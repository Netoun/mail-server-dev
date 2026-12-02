use crate::models::{Attachment, StoredMail};
use mail_parser::{Message, MessageParser, MimeHeaders};
use mailin_embedded::{Handler, Response, response::OK};
use rusqlite::Connection;
use std::borrow::Cow;
use tokio::{io, sync::broadcast};

#[derive(Clone)]
pub struct MailinHandler {
    buffer: Vec<u8>,
    db_path: String,
    sender: broadcast::Sender<StoredMail>,
}

impl MailinHandler {
    pub fn new(db_path: String, sender: broadcast::Sender<StoredMail>) -> Self {
        Self {
            buffer: Vec::new(),
            db_path,
            sender,
        }
    }
}

impl Handler for MailinHandler {
    fn data_start(
        &mut self,
        _domain: &str,
        _from: &str,
        _is8bit: bool,
        _to: &[String],
    ) -> Response {
        self.buffer.clear();
        OK
    }

    fn data(&mut self, buf: &[u8]) -> io::Result<()> {
        self.buffer.extend_from_slice(buf);
        Ok(())
    }

    fn data_end(&mut self) -> Response {
        let full_message: String = String::from_utf8_lossy(&self.buffer).to_string();
        let message: Message = MessageParser::default().parse(&full_message).unwrap();
        let conn = Connection::open(&self.db_path).unwrap();

        let from = message.from().unwrap().first().unwrap();
        let to = message.to().unwrap().first().unwrap();

        let from_address = from.address.as_ref().unwrap().to_string();
        let from_name = from.name.as_ref().unwrap_or(&Cow::Borrowed(""));
        let to_address = to.address.as_ref().unwrap().to_string();
        let to_name = to.name.as_ref().unwrap_or(&Cow::Borrowed(""));

        let subject = message.subject().unwrap().to_string();
        let html = message
            .body_html(0)
            .map(|s| s.to_string())
            .unwrap_or_default();
        let text = message
            .body_text(0)
            .map(|s| s.to_string())
            .unwrap_or_default();
        let date = message.date().unwrap().to_rfc3339();

        // Insert mail record first to get the ID
        conn.execute(
            "INSERT INTO mails (from_address, from_name, to_address, to_name, subject, html, text, date, is_read) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 0)",
            [
                from_address.clone(),
                from_name.to_string(),
                to_address.clone(),
                to_name.to_string(),
                subject.clone(),
                html.clone(),
                text.clone(),
                date.clone(),
            ],
        )
        .unwrap();

        let mail_id = conn.last_insert_rowid();

        // Process attachments using correct mail_parser API
        let mut stored_attachments = Vec::new();
        println!("Processing {} attachments", message.attachment_count());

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
                let content_disposition = Some("attachment".to_string());
                let size_bytes = data.len() as i64;

                // Save file to disk with unique name
                let unique_filename = format!("{}_{}_{}", mail_id, i, filename);
                let file_url = format!("/attachments/{}", unique_filename);
                let file_path = format!("./attachments/{}", unique_filename);
                if let Err(err) = std::fs::write(&file_path, &data) {
                    eprintln!("Could not store attachment {file_path}: {err}");
                    continue;
                }

                conn.execute(
                    "INSERT INTO attachments (mail_id, filename, content_type, content_disposition, size_bytes, file_url) VALUES (?, ?, ?, ?, ?, ?)",
                    rusqlite::params![
                        mail_id,
                        filename.clone(),
                        content_type.clone(),
                        content_disposition.clone(),
                        size_bytes,
                        file_url.clone()
                    ],
                )
                .unwrap();

                let attachment_id = conn.last_insert_rowid();
                stored_attachments.push(Attachment {
                    id: attachment_id,
                    mail_id,
                    filename,
                    content_type,
                    content_disposition,
                    size_bytes,
                    file_url,
                });
            }
        }

        let sse_mail = StoredMail {
            id: mail_id,
            from_address: from_address.clone(),
            from_name: from_name.to_string(),
            to_address: to_address.clone(),
            to_name: to_name.to_string(),
            subject: subject.clone(),
            html: html.clone(),
            text: text.clone(),
            date: date.clone(),
            is_read: false,
            attachments: stored_attachments,
        };
        // Notify via SSE
        let _ = self.sender.send(sse_mail);
        OK
    }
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
    use super::safe_filename;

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
