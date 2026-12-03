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
