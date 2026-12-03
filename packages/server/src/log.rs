//! Log level and mail-content logging, set by `LOG_LEVEL` and `LOG_MAIL_CONTENTS`.

use std::sync::OnceLock;
#[cfg(test)]
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Silent,
    Normal,
    Verbose,
}

impl Level {
    /// `silent`, `normal` or `verbose` (any case); anything else is `normal`.
    fn parse(value: Option<&str>) -> Self {
        match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
            Some("silent") => Level::Silent,
            Some("verbose") => Level::Verbose,
            _ => Level::Normal,
        }
    }
}

#[derive(Clone)]
enum Sink {
    Stdio,
    #[cfg(test)]
    Capture(Arc<Mutex<Vec<String>>>),
}

#[derive(Clone)]
pub struct Logger {
    level: Level,
    mail_contents: bool,
    sink: Sink,
}

impl Logger {
    pub fn new(level: Level, mail_contents: bool) -> Self {
        Self {
            level,
            mail_contents,
            sink: Sink::Stdio,
        }
    }

    pub fn from_env() -> Self {
        let level = Level::parse(std::env::var("LOG_LEVEL").ok().as_deref());
        let contents = std::env::var("LOG_MAIL_CONTENTS").ok();
        let mail_contents = matches!(
            contents
                .as_deref()
                .map(|v| v.trim().to_ascii_lowercase())
                .as_deref(),
            Some("1" | "true" | "yes" | "on")
        );
        Self::new(level, mail_contents)
    }

    /// The logger every component shares, read from the environment on first use.
    pub fn global() -> &'static Logger {
        static GLOBAL: OnceLock<Logger> = OnceLock::new();
        GLOBAL.get_or_init(Logger::from_env)
    }

    /// Collects lines instead of printing them.
    #[cfg(test)]
    pub fn capturing(level: Level, mail_contents: bool) -> (Self, Arc<Mutex<Vec<String>>>) {
        let lines = Arc::new(Mutex::new(Vec::new()));
        let logger = Self {
            sink: Sink::Capture(lines.clone()),
            ..Self::new(level, mail_contents)
        };
        (logger, lines)
    }

    fn write(&self, min: Level, error: bool, line: String) {
        if self.level < min || self.level == Level::Silent {
            return;
        }
        match &self.sink {
            Sink::Stdio if error => eprintln!("{line}"),
            Sink::Stdio => println!("{line}"),
            #[cfg(test)]
            Sink::Capture(lines) => lines.lock().unwrap().push(line),
        }
    }

    /// Printed at `normal` and `verbose`.
    pub fn info(&self, line: impl Into<String>) {
        self.write(Level::Normal, false, line.into());
    }

    /// Printed at `normal` and `verbose`, on stderr.
    pub fn error(&self, line: impl Into<String>) {
        self.write(Level::Normal, true, line.into());
    }

    /// Printed at `verbose` only.
    pub fn verbose(&self, line: impl Into<String>) {
        self.write(Level::Verbose, false, line.into());
    }

    /// The JSON of a received mail, when `LOG_MAIL_CONTENTS` is on (never when silent).
    pub fn mail_contents(&self, mail: &impl serde::Serialize) {
        if self.mail_contents
            && let Ok(json) = serde_json::to_string(mail)
        {
            self.write(Level::Normal, false, json);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn emit_all(logger: &Logger) {
        logger.info("info");
        logger.error("error");
        logger.verbose("verbose");
    }

    fn lines(level: Level) -> Vec<String> {
        let (logger, lines) = Logger::capturing(level, false);
        emit_all(&logger);
        lines.lock().unwrap().clone()
    }

    #[test]
    fn each_level_changes_what_is_written() {
        assert!(lines(Level::Silent).is_empty());
        assert_eq!(lines(Level::Normal), ["info", "error"]);
        assert_eq!(lines(Level::Verbose), ["info", "error", "verbose"]);
    }

    #[test]
    fn parses_the_level_and_defaults_to_normal() {
        assert_eq!(Level::parse(Some("SILENT")), Level::Silent);
        assert_eq!(Level::parse(Some("verbose")), Level::Verbose);
        assert_eq!(Level::parse(Some("normal")), Level::Normal);
        assert_eq!(Level::parse(Some("loud")), Level::Normal);
        assert_eq!(Level::parse(None), Level::Normal);
    }

    #[test]
    fn mail_contents_are_logged_only_when_enabled_and_not_silent() {
        let mail = serde_json::json!({"subject": "Hi"});
        for (level, enabled, expected) in [
            (Level::Normal, true, 1),
            (Level::Normal, false, 0),
            (Level::Silent, true, 0),
        ] {
            let (logger, lines) = Logger::capturing(level, enabled);
            logger.mail_contents(&mail);
            let lines = lines.lock().unwrap();
            assert_eq!(lines.len(), expected);
            if expected == 1 {
                assert_eq!(lines[0], r#"{"subject":"Hi"}"#);
            }
        }
    }
}
