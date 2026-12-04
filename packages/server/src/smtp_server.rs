use crate::mail_handler::MailinHandler;
use crate::models::MailEvent;
use crate::relay::{AutoRelay, OutgoingConfig};
use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use mailin::response::{AUTH_OK, AUTHENTICATION_REQUIRED, INVALID_CREDENTIALS};
use mailin::{Action, Handler, Response, SessionBuilder};
use std::io::{self, BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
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

pub struct SmtpServer {
    db_path: String,
    attachments_dir: PathBuf,
    sender: broadcast::Sender<MailEvent>,
    auto_relay: Option<(AutoRelay, OutgoingConfig)>,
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
        }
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
        let runtime = tokio::runtime::Handle::current();
        let smtp_port = std::env::var("SMTP_PORT").unwrap_or_else(|_| "1025".to_string());
        task::spawn_blocking(move || {
            let bind_addr = format!("0.0.0.0:{}", smtp_port);
            let listener = TcpListener::bind(&bind_addr).unwrap();
            let logger = crate::log::Logger::global();
            logger.info(format!("SMTP server listening on {bind_addr}"));
            let mut handler =
                MailinHandler::new(db_path, sender).with_attachments_dir(attachments_dir);
            if let Some((auto_relay, outgoing)) = auto_relay {
                logger.info("Auto-relay enabled");
                let _guard = runtime.enter();
                handler = handler.with_auto_relay(auto_relay, outgoing);
            }
            let credentials = Credentials::from_env();
            if credentials.is_some() {
                logger.info("SMTP authentication required");
            }
            serve(listener, handler, credentials);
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
) {
    let builder = SessionBuilder::new("example.com");
    for stream in listener.incoming() {
        let stream = match stream {
            Ok(stream) => stream,
            Err(e) => {
                crate::log::Logger::global().error(format!("SMTP connection failed: {e}"));
                continue;
            }
        };
        let (builder, handler, credentials) =
            (builder.clone(), handler.clone(), credentials.clone());
        std::thread::spawn(move || {
            // A client that hangs up or times out only ends its own session.
            let _ = handle_connection(stream, &builder, handler, credentials.as_ref());
        });
    }
}

fn handle_connection<H: Handler>(
    stream: TcpStream,
    builder: &SessionBuilder,
    handler: H,
    credentials: Option<&Credentials>,
) -> io::Result<()> {
    stream.set_read_timeout(Some(FIVE_MINUTES))?;
    stream.set_write_timeout(Some(FIVE_MINUTES))?;
    let mut session = builder.build(stream.peer_addr()?.ip(), handler);
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut writer = stream;
    let mut authenticated = false;
    let mut in_data = false;
    write_response(&mut writer, &session.greeting())?;
    while let Some(line) = read_line(&mut reader)? {
        // Message lines go to mailin untouched, even one that looks like a command.
        if in_data {
            in_data = line != b".\r\n";
            if !write_response(&mut writer, &session.process(&line))? {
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
                    write!(writer, "334 {prompt}\r\n")?;
                    writer.flush()?;
                    read_line(&mut reader)?.ok_or_else(|| io::ErrorKind::UnexpectedEof.into())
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
                }
                writer.write_all(&reply)?;
                writer.flush()?;
                continue;
            }
            _ => session.process(&line),
        };
        in_data = response.code == 354;
        if !write_response(&mut writer, &response)? {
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
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("mails.db").to_string_lossy().to_string();
        init_db(&db_path).unwrap();
        let (sender, _) = broadcast::channel(4);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let handler = MailinHandler::new(db_path.clone(), sender);
        std::thread::spawn(move || serve(listener, handler, credentials));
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
}
