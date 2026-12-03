use crate::mail_handler::MailinHandler;
use std::path::Path;
use std::sync::Mutex;

/// Serializes imports, so the "already stored?" check and the insert cannot interleave.
static IMPORT_LOCK: Mutex<()> = Mutex::new(());

/// Imports every `.eml` file of `dir` (sorted by name) through the SMTP parsing path and returns
/// how many were added. A file whose raw bytes are already stored is skipped, so importing the
/// same directory twice adds nothing. A missing directory imports nothing. Messages go through
/// the handler's logger.
pub fn import_dir(dir: &Path, db_path: &str, handler: &mut MailinHandler) -> usize {
    let _guard = IMPORT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut files: Vec<_> = entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("eml"))
        })
        .collect();
    files.sort();

    let Ok(conn) = crate::db::open_db(db_path) else {
        return 0;
    };
    let mut imported = 0;
    for path in files {
        let raw = match std::fs::read(&path) {
            Ok(raw) => raw,
            Err(err) => {
                handler
                    .logger()
                    .error(format!("Could not read {}: {err}", path.display()));
                continue;
            }
        };
        let known = conn
            .prepare("SELECT 1 FROM mails WHERE raw = ?")
            .and_then(|mut stmt| stmt.exists([&raw]))
            .unwrap_or(false);
        if known {
            continue;
        }
        match handler.import(&raw) {
            Ok(()) => imported += 1,
            Err(_) => handler
                .logger()
                .error(format!("Could not import {}", path.display())),
        }
    }
    handler.logger().info(format!(
        "Imported {imported} .eml file(s) from {}",
        dir.display()
    ));
    imported
}
