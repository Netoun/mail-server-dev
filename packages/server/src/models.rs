use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Clone)]
pub struct Attachment {
    pub id: i64,
    pub mail_id: i64,
    pub filename: String,
    pub content_type: String,
    pub content_disposition: Option<String>,
    pub size_bytes: i64,
    pub file_url: String, // Path to file on disk
    /// `Content-ID` of the part without angle brackets, which `cid:` references in the HTML
    /// point to.
    pub content_id: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Recipient {
    pub address: String,
    pub name: String,
}

/// Recipients from a stored JSON column; mails stored before the column existed (NULL) fall
/// back to the single `to_address` they kept.
pub fn recipients_from_column(
    json: Option<String>,
    fallback: Option<(&str, &str)>,
) -> Vec<Recipient> {
    if let Some(list) = json.and_then(|j| serde_json::from_str(&j).ok()) {
        return list;
    }
    match fallback {
        Some((address, name)) if !address.is_empty() => vec![Recipient {
            address: address.to_string(),
            name: name.to_string(),
        }],
        _ => Vec::new(),
    }
}

#[derive(Debug, Serialize, Clone)]
pub struct StoredMail {
    pub id: i64,
    pub from_address: String,
    pub from_name: String,
    pub to_address: String,
    pub to_name: String,
    pub to: Vec<Recipient>,
    pub cc: Vec<Recipient>,
    pub bcc: Vec<Recipient>,
    pub subject: String,
    pub html: String,
    pub text: String,
    pub date: String,
    pub is_read: bool,
    pub attachments: Vec<Attachment>,
    /// `http(s)` URLs of the HTML and the text, computed when the mail is read.
    pub links: Vec<String>,
    /// Candidate one-time codes (4 to 8 isolated digits), computed when the mail is read.
    pub codes: Vec<String>,
}

impl StoredMail {
    /// Fill `links` and `codes` from the mail's own HTML and text; call it before the HTML is
    /// rewritten or left out.
    pub fn extract(&mut self) {
        self.links = crate::extract::links(&self.html, &self.text);
        self.codes = crate::extract::codes(&self.html, &self.text);
    }
}

/// What the SSE stream pushes to every open tab.
#[derive(Debug, Clone)]
pub enum MailEvent {
    New(Box<StoredMail>),
    /// A deleted mail, or every mail when `None`.
    Delete(Option<i64>),
}

impl MailEvent {
    /// SSE event name and JSON payload.
    pub fn to_sse(&self) -> (&'static str, String) {
        match self {
            MailEvent::New(mail) => ("mail", serde_json::to_string(mail).unwrap()),
            MailEvent::Delete(Some(id)) => ("delete", serde_json::json!({ "id": id }).to_string()),
            MailEvent::Delete(None) => ("delete", serde_json::json!({ "id": "all" }).to_string()),
        }
    }
}

/// Replace every `cid:<id>` of a mail's HTML with the URL of the attachment whose Content-ID
/// matches. A `cid:` no attachment claims stays as it is.
pub fn rewrite_cid_references(html: &str, attachments: &[Attachment]) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.to_ascii_lowercase().find("cid:") {
        let (before, tail) = rest.split_at(start);
        out.push_str(before);
        let reference = &tail[4..];
        let end = reference
            .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ')' | '<' | '>'))
            .unwrap_or(reference.len());
        let wanted = reference[..end].trim_matches(['<', '>']);
        let url = attachments
            .iter()
            .find(|a| a.content_id.as_deref() == Some(wanted))
            .map(attachment_url);
        match url {
            Some(url) => out.push_str(&url),
            None => out.push_str(&tail[..4 + end]),
        }
        rest = &reference[end..];
    }
    out.push_str(rest);
    out
}

/// `/api/attachments/...` URL of an attachment, with its file name percent-encoded.
fn attachment_url(attachment: &Attachment) -> String {
    let name = attachment.file_url.rsplit('/').next().unwrap_or_default();
    let mut url = String::from("/api/attachments/");
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            url.push(byte as char);
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    url
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attachment(content_id: Option<&str>, file_url: &str) -> Attachment {
        Attachment {
            id: 1,
            mail_id: 1,
            filename: String::new(),
            content_type: "image/png".into(),
            content_disposition: None,
            size_bytes: 0,
            file_url: file_url.into(),
            content_id: content_id.map(String::from),
        }
    }

    #[test]
    fn rewrites_known_cid_and_keeps_unknown_ones() {
        let attachments = [attachment(
            Some("logo@acme"),
            "/attachments/1_0_my logo.png",
        )];
        let html = r#"<img src="cid:logo@acme"><img src='CID:other'><p>cid:logo@acme</p>"#;
        assert_eq!(
            rewrite_cid_references(html, &attachments),
            r#"<img src="/api/attachments/1_0_my%20logo.png"><img src='CID:other'><p>/api/attachments/1_0_my%20logo.png</p>"#
        );
    }
}
