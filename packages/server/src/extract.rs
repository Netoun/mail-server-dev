//! Links and one-time codes of a mail, computed when the mail is read: nothing is stored.

/// Every `http(s)` URL of a mail, deduplicated, in order of appearance: first the `href`
/// attributes of the HTML (with entities such as `&amp;` decoded), then the URLs written in
/// the text.
pub fn links(html: &str, text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for href in hrefs(html) {
        push_link(&mut found, decode_entities(&href));
    }
    for url in urls_in_text(text) {
        push_link(&mut found, url);
    }
    found
}

fn push_link(found: &mut Vec<String>, url: String) {
    let lower = url.to_ascii_lowercase();
    let is_http = lower.starts_with("http://") || lower.starts_with("https://");
    if is_http && url.len() > 8 && !found.contains(&url) {
        found.push(url);
    }
}

/// Values of every `href=` attribute, quoted or not.
fn hrefs(html: &str) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = lower[from..].find("href") {
        let mut i = from + at + 4;
        from = i;
        let rest = html[i..].trim_start();
        let Some(rest) = rest.strip_prefix('=') else {
            continue;
        };
        let rest = rest.trim_start();
        i = html.len() - rest.len();
        let (value, consumed) = match rest.chars().next() {
            Some(q @ ('"' | '\'')) => {
                let inner = &rest[1..];
                let end = inner.find(q).unwrap_or(inner.len());
                (&inner[..end], end + 2)
            }
            _ => {
                let end = rest
                    .find(|c: char| c.is_whitespace() || c == '>')
                    .unwrap_or(rest.len());
                (&rest[..end], end)
            }
        };
        out.push(value.trim().to_string());
        from = (i + consumed).min(html.len());
    }
    out
}

fn decode_entities(raw: &str) -> String {
    raw.replace("&amp;", "&")
        .replace("&#38;", "&")
        .replace("&#x26;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}

/// `http(s)://…` runs of a text, up to a space or quote, without the punctuation that ends a
/// sentence.
fn urls_in_text(text: &str) -> Vec<String> {
    let lower = text.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = lower[from..].find("http") {
        let start = from + at;
        from = start + 4;
        let rest = &text[start..];
        if !(rest.len() >= 8
            && (rest[..7].eq_ignore_ascii_case("http://")
                || rest[..8].eq_ignore_ascii_case("https://")))
        {
            continue;
        }
        let end = rest
            .find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '\'' | '`'))
            .unwrap_or(rest.len());
        let url = rest[..end].trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '}']);
        out.push(url.to_string());
        from = start + end.max(4);
    }
    out
}

/// One-time codes: runs of 4 to 8 digits standing alone in the text, deduplicated. Heuristic:
/// a run glued to a letter or digit (`abc1234`, `ab-12345678901`), part of a number written with
/// separators (`1.234`, `12:30:45`, `10/12/2026`), a `#` color or part of a URL is not a code.
/// A year or a price without separator (`2026`) still counts. Without a text part, the HTML
/// body stripped of its tags is read.
pub fn codes(html: &str, text: &str) -> Vec<String> {
    let body = if text.trim().is_empty() {
        strip_tags(html)
    } else {
        text.to_string()
    };
    let body = without_urls(&body);
    let chars: Vec<char> = body.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && chars[i].is_ascii_digit() {
            i += 1;
        }
        let len = i - start;
        let before = start.checked_sub(1).map(|p| chars[p]);
        let after = chars.get(i).copied();
        let glued =
            |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '#');
        let joined = |sep: Option<char>, beyond: Option<char>| {
            sep.is_some_and(|c| matches!(c, '.' | ',' | ':' | '/' | '-'))
                && beyond.is_some_and(|c| c.is_ascii_digit())
        };
        let before_beyond = start.checked_sub(2).map(|p| chars[p]);
        let after_beyond = chars.get(i + 1).copied();
        if (4..=8).contains(&len)
            && !glued(before)
            && !glued(after)
            && !joined(before, before_beyond)
            && !joined(after, after_beyond)
        {
            let code: String = chars[start..i].iter().collect();
            if !out.contains(&code) {
                out.push(code);
            }
        }
    }
    out
}

fn without_urls(text: &str) -> String {
    text.split_whitespace()
        .filter(|word| {
            let lower = word.to_ascii_lowercase();
            !(lower.starts_with("http://") || lower.starts_with("https://"))
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// HTML as plain text: `<style>` and `<script>` blocks dropped, tags replaced by a space.
fn strip_tags(html: &str) -> String {
    let mut text = html.to_string();
    for tag in ["style", "script"] {
        loop {
            let lower = text.to_ascii_lowercase();
            let Some(start) = lower.find(&format!("<{tag}")) else {
                break;
            };
            let end = lower[start..]
                .find(&format!("</{tag}>"))
                .map_or(text.len(), |e| start + e + tag.len() + 3);
            text.replace_range(start..end, " ");
        }
    }
    let mut out = String::with_capacity(text.len());
    let mut in_tag = false;
    for c in text.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => {
                in_tag = false;
                out.push(' ');
            }
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    decode_entities(&out).replace("&nbsp;", " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn magic_link_mail_gives_the_html_href_once_with_decoded_entities() {
        let html = r#"<p><a href="https://app.example.com/magic?token=abc&amp;next=%2Fhome">Sign in</a></p>
            <a class=btn href='https://app.example.com/help'>Help</a> <a href="mailto:a@example.com">Mail</a>"#;
        let text = "Sign in: https://app.example.com/magic?token=abc&next=%2Fhome.\nHelp (https://app.example.com/help), or https://other.example.com/x";
        assert_eq!(
            links(html, text),
            [
                "https://app.example.com/magic?token=abc&next=%2Fhome",
                "https://app.example.com/help",
                "https://other.example.com/x",
            ]
        );
    }

    #[test]
    fn links_come_from_the_text_alone_without_html() {
        assert_eq!(
            links("", "go to HTTP://Example.com/a, then"),
            ["HTTP://Example.com/a"]
        );
        assert!(links("<p>none</p>", "no link, http alone").is_empty());
    }

    #[test]
    fn otp_mail_gives_the_isolated_code() {
        let text = "Your code is 482913. It expires in 10 minutes.\nCall 555-1234 or see https://x.example.com/v/987654";
        assert_eq!(codes("", text), ["482913"]);
    }

    #[test]
    fn codes_skip_glued_digits_separated_numbers_and_colors() {
        let text = "ref abc12345, 1.2345 and 12:3456 and #123456 and 123 and 123456789 and 4821";
        assert_eq!(codes("", text), ["4821"]);
    }

    #[test]
    fn codes_fall_back_to_the_html_without_style() {
        let html = "<style>.a{color:#112233}</style><p>Code:&nbsp;<b>7788</b></p>";
        assert_eq!(codes(html, ""), ["7788"]);
    }
}
