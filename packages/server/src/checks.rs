//! Static checks of a stored mail: template mistakes that would otherwise reach production.
//! Everything is read from the raw message, with no network call.

use crate::headers::parse_headers;
use mail_parser::{Message, MessageParser, MimeHeaders};
use serde::Serialize;
use std::net::{Ipv4Addr, Ipv6Addr};

/// Gmail clips a message from about this many bytes of HTML.
const GMAIL_CLIP_BYTES: usize = 102 * 1024;

#[derive(Debug, Serialize, PartialEq)]
pub struct Check {
    pub id: &'static str,
    pub niveau: &'static str,
    pub message: &'static str,
    #[serde(rename = "détail")]
    pub detail: String,
}

fn check(id: &'static str, niveau: &'static str, message: &'static str, detail: String) -> Check {
    Check {
        id,
        niveau,
        message,
        detail,
    }
}

/// The checks a raw message triggers, in a stable order. An unparsable message triggers none.
pub fn run(raw: &[u8]) -> Vec<Check> {
    let Some(message) = MessageParser::default().parse(raw) else {
        return Vec::new();
    };
    let headers = parse_headers(raw);
    let header = |name: &str| {
        headers
            .iter()
            .find(|h| h.key.eq_ignore_ascii_case(name))
            .map(|h| h.value.as_str())
    };
    let html = html_part(&message);
    let mut checks = Vec::new();

    if let Some(html) = html {
        let bad = local_urls(html);
        if !bad.is_empty() {
            checks.push(check(
                "local-link",
                "error",
                "A link or image points to a local or private address",
                bad.join("\n"),
            ));
        }
        if html.len() >= GMAIL_CLIP_BYTES {
            checks.push(check(
                "html-size",
                "warning",
                "The HTML is large enough for Gmail to clip the mail",
                format!("{} KB of HTML, Gmail clips from 102 KB", html.len() / 1024),
            ));
        }
        let (without_alt, without_lang) = scan_tags(html);
        if without_alt > 0 {
            checks.push(check(
                "img-alt",
                "warning",
                "An image has no alt attribute",
                format!("{without_alt} image(s) without alt"),
            ));
        }
        if without_lang {
            checks.push(check(
                "html-lang",
                "warning",
                "The <html> element has no lang attribute",
                String::new(),
            ));
        }
        let missing = missing_cids(html, &message);
        if !missing.is_empty() {
            checks.push(check(
                "cid-missing",
                "error",
                "A cid: reference has no matching attachment",
                missing.join("\n"),
            ));
        }
    }

    if !has_text_part(&message) {
        checks.push(check(
            "no-text-part",
            "warning",
            "The mail has no plain text part",
            String::new(),
        ));
    }
    if header("Message-ID").is_none() {
        checks.push(check(
            "message-id-missing",
            "warning",
            "The Message-ID header is missing",
            String::new(),
        ));
    }
    if header("Date").is_none() {
        checks.push(check(
            "date-missing",
            "warning",
            "The Date header is missing",
            String::new(),
        ));
    }
    if header("List-Unsubscribe").is_none() {
        checks.push(check(
            "list-unsubscribe",
            "info",
            "No List-Unsubscribe header (bulk senders need it; transactional mail does not)",
            String::new(),
        ));
    } else if !header("List-Unsubscribe-Post").is_some_and(|v| {
        v.replace(' ', "")
            .eq_ignore_ascii_case("List-Unsubscribe=One-Click")
    }) {
        checks.push(check(
            "list-unsubscribe-post",
            "info",
            "No List-Unsubscribe-Post: List-Unsubscribe=One-Click header (RFC 8058)",
            String::new(),
        ));
    }
    checks
}

fn is_attachment(part: &mail_parser::MessagePart) -> bool {
    part.content_disposition()
        .is_some_and(|d| d.ctype().eq_ignore_ascii_case("attachment"))
}

fn is_text_part(part: &mail_parser::MessagePart, subtype: &str) -> bool {
    !is_attachment(part)
        && part.content_type().is_some_and(|ct| {
            ct.ctype().eq_ignore_ascii_case("text")
                && ct
                    .subtype()
                    .is_some_and(|s| s.eq_ignore_ascii_case(subtype))
        })
}

fn html_part<'a>(message: &'a Message) -> Option<&'a str> {
    message
        .parts
        .iter()
        .find(|p| is_text_part(p, "html"))
        .and_then(|p| p.text_contents())
}

fn has_text_part(message: &Message) -> bool {
    message.parts.iter().any(|p| is_text_part(p, "plain"))
}

/// Attributes of each tag of the HTML: `(tag name lowercased, [(attribute lowercased, value)])`.
fn tags(html: &str) -> Vec<(String, Vec<(String, String)>)> {
    let bytes = html.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        if html[i..].starts_with("<!--") {
            i = html[i..].find("-->").map_or(bytes.len(), |end| i + end + 3);
            continue;
        }
        let name_start = i + 1;
        let mut j = name_start;
        while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'-') {
            j += 1;
        }
        if j == name_start {
            i += 1;
            continue;
        }
        let name = html[name_start..j].to_ascii_lowercase();
        let mut attrs = Vec::new();
        loop {
            while j < bytes.len() && (bytes[j].is_ascii_whitespace() || bytes[j] == b'/') {
                j += 1;
            }
            if j >= bytes.len() || bytes[j] == b'>' {
                break;
            }
            let key_start = j;
            while j < bytes.len()
                && !bytes[j].is_ascii_whitespace()
                && !matches!(bytes[j], b'=' | b'>' | b'/')
            {
                j += 1;
            }
            let key = html[key_start..j].to_ascii_lowercase();
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            let mut value = String::new();
            if j < bytes.len() && bytes[j] == b'=' {
                j += 1;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < bytes.len() && matches!(bytes[j], b'"' | b'\'') {
                    let quote = bytes[j];
                    let start = j + 1;
                    j = start;
                    while j < bytes.len() && bytes[j] != quote {
                        j += 1;
                    }
                    value = html[start..j].to_string();
                    j = (j + 1).min(bytes.len());
                } else {
                    let start = j;
                    while j < bytes.len() && !bytes[j].is_ascii_whitespace() && bytes[j] != b'>' {
                        j += 1;
                    }
                    value = html[start..j].to_string();
                }
            }
            if key.is_empty() {
                j += 1;
            } else {
                attrs.push((key, value));
            }
        }
        out.push((name, attrs));
        i = j;
    }
    out
}

/// Images without `alt`, and whether `<html>` lacks `lang`.
fn scan_tags(html: &str) -> (usize, bool) {
    let mut without_alt = 0;
    let mut without_lang = false;
    for (name, attrs) in tags(html) {
        let has = |key: &str| attrs.iter().any(|(k, _)| k == key);
        match name.as_str() {
            "img" if !has("alt") => without_alt += 1,
            "html" if !has("lang") => without_lang = true,
            _ => {}
        }
    }
    (without_alt, without_lang)
}

/// Every `href`, `src` and `background` URL that targets a local or private host.
fn local_urls(html: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (_, attrs) in tags(html) {
        for (key, value) in attrs {
            if matches!(key.as_str(), "href" | "src" | "background")
                && is_local_url(&value)
                && !found.contains(&value)
            {
                found.push(value);
            }
        }
    }
    found
}

fn is_local_url(url: &str) -> bool {
    let url = url.trim();
    let lower = url.to_ascii_lowercase();
    let rest = ["http://", "https://", "//"]
        .iter()
        .find_map(|scheme| lower.strip_prefix(scheme));
    let Some(rest) = rest else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host_port = authority.rsplit('@').next().unwrap_or_default();
    let host = match host_port.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => host_port.split(':').next().unwrap_or_default(),
    };
    is_local_host(host)
}

fn is_local_host(host: &str) -> bool {
    let host = host.trim_end_matches('.');
    if let Ok(ip) = host.parse::<Ipv4Addr>() {
        return ip.is_loopback() || ip.is_private() || ip.is_link_local() || ip.is_unspecified();
    }
    if let Ok(ip) = host.parse::<Ipv6Addr>() {
        return ip.is_loopback()
            || ip.is_unspecified()
            || (ip.segments()[0] & 0xfe00) == 0xfc00
            || (ip.segments()[0] & 0xffc0) == 0xfe80;
    }
    host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".test")
}

/// `cid:` references of the HTML that no part's Content-ID answers.
fn missing_cids(html: &str, message: &Message) -> Vec<String> {
    let known: Vec<&str> = message
        .parts
        .iter()
        .filter_map(|p| p.content_id())
        .map(|id| id.trim_matches(['<', '>']))
        .collect();
    let lower = html.to_ascii_lowercase();
    let mut missing: Vec<String> = Vec::new();
    let mut from = 0;
    while let Some(pos) = lower[from..].find("cid:") {
        let start = from + pos + 4;
        let end = html[start..]
            .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ')' | '<' | '>'))
            .map_or(html.len(), |e| start + e);
        let wanted = html[start..end].trim_matches(['<', '>']);
        if !wanted.is_empty() && !known.contains(&wanted) && !missing.iter().any(|m| m == wanted) {
            missing.push(wanted.to_string());
        }
        from = end;
    }
    missing
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "From: a@example.com\r\nTo: b@example.com\r\nSubject: Hi\r\n\
        Date: Fri, 11 Dec 2026 10:00:00 +0000\r\nMessage-ID: <1@example.com>\r\n\
        List-Unsubscribe: <https://example.com/u>\r\n\
        List-Unsubscribe-Post: List-Unsubscribe=One-Click\r\n";
    const CLEAN_HTML: &str =
        r#"<html lang="en"><body><img src="https://example.com/a.png" alt="A"></body></html>"#;

    fn alternative(head: &str, html: &str) -> Vec<u8> {
        format!(
            "{head}MIME-Version: 1.0\r\nContent-Type: multipart/alternative; boundary=\"b\"\r\n\r\n\
             --b\r\nContent-Type: text/plain\r\n\r\nHello\r\n\
             --b\r\nContent-Type: text/html\r\n\r\n{html}\r\n--b--\r\n"
        )
        .into_bytes()
    }

    fn ids(raw: &[u8]) -> Vec<&'static str> {
        run(raw).iter().map(|c| c.id).collect()
    }

    #[test]
    fn a_clean_mail_triggers_nothing() {
        assert!(ids(&alternative(HEAD, CLEAN_HTML)).is_empty());
    }

    #[test]
    fn local_and_private_targets_are_flagged() {
        for url in [
            "http://localhost:3000/x",
            "https://127.0.0.1/x",
            "http://192.168.1.4/x",
            "http://10.0.0.2/x",
            "http://172.20.0.1/x",
            "https://app.local/x",
            "https://shop.test/x",
            "http://[::1]:8080/x",
        ] {
            let html = format!(r#"<html lang="en"><a href="{url}">x</a></html>"#);
            assert_eq!(ids(&alternative(HEAD, &html)), ["local-link"], "{url}");
        }
        let image = r#"<html lang="en"><img src="http://localhost/a.png" alt=""></html>"#;
        assert_eq!(ids(&alternative(HEAD, image)), ["local-link"]);
        let public = r#"<html lang="en"><a href="https://172.32.0.1/x">x</a></html>"#;
        assert!(ids(&alternative(HEAD, public)).is_empty());
    }

    #[test]
    fn large_html_is_flagged() {
        let html = format!(r#"<html lang="en">{}</html>"#, "a".repeat(GMAIL_CLIP_BYTES));
        assert_eq!(ids(&alternative(HEAD, &html)), ["html-size"]);
    }

    #[test]
    fn unsubscribe_headers_are_reported_one_at_a_time() {
        let none = HEAD.replace("List-Unsubscribe: <https://example.com/u>\r\n", "");
        let none = none.replace("List-Unsubscribe-Post: List-Unsubscribe=One-Click\r\n", "");
        assert_eq!(ids(&alternative(&none, CLEAN_HTML)), ["list-unsubscribe"]);
        let no_post = HEAD.replace("List-Unsubscribe-Post: List-Unsubscribe=One-Click\r\n", "");
        assert_eq!(
            ids(&alternative(&no_post, CLEAN_HTML)),
            ["list-unsubscribe-post"]
        );
    }

    #[test]
    fn a_missing_text_part_is_flagged() {
        let raw = format!("{HEAD}Content-Type: text/html\r\n\r\n{CLEAN_HTML}\r\n");
        assert_eq!(ids(raw.as_bytes()), ["no-text-part"]);
    }

    #[test]
    fn a_missing_message_id_or_date_is_flagged() {
        let no_id = HEAD.replace("Message-ID: <1@example.com>\r\n", "");
        assert_eq!(
            ids(&alternative(&no_id, CLEAN_HTML)),
            ["message-id-missing"]
        );
        let no_date = HEAD.replace("Date: Fri, 11 Dec 2026 10:00:00 +0000\r\n", "");
        assert_eq!(ids(&alternative(&no_date, CLEAN_HTML)), ["date-missing"]);
    }

    #[test]
    fn an_image_without_alt_is_flagged() {
        let html = r#"<html lang="en"><img src="https://example.com/a.png"></html>"#;
        assert_eq!(ids(&alternative(HEAD, html)), ["img-alt"]);
    }

    #[test]
    fn an_html_element_without_lang_is_flagged() {
        let html = r#"<html><body><p>Hi</p></body></html>"#;
        assert_eq!(ids(&alternative(HEAD, html)), ["html-lang"]);
    }

    #[test]
    fn a_cid_without_attachment_is_flagged_and_a_matching_one_is_not() {
        let html = r#"<html lang="en"><img src="cid:logo@acme" alt="Logo"></html>"#;
        assert_eq!(ids(&alternative(HEAD, html)), ["cid-missing"]);

        let related = format!(
            "{HEAD}MIME-Version: 1.0\r\nContent-Type: multipart/related; boundary=\"r\"\r\n\r\n\
             --r\r\nContent-Type: multipart/alternative; boundary=\"b\"\r\n\r\n\
             --b\r\nContent-Type: text/plain\r\n\r\nHello\r\n\
             --b\r\nContent-Type: text/html\r\n\r\n{html}\r\n--b--\r\n\
             --r\r\nContent-Type: image/png\r\nContent-ID: <logo@acme>\r\n\
             Content-Transfer-Encoding: base64\r\nContent-Disposition: inline\r\n\r\niVBORw0KGgo=\r\n--r--\r\n"
        );
        assert!(ids(related.as_bytes()).is_empty());
    }
}
