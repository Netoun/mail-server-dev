use crate::relay::wildcard_match;
use std::time::Duration;

/// One entry of the fault rules file.
#[derive(Debug, Clone, PartialEq)]
pub struct FaultRule {
    pattern: String,
    reply: Option<u16>,
    delay_ms: Option<u64>,
}

/// What to do on a `RCPT TO`: wait, then maybe answer with an error code.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Fault {
    pub reply: Option<u16>,
    pub delay: Duration,
}

/// SMTP fault injection by recipient, set by `SMTP_FAULT_RULES` (a JSON file).
#[derive(Debug, Clone, Default)]
pub struct FaultRules {
    rules: Vec<FaultRule>,
}

impl FaultRules {
    /// `SMTP_FAULT_RULES`, the path of the rules file. Unset means no faults; an unreadable or
    /// invalid file is an error.
    pub fn from_env() -> Result<Option<Self>, String> {
        let Some(path) = Self::path_from_env() else {
            return Ok(None);
        };
        let text = std::fs::read_to_string(&path)
            .map_err(|e| format!("SMTP_FAULT_RULES: cannot read {path}: {e}"))?;
        parse_fault_rules(&text)
            .map(Some)
            .map_err(|e| format!("SMTP_FAULT_RULES: {path}: {e}"))
    }

    pub fn path_from_env() -> Option<String> {
        std::env::var("SMTP_FAULT_RULES")
            .ok()
            .filter(|v| !v.is_empty())
    }

    /// The fault for `address`: the last matching rule wins; none matching means no fault.
    pub fn fault_for(&self, address: &str) -> Fault {
        self.rules
            .iter()
            .rfind(|r| wildcard_match(&r.pattern, address))
            .map(|r| Fault {
                reply: r.reply,
                delay: Duration::from_millis(r.delay_ms.unwrap_or(0)),
            })
            .unwrap_or_default()
    }
}

/// Parses the rules file: a JSON array of `{"match": pattern, "reply"?: 400-599, "delay_ms"?: n}`.
pub fn parse_fault_rules(text: &str) -> Result<FaultRules, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| format!("invalid JSON: {e}"))?;
    let entries = value
        .as_array()
        .ok_or("expected a JSON array of {\"match\": pattern, \"reply\": code, \"delay_ms\": n}")?;
    let rules = entries
        .iter()
        .enumerate()
        .map(|(i, entry)| {
            let n = i + 1;
            let object = entry
                .as_object()
                .ok_or_else(|| format!("rule {n}: expected an object"))?;
            if let Some(key) = object
                .keys()
                .find(|k| !["match", "reply", "delay_ms"].contains(&k.as_str()))
            {
                return Err(format!("rule {n}: unknown key `{key}`"));
            }
            let pattern = object
                .get("match")
                .and_then(|p| p.as_str())
                .ok_or_else(|| format!("rule {n}: `match` must be a string"))?
                .to_string();
            let reply =
                match object.get("reply") {
                    None => None,
                    Some(v) => Some(v.as_u64().filter(|c| (400..=599).contains(c)).ok_or_else(
                        || format!("rule {n}: `reply` must be a code from 400 to 599"),
                    )? as u16),
                };
            let delay_ms = match object.get("delay_ms") {
                None => None,
                Some(v) => Some(v.as_u64().ok_or_else(|| {
                    format!("rule {n}: `delay_ms` must be a non-negative integer")
                })?),
            };
            if reply.is_none() && delay_ms.is_none() {
                return Err(format!("rule {n}: needs `reply` and/or `delay_ms`"));
            }
            Ok(FaultRule {
                pattern,
                reply,
                delay_ms,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(FaultRules { rules })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: &str = r#"[
        {"match": "fail@example.com", "reply": 550},
        {"match": "temp@*", "reply": 451},
        {"match": "*@slow.example.com", "delay_ms": 5000},
        {"match": "*@example.com", "reply": 452},
        {"match": "ok@example.com", "delay_ms": 1}
    ]"#;

    #[test]
    fn last_matching_rule_wins() {
        let rules = parse_fault_rules(RULES).unwrap();
        // Matches the first and the 452 rule: the later one wins.
        assert_eq!(rules.fault_for("fail@example.com").reply, Some(452));
        assert_eq!(rules.fault_for("TEMP@other.org").reply, Some(451));
        let slow = rules.fault_for("a@slow.example.com");
        assert_eq!((slow.reply, slow.delay), (None, Duration::from_secs(5)));
        // The last rule replaces the whole fault, it does not merge.
        let ok = rules.fault_for("ok@example.com");
        assert_eq!((ok.reply, ok.delay), (None, Duration::from_millis(1)));
        assert_eq!(rules.fault_for("a@other.org"), Fault::default());
        assert_eq!(FaultRules::default().fault_for("a@b.c"), Fault::default());
    }

    #[test]
    fn invalid_files_give_a_clear_error() {
        for (text, expected) in [
            ("nope", "invalid JSON"),
            ("{}", "expected a JSON array"),
            ("[1]", "rule 1: expected an object"),
            (r#"[{"reply": 550}]"#, "rule 1: `match` must be a string"),
            (
                r#"[{"match": "a"}]"#,
                "rule 1: needs `reply` and/or `delay_ms`",
            ),
            (
                r#"[{"match": "a", "reply": 250}]"#,
                "rule 1: `reply` must be a code from 400 to 599",
            ),
            (
                r#"[{"match": "a", "reply": 550}, {"match": "b", "delay_ms": -1}]"#,
                "rule 2: `delay_ms` must be a non-negative integer",
            ),
            (
                r#"[{"match": "a", "reply": 550, "foo": 1}]"#,
                "rule 1: unknown key `foo`",
            ),
        ] {
            let err = parse_fault_rules(text).unwrap_err();
            assert!(err.contains(expected), "{text}: {err}");
        }
    }
}
