use lettre::address::Envelope;
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{Address, AsyncSmtpTransport, AsyncTransport, Tokio1Executor};

/// Outgoing SMTP server mails are relayed to, as MailDev's `--outgoing-*` options.
#[derive(Debug, Clone)]
pub struct OutgoingConfig {
    pub host: String,
    pub port: u16,
    pub user: Option<String>,
    pub pass: Option<String>,
    pub secure: bool,
}

#[derive(Debug)]
pub enum RelayError {
    /// Bad recipient, sender or empty recipient list.
    Invalid(String),
    /// The outgoing server refused or could not be reached.
    Send(String),
}

impl OutgoingConfig {
    /// `OUTGOING_HOST/PORT/USER/PASS/SECURE`; no host means relaying is disabled.
    pub fn from_env() -> Option<Self> {
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        let host = var("OUTGOING_HOST")?;
        let secure = var("OUTGOING_SECURE").is_some_and(|v| v == "true" || v == "1");
        let port = var("OUTGOING_PORT")
            .and_then(|p| p.parse().ok())
            .unwrap_or(if secure { 465 } else { 25 });
        Some(Self {
            host,
            port,
            user: var("OUTGOING_USER"),
            pass: var("OUTGOING_PASS"),
            secure,
        })
    }

    /// Send the raw RFC 822 message from `from` to `recipients`.
    pub async fn relay(
        &self,
        from: &str,
        recipients: &[String],
        raw: &[u8],
    ) -> Result<(), RelayError> {
        let invalid = |what: &str, value: &str| RelayError::Invalid(format!("{what}: {value}"));
        let from = from
            .parse::<Address>()
            .map_err(|_| invalid("invalid sender", from))?;
        let to = recipients
            .iter()
            .map(|r| {
                r.parse::<Address>()
                    .map_err(|_| invalid("invalid recipient", r))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let envelope = Envelope::new(Some(from), to)
            .map_err(|e| RelayError::Invalid(format!("no recipient: {e}")))?;

        let mut builder =
            AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&self.host).port(self.port);
        if self.secure {
            let tls = TlsParameters::new(self.host.clone())
                .map_err(|e| RelayError::Send(e.to_string()))?;
            builder = builder.tls(Tls::Wrapper(tls));
        }
        if let (Some(user), Some(pass)) = (&self.user, &self.pass) {
            builder = builder.credentials(Credentials::new(user.clone(), pass.clone()));
        }
        builder
            .build()
            .send_raw(&envelope, raw)
            .await
            .map(|_| ())
            .map_err(|e| RelayError::Send(e.to_string()))
    }
}

/// One `{"allow": pattern}` or `{"deny": pattern}` entry of the rules file.
#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    allow: bool,
    pattern: String,
}

/// Auto-relay, as MailDev's `--auto-relay` and `--auto-relay-rules`: every received mail is
/// relayed through the outgoing server.
#[derive(Debug, Clone, Default)]
pub struct AutoRelay {
    /// Address every mail is relayed to; the original recipients when `None`.
    pub target: Option<String>,
    pub rules: Vec<Rule>,
}

impl AutoRelay {
    /// `AUTO_RELAY` (`true`/`1`, or the address to relay to) and `AUTO_RELAY_RULES` (a file).
    /// Unset or `false` means disabled; an unreadable or invalid rules file is an error.
    pub fn from_env() -> Result<Option<Self>, String> {
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        let target = match var("AUTO_RELAY") {
            None => return Ok(None),
            Some(v) if v == "false" || v == "0" => return Ok(None),
            Some(v) if v == "true" || v == "1" => None,
            Some(address) => Some(address),
        };
        let rules = match var("AUTO_RELAY_RULES") {
            Some(path) => {
                let text = std::fs::read_to_string(&path)
                    .map_err(|e| format!("AUTO_RELAY_RULES: cannot read {path}: {e}"))?;
                parse_rules(&text).map_err(|e| format!("AUTO_RELAY_RULES: {path}: {e}"))?
            }
            None => Vec::new(),
        };
        Ok(Some(Self { target, rules }))
    }

    /// Whether the rules let a mail to `address` through: the last matching rule wins, and
    /// without any rule everything is allowed.
    pub fn allows(&self, address: &str) -> bool {
        if self.rules.is_empty() {
            return true;
        }
        self.rules
            .iter()
            .rfind(|r| wildcard_match(&r.pattern, address))
            .is_some_and(|r| r.allow)
    }

    /// Addresses to send a mail to, or none when no recipient is allowed: the target address
    /// when set, else the allowed recipients.
    pub fn recipients(&self, all: &[String]) -> Vec<String> {
        let allowed: Vec<String> = all.iter().filter(|a| self.allows(a)).cloned().collect();
        match (&self.target, allowed.is_empty()) {
            (_, true) => Vec::new(),
            (Some(target), false) => vec![target.clone()],
            (None, false) => allowed,
        }
    }
}

/// Parses the rules file: a JSON array of objects with one `allow` or `deny` pattern.
pub fn parse_rules(text: &str) -> Result<Vec<Rule>, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("invalid JSON: {e}"))?;
    let entries = value
        .as_array()
        .ok_or("expected a JSON array of {\"allow\": pattern} or {\"deny\": pattern}")?;
    entries
        .iter()
        .enumerate()
        .map(|(i, entry)| {
            let bad = || {
                format!(
                    "rule {}: expected an object with one string `allow` or `deny`",
                    i + 1
                )
            };
            let object = entry.as_object().ok_or_else(bad)?;
            match (object.get("allow"), object.get("deny"), object.len()) {
                (Some(p), None, 1) => Ok((true, p)),
                (None, Some(p), 1) => Ok((false, p)),
                _ => Err(bad()),
            }
            .and_then(|(allow, pattern)| {
                let pattern = pattern.as_str().ok_or_else(bad)?;
                Ok(Rule {
                    allow,
                    pattern: pattern.to_string(),
                })
            })
        })
        .collect()
}

/// Case-insensitive match where `*` stands for any run of characters.
fn wildcard_match(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.to_lowercase().chars().collect();
    let text: Vec<char> = text.to_lowercase().chars().collect();
    let (mut p, mut t, mut star, mut mark) = (0, 0, None, 0);
    while t < text.len() {
        if p < pattern.len() && pattern[p] == '*' {
            star = Some(p);
            mark = t;
            p += 1;
        } else if p < pattern.len() && pattern[p] == text[t] {
            p += 1;
            t += 1;
        } else if let Some(s) = star {
            p = s + 1;
            mark += 1;
            t = mark;
        } else {
            return false;
        }
    }
    pattern[p..].iter().all(|&c| c == '*')
}
