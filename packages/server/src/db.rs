use rusqlite::Connection;

/// Open the database with foreign keys enforced, so deleting a mail also deletes its
/// attachment rows.
pub fn open_db(db_path: &str) -> Result<Connection, rusqlite::Error> {
    let conn = Connection::open(db_path)?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    Ok(conn)
}

/// Initialize the database with the necessary tables
pub fn init_db(db_path: &str) -> Result<Connection, rusqlite::Error> {
    let conn = open_db(db_path)?;

    // Create mails table
    conn.execute(
        "CREATE TABLE IF NOT EXISTS mails (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            from_address TEXT,
            from_name TEXT,
            to_address TEXT,
            to_name TEXT,
            subject TEXT,
            html TEXT,
            text TEXT,
            date TEXT,
            is_read INTEGER DEFAULT 0
        )",
        [],
    )?;

    // Create attachments table
    conn.execute(
        "CREATE TABLE IF NOT EXISTS attachments (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            mail_id INTEGER NOT NULL,
            filename TEXT NOT NULL,
            content_type TEXT NOT NULL,
            content_disposition TEXT,
            size_bytes INTEGER NOT NULL,
            file_url TEXT NOT NULL,
            FOREIGN KEY(mail_id) REFERENCES mails(id) ON DELETE CASCADE
        )",
        [],
    )?;

    // Raw RFC 822 message; mails stored before this column existed keep an empty value
    let has_raw = conn
        .prepare("SELECT 1 FROM pragma_table_info('mails') WHERE name = 'raw'")?
        .exists([])?;
    if !has_raw {
        conn.execute(
            "ALTER TABLE mails ADD COLUMN raw BLOB NOT NULL DEFAULT x''",
            [],
        )?;
    }

    // Recipient lists as JSON; mails stored before these columns existed keep NULL and fall
    // back to their first `to_address`
    for column in ["to_list", "cc_list", "bcc_list"] {
        let exists = conn
            .prepare("SELECT 1 FROM pragma_table_info('mails') WHERE name = ?")?
            .exists([column])?;
        if !exists {
            conn.execute(&format!("ALTER TABLE mails ADD COLUMN {column} TEXT"), [])?;
        }
    }

    // Recipient lists as JSON; mails stored before these columns existed keep NULL and fall
    // back to their first `to_address`
    for column in ["to_list", "cc_list", "bcc_list"] {
        let exists = conn
            .prepare("SELECT 1 FROM pragma_table_info('mails') WHERE name = ?")?
            .exists([column])?;
        if !exists {
            conn.execute(&format!("ALTER TABLE mails ADD COLUMN {column} TEXT"), [])?;
        }
    }

    // Content-ID of each attachment, which `cid:` references in the HTML resolve to; attachments
    // stored before this column existed keep NULL
    let has_content_id = conn
        .prepare("SELECT 1 FROM pragma_table_info('attachments') WHERE name = 'content_id'")?
        .exists([])?;
    if !has_content_id {
        conn.execute("ALTER TABLE attachments ADD COLUMN content_id TEXT", [])?;
    }

    Ok(conn)
}
