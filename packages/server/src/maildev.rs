//! MailDev 2.2.1 compatible view of the stored mails: JSON shape of `/email` and the
//! `skip` / `?field=value` query handling, which `/api/mails` shares.

use crate::headers::parse_headers;
use crate::models::{Attachment, Recipient, StoredMail};
use serde_json::{Map, Value, json};

/// Header map as MailDev exposes it: lowercase names, repeated headers joined with `, `.
pub fn headers_map(raw: &[u8]) -> Map<String, Value> {
    let mut map = Map::new();
    for header in parse_headers(raw) {
        let key = header.key.to_ascii_lowercase();
        let value = match map.get(&key) {
            Some(Value::String(previous)) => format!("{previous}, {}", header.value),
            _ => header.value,
        };
        map.insert(key, Value::String(value));
    }
    map
}

fn recipients(list: &[Recipient]) -> Value {
    Value::Array(
        list.iter()
            .map(|r| json!({ "address": r.address, "name": r.name }))
            .collect(),
    )
}

fn attachment(attachment: &Attachment) -> Value {
    json!({
        "contentType": attachment.content_type,
        "contentDisposition": attachment.content_disposition,
        "fileName": attachment.filename,
        "generatedFileName": attachment.filename,
        "contentId": attachment.content_id,
        "length": attachment.size_bytes,
    })
}

/// A mail in the shape of MailDev's `/email` routes. The id is a string, as in MailDev.
pub fn mail(mail: &StoredMail, raw: &[u8]) -> Value {
    let envelope_to: Vec<Value> = mail
        .to
        .iter()
        .chain(&mail.cc)
        .chain(&mail.bcc)
        .map(|r| json!({ "address": r.address }))
        .collect();
    json!({
        "id": mail.id.to_string(),
        "time": mail.date,
        "date": mail.date,
        "read": mail.is_read,
        "subject": mail.subject,
        "from": [{ "address": mail.from_address, "name": mail.from_name }],
        "to": recipients(&mail.to),
        "cc": recipients(&mail.cc),
        "bcc": recipients(&mail.bcc),
        "calculatedBcc": recipients(&mail.bcc),
        "headers": headers_map(raw),
        "html": mail.html,
        "text": mail.text,
        "attachments": mail.attachments.iter().map(attachment).collect::<Vec<_>>(),
        "envelope": { "from": { "address": mail.from_address }, "to": envelope_to },
        "size": raw.len(),
    })
}

/// `skip`, `summary` and the `field=value` filters of a query string.
#[derive(Debug, Default)]
pub struct ListQuery {
    pub skip: usize,
    /// `summary=true` (or `1`): `GET /api/mails` leaves out the HTML bodies.
    pub summary: bool,
    filters: Vec<(String, String)>,
}

impl ListQuery {
    pub fn from_pairs(pairs: Vec<(String, String)>) -> Self {
        let mut query = Self::default();
        for (key, value) in pairs {
            if key == "skip" {
                query.skip = value.parse().unwrap_or(0);
            } else if key == "summary" {
                query.summary = matches!(value.as_str(), "true" | "1");
            } else {
                query.filters.push((key, value));
            }
        }
        query
    }

    /// Whether the query holds at least one `field=value` filter.
    pub fn has_filters(&self) -> bool {
        !self.filters.is_empty()
    }

    /// Whether a filter has an empty value, which would match every mail.
    pub fn has_empty_filter(&self) -> bool {
        self.filters.iter().any(|(_, v)| v.is_empty())
    }

    /// Whether a filter reads `headers.*`, which needs the raw message.
    pub fn needs_headers(&self) -> bool {
        self.filters.iter().any(|(k, _)| k.starts_with("headers."))
    }

    /// Whether a filter reads the top-level field `name`.
    pub fn reads_field(&self, name: &str) -> bool {
        self.filters.iter().any(|(k, _)| k == name)
    }

    /// Whether `mail` (JSON, with a `headers` object) satisfies every filter.
    pub fn matches(&self, mail: &Value) -> bool {
        self.filters.iter().all(|(path, wanted)| {
            let wanted = wanted.to_lowercase();
            // A header name may hold dots, so everything after `headers.` is one key.
            let segments: Vec<String> = match path.strip_prefix("headers.") {
                Some(name) => vec!["headers".into(), name.to_ascii_lowercase()],
                None => path.split('.').map(String::from).collect(),
            };
            let mut current = vec![mail];
            for segment in &segments {
                current = current
                    .into_iter()
                    .flat_map(|value| match value {
                        Value::Array(items) => items.iter().collect(),
                        other => vec![other],
                    })
                    .filter_map(|value| value.get(segment.as_str()))
                    .collect();
            }
            current.into_iter().any(|value| contains(value, &wanted))
        })
    }

    /// Keeps the mails that match, then drops the first `skip`.
    pub fn apply<T>(&self, items: Vec<T>, as_json: impl Fn(&T) -> Value) -> Vec<T> {
        if self.filters.is_empty() {
            return items.into_iter().skip(self.skip).collect();
        }
        items
            .into_iter()
            .filter(|item| self.matches(&as_json(item)))
            .skip(self.skip)
            .collect()
    }
}

/// Case-insensitive substring match on a scalar, or on any scalar nested in an array/object.
fn contains(value: &Value, wanted: &str) -> bool {
    match value {
        Value::String(s) => s.to_lowercase().contains(wanted),
        Value::Array(items) => items.iter().any(|v| contains(v, wanted)),
        Value::Object(map) => map.values().any(|v| contains(v, wanted)),
        Value::Null => false,
        other => other.to_string().to_lowercase().contains(wanted),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_by_field_nested_recipient_and_header() {
        let doc = json!({
            "subject": "Welcome Bob",
            "to": [{ "address": "bob@example.com", "name": "Bob" }],
            "headers": { "x-tag": "Alpha" },
        });
        let q = |k: &str, v: &str| ListQuery::from_pairs(vec![(k.into(), v.into())]);
        assert!(q("subject", "welcome").matches(&doc));
        assert!(q("to.address", "bob@").matches(&doc));
        assert!(q("headers.x-tag", "alpha").matches(&doc));
        assert!(!q("headers.x-tag", "beta").matches(&doc));
        assert!(!q("subject", "nope").matches(&doc));
    }
}
