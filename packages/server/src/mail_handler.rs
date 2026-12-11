use crate::faults::FaultRules;
use crate::log::Logger;
use crate::models::{Attachment, MailEvent, Recipient, StoredMail, rewrite_cid_references};
use crate::relay::{AutoRelay, OutgoingConfig};
use mail_parser::{Message, MessageParser, MimeHeaders};
use mailin::{
    Handler, Response,
    response::{INTERNAL_ERROR, OK, TRANSACTION_FAILED},
};
use std::path::PathBuf;
use tokio::{io, sync::broadcast};

#[derive(Clone)]
pub struct MailinHandler {
    buffer: Vec<u8>,
    envelope_to: Vec<String>,
    db_path: String,
    attachments_dir: PathBuf,
    sender: broadcast::Sender<MailEvent>,
    logger: Logger,
    auto_relay: Option<(AutoRelay, OutgoingConfig, tokio::runtime::Handle)>,
    fault_rules: Option<FaultRules>,
}

impl MailinHandler {
    pub fn new(db_path: String, sender: broadcast::Sender<MailEvent>) -> Self {
        Self {
            buffer: Vec::new(),
            envelope_to: Vec::new(),
            db_path,
            attachments_dir: PathBuf::from("./attachments"),
            sender,
            logger: Logger::global().clone(),
            auto_relay: None,
            fault_rules: None,
        }
    }

    /// Delays or rejects recipients as `rules` say.
    pub fn with_fault_rules(mut self, rules: FaultRules) -> Self {
        self.fault_rules = Some(rules);
        self
    }

    /// Relays every stored mail through `outgoing`, on the runtime of the caller.
    pub fn with_auto_relay(mut self, auto_relay: AutoRelay, outgoing: OutgoingConfig) -> Self {
        self.auto_relay = Some((auto_relay, outgoing, tokio::runtime::Handle::current()));
        self
    }

    pub fn logger(&self) -> &Logger {
        &self.logger
    }

    /// Logs through `logger` instead of the global one.
    #[cfg(test)]
    pub fn with_logger(mut self, logger: Logger) -> Self {
        self.logger = logger;
        self
    }

    /// Stores attachment files under `dir` instead of `./attachments`.
    pub fn with_attachments_dir(mut self, dir: PathBuf) -> Self {
        self.attachments_dir = dir;
        self
    }

    /// Stores a raw RFC 822 message as if it had been received over SMTP.
    pub fn import(&mut self, raw: &[u8]) -> Result<(), Response> {
        self.buffer = raw.to_vec();
        self.envelope_to.clear();
        self.store()
    }

    fn storage_error(&self, err: rusqlite::Error) -> Response {
        self.logger
            .error(format!("Could not store a message: {err}"));
        INTERNAL_ERROR
    }

    /// Parses the buffered message and stores it. Returns the SMTP reply to send on failure.
    fn store(&self) -> Result<(), Response> {
        let full_message: String = String::from_utf8_lossy(&self.buffer).to_string();
        let message: Message = MessageParser::default()
            .parse(&full_message)
            .ok_or_else(|| {
                self.logger
                    .error("Rejected a message that could not be parsed");
                TRANSACTION_FAILED
            })?;
        let conn = crate::db::open_db(&self.db_path).map_err(|e| self.storage_error(e))?;

        let (from_address, from_name) = first_address(message.from());
        let (to_address, to_name) = first_address(message.to());
        let to = recipients(message.to());
        let cc = recipients(message.cc());
        let bcc = bcc_recipients(&self.envelope_to, &[&to, &cc]);
        let subject = message.subject().unwrap_or_default().to_string();
        let html = message
            .body_html(0)
            .map(|s| s.to_string())
            .unwrap_or_default();
        let text = message
            .body_text(0)
            .map(|s| s.to_string())
            .unwrap_or_default();
        let date = message.date().cloned().unwrap_or_else(now).to_rfc3339();

        // Insert mail record first to get the ID
        conn.execute(
            "INSERT INTO mails (from_address, from_name, to_address, to_name, subject, html, text, date, is_read, raw, to_list, cc_list, bcc_list) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 0, ?, ?, ?, ?)",
            rusqlite::params![
                from_address,
                from_name,
                to_address,
                to_name,
                subject,
                html,
                text,
                date,
                self.buffer,
                serde_json::to_string(&to).unwrap_or_default(),
                serde_json::to_string(&cc).unwrap_or_default(),
                serde_json::to_string(&bcc).unwrap_or_default(),
            ],
        )
        .map_err(|e| self.storage_error(e))?;

        let mail_id = conn.last_insert_rowid();

        // Process attachments using correct mail_parser API
        let mut stored_attachments = Vec::new();
        self.logger.info(format!(
            "Processing {} attachments",
            message.attachment_count()
        ));

        for i in 0..message.attachment_count() {
            if let Some(attachment) = message.attachment(i as u32) {
                let filename = safe_filename(attachment.attachment_name(), i);

                let data = attachment.contents().to_vec();
                let headers = attachment.headers();

                // Extract content type from headers
                let content_type = headers
                    .iter()
                    .find_map(|header| {
                        if let mail_parser::HeaderName::ContentType = header.name
                            && let mail_parser::HeaderValue::ContentType(ct) = &header.value
                        {
                            if let Some(subtype) = &ct.c_subtype {
                                return Some(format!("{}/{}", ct.c_type, subtype));
                            } else {
                                return Some(ct.c_type.to_string());
                            }
                        }
                        None
                    })
                    .unwrap_or_else(|| "application/octet-stream".to_string());
                let content_id = attachment.content_id().map(|id| id.to_string());
                let content_disposition = Some("attachment".to_string());
                let size_bytes = data.len() as i64;

                // Save file to disk with unique name
                let unique_filename = format!("{}_{}_{}", mail_id, i, filename);
                let file_url = format!("/attachments/{}", unique_filename);
                let file_path = self.attachments_dir.join(&unique_filename);
                if let Err(err) = std::fs::write(&file_path, &data) {
                    self.logger.error(format!(
                        "Could not store attachment {}: {err}",
                        file_path.display()
                    ));
                    continue;
                }

                conn.execute(
                    "INSERT INTO attachments (mail_id, filename, content_type, content_disposition, size_bytes, file_url, content_id) VALUES (?, ?, ?, ?, ?, ?, ?)",
                    rusqlite::params![
                        mail_id,
                        filename.clone(),
                        content_type.clone(),
                        content_disposition.clone(),
                        size_bytes,
                        file_url.clone(),
                        content_id.clone()
                    ],
                )
                .map_err(|e| self.storage_error(e))?;

                let attachment_id = conn.last_insert_rowid();
                stored_attachments.push(Attachment {
                    id: attachment_id,
                    mail_id,
                    filename,
                    content_type,
                    content_disposition,
                    size_bytes,
                    file_url,
                    content_id,
                });
            }
        }

        if let Some((auto_relay, outgoing, runtime)) = &self.auto_relay {
            let all: Vec<String> = to
                .iter()
                .chain(&cc)
                .chain(&bcc)
                .map(|r| r.address.clone())
                .collect();
            let recipients = auto_relay.recipients(&all);
            if recipients.is_empty() {
                self.logger.verbose(format!(
                    "Auto-relay: no recipient allowed for mail {mail_id}"
                ));
            } else {
                let (outgoing, logger, from, raw) = (
                    outgoing.clone(),
                    self.logger.clone(),
                    from_address.clone(),
                    self.buffer.clone(),
                );
                runtime.spawn(async move {
                    match outgoing.relay(&from, &recipients, &raw).await {
                        Ok(()) => logger.verbose(format!(
                            "Auto-relayed mail {mail_id} to {}",
                            recipients.join(", ")
                        )),
                        Err(e) => {
                            logger.error(format!("Auto-relay of mail {mail_id} failed: {e:?}"))
                        }
                    }
                });
            }
        }

        let mut sse_mail = StoredMail {
            id: mail_id,
            from_address: from_address.clone(),
            from_name: from_name.to_string(),
            to_address: to_address.clone(),
            to_name: to_name.to_string(),
            to,
            cc,
            bcc,
            subject: subject.clone(),
            html: rewrite_cid_references(&html, &stored_attachments),
            text: text.clone(),
            date: date.clone(),
            is_read: false,
            attachments: stored_attachments,
            links: Vec::new(),
            codes: Vec::new(),
        };
        sse_mail.extract();
        self.logger.verbose(format!(
            "Received mail {mail_id} from {from_address} to {to_address}: {subject}"
        ));
        self.logger.mail_contents(&sse_mail);
        // Notify via SSE
        let _ = self.sender.send(MailEvent::New(Box::new(sse_mail)));
        Ok(())
    }
}

impl Handler for MailinHandler {
    /// Applies the fault rules: waits (this runs on the connection's own thread), then answers
    /// with the rule's error code. A rejected recipient never reaches `data_start`.
    fn rcpt(&mut self, to: &str) -> Response {
        let Some(rules) = &self.fault_rules else {
            return OK;
        };
        let fault = rules.fault_for(to);
        if !fault.delay.is_zero() {
            self.logger.info(format!(
                "Fault rule: delaying RCPT TO {to} by {} ms",
                fault.delay.as_millis()
            ));
            std::thread::sleep(fault.delay);
        }
        match fault.reply {
            Some(code) => {
                self.logger
                    .info(format!("Fault rule: rejecting RCPT TO {to} with {code}"));
                Response::custom(code, "Rejected by SMTP_FAULT_RULES".to_string())
            }
            None => OK,
        }
    }

    fn data_start(&mut self, _domain: &str, _from: &str, _is8bit: bool, to: &[String]) -> Response {
        self.buffer.clear();
        self.envelope_to = to.to_vec();
        OK
    }

    fn data(&mut self, buf: &[u8]) -> io::Result<()> {
        self.buffer.extend_from_slice(buf);
        Ok(())
    }

    fn data_end(&mut self) -> Response {
        match self.store() {
            Ok(()) => OK,
            Err(response) => response,
        }
    }
}

/// Address and display name of the first mailbox in a header, or empty strings.
fn first_address(address: Option<&mail_parser::Address>) -> (String, String) {
    address
        .and_then(|a| a.first())
        .map(|a| {
            (
                a.address.as_deref().unwrap_or_default().to_string(),
                a.name.as_deref().unwrap_or_default().to_string(),
            )
        })
        .unwrap_or_default()
}

/// Every mailbox of a header, in order.
fn recipients(address: Option<&mail_parser::Address>) -> Vec<Recipient> {
    address
        .map(|a| {
            a.iter()
                .filter_map(|m| {
                    Some(Recipient {
                        address: m.address.as_deref()?.to_string(),
                        name: m.name.as_deref().unwrap_or_default().to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Envelope recipients (`RCPT TO`) that appear in none of the header lists.
fn bcc_recipients(envelope: &[String], headers: &[&Vec<Recipient>]) -> Vec<Recipient> {
    let mut bcc: Vec<Recipient> = Vec::new();
    for address in envelope {
        let known = |r: &Recipient| r.address.eq_ignore_ascii_case(address);
        if !headers.iter().any(|list| list.iter().any(known)) && !bcc.iter().any(known) {
            bcc.push(Recipient {
                address: address.clone(),
                name: String::new(),
            });
        }
    }
    bcc
}

fn now() -> mail_parser::DateTime {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default();
    mail_parser::DateTime::from_timestamp(seconds)
}

/// Name to store an attachment under: the sender's file name reduced to its last path
/// component, without control characters, or `attachment-<index>` when there is none.
fn safe_filename(name: Option<&str>, index: usize) -> String {
    let base = name
        .and_then(|n| n.rsplit(['/', '\\']).next())
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>();
    let base = base.trim().trim_start_matches('.');
    if base.is_empty() {
        format!("attachment-{index}")
    } else {
        base.chars().take(200).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::init_db;
    use rusqlite::Connection;

    fn handler_with_db() -> (MailinHandler, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("mails.db").to_string_lossy().to_string();
        init_db(&db_path).unwrap();
        let (sender, _) = broadcast::channel(4);
        (MailinHandler::new(db_path, sender), dir)
    }

    fn deliver(handler: &mut MailinHandler, raw: &str) -> Response {
        handler.data_start("example.com", "a@example.com", false, &[]);
        handler.data(raw.as_bytes()).unwrap();
        handler.data_end()
    }

    #[test]
    fn stores_a_message_without_subject_date_or_to() {
        let (mut handler, _dir) = handler_with_db();
        let response = deliver(&mut handler, "From: a@example.com\r\n\r\nHello\r\n");
        assert_eq!(response.code, 250);
        let conn = Connection::open(&handler.db_path).unwrap();
        let (subject, to): (String, String) = conn
            .query_row("SELECT subject, to_address FROM mails", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!((subject.as_str(), to.as_str()), ("", ""));
    }

    #[test]
    fn stores_a_message_while_a_reader_holds_a_read_transaction() {
        let (mut handler, _dir) = handler_with_db();
        // An API request reading the mail list while SMTP stores a new one
        let reader = crate::db::open_db(&handler.db_path).unwrap();
        reader.execute_batch("BEGIN").unwrap();
        let before: i64 = reader
            .query_row("SELECT count(*) FROM mails", [], |r| r.get(0))
            .unwrap();
        let started = std::time::Instant::now();
        let stored = handler.import(b"From: a@example.com\r\nSubject: Hi\r\n\r\nHello\r\n");
        assert!(stored.is_ok());
        assert!(started.elapsed() < std::time::Duration::from_secs(1));
        reader.execute_batch("COMMIT").unwrap();
        let after: i64 = reader
            .query_row("SELECT count(*) FROM mails", [], |r| r.get(0))
            .unwrap();
        assert_eq!((before, after), (0, 1));
    }

    #[test]
    fn stores_the_raw_message_sent_over_smtp_byte_for_byte() {
        use std::io::{BufRead, BufReader, Write};
        use std::net::{TcpListener, TcpStream};

        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("mails.db").to_string_lossy().to_string();
        init_db(&db_path).unwrap();
        let (sender, _) = broadcast::channel(4);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn({
            let db_path = db_path.clone();
            move || {
                crate::smtp_server::serve(
                    listener,
                    MailinHandler::new(db_path, sender),
                    None,
                    None,
                    vec![],
                )
            }
        });

        // Non-ASCII bytes, odd spacing and a line starting with a dot (dot-stuffed on the wire)
        let raw: &[u8] = b"From: a@example.com\r\nSubject: caf\xc3\xa9\r\nX-Odd:  spaced \r\n\r\nBody \xff\xfe\r\n.dot line\r\nlast\r\n";
        let stream = TcpStream::connect(addr).unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut writer = stream;
        let reply = |reader: &mut BufReader<TcpStream>| loop {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            if line.as_bytes().get(3) != Some(&b'-') {
                return line;
            }
        };
        reply(&mut reader);
        for command in [
            "EHLO client.example.com\r\n",
            "MAIL FROM:<a@example.com>\r\n",
            "RCPT TO:<b@example.com>\r\n",
            "DATA\r\n",
        ] {
            writer.write_all(command.as_bytes()).unwrap();
            assert!(reply(&mut reader).starts_with(['2', '3']));
        }
        writer
            .write_all(b"From: a@example.com\r\nSubject: caf\xc3\xa9\r\nX-Odd:  spaced \r\n\r\nBody \xff\xfe\r\n..dot line\r\nlast\r\n.\r\n")
            .unwrap();
        assert!(reply(&mut reader).starts_with("250"));

        let conn = Connection::open(&db_path).unwrap();
        let stored: Vec<u8> = conn
            .query_row("SELECT raw FROM mails", [], |r| r.get(0))
            .unwrap();
        assert_eq!(stored, raw);
    }

    #[test]
    fn stores_all_to_cc_and_derives_bcc_from_the_envelope() {
        let (mut handler, _dir) = handler_with_db();
        let envelope = [
            "a@example.com",
            "b@example.com",
            "c@example.com",
            "hidden@example.com",
        ]
        .map(String::from);
        handler.data_start("example.com", "s@example.com", false, &envelope);
        handler
            .data(b"From: s@example.com\r\nTo: A <a@example.com>, b@example.com\r\nCc: c@example.com\r\nSubject: x\r\n\r\nHi\r\n")
            .unwrap();
        assert_eq!(handler.data_end().code, 250);
        let conn = Connection::open(&handler.db_path).unwrap();
        let (to, cc, bcc): (String, String, String) = conn
            .query_row("SELECT to_list, cc_list, bcc_list FROM mails", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .unwrap();
        let addresses = |json: &str| -> Vec<String> {
            serde_json::from_str::<Vec<Recipient>>(json)
                .unwrap()
                .into_iter()
                .map(|r| r.address)
                .collect()
        };
        assert_eq!(addresses(&to), ["a@example.com", "b@example.com"]);
        assert_eq!(addresses(&cc), ["c@example.com"]);
        assert_eq!(addresses(&bcc), ["hidden@example.com"]);
    }

    #[test]
    fn logs_the_mail_json_only_when_enabled() {
        for (enabled, expected) in [(true, 1), (false, 0)] {
            let (mut handler, _dir) = handler_with_db();
            let (logger, lines) = crate::log::Logger::capturing(crate::log::Level::Normal, enabled);
            handler.logger = logger;
            deliver(
                &mut handler,
                "From: a@example.com\r\nSubject: Logged\r\n\r\nHi\r\n",
            );
            let lines = lines.lock().unwrap();
            let json = lines
                .iter()
                .filter(|l| l.starts_with('{'))
                .collect::<Vec<_>>();
            assert_eq!(json.len(), expected);
            assert!(json.iter().all(|l| l.contains("\"subject\":\"Logged\"")));
        }
    }

    #[test]
    fn keeps_accepting_mail_after_malformed_messages() {
        let (mut handler, _dir) = handler_with_db();
        for _ in 0..5 {
            deliver(&mut handler, "\r\n");
        }
        let response = deliver(
            &mut handler,
            "From: a@example.com\r\nSubject: ok\r\n\r\nHi\r\n",
        );
        assert_eq!(response.code, 250);
    }

    #[test]
    fn keeps_a_plain_name() {
        assert_eq!(safe_filename(Some("INV-0042.csv"), 0), "INV-0042.csv");
    }

    #[test]
    fn strips_directories_and_control_characters() {
        assert_eq!(safe_filename(Some("../../etc/pass\nwd"), 0), "passwd");
        assert_eq!(safe_filename(Some("C:\\temp\\report.pdf"), 1), "report.pdf");
    }

    #[test]
    fn falls_back_to_the_index() {
        assert_eq!(safe_filename(None, 2), "attachment-2");
        assert_eq!(safe_filename(Some(".."), 3), "attachment-3");
    }
}
