use crate::faults::FaultRules;
use crate::mail_handler::MailinHandler;
use crate::models::MailEvent;
use crate::relay::{AutoRelay, OutgoingConfig};
use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use mailin::response::{AUTH_OK, AUTHENTICATION_REQUIRED, INVALID_CREDENTIALS};
use mailin::{Action, Handler, Response, SessionBuilder};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject};
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::{sync::broadcast, task};

const FIVE_MINUTES: Duration = Duration::from_secs(5 * 60);
// base64 of "Username:" and "Password:", the AUTH LOGIN prompts
const USERNAME_PROMPT: &str = "VXNlcm5hbWU6";
const PASSWORD_PROMPT: &str = "UGFzc3dvcmQ6";

/// Credentials AUTH must match, set by `INCOMING_USER` and `INCOMING_PASS`.
#[derive(Clone)]
pub struct Credentials {
    user: String,
    pass: String,
}

impl Credentials {
    /// Both variables set and non-empty, like MailDev; otherwise AUTH is optional.
    pub fn from_env() -> Option<Self> {
        let var = |name| std::env::var(name).ok().filter(|v: &String| !v.is_empty());
        Some(Self {
            user: var("INCOMING_USER")?,
            pass: var("INCOMING_PASS")?,
        })
    }

    fn matches(&self, user: &[u8], pass: &[u8]) -> bool {
        self.user.as_bytes() == user && self.pass.as_bytes() == pass
    }
}

/// TLS on connect (SMTPS), set by `INCOMING_SECURE`, `INCOMING_CERT` and `INCOMING_KEY`.
/// STARTTLS is never announced, as in MailDev.
pub fn tls_from_env() -> Result<Option<Arc<ServerConfig>>, String> {
    let var = |name| std::env::var(name).ok().filter(|v: &String| !v.is_empty());
    let secure = var("INCOMING_SECURE").is_some_and(|v| matches!(v.as_str(), "true" | "1"));
    if !secure {
        return Ok(None);
    }
    let cert = var("INCOMING_CERT").ok_or("INCOMING_SECURE needs INCOMING_CERT")?;
    let key = var("INCOMING_KEY").ok_or("INCOMING_SECURE needs INCOMING_KEY")?;
    tls_config(Path::new(&cert), Path::new(&key)).map(Some)
}

/// Builds the TLS server configuration from a PEM certificate chain and a PEM private key.
pub fn tls_config(cert: &Path, key: &Path) -> Result<Arc<ServerConfig>, String> {
    load_tls(cert, key, "INCOMING_CERT", "INCOMING_KEY")
}

/// Same as `tls_config`; the variable names only label the error messages.
pub fn load_tls(
    cert: &Path,
    key: &Path,
    cert_var: &str,
    key_var: &str,
) -> Result<Arc<ServerConfig>, String> {
    let certs = CertificateDer::pem_file_iter(cert)
        .map_err(|e| format!("cannot read {cert_var} {}: {e}", cert.display()))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("invalid {cert_var} {}: {e}", cert.display()))?;
    if certs.is_empty() {
        return Err(format!("no certificate in {cert_var} {}", cert.display()));
    }
    let key = PrivateKeyDer::from_pem_file(key)
        .map_err(|e| format!("cannot read {key_var} {}: {e}", key.display()))?;
    // ring is the only crypto provider compiled in, so rustls picks it.
    ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .map(Arc::new)
        .map_err(|e| format!("{cert_var} and {key_var} do not match: {e}"))
}

/// Extension names to leave out of the EHLO reply, set by `HIDE_EXTENSIONS` (comma separated,
/// case-insensitive). Names the server does not announce are ignored.
pub fn hidden_extensions_from_env() -> Vec<String> {
    std::env::var("HIDE_EXTENSIONS")
        .unwrap_or_default()
        .split(',')
        .map(|name| name.trim().to_ascii_uppercase())
        .filter(|name| !name.is_empty())
        .collect()
}

pub struct SmtpServer {
    db_path: String,
    attachments_dir: PathBuf,
    sender: broadcast::Sender<MailEvent>,
    auto_relay: Option<(AutoRelay, OutgoingConfig)>,
    fault_rules: Option<FaultRules>,
}

impl SmtpServer {
    pub fn new(
        db_path: String,
        attachments_dir: PathBuf,
        sender: broadcast::Sender<MailEvent>,
    ) -> Self {
        Self {
            db_path,
            attachments_dir,
            sender,
            auto_relay: None,
            fault_rules: None,
        }
    }

    pub fn with_fault_rules(mut self, rules: FaultRules) -> Self {
        self.fault_rules = Some(rules);
        self
    }

    pub fn with_auto_relay(mut self, auto_relay: AutoRelay, outgoing: OutgoingConfig) -> Self {
        self.auto_relay = Some((auto_relay, outgoing));
        self
    }

    pub async fn run(&self) {
        let db_path = self.db_path.clone();
        let attachments_dir = self.attachments_dir.clone();
        let sender = self.sender.clone();
        let auto_relay = self.auto_relay.clone();
        let fault_rules = self.fault_rules.clone();
        let runtime = tokio::runtime::Handle::current();
        let tls = tls_from_env().unwrap_or_else(|message| {
            crate::log::Logger::global().error(message);
            std::process::exit(1);
        });
        let smtp_port = std::env::var("SMTP_PORT").unwrap_or_else(|_| "1025".to_string());
        task::spawn_blocking(move || {
            let host = crate::listen::smtp_host();
            let listener = crate::listen::bind(&host, &smtp_port).unwrap();
            let logger = crate::log::Logger::global();
            logger.info(format!(
                "SMTP server listening on {}",
                listener.local_addr().unwrap()
            ));
            let mut handler =
                MailinHandler::new(db_path, sender).with_attachments_dir(attachments_dir);
            if let Some(rules) = fault_rules {
                logger.info("SMTP fault rules enabled");
                handler = handler.with_fault_rules(rules);
            }
            if let Some((auto_relay, outgoing)) = auto_relay {
                logger.info("Auto-relay enabled");
                let _guard = runtime.enter();
                handler = handler.with_auto_relay(auto_relay, outgoing);
            }
            let credentials = Credentials::from_env();
            if tls.is_some() {
                logger.info("SMTP over TLS (implicit)");
            }
            if credentials.is_some() {
                logger.info("SMTP authentication required");
            }
            serve(
                listener,
                handler,
                credentials,
                tls,
                hidden_extensions_from_env(),
            );
        })
        .await
        .unwrap();
    }
}

/// Accepts SMTP connections forever, one thread each.
///
/// mailin only offers AUTH over TLS and, once AUTH is on, requires it. So AUTH is handled here,
/// in front of the mailin session: always offered, checked against `credentials` when set, and
/// then required before MAIL FROM.
pub fn serve<H: Handler + Clone + Send + 'static>(
    listener: TcpListener,
    handler: H,
    credentials: Option<Credentials>,
    tls: Option<Arc<ServerConfig>>,
    hidden: Vec<String>,
) {
    let hidden = Arc::new(hidden);
    let builder = SessionBuilder::new("example.com");
    for stream in listener.incoming() {
        let stream = match stream {
            Ok(stream) => stream,
            Err(e) => {
                crate::log::Logger::global().error(format!("SMTP connection failed: {e}"));
                continue;
            }
        };
        let (builder, handler, credentials, tls, hidden) = (
            builder.clone(),
            handler.clone(),
            credentials.clone(),
            tls.clone(),
            hidden.clone(),
        );
        std::thread::spawn(move || {
            // A client that hangs up or times out only ends its own session.
            let _ = (|| {
                stream.set_read_timeout(Some(FIVE_MINUTES))?;
                stream.set_write_timeout(Some(FIVE_MINUTES))?;
                let peer = stream.peer_addr()?.ip();
                match tls {
                    Some(config) => {
                        let connection = ServerConnection::new(config).map_err(io::Error::other)?;
                        let stream = StreamOwned::new(connection, stream);
                        handle_connection(
                            stream,
                            peer,
                            &builder,
                            handler,
                            credentials.as_ref(),
                            &hidden,
                        )
                    }
                    None => handle_connection(
                        stream,
                        peer,
                        &builder,
                        handler,
                        credentials.as_ref(),
                        &hidden,
                    ),
                }
            })();
        });
    }
}

fn handle_connection<S: Read + Write, H: Handler>(
    stream: S,
    peer: std::net::IpAddr,
    builder: &SessionBuilder,
    handler: H,
    credentials: Option<&Credentials>,
    hidden: &[String],
) -> io::Result<()> {
    let mut session = builder.build(peer, handler);
    let mut conn = BufReader::new(stream);
    let mut authenticated = false;
    let mut in_data = false;
    write_response(conn.get_mut(), &session.greeting())?;
    while let Some(line) = read_line(&mut conn)? {
        // Message lines go to mailin untouched, even one that looks like a command.
        if in_data {
            in_data = line != b".\r\n";
            if !write_response(conn.get_mut(), &session.process(&line))? {
                return Ok(());
            }
            continue;
        }
        let verb = line
            .split(|b| b.is_ascii_whitespace())
            .next()
            .unwrap_or_default()
            .to_ascii_uppercase();
        let response = match verb.as_slice() {
            b"AUTH" if authenticated => Response::custom(503, "Already authenticated".into()),
            b"AUTH" => {
                let mut challenge = |prompt: &str| -> io::Result<Vec<u8>> {
                    write!(conn.get_mut(), "334 {prompt}\r\n")?;
                    conn.get_mut().flush()?;
                    read_line(&mut conn)?.ok_or_else(|| io::ErrorKind::UnexpectedEof.into())
                };
                let response = authenticate(&line[4..], &mut challenge, credentials)?;
                authenticated = response.code == 235;
                response
            }
            b"MAIL" if credentials.is_some() && !authenticated => AUTHENTICATION_REQUIRED,
            b"EHLO" => {
                let response = session.process(&line);
                let mut reply = response.buffer()?;
                if response.code == 250 {
                    announce_auth(&mut reply);
                    reply = hide_extensions(&reply, hidden);
                }
                conn.get_mut().write_all(&reply)?;
                conn.get_mut().flush()?;
                continue;
            }
            _ => session.process(&line),
        };
        in_data = response.code == 354;
        if !write_response(conn.get_mut(), &response)? {
            return Ok(());
        }
    }
    Ok(())
}

/// Reads one line with its CRLF; `None` once the client has closed the connection.
fn read_line(reader: &mut impl BufRead) -> io::Result<Option<Vec<u8>>> {
    let mut line = Vec::with_capacity(80);
    Ok((reader.read_until(b'\n', &mut line)? > 0).then_some(line))
}

/// Writes the response, if any; returns false when the session must end.
fn write_response(writer: &mut impl Write, response: &Response) -> io::Result<bool> {
    response.write_to(writer)?;
    writer.flush()?;
    Ok(response.action != Action::Close)
}

/// Adds `AUTH PLAIN LOGIN` as the last line of a multiline EHLO reply.
fn announce_auth(reply: &mut Vec<u8>) {
    let last_line = reply[..reply.len().saturating_sub(2)]
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(0, |i| i + 1);
    if let Some(separator) = reply.get_mut(last_line + 3) {
        *separator = b'-';
    }
    reply.extend_from_slice(b"250 AUTH PLAIN LOGIN\r\n");
}

/// Drops the extension lines named in `hidden` from a multiline EHLO reply, keeping the greeting
/// line and the `250-` / `250 ` separators right.
fn hide_extensions(reply: &[u8], hidden: &[String]) -> Vec<u8> {
    if hidden.is_empty() {
        return reply.to_vec();
    }
    let text = String::from_utf8_lossy(reply);
    let mut lines: Vec<&str> = text
        .split("\r\n")
        .filter(|line| !line.is_empty())
        .enumerate()
        .filter(|(i, line)| {
            let keyword = line.get(4..).unwrap_or_default();
            let keyword = keyword.split_whitespace().next().unwrap_or_default();
            *i == 0 || !hidden.iter().any(|h| h.eq_ignore_ascii_case(keyword))
        })
        .map(|(_, line)| line)
        .collect();
    let last = lines.pop().unwrap_or_default();
    let mut out = String::new();
    for line in lines {
        out.push_str(&format!(
            "{}-{}\r\n",
            &line[..3],
            line.get(4..).unwrap_or_default()
        ));
    }
    out.push_str(&format!(
        "{} {}\r\n",
        &last[..3],
        last.get(4..).unwrap_or_default()
    ));
    out.into_bytes()
}

/// Runs an AUTH PLAIN or AUTH LOGIN exchange (RFC 4954). Without `expected` credentials, any
/// user and password are accepted.
fn authenticate(
    args: &[u8],
    challenge: &mut dyn FnMut(&str) -> io::Result<Vec<u8>>,
    expected: Option<&Credentials>,
) -> io::Result<Response> {
    let args = String::from_utf8_lossy(args);
    let mut words = args.split_whitespace();
    let mechanism = words.next().unwrap_or_default().to_ascii_uppercase();
    let initial = words.next().map(|w| w.as_bytes().to_vec());
    // The decoded answer to a prompt; None when the client cancels with "*" or sends bad base64.
    let mut answer = |prompt: &str, given: Option<Vec<u8>>| -> io::Result<Option<Vec<u8>>> {
        let line = match given {
            Some(line) => line,
            None => challenge(prompt)?,
        };
        Ok(BASE64.decode(line.trim_ascii()).ok())
    };
    let given = match mechanism.as_str() {
        "PLAIN" => answer("", initial)?.and_then(|decoded| {
            // authorization identity, NUL, user, NUL, password
            let mut parts = decoded.split(|&b| b == 0).skip(1);
            Some((parts.next()?.to_vec(), parts.next()?.to_vec()))
        }),
        "LOGIN" => match answer(USERNAME_PROMPT, initial)? {
            Some(user) => answer(PASSWORD_PROMPT, None)?.map(|pass| (user, pass)),
            None => None,
        },
        _ => {
            return Ok(Response::custom(
                504,
                "Unrecognized authentication type".into(),
            ));
        }
    };
    Ok(match given {
        None => Response::custom(501, "Authentication cancelled or malformed".into()),
        Some((user, pass)) if expected.is_none_or(|c| c.matches(&user, &pass)) => AUTH_OK,
        Some(_) => INVALID_CREDENTIALS,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::init_db;
    use rusqlite::Connection;
    use std::io::{BufRead, BufReader, Write};
    use std::net::{SocketAddr, TcpStream};

    /// Starts a server on a free port and returns its address and database path.
    fn start(credentials: Option<Credentials>) -> (SocketAddr, String, tempfile::TempDir) {
        start_with(credentials, None, vec![])
    }

    fn start_with(
        credentials: Option<Credentials>,
        tls: Option<Arc<ServerConfig>>,
        hidden: Vec<String>,
    ) -> (SocketAddr, String, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("mails.db").to_string_lossy().to_string();
        init_db(&db_path).unwrap();
        let (sender, _) = broadcast::channel(4);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handler = MailinHandler::new(db_path.clone(), sender);
        std::thread::spawn(move || serve(listener, handler, credentials, tls, hidden));
        (addr, db_path, dir)
    }

    struct Client {
        reader: BufReader<TcpStream>,
        writer: TcpStream,
    }

    impl Client {
        fn connect(addr: SocketAddr) -> Self {
            let stream = TcpStream::connect(addr).unwrap();
            let mut client = Self {
                reader: BufReader::new(stream.try_clone().unwrap()),
                writer: stream,
            };
            client.reply();
            client
        }

        /// Reads a full (possibly multiline) reply.
        fn reply(&mut self) -> String {
            let mut reply = String::new();
            loop {
                let mut line = String::new();
                self.reader.read_line(&mut line).unwrap();
                reply.push_str(&line);
                if line.as_bytes().get(3) != Some(&b'-') {
                    return reply;
                }
            }
        }

        fn send(&mut self, line: &str) -> String {
            self.writer
                .write_all(format!("{line}\r\n").as_bytes())
                .unwrap();
            self.reply()
        }

        /// Sends a mail after EHLO and returns the reply to MAIL FROM, or to the final dot.
        fn deliver(&mut self, auth: &[&str]) -> String {
            self.send("EHLO client.example.com");
            for line in auth {
                self.send(line);
            }
            let mail = self.send("MAIL FROM:<a@example.com>");
            if !mail.starts_with('2') {
                return mail;
            }
            self.send("RCPT TO:<b@example.com>");
            self.send("DATA");
            self.send("Subject: hi\r\n\r\nMAIL FROM:<not-a-command@example.com>\r\nAUTH LOGIN\r\n.")
        }
    }

    fn stored(db_path: &str) -> i64 {
        let conn = Connection::open(db_path).unwrap();
        conn.query_row("SELECT COUNT(*) FROM mails", [], |r| r.get(0))
            .unwrap()
    }

    // base64 of "\0alice\0secret", "alice", "secret", "\0alice\0wrong"
    const PLAIN_GOOD: &str = "AUTH PLAIN AGFsaWNlAHNlY3JldA==";
    const PLAIN_BAD: &str = "AUTH PLAIN AGFsaWNlAHdyb25n";

    fn alice() -> Option<Credentials> {
        Some(Credentials {
            user: "alice".into(),
            pass: "secret".into(),
        })
    }

    #[test]
    fn ehlo_announces_8bitmime_unless_hidden() {
        let (addr, _db, _dir) = start(None);
        let reply = Client::connect(addr).send("EHLO client.example.com");
        assert!(reply.contains("8BITMIME"), "{reply}");

        let hidden = vec!["8BITMIME".to_string(), "PIPELINING".to_string()];
        let (addr, db_path, _dir) = start_with(None, None, hidden);
        let mut client = Client::connect(addr);
        let reply = client.send("EHLO client.example.com");
        assert!(!reply.contains("8BITMIME"), "{reply}");
        assert!(reply.starts_with("250-") && reply.contains("AUTH PLAIN LOGIN"));
        assert!(reply.ends_with("250 AUTH PLAIN LOGIN\r\n"), "{reply}");
        assert!(client.send("MAIL FROM:<a@example.com>").starts_with("250"));
        assert!(client.send("RCPT TO:<b@example.com>").starts_with("250"));
        assert!(client.send("DATA").starts_with("354"));
        assert!(
            client
                .send("Subject: hi\r\n\r\nbody\r\n.")
                .starts_with("250")
        );
        assert_eq!(stored(&db_path), 1);
    }

    #[test]
    fn fault_rules_reject_or_delay_a_recipient() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("mails.db").to_string_lossy().to_string();
        init_db(&db_path).unwrap();
        let (sender, _) = broadcast::channel(4);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let rules = crate::faults::parse_fault_rules(
            r#"[{"match": "fail@example.com", "reply": 550},
                {"match": "*@slow.example.com", "delay_ms": 400}]"#,
        )
        .unwrap();
        let handler = MailinHandler::new(db_path.clone(), sender).with_fault_rules(rules);
        std::thread::spawn(move || serve(listener, handler, None, None, vec![]));

        let mut client = Client::connect(addr);
        client.send("EHLO client.example.com");
        client.send("MAIL FROM:<a@example.com>");
        assert!(client.send("RCPT TO:<fail@example.com>").starts_with("550"));
        // Nothing accepted: the message cannot be sent, and nothing is stored.
        assert!(!client.send("DATA").starts_with("354"));
        assert_eq!(stored(&db_path), 0);

        // No rule: stored as usual.
        assert!(client.send("RCPT TO:<ok@example.com>").starts_with("250"));
        assert!(client.send("DATA").starts_with("354"));
        assert!(
            client
                .send("Subject: hi\r\n\r\nbody\r\n.")
                .starts_with("250")
        );
        assert_eq!(stored(&db_path), 1);

        // Delayed: the reply comes late, but it is an acceptance.
        let mut client = Client::connect(addr);
        client.send("EHLO client.example.com");
        client.send("MAIL FROM:<a@example.com>");
        let start = std::time::Instant::now();
        assert!(
            client
                .send("RCPT TO:<x@slow.example.com>")
                .starts_with("250")
        );
        assert!(start.elapsed() >= std::time::Duration::from_millis(400));
    }

    #[test]
    fn hide_extensions_keeps_a_valid_multiline_reply() {
        let reply = b"250-host\r\n250-8BITMIME\r\n250 AUTH PLAIN LOGIN\r\n";
        let hide = |names: &[&str]| {
            let names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
            String::from_utf8(hide_extensions(reply, &names)).unwrap()
        };
        assert_eq!(hide(&["8BITMIME"]), "250-host\r\n250 AUTH PLAIN LOGIN\r\n");
        assert_eq!(hide(&["8BITMIME", "AUTH"]), "250 host\r\n");
        assert_eq!(
            hide(&["STARTTLS"]),
            "250-host\r\n250-8BITMIME\r\n250 AUTH PLAIN LOGIN\r\n"
        );
    }

    #[test]
    fn with_credentials_only_an_authenticated_client_can_send() {
        let (addr, db_path, _dir) = start(alice());

        let mut client = Client::connect(addr);
        assert!(client.deliver(&[]).starts_with("530"));
        let mut client = Client::connect(addr);
        assert!(
            client
                .send("EHLO client.example.com")
                .contains("AUTH PLAIN LOGIN")
        );
        assert!(client.send(PLAIN_BAD).starts_with("535"));
        assert!(client.send("MAIL FROM:<a@example.com>").starts_with("530"));
        assert_eq!(stored(&db_path), 0);

        let mut client = Client::connect(addr);
        assert!(client.deliver(&[PLAIN_GOOD]).starts_with("250"));
        // AUTH LOGIN, with a RSET before the mail
        let mut client = Client::connect(addr);
        assert!(client.send("EHLO client.example.com").starts_with("250"));
        assert!(client.send("AUTH LOGIN").starts_with("334"));
        assert!(client.send("YWxpY2U=").starts_with("334"));
        assert!(client.send("c2VjcmV0").starts_with("235"));
        assert!(client.send("RSET").starts_with("250"));
        assert!(client.send("MAIL FROM:<a@example.com>").starts_with("250"));
        assert_eq!(stored(&db_path), 1);
    }

    #[test]
    fn without_credentials_auth_is_offered_and_optional() {
        let (addr, db_path, _dir) = start(None);

        let mut client = Client::connect(addr);
        assert!(
            client
                .send("EHLO client.example.com")
                .contains("AUTH PLAIN LOGIN")
        );
        assert!(client.send(PLAIN_BAD).starts_with("235"));
        let mut client = Client::connect(addr);
        assert!(
            client
                .deliver(&["AUTH LOGIN Ym9i", "YW55"])
                .starts_with("250")
        );
        let mut client = Client::connect(addr);
        assert!(client.deliver(&[]).starts_with("250"));
        assert_eq!(stored(&db_path), 2);
    }

    /// A throwaway self-signed certificate for localhost, written as PEM files.
    fn test_cert(dir: &Path) -> (PathBuf, PathBuf, CertificateDer<'static>) {
        let cert = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
        let (cert_path, key_path) = (dir.join("cert.pem"), dir.join("key.pem"));
        std::fs::write(&cert_path, cert.cert.pem()).unwrap();
        std::fs::write(&key_path, cert.signing_key.serialize_pem()).unwrap();
        (cert_path, key_path, cert.cert.der().clone())
    }

    #[test]
    fn implicit_tls_receives_a_mail_and_never_announces_starttls() {
        let dir = tempfile::tempdir().unwrap();
        let (cert, key, der) = test_cert(dir.path());
        let config = tls_config(&cert, &key).unwrap();
        let (addr, db_path, _db) = start_with(None, Some(config), vec![]);

        let mut roots = rustls::RootCertStore::empty();
        roots.add(der).unwrap();
        let client_config = Arc::new(
            rustls::ClientConfig::builder()
                .with_root_certificates(roots)
                .with_no_client_auth(),
        );
        let connection =
            rustls::ClientConnection::new(client_config, "localhost".try_into().unwrap()).unwrap();
        let mut stream = StreamOwned::new(connection, TcpStream::connect(addr).unwrap());
        let read = |stream: &mut StreamOwned<_, _>| {
            let mut reply = String::new();
            loop {
                let mut line = Vec::new();
                loop {
                    let mut byte = [0u8];
                    stream.read_exact(&mut byte).unwrap();
                    line.push(byte[0]);
                    if byte[0] == b'\n' {
                        break;
                    }
                }
                let line = String::from_utf8(line).unwrap();
                reply.push_str(&line);
                if line.as_bytes().get(3) != Some(&b'-') {
                    return reply;
                }
            }
        };
        assert!(read(&mut stream).starts_with("220"));
        let send = |stream: &mut StreamOwned<_, _>, line: &str| {
            stream.write_all(format!("{line}\r\n").as_bytes()).unwrap();
            read(stream)
        };
        let ehlo = send(&mut stream, "EHLO client.example.com");
        assert!(ehlo.starts_with("250"));
        assert!(!ehlo.to_ascii_uppercase().contains("STARTTLS"), "{ehlo}");
        send(&mut stream, "MAIL FROM:<a@example.com>");
        send(&mut stream, "RCPT TO:<b@example.com>");
        send(&mut stream, "DATA");
        assert!(send(&mut stream, "Subject: hi\r\n\r\nbody\r\n.").starts_with("250"));
        assert_eq!(stored(&db_path), 1);
    }

    #[test]
    fn plain_text_connection_to_a_tls_server_stores_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (cert, key, _) = test_cert(dir.path());
        let (addr, db_path, _db) = start_with(None, Some(tls_config(&cert, &key).unwrap()), vec![]);
        let mut stream = TcpStream::connect(addr).unwrap();
        stream.write_all(b"EHLO a\r\n").unwrap();
        let mut sink = Vec::new();
        let _ = stream.read_to_end(&mut sink);
        assert!(!String::from_utf8_lossy(&sink).contains("250"));
        assert_eq!(stored(&db_path), 0);
    }

    #[test]
    fn tls_config_fails_clearly_without_a_readable_cert_or_key() {
        let dir = tempfile::tempdir().unwrap();
        let (cert, key, _) = test_cert(dir.path());
        let missing = dir.path().join("missing.pem");
        let error = |r: Result<Arc<ServerConfig>, String>| r.err().unwrap();
        assert!(error(tls_config(&missing, &key)).contains("INCOMING_CERT"));
        assert!(error(tls_config(&cert, &missing)).contains("INCOMING_KEY"));
        let empty = dir.path().join("empty.pem");
        std::fs::write(&empty, "").unwrap();
        assert!(error(tls_config(&empty, &key)).contains("no certificate"));
        assert!(error(tls_config(&cert, &empty)).contains("INCOMING_KEY"));
    }

    #[test]
    fn tls_from_env_is_off_by_default_and_needs_cert_and_key() {
        // Env is process-wide: this is the only test touching these variables.
        unsafe {
            for name in ["INCOMING_SECURE", "INCOMING_CERT", "INCOMING_KEY"] {
                std::env::remove_var(name);
            }
        }
        assert!(tls_from_env().unwrap().is_none());
        unsafe { std::env::set_var("INCOMING_SECURE", "true") };
        assert!(tls_from_env().err().unwrap().contains("INCOMING_CERT"));
        unsafe { std::env::set_var("INCOMING_CERT", "/nonexistent/cert.pem") };
        assert!(tls_from_env().err().unwrap().contains("INCOMING_KEY"));
        unsafe { std::env::set_var("INCOMING_KEY", "/nonexistent/key.pem") };
        assert!(tls_from_env().err().unwrap().contains("cannot read"));
        unsafe {
            for name in ["INCOMING_SECURE", "INCOMING_CERT", "INCOMING_KEY"] {
                std::env::remove_var(name);
            }
        }
    }
}
