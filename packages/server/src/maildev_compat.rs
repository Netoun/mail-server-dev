//! MailDev compatibility for configuration: `MAILDEV_*` variables and CLI flags are translated
//! into this server's own variables before anything reads the environment.
//!
//! Priority, highest first: the server's own variable (`SMTP_PORT`), a CLI flag (`--smtp`), the
//! `MAILDEV_*` alias (`MAILDEV_SMTP_PORT`).

/// One MailDev option: its flag names, its alias suffix and the variable it sets here.
struct Opt {
    long: &'static str,
    short: Option<&'static str>,
    alias: &'static str,
    var: &'static str,
    kind: Kind,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// `--flag <value>`
    Value,
    /// `--flag`, sets the variable to `true`
    Switch,
    /// `--flag [value]`, `true` when no value follows
    OptionalValue,
}

const fn opt(
    long: &'static str,
    short: Option<&'static str>,
    alias: &'static str,
    var: &'static str,
    kind: Kind,
) -> Opt {
    Opt {
        long,
        short,
        alias,
        var,
        kind,
    }
}

const OPTIONS: &[Opt] = &[
    opt("smtp", Some("s"), "SMTP_PORT", "SMTP_PORT", Kind::Value),
    opt("web", Some("w"), "WEB_PORT", "API_PORT", Kind::Value),
    opt("ip", None, "IP", "SMTP_HOST", Kind::Value),
    opt("web-ip", None, "WEB_IP", "WEB_HOST", Kind::Value),
    opt(
        "base-pathname",
        None,
        "BASE_PATHNAME",
        "BASE_PATHNAME",
        Kind::Value,
    ),
    opt("web-user", None, "WEB_USER", "WEB_USER", Kind::Value),
    opt("web-pass", None, "WEB_PASS", "WEB_PASS", Kind::Value),
    opt("https", None, "HTTPS", "HTTPS", Kind::Switch),
    opt("https-cert", None, "HTTPS_CERT", "HTTPS_CERT", Kind::Value),
    opt("https-key", None, "HTTPS_KEY", "HTTPS_KEY", Kind::Value),
    opt(
        "incoming-user",
        None,
        "INCOMING_USER",
        "INCOMING_USER",
        Kind::Value,
    ),
    opt(
        "incoming-pass",
        None,
        "INCOMING_PASS",
        "INCOMING_PASS",
        Kind::Value,
    ),
    opt(
        "incoming-secure",
        None,
        "INCOMING_SECURE",
        "INCOMING_SECURE",
        Kind::Switch,
    ),
    opt(
        "incoming-cert",
        None,
        "INCOMING_CERT",
        "INCOMING_CERT",
        Kind::Value,
    ),
    opt(
        "incoming-key",
        None,
        "INCOMING_KEY",
        "INCOMING_KEY",
        Kind::Value,
    ),
    opt(
        "outgoing-host",
        None,
        "OUTGOING_HOST",
        "OUTGOING_HOST",
        Kind::Value,
    ),
    opt(
        "outgoing-port",
        None,
        "OUTGOING_PORT",
        "OUTGOING_PORT",
        Kind::Value,
    ),
    opt(
        "outgoing-user",
        None,
        "OUTGOING_USER",
        "OUTGOING_USER",
        Kind::Value,
    ),
    opt(
        "outgoing-pass",
        None,
        "OUTGOING_PASS",
        "OUTGOING_PASS",
        Kind::Value,
    ),
    opt(
        "outgoing-secure",
        None,
        "OUTGOING_SECURE",
        "OUTGOING_SECURE",
        Kind::Switch,
    ),
    opt(
        "auto-relay",
        None,
        "AUTO_RELAY",
        "AUTO_RELAY",
        Kind::OptionalValue,
    ),
    opt(
        "auto-relay-rules",
        None,
        "AUTO_RELAY_RULES",
        "AUTO_RELAY_RULES",
        Kind::Value,
    ),
    opt(
        "hide-extensions",
        None,
        "HIDE_EXTENSIONS",
        "HIDE_EXTENSIONS",
        Kind::Value,
    ),
    opt(
        "disable-web",
        None,
        "DISABLE_WEB",
        "DISABLE_WEB",
        Kind::Switch,
    ),
    opt(
        "log-mail-contents",
        None,
        "LOG_MAIL_CONTENTS",
        "LOG_MAIL_CONTENTS",
        Kind::Switch,
    ),
];

/// MailDev options with no equivalent here: accepted, ignored with a warning.
const IGNORED_FLAGS: &[&str] = &["mail-directory", "open", "verbose", "silent"];
const IGNORED_ALIASES: &[&str] = &["MAIL_DIRECTORY", "OPEN"];

/// What to set in the process environment, and what to tell the user.
#[derive(Debug, Default, PartialEq)]
pub struct Resolved {
    pub set: Vec<(&'static str, String)>,
    pub warnings: Vec<String>,
}

fn find_flag(name: &str) -> Option<&'static Opt> {
    OPTIONS
        .iter()
        .find(|o| o.long == name || o.short == Some(name))
}

/// Translates `MAILDEV_*` variables and CLI flags. `env` looks a variable up, `args` excludes
/// the program name. Positional arguments (the `healthcheck` subcommand) are skipped.
pub fn resolve(env: impl Fn(&str) -> Option<String>, args: &[String]) -> Resolved {
    let mut out = Resolved::default();
    let get = |name: &str| env(name).filter(|v| !v.is_empty());
    let mut from_flags: Vec<(&'static str, String)> = Vec::new();

    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        i += 1;
        let Some(stripped) = arg.strip_prefix("--").or_else(|| arg.strip_prefix('-')) else {
            continue;
        };
        let (name, inline) = match stripped.split_once('=') {
            Some((n, v)) => (n, Some(v.to_string())),
            None => (stripped, None),
        };
        let Some(o) = find_flag(name) else {
            if IGNORED_FLAGS.contains(&name) {
                out.warnings.push(format!(
                    "MailDev option {arg} has no equivalent here, ignored"
                ));
            } else {
                out.warnings.push(format!("unknown option {arg}, ignored"));
            }
            // Skip a value that follows an ignored flag taking one.
            if inline.is_none()
                && matches!(name, "mail-directory")
                && args.get(i).is_some_and(|a| !a.starts_with('-'))
            {
                i += 1;
            }
            continue;
        };
        let value = match (o.kind, inline) {
            (Kind::Switch, None) => Some("true".to_string()),
            (Kind::Switch, Some(v)) => Some(v),
            (_, Some(v)) => Some(v),
            (Kind::Value, None) => {
                let v = args.get(i).filter(|a| !a.starts_with('-')).cloned();
                if v.is_some() {
                    i += 1;
                }
                v
            }
            (Kind::OptionalValue, None) => match args.get(i).filter(|a| !a.starts_with('-')) {
                Some(v) => {
                    i += 1;
                    Some(v.clone())
                }
                None => Some("true".to_string()),
            },
        };
        match value {
            Some(v) => from_flags.push((o.var, v)),
            None => out
                .warnings
                .push(format!("option {arg} needs a value, ignored")),
        }
    }

    for o in OPTIONS {
        if get(o.var).is_some() {
            continue;
        }
        if let Some((_, v)) = from_flags.iter().rev().find(|(var, _)| *var == o.var) {
            out.set.push((o.var, v.clone()));
        } else if let Some(v) = get(&format!("MAILDEV_{}", o.alias)) {
            out.set.push((o.var, v));
        }
    }
    for alias in IGNORED_ALIASES {
        if get(&format!("MAILDEV_{alias}")).is_some() {
            out.warnings
                .push(format!("MAILDEV_{alias} has no equivalent here, ignored"));
        }
    }
    // MailDev's log switches map onto LOG_LEVEL.
    if get("LOG_LEVEL").is_none() {
        let flag = |n: &str| args.iter().any(|a| a == &format!("--{n}"));
        let on = |n: &str| get(&format!("MAILDEV_{n}")).is_some_and(|v| v != "false" && v != "0");
        if flag("silent") || on("SILENT") {
            out.set.push(("LOG_LEVEL", "silent".to_string()));
        } else if flag("verbose") || on("VERBOSE") {
            out.set.push(("LOG_LEVEL", "verbose".to_string()));
        }
    }
    // `--verbose` and `--silent` are handled above: drop their "ignored" warnings.
    out.warnings.retain(|w| {
        !w.starts_with("MailDev option --verbose") && !w.starts_with("MailDev option --silent")
    });
    out
}

/// Arguments of the server process (PID 1 in the image) from its `/proc` command line, or
/// `None` when PID 1 is not a `server` binary.
fn server_args_from_cmdline(raw: &[u8]) -> Option<Vec<String>> {
    let mut parts = raw
        .split(|b| *b == 0)
        .filter(|p| !p.is_empty())
        .map(|p| String::from_utf8_lossy(p).into_owned());
    let program = parts.next()?;
    (program.rsplit('/').next() == Some("server")).then(|| parts.collect())
}

/// Applies the translation to the process environment; call it first thing in `main`, while the
/// process is still single-threaded. `server healthcheck` runs beside the server (Docker
/// HEALTHCHECK), so it reads the flags the server was started with from PID 1.
pub fn apply_from_process() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("healthcheck")
        && let Some(server_args) = std::fs::read("/proc/1/cmdline")
            .ok()
            .and_then(|raw| server_args_from_cmdline(&raw))
    {
        args = server_args;
    }
    let resolved = resolve(|n| std::env::var(n).ok(), &args);
    for w in &resolved.warnings {
        eprintln!("warning: {w}");
    }
    for (var, value) in resolved.set {
        // SAFETY: called at the top of `main`, before any thread starts.
        unsafe { std::env::set_var(var, value) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_of(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let m: Vec<(String, String)> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |n| m.iter().find(|(k, _)| k == n).map(|(_, v)| v.clone())
    }

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn aliases_map_to_own_variables() {
        let r = resolve(
            env_of(&[("MAILDEV_SMTP_PORT", "2025"), ("MAILDEV_WEB_PORT", "2080")]),
            &[],
        );
        assert!(r.set.contains(&("SMTP_PORT", "2025".into())));
        assert!(r.set.contains(&("API_PORT", "2080".into())));
    }

    #[test]
    fn own_variable_beats_alias_and_flag() {
        let r = resolve(
            env_of(&[("SMTP_PORT", "1111"), ("MAILDEV_SMTP_PORT", "2222")]),
            &args(&["--smtp", "3333"]),
        );
        assert!(!r.set.iter().any(|(v, _)| *v == "SMTP_PORT"));
    }

    #[test]
    fn flag_beats_alias() {
        let r = resolve(
            env_of(&[("MAILDEV_SMTP_PORT", "2222")]),
            &args(&["-s", "3333"]),
        );
        assert!(r.set.contains(&("SMTP_PORT", "3333".into())));
    }

    #[test]
    fn flags_forms_and_switches() {
        let r = resolve(
            env_of(&[]),
            &args(&[
                "--web=2080",
                "--web-ip",
                "127.0.0.1",
                "--https",
                "--auto-relay",
                "--disable-web",
            ]),
        );
        assert!(r.set.contains(&("API_PORT", "2080".into())));
        assert!(r.set.contains(&("WEB_HOST", "127.0.0.1".into())));
        assert!(r.set.contains(&("HTTPS", "true".into())));
        assert!(r.set.contains(&("AUTO_RELAY", "true".into())));
        assert!(r.set.contains(&("DISABLE_WEB", "true".into())));
    }

    #[test]
    fn unsupported_options_warn_without_failing() {
        let r = resolve(
            env_of(&[("MAILDEV_MAIL_DIRECTORY", "/x")]),
            &args(&["healthcheck", "--open", "--bogus"]),
        );
        assert_eq!(r.warnings.len(), 3);
        assert!(r.set.is_empty());
    }

    #[test]
    fn pid_one_command_line_gives_the_server_flags() {
        assert_eq!(
            server_args_from_cmdline(b"/app/server\0--smtp\x002025\x00--web\x002080\x00"),
            Some(args(&["--smtp", "2025", "--web", "2080"]))
        );
        assert_eq!(server_args_from_cmdline(b"/sbin/init\0--system\0"), None);
    }

    #[test]
    fn verbose_and_silent_set_log_level() {
        let r = resolve(env_of(&[]), &args(&["--silent"]));
        assert_eq!(r.set, vec![("LOG_LEVEL", "silent".to_string())]);
        assert!(r.warnings.is_empty());
    }
}
