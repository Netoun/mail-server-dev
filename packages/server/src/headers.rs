use serde::Serialize;

#[derive(Debug, Serialize, PartialEq)]
pub struct Header {
    pub key: String,
    pub value: String,
}

/// Parse the header block of a raw RFC 822 message into key/value pairs, in order. Repeated
/// headers stay separate and folded lines are joined into one value. Values are not decoded.
pub fn parse_headers(raw: &[u8]) -> Vec<Header> {
    let text = String::from_utf8_lossy(raw);
    let mut headers: Vec<Header> = Vec::new();
    for line in text.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.is_empty() {
            break;
        }
        if line.starts_with([' ', '\t']) {
            if let Some(last) = headers.last_mut() {
                last.value.push(' ');
                last.value.push_str(line.trim());
            }
        } else if let Some((key, value)) = line.split_once(':') {
            headers.push(Header {
                key: key.trim().to_string(),
                value: value.trim().to_string(),
            });
        }
    }
    headers
}
