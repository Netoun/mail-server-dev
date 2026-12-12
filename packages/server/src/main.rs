mod checks;
mod db;
mod eml_import;
mod extract;
mod faults;
mod headers;
mod listen;
mod log;
mod mail_handler;
mod maildev;
mod maildev_compat;
mod mcp;
mod models;
mod relay;
mod rest_server;
mod smtp_server;
mod web_auth;

use db::init_db;
use rest_server::RestServer;
use smtp_server::SmtpServer;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::broadcast;

fn main() {
    maildev_compat::apply_from_process();
    // `server healthcheck` is the Docker HEALTHCHECK: the `scratch` image has no wget.
    if std::env::args().nth(1).as_deref() == Some("healthcheck") {
        let healthy = if web_disabled_from_env() {
            // No `/healthz` without the web server: the open SMTP port is the proof.
            let port = std::env::var("SMTP_PORT").unwrap_or_else(|_| "1025".to_string());
            tcp_reachable(&listen::probe_host(&listen::smtp_host()), &port)
        } else {
            let port = std::env::var("API_PORT").unwrap_or_else(|_| "1080".to_string());
            healthcheck(
                &listen::probe_host(&listen::web_host()),
                &port,
                https_enabled(),
                &rest_server::base_pathname_from_env(),
            )
        };
        std::process::exit(if healthy { 0 } else { 1 });
    }
    run_server();
}

/// True when `DISABLE_WEB` is `true` or `1`: the SMTP server runs alone, no HTTP port opens.
fn web_disabled_from_env() -> bool {
    std::env::var("DISABLE_WEB")
        .ok()
        .is_some_and(|v| matches!(v.as_str(), "true" | "1"))
}

/// Opens a TCP connection to `host:port`, giving up after five seconds.
fn connect(host: &str, port: &str) -> Option<std::net::TcpStream> {
    use std::net::ToSocketAddrs;
    let addr = listen::bind_addr(host, port)
        .to_socket_addrs()
        .ok()?
        .next()?;
    std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(5)).ok()
}

/// True when something accepts TCP connections on `port`.
fn tcp_reachable(host: &str, port: &str) -> bool {
    connect(host, port).is_some()
}

/// True when `HTTPS` is `true` or `1`: the web port speaks TLS.
fn https_enabled() -> bool {
    std::env::var("HTTPS")
        .ok()
        .is_some_and(|v| matches!(v.as_str(), "true" | "1"))
}

/// Accepts any certificate: the healthcheck only asks the local server whether it is alive.
#[derive(Debug)]
struct AnyCertificate(rustls::crypto::CryptoProvider);

impl rustls::client::danger::ServerCertVerifier for AnyCertificate {
    fn verify_server_cert(
        &self,
        _: &rustls::pki_types::CertificateDer<'_>,
        _: &[rustls::pki_types::CertificateDer<'_>],
        _: &rustls::pki_types::ServerName<'_>,
        _: &[u8],
        _: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.0.signature_verification_algorithms,
        )
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

/// True when `GET <base_pathname>/healthz` on `host:port` answers 200, over TLS when `tls` is set.
fn healthcheck(host: &str, port: &str, tls: bool, base_pathname: &str) -> bool {
    use std::io::{Read, Write};
    let timeout = Duration::from_secs(5);
    let Some(mut tcp) = connect(host, port) else {
        return false;
    };
    let _ = tcp.set_read_timeout(Some(timeout));
    let request = format!("GET {base_pathname}/healthz HTTP/1.0\r\nHost: localhost\r\n\r\n");
    let mut response = String::new();
    let read = if tls {
        // Only the signature algorithms are needed here, not post-quantum key exchange.
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let config = rustls::ClientConfig::builder()
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(AnyCertificate(provider)))
            .with_no_client_auth();
        let Ok(connection) =
            rustls::ClientConnection::new(Arc::new(config), "localhost".try_into().unwrap())
        else {
            return false;
        };
        let mut stream = rustls::StreamOwned::new(connection, tcp);
        stream.write_all(request.as_bytes()).is_ok() && {
            // The server closes without close_notify: keep what was read before the error.
            let _ = stream.read_to_string(&mut response);
            true
        }
    } else {
        tcp.write_all(request.as_bytes()).is_ok() && tcp.read_to_string(&mut response).is_ok()
    };
    read && response
        .lines()
        .next()
        .is_some_and(|status| status.split_whitespace().nth(1) == Some("200"))
}

/// Creates `mails.db` and `attachments/` under `data_dir`; returns the database path and the
/// attachments directory.
fn prepare_data_dir(data_dir: &std::path::Path) -> (String, PathBuf) {
    let attachments_dir = data_dir.join("attachments");
    std::fs::create_dir_all(&attachments_dir).unwrap();
    let db_path = data_dir.join("mails.db").to_string_lossy().into_owned();
    init_db(&db_path).unwrap();
    (db_path, attachments_dir)
}

#[tokio::main]
async fn run_server() {
    let data_dir = PathBuf::from(std::env::var("DATA_DIR").unwrap_or_else(|_| ".".to_string()));
    let (db_path, attachments_dir) = prepare_data_dir(&data_dir);

    let (sender, _) = broadcast::channel(100);
    // Same as GET /reloadMailsFromDirectory: load the `.eml` files left in `<DATA_DIR>/eml`
    let mut importer = mail_handler::MailinHandler::new(db_path.clone(), sender.clone())
        .with_attachments_dir(attachments_dir.clone());
    eml_import::import_dir(&data_dir.join("eml"), &db_path, &mut importer);
    let mut smtp_server = SmtpServer::new(db_path.clone(), attachments_dir, sender.clone());
    match relay::AutoRelay::from_env() {
        Ok(Some(auto_relay)) => match relay::OutgoingConfig::from_env() {
            Some(outgoing) => smtp_server = smtp_server.with_auto_relay(auto_relay, outgoing),
            None => {
                eprintln!("AUTO_RELAY needs an outgoing server: set OUTGOING_HOST");
                std::process::exit(1);
            }
        },
        Ok(None) => {}
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
    match faults::FaultRules::from_env() {
        Ok(Some(rules)) => smtp_server = smtp_server.with_fault_rules(rules),
        Ok(None) => {}
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
    let smtp_fut = smtp_server.run();
    // `DISABLE_WEB` leaves SMTP alone: no listener, so API_PORT stays closed.
    let rest_task = if web_disabled_from_env() {
        log::Logger::global().info("Web UI and REST API disabled (DISABLE_WEB)");
        None
    } else {
        let mut rest_server = RestServer::new(db_path, sender).with_data_dir(&data_dir);
        match rest_server::https_from_env() {
            Ok(Some(config)) => rest_server = rest_server.with_tls(config),
            Ok(None) => {}
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        let rest_server = Arc::new(rest_server);
        let (stop_tx, stop_rx) = tokio::sync::oneshot::channel::<()>();
        Some((
            stop_tx,
            tokio::spawn(rest_server.run(async {
                let _ = stop_rx.await;
            })),
        ))
    };
    tokio::select! {
        _ = shutdown_signal() => {
            if let Some((stop_tx, rest_task)) = rest_task {
                let _ = stop_tx.send(());
                // Open SSE streams can hold the graceful shutdown: give it a moment, then leave.
                let _ = tokio::time::timeout(Duration::from_secs(1), rest_task).await;
            }
        }
        _ = smtp_fut => {}
    }
    // The SMTP server blocks a thread that cannot be cancelled, so exit explicitly.
    std::process::exit(0);
}

/// Resolves on SIGINT or SIGTERM.
async fn shutdown_signal() {
    use tokio::signal::unix::{SignalKind, signal};
    let mut term = signal(SignalKind::terminate()).expect("install SIGTERM handler");
    let mut int = signal(SignalKind::interrupt()).expect("install SIGINT handler");
    tokio::select! {
        _ = term.recv() => {}
        _ = int.recv() => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mailin::Handler;
    use rusqlite::Connection;
    use tempfile::TempDir;
    use tower::ServiceExt;

    #[tokio::test]
    async fn test_shutdown_signal_resolves_on_sigterm() {
        let waiter = tokio::spawn(shutdown_signal());
        tokio::time::sleep(Duration::from_millis(200)).await;
        std::process::Command::new("kill")
            .args(["-TERM", &std::process::id().to_string()])
            .status()
            .unwrap();
        tokio::time::timeout(Duration::from_secs(2), waiter)
            .await
            .expect("shutdown_signal did not resolve")
            .unwrap();
    }

    fn setup_test_db() -> (TempDir, String) {
        let temp_dir = TempDir::new().unwrap();
        let db_path = temp_dir.path().join("test_mails.db");
        let db_path_str = db_path.to_str().unwrap().to_string();

        init_db(&db_path_str).unwrap();

        (temp_dir, db_path_str)
    }

    #[test]
    fn test_database_creation() {
        let (_temp_dir, db_path) = setup_test_db();
        let conn = Connection::open(&db_path).unwrap();

        // Verify that tables exist
        let mut stmt = conn
            .prepare("SELECT name FROM sqlite_master WHERE type='table' AND name IN ('mails', 'attachments')")
            .unwrap();
        let tables: Vec<String> = stmt
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();

        assert_eq!(tables.len(), 2);
        assert!(tables.contains(&"mails".to_string()));
        assert!(tables.contains(&"attachments".to_string()));
    }

    #[test]
    fn test_existing_database_without_raw_is_migrated() {
        let temp_dir = TempDir::new().unwrap();
        let db_path = temp_dir.path().join("old.db").to_str().unwrap().to_string();
        let conn = Connection::open(&db_path).unwrap();
        conn.execute(
            "CREATE TABLE mails (id INTEGER PRIMARY KEY AUTOINCREMENT, from_address TEXT, from_name TEXT, to_address TEXT, to_name TEXT, subject TEXT, html TEXT, text TEXT, date TEXT, is_read INTEGER DEFAULT 0)",
            [],
        )
        .unwrap();
        conn.execute("INSERT INTO mails (subject) VALUES ('old')", [])
            .unwrap();
        drop(conn);

        init_db(&db_path).unwrap();
        init_db(&db_path).unwrap();

        let conn = Connection::open(&db_path).unwrap();
        let (subject, raw): (String, Vec<u8>) = conn
            .query_row("SELECT subject, raw FROM mails", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!(subject, "old");
        assert!(raw.is_empty());
    }

    #[test]
    fn test_insert_and_retrieve_mail() {
        let (_temp_dir, db_path) = setup_test_db();
        let conn = Connection::open(&db_path).unwrap();

        conn.execute(
            "INSERT INTO mails (from_address, from_name, to_address, to_name, subject, html, text, date, is_read) 
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            [
                "test@example.com",
                "Test User",
                "recipient@example.com",
                "Recipient",
                "Test Subject",
                "<html><body>Test HTML</body></html>",
                "Test text content",
                "2024-01-01T00:00:00Z",
                "0",
            ],
        )
        .unwrap();

        let mail_id = conn.last_insert_rowid();

        let mut stmt = conn
            .prepare("SELECT id, from_address, subject, is_read FROM mails WHERE id = ?")
            .unwrap();
        let (id, from_address, subject, is_read): (i64, String, String, i64) = stmt
            .query_row([mail_id], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .unwrap();

        assert_eq!(id, mail_id);
        assert_eq!(from_address, "test@example.com");
        assert_eq!(subject, "Test Subject");
        assert_eq!(is_read, 0);
    }

    #[test]
    fn test_delete_mail_cascade() {
        let (_temp_dir, db_path) = setup_test_db();
        let conn = Connection::open(&db_path).unwrap();

        conn.execute(
            "INSERT INTO mails (from_address, from_name, to_address, to_name, subject, html, text, date, is_read) 
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            [
                "test@example.com",
                "Test",
                "recipient@example.com",
                "Recipient",
                "Subject",
                "<html>Test</html>",
                "Test",
                "2024-01-01T00:00:00Z",
                "0",
            ],
        )
        .unwrap();

        let mail_id = conn.last_insert_rowid();

        conn.execute(
            "INSERT INTO attachments (mail_id, filename, content_type, content_disposition, size_bytes, file_url) 
             VALUES (?, ?, ?, ?, ?, ?)",
            [
                mail_id.to_string(),
                "test.txt".to_string(),
                "text/plain".to_string(),
                "attachment".to_string(),
                "10".to_string(),
                "/attachments/test.txt".to_string(),
            ],
        )
        .unwrap();

        conn.execute("DELETE FROM mails WHERE id = ?", [mail_id])
            .unwrap();

        // Verify that the mail was deleted
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM mails WHERE id = ?",
                [mail_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);

        // Verify that the attachment was deleted in cascade
        let attachment_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM attachments WHERE mail_id = ?",
                [mail_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(attachment_count, 0);
    }

    async fn get_json(db_path: String, id: i64) -> serde_json::Value {
        let (sender, _) = broadcast::channel(4);
        let response = Arc::new(RestServer::new(db_path, sender))
            .router()
            .oneshot(
                axum::http::Request::builder()
                    .uri(format!("/api/mails/{id}"))
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    #[tokio::test]
    async fn test_old_database_keeps_first_to_and_new_mail_exposes_all_recipients() {
        let temp_dir = TempDir::new().unwrap();
        let db_path = temp_dir.path().join("old.db").to_str().unwrap().to_string();
        let conn = Connection::open(&db_path).unwrap();
        conn.execute(
            "CREATE TABLE mails (id INTEGER PRIMARY KEY AUTOINCREMENT, from_address TEXT, from_name TEXT, to_address TEXT, to_name TEXT, subject TEXT, html TEXT, text TEXT, date TEXT, is_read INTEGER DEFAULT 0)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO mails (from_address, from_name, to_address, to_name, subject, html, text, date) VALUES ('s@example.com', '', 'first@example.com', 'First', 'old', '', '', '2024-01-01T00:00:00Z')",
            [],
        )
        .unwrap();
        drop(conn);
        init_db(&db_path).unwrap();

        let old = get_json(db_path.clone(), 1).await;
        assert_eq!(old["to"][0]["address"], "first@example.com");
        assert_eq!(old["to"].as_array().unwrap().len(), 1);
        assert_eq!(old["cc"].as_array().unwrap().len(), 0);
        assert_eq!(old["bcc"].as_array().unwrap().len(), 0);

        let (sender, _) = broadcast::channel(4);
        let mut handler = crate::mail_handler::MailinHandler::new(db_path.clone(), sender);
        let envelope = [
            "a@example.com",
            "b@example.com",
            "c@example.com",
            "hidden@example.com",
        ]
        .map(String::from);
        handler.data_start("example.com", "s@example.com", false, &envelope);
        handler
            .data(b"From: s@example.com\r\nTo: a@example.com, b@example.com\r\nCc: c@example.com\r\nSubject: x\r\n\r\nHi\r\n")
            .unwrap();
        handler.data_end();

        let mail = get_json(db_path, 2).await;
        let addresses = |key: &str| -> Vec<String> {
            mail[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| r["address"].as_str().unwrap().to_string())
                .collect()
        };
        assert_eq!(addresses("to"), ["a@example.com", "b@example.com"]);
        assert_eq!(addresses("cc"), ["c@example.com"]);
        assert_eq!(addresses("bcc"), ["hidden@example.com"]);
    }

    #[tokio::test]
    async fn test_delete_mail_via_api_removes_attachment_rows_and_files() {
        let (temp_dir, db_path) = setup_test_db();
        let attachments_dir = temp_dir.path().join("attachments");
        std::fs::create_dir_all(&attachments_dir).unwrap();

        let conn = Connection::open(&db_path).unwrap();
        conn.execute(
            "INSERT INTO mails (from_address, from_name, to_address, to_name, subject, html, text, date, is_read)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            [
                "test@example.com",
                "Test",
                "recipient@example.com",
                "Recipient",
                "Invoice",
                "<html>Invoice</html>",
                "Invoice",
                "2024-01-01T00:00:00Z",
                "0",
            ],
        )
        .unwrap();
        let mail_id = conn.last_insert_rowid();

        let file_name = format!("{mail_id}_0_invoice.pdf");
        let file_path = attachments_dir.join(&file_name);
        std::fs::write(&file_path, b"invoice bytes").unwrap();
        conn.execute(
            "INSERT INTO attachments (mail_id, filename, content_type, content_disposition, size_bytes, file_url)
             VALUES (?, ?, ?, ?, ?, ?)",
            rusqlite::params![
                mail_id,
                "invoice.pdf",
                "application/pdf",
                "attachment",
                13i64,
                format!("/attachments/{file_name}")
            ],
        )
        .unwrap();
        drop(conn);

        let (sender, _) = broadcast::channel(4);
        let server = Arc::new(RestServer::with_attachments_dir(
            db_path.clone(),
            sender,
            attachments_dir.clone(),
        ));
        let response = server
            .router()
            .oneshot(
                axum::http::Request::builder()
                    .method(axum::http::Method::DELETE)
                    .uri(format!("/api/mails/{mail_id}"))
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), axum::http::StatusCode::OK);

        let conn = Connection::open(&db_path).unwrap();
        let mail_rows: i64 = conn
            .query_row("SELECT COUNT(*) FROM mails WHERE id = ?", [mail_id], |r| {
                r.get(0)
            })
            .unwrap();
        let attachment_rows: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM attachments WHERE mail_id = ?",
                [mail_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!((mail_rows, attachment_rows), (0, 0));
        assert!(
            !file_path.exists(),
            "the attachment file should be deleted from disk"
        );
    }

    #[tokio::test]
    async fn test_read_all_marks_every_mail_read_and_returns_count() {
        let (_temp_dir, db_path) = setup_test_db();
        let conn = Connection::open(&db_path).unwrap();
        for n in 0..3 {
            conn.execute(
                "INSERT INTO mails (subject, is_read) VALUES (?, ?)",
                rusqlite::params![format!("Mail {n}"), if n == 0 { 1 } else { 0 }],
            )
            .unwrap();
        }
        drop(conn);

        let (sender, _) = broadcast::channel(4);
        let response = Arc::new(RestServer::new(db_path.clone(), sender))
            .router()
            .oneshot(
                axum::http::Request::builder()
                    .method(axum::http::Method::PATCH)
                    .uri("/api/mails/read-all")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), axum::http::StatusCode::OK);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(String::from_utf8(bytes.to_vec()).unwrap(), "2");

        let conn = Connection::open(&db_path).unwrap();
        let unread: i64 = conn
            .query_row("SELECT COUNT(*) FROM mails WHERE is_read = 0", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(unread, 0);
    }

    #[tokio::test]
    async fn test_source_and_download_routes_serve_the_raw_message() {
        let (temp_dir, db_path) = setup_test_db();
        let raw: &[u8] = b"From: a@example.com\r\nSubject: Hi\r\n\r\nBody\r\n";
        let conn = Connection::open(&db_path).unwrap();
        conn.execute(
            "INSERT INTO mails (from_address, from_name, to_address, to_name, subject, html, text, date, is_read, raw)
             VALUES ('a@example.com', 'A', 'b@example.com', 'B', 'Hi', '', 'Body', '2024-01-01T00:00:00Z', 0, ?)",
            [raw],
        )
        .unwrap();
        let mail_id = conn.last_insert_rowid();
        drop(conn);

        let (sender, _) = broadcast::channel(4);
        let server = Arc::new(RestServer::with_attachments_dir(
            db_path,
            sender,
            temp_dir.path().join("attachments"),
        ));
        let get = |uri: String| {
            let router = Arc::clone(&server).router();
            async move {
                router
                    .oneshot(
                        axum::http::Request::builder()
                            .uri(uri)
                            .body(axum::body::Body::empty())
                            .unwrap(),
                    )
                    .await
                    .unwrap()
            }
        };

        let source = get(format!("/api/mails/{mail_id}/source")).await;
        assert_eq!(source.status(), axum::http::StatusCode::OK);
        let body = axum::body::to_bytes(source.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(body.as_ref(), raw);

        let download = get(format!("/api/mails/{mail_id}/download")).await;
        assert_eq!(download.status(), axum::http::StatusCode::OK);
        let headers = download.headers();
        assert_eq!(headers["content-type"], "message/rfc822");
        assert_eq!(
            headers["content-disposition"],
            format!("attachment; filename=\"{mail_id}.eml\"").as_str()
        );
        let body = axum::body::to_bytes(download.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(body.as_ref(), raw);

        for route in ["source", "download"] {
            let missing = get(format!("/api/mails/9999/{route}")).await;
            assert_eq!(missing.status(), axum::http::StatusCode::NOT_FOUND);
        }
    }

    #[tokio::test]
    async fn test_maildev_routes_pagination_and_filters() {
        let (temp_dir, db_path) = setup_test_db();
        let attachments_dir = temp_dir.path().join("attachments");
        std::fs::create_dir_all(&attachments_dir).unwrap();
        std::fs::write(attachments_dir.join("1_0_note.txt"), b"hello").unwrap();
        let conn = Connection::open(&db_path).unwrap();
        for n in 1..=3 {
            let raw =
                format!("From: a@example.com\r\nX-Tag: t{n}\r\nSubject: Mail {n}\r\n\r\nBody\r\n");
            conn.execute(
                "INSERT INTO mails (from_address, from_name, to_address, to_name, subject, html, text, date, is_read, raw)
                 VALUES ('a@example.com', 'A', 'b@example.com', 'B', ?, '<p>hi</p>', 'Body', ?, 0, ?)",
                rusqlite::params![format!("Mail {n}"), format!("2024-01-0{n}T00:00:00Z"), raw.as_bytes()],
            )
            .unwrap();
        }
        conn.execute(
            "INSERT INTO attachments (mail_id, filename, content_type, size_bytes, file_url)
             VALUES (1, 'note.txt', 'text/plain', 5, '/attachments/1_0_note.txt')",
            [],
        )
        .unwrap();
        drop(conn);

        let (sender, _) = broadcast::channel(4);
        let server = Arc::new(RestServer::with_attachments_dir(
            db_path,
            sender,
            attachments_dir,
        ));
        let call = |method: axum::http::Method, uri: &str| {
            let router = Arc::clone(&server).router();
            let uri = uri.to_string();
            async move {
                let response = router
                    .oneshot(
                        axum::http::Request::builder()
                            .method(method)
                            .uri(uri)
                            .body(axum::body::Body::empty())
                            .unwrap(),
                    )
                    .await
                    .unwrap();
                let status = response.status();
                let body = axum::body::to_bytes(response.into_body(), usize::MAX)
                    .await
                    .unwrap();
                (status, body.to_vec())
            }
        };
        let get = |uri: &str| call(axum::http::Method::GET, uri);
        let json = |body: &[u8]| serde_json::from_slice::<serde_json::Value>(body).unwrap();
        let subjects = |body: &[u8]| -> Vec<String> {
            json(body)
                .as_array()
                .unwrap()
                .iter()
                .map(|m| m["subject"].as_str().unwrap().to_string())
                .collect()
        };

        // MailDev shape
        let (status, body) = get("/email").await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(subjects(&body), ["Mail 1", "Mail 2", "Mail 3"]);
        let first = &json(&body)[0];
        assert_eq!(first["id"], "1");
        assert_eq!(first["read"], false);
        assert_eq!(first["from"][0]["address"], "a@example.com");
        assert_eq!(first["to"][0]["address"], "b@example.com");
        assert_eq!(first["headers"]["x-tag"], "t1");
        assert_eq!(first["attachments"][0]["fileName"], "note.txt");
        assert_eq!(first["attachments"][0]["contentType"], "text/plain");

        let (status, body) = get("/email/2").await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(json(&body)["subject"], "Mail 2");
        assert_eq!(get("/email/99").await.0, axum::http::StatusCode::NOT_FOUND);

        let (status, body) = get("/email/1/html").await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(body, b"<p>hi</p>");

        let (status, body) = get("/email/1/attachment/note.txt").await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(body, b"hello");
        assert_eq!(
            get("/email/1/attachment/none.txt").await.0,
            axum::http::StatusCode::NOT_FOUND
        );

        // skip and filters, on both APIs
        assert_eq!(
            subjects(&get("/email?skip=1").await.1),
            ["Mail 2", "Mail 3"]
        );
        assert_eq!(
            subjects(&get("/email?subject=mail%203").await.1),
            ["Mail 3"]
        );
        assert_eq!(
            subjects(&get("/email?headers.x-tag=t2").await.1),
            ["Mail 2"]
        );
        assert_eq!(subjects(&get("/api/mails?skip=2").await.1), ["Mail 1"]);
        assert_eq!(
            subjects(&get("/api/mails?headers.x-tag=t3").await.1),
            ["Mail 3"]
        );
        assert_eq!(
            subjects(&get("/api/mails?subject=Mail%202").await.1),
            ["Mail 2"]
        );

        // the list keeps the HTML body; `summary=true` leaves it to /api/mails/:id, and an html
        // filter still reads it
        assert_eq!(json(&get("/api/mails").await.1)[0]["html"], "<p>hi</p>");
        let list = json(&get("/api/mails?summary=true").await.1);
        assert!(list[0].get("html").is_none(), "{list}");
        assert_eq!(list[0]["text"], "Body");
        assert_eq!(json(&get("/api/mails/1").await.1)["html"], "<p>hi</p>");
        assert_eq!(
            subjects(&get("/api/mails?summary=true&html=hi&skip=2").await.1),
            ["Mail 1"]
        );
        assert!(subjects(&get("/api/mails?summary=true&html=nope").await.1).is_empty());
        assert!(
            json(&get("/api/mails?summary=true&html=hi").await.1)[0]
                .get("html")
                .is_none()
        );

        // delete
        let (status, body) = call(axum::http::Method::DELETE, "/email/1").await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(body, b"true");
        assert_eq!(get("/email/1").await.0, axum::http::StatusCode::NOT_FOUND);
        assert_eq!(subjects(&get("/email").await.1), ["Mail 2", "Mail 3"]);

        // remaining MailDev routes answer like their /api/ twins
        for (maildev, api) in [
            ("/email/2/source", "/api/mails/2/source"),
            ("/email/2/download", "/api/mails/2/download"),
        ] {
            let (status, body) = get(maildev).await;
            assert_eq!(status, axum::http::StatusCode::OK, "{maildev}");
            assert_eq!(body, get(api).await.1, "{maildev}");
        }
        let (status, body) = get("/config").await;
        assert_eq!(status, axum::http::StatusCode::OK);
        let config = json(&body);
        assert_eq!(config["version"], env!("CARGO_PKG_VERSION"));
        assert!(config["smtpPort"].is_u64());
        assert_eq!(config["isOutgoingEnabled"], false);
        assert!(config["outgoingHost"].is_null());
        assert_eq!(
            get("/email/99/source").await.0,
            axum::http::StatusCode::NOT_FOUND
        );
        let (status, _) = call(axum::http::Method::PATCH, "/email/read-all").await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert!(
            json(&get("/email").await.1)
                .as_array()
                .unwrap()
                .iter()
                .all(|m| m["read"] == true)
        );
        let (status, body) = call(axum::http::Method::DELETE, "/email/all").await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(body, b"true");
        assert_eq!(subjects(&get("/email").await.1), Vec::<String>::new());
    }

    #[tokio::test]
    async fn test_delete_all_mails_via_api_removes_rows_and_files() {
        let (temp_dir, db_path) = setup_test_db();
        let attachments_dir = temp_dir.path().join("attachments");
        std::fs::create_dir_all(&attachments_dir).unwrap();

        let conn = Connection::open(&db_path).unwrap();
        let mut files = Vec::new();
        for n in 0..2 {
            conn.execute(
                "INSERT INTO mails (subject, is_read) VALUES (?, 0)",
                [format!("Mail {n}")],
            )
            .unwrap();
            let mail_id = conn.last_insert_rowid();
            let file_name = format!("{mail_id}_0_a.txt");
            let file_path = attachments_dir.join(&file_name);
            std::fs::write(&file_path, b"bytes").unwrap();
            conn.execute(
                "INSERT INTO attachments (mail_id, filename, content_type, content_disposition, size_bytes, file_url)
                 VALUES (?, 'a.txt', 'text/plain', 'attachment', 5, ?)",
                rusqlite::params![mail_id, format!("/attachments/{file_name}")],
            )
            .unwrap();
            files.push(file_path);
        }
        // A file no row points to is removed too.
        let orphan = attachments_dir.join("orphan.bin");
        std::fs::write(&orphan, b"x").unwrap();
        drop(conn);

        let (sender, _) = broadcast::channel(4);
        let server = Arc::new(RestServer::with_attachments_dir(
            db_path.clone(),
            sender,
            attachments_dir.clone(),
        ));
        let response = server
            .router()
            .oneshot(
                axum::http::Request::builder()
                    .method(axum::http::Method::DELETE)
                    .uri("/api/mails")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), axum::http::StatusCode::OK);

        let conn = Connection::open(&db_path).unwrap();
        let count = |table: &str| -> i64 {
            conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
                .unwrap()
        };
        assert_eq!((count("mails"), count("attachments")), (0, 0));
        assert!(files.iter().all(|f| !f.exists()) && !orphan.exists());
    }

    /// Inserts a mail to `to` (with `raw` headers) and an attachment file when asked.
    fn insert_filtered_mail(
        conn: &Connection,
        attachments_dir: &std::path::Path,
        to: &str,
        raw: &str,
        attachment: bool,
    ) -> (i64, Option<std::path::PathBuf>) {
        conn.execute(
            "INSERT INTO mails (from_address, from_name, subject, to_address, to_name, html, text, date, to_list, raw, is_read) VALUES ('f@example.com', 'F', 's', ?1, '', '', '', '2024-01-01T00:00:00Z', ?2, ?3, 0)",
            rusqlite::params![
                to,
                serde_json::json!([{ "address": to, "name": "" }]).to_string(),
                raw.as_bytes()
            ],
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        let file = attachment.then(|| {
            let name = format!("{id}_0_a.txt");
            let path = attachments_dir.join(&name);
            std::fs::write(&path, b"bytes").unwrap();
            conn.execute(
                "INSERT INTO attachments (mail_id, filename, content_type, content_disposition, size_bytes, file_url)
                 VALUES (?, 'a.txt', 'text/plain', 'attachment', 5, ?)",
                rusqlite::params![id, format!("/attachments/{name}")],
            )
            .unwrap();
            path
        });
        (id, file)
    }

    async fn delete_uri(server: &Arc<RestServer>, uri: &str) -> (axum::http::StatusCode, String) {
        let response = Arc::clone(server)
            .router()
            .oneshot(
                axum::http::Request::builder()
                    .method(axum::http::Method::DELETE)
                    .uri(uri)
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, String::from_utf8(bytes.to_vec()).unwrap())
    }

    #[tokio::test]
    async fn test_filtered_delete_removes_only_matching_mails_and_files() {
        let (temp_dir, db_path) = setup_test_db();
        let attachments_dir = temp_dir.path().join("attachments");
        std::fs::create_dir_all(&attachments_dir).unwrap();
        let conn = Connection::open(&db_path).unwrap();
        let (_, _) = insert_filtered_mail(&conn, &attachments_dir, "a@example.com", "", false);
        let (a2, a2_file) =
            insert_filtered_mail(&conn, &attachments_dir, "a@example.com", "", true);
        let (b, b_file) = insert_filtered_mail(&conn, &attachments_dir, "b@example.com", "", true);
        drop(conn);

        let (sender, _) = broadcast::channel(8);
        let server = Arc::new(RestServer::with_attachments_dir(
            db_path.clone(),
            sender,
            attachments_dir,
        ));
        let (status, body) = delete_uri(&server, "/api/mails?to=a@example.com").await;
        assert_eq!((status, body.as_str()), (axum::http::StatusCode::OK, "2"));

        let conn = Connection::open(&db_path).unwrap();
        let ids: Vec<i64> = conn
            .prepare("SELECT id FROM mails")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(ids, vec![b]);
        let rows = |id: i64| -> i64 {
            conn.query_row(
                "SELECT COUNT(*) FROM attachments WHERE mail_id = ?",
                [id],
                |r| r.get(0),
            )
            .unwrap()
        };
        assert_eq!((rows(a2), rows(b)), (0, 1));
        assert!(!a2_file.unwrap().exists() && b_file.unwrap().exists());

        let (status, body) = delete_uri(&server, "/api/mails?to=nobody@example.com").await;
        assert_eq!((status, body.as_str()), (axum::http::StatusCode::OK, "0"));
    }

    #[tokio::test]
    async fn test_filtered_delete_matches_headers() {
        let (temp_dir, db_path) = setup_test_db();
        let attachments_dir = temp_dir.path().join("attachments");
        let conn = Connection::open(&db_path).unwrap();
        let tagged = "X-Tag: worker-1\r\nSubject: s\r\n\r\nbody";
        insert_filtered_mail(&conn, &attachments_dir, "a@example.com", tagged, false);
        let (other, _) = insert_filtered_mail(
            &conn,
            &attachments_dir,
            "a@example.com",
            "X-Tag: worker-2\r\n\r\nbody",
            false,
        );
        drop(conn);

        let (sender, _) = broadcast::channel(8);
        let server = Arc::new(RestServer::new(db_path.clone(), sender));
        let (status, body) = delete_uri(&server, "/api/mails?headers.x-tag=worker-1").await;
        assert_eq!((status, body.as_str()), (axum::http::StatusCode::OK, "1"));
        let conn = Connection::open(&db_path).unwrap();
        let left: i64 = conn
            .query_row("SELECT id FROM mails", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, other);
        drop(temp_dir);
    }

    #[tokio::test]
    async fn test_filtered_delete_without_usable_filter_is_rejected() {
        let (_temp_dir, db_path) = setup_test_db();
        let conn = Connection::open(&db_path).unwrap();
        conn.execute("INSERT INTO mails (subject, is_read) VALUES ('a', 0)", [])
            .unwrap();
        drop(conn);

        let (sender, _) = broadcast::channel(8);
        let server = Arc::new(RestServer::new(db_path.clone(), sender));
        for uri in [
            "/api/mails?skip=1",
            "/api/mails?summary=true",
            "/api/mails?",
            "/api/mails?to=",
            "/api/mails?subject=a&to=",
        ] {
            let (status, _) = delete_uri(&server, uri).await;
            assert_eq!(status, axum::http::StatusCode::BAD_REQUEST, "{uri}");
        }
        let conn = Connection::open(&db_path).unwrap();
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM mails", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }

    #[tokio::test]
    async fn test_filtered_delete_broadcasts_one_delete_event_per_mail() {
        let (temp_dir, db_path) = setup_test_db();
        let attachments_dir = temp_dir.path().join("attachments");
        let conn = Connection::open(&db_path).unwrap();
        let (a1, _) = insert_filtered_mail(&conn, &attachments_dir, "a@example.com", "", false);
        let (a2, _) = insert_filtered_mail(&conn, &attachments_dir, "a@example.com", "", false);
        insert_filtered_mail(&conn, &attachments_dir, "b@example.com", "", false);
        drop(conn);

        let (sender, mut rx) = broadcast::channel(8);
        let server = Arc::new(RestServer::with_attachments_dir(
            db_path,
            sender,
            attachments_dir,
        ));
        let (status, _) = delete_uri(&server, "/api/mails?to=a@example.com").await;
        assert_eq!(status, axum::http::StatusCode::OK);
        let mut ids = Vec::new();
        while let Ok(event) = rx.try_recv() {
            let (name, json) = event.to_sse();
            assert_eq!(name, "delete");
            let json: serde_json::Value = serde_json::from_str(&json).unwrap();
            ids.push(json["id"].as_i64().unwrap());
        }
        ids.sort();
        assert_eq!(ids, vec![a1, a2]);
        drop(temp_dir);
    }

    #[tokio::test]
    async fn test_healthz_returns_true() {
        let (_temp_dir, db_path) = setup_test_db();
        let (sender, _) = broadcast::channel(4);
        let server = Arc::new(RestServer::new(db_path, sender));
        let response = server
            .router()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/healthz")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), axum::http::StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap();
        assert_eq!(&body[..], b"true");
    }

    async fn status_with_auth(
        server: &Arc<RestServer>,
        uri: &str,
        authorization: Option<&str>,
    ) -> (axum::http::StatusCode, Option<String>) {
        let mut request = axum::http::Request::builder().uri(uri);
        if let Some(value) = authorization {
            request = request.header("authorization", value);
        }
        let response = Arc::clone(server)
            .router()
            .oneshot(request.body(axum::body::Body::empty()).unwrap())
            .await
            .unwrap();
        let challenge = response
            .headers()
            .get("www-authenticate")
            .map(|v| v.to_str().unwrap().to_string());
        (response.status(), challenge)
    }

    const WEB_ROUTES: [&str; 5] = [
        "/",
        "/api/mails",
        "/api/config",
        "/api/events",
        "/api/attachments/missing.png",
    ];

    #[tokio::test]
    async fn test_web_routes_are_open_without_credentials_configured() {
        let (_temp_dir, db_path) = setup_test_db();
        let (sender, _) = broadcast::channel(4);
        let server = Arc::new(RestServer::new(db_path, sender));
        for uri in ["/api/mails", "/api/config", "/api/events"] {
            let (status, challenge) = status_with_auth(&server, uri, None).await;
            assert_eq!(status, axum::http::StatusCode::OK, "{uri}");
            assert_eq!(challenge, None, "{uri}");
        }
    }

    #[tokio::test]
    async fn test_web_routes_require_basic_auth_when_configured() {
        let (_temp_dir, db_path) = setup_test_db();
        let (sender, _) = broadcast::channel(4);
        let server = Arc::new(RestServer::new(db_path, sender).with_web_auth(
            "alice",
            "secret",
            web_auth::AuthMode::Basic,
        ));
        // base64 of "alice:wrong" and "bob:secret"
        for header in [
            None,
            Some("Basic YWxpY2U6d3Jvbmc="),
            Some("Basic Ym9iOnNlY3JldA=="),
            Some("Bearer x"),
        ] {
            for uri in WEB_ROUTES {
                let (status, challenge) = status_with_auth(&server, uri, header).await;
                assert_eq!(
                    status,
                    axum::http::StatusCode::UNAUTHORIZED,
                    "{uri} {header:?}"
                );
                assert!(challenge.is_some_and(|c| c.starts_with("Basic")), "{uri}");
            }
        }
    }

    #[tokio::test]
    async fn test_web_routes_accept_the_right_credentials() {
        let (_temp_dir, db_path) = setup_test_db();
        let (sender, _) = broadcast::channel(4);
        let server = Arc::new(RestServer::new(db_path, sender).with_web_auth(
            "alice",
            "secret",
            web_auth::AuthMode::Basic,
        ));
        // base64 of "alice:secret"
        let ok = Some("Basic YWxpY2U6c2VjcmV0");
        for uri in ["/api/mails", "/api/config", "/api/events"] {
            let (status, _) = status_with_auth(&server, uri, ok).await;
            assert_eq!(status, axum::http::StatusCode::OK, "{uri}");
        }
        // UI and attachments pass the guard: whatever they answer, it is not 401
        for uri in ["/", "/api/attachments/missing.png"] {
            let (status, _) = status_with_auth(&server, uri, ok).await;
            assert_ne!(status, axum::http::StatusCode::UNAUTHORIZED, "{uri}");
        }
    }

    #[tokio::test]
    async fn test_healthz_stays_open_with_web_auth() {
        let (_temp_dir, db_path) = setup_test_db();
        let (sender, _) = broadcast::channel(4);
        let server = Arc::new(RestServer::new(db_path, sender).with_web_auth(
            "alice",
            "secret",
            web_auth::AuthMode::Basic,
        ));
        let (status, _) = status_with_auth(&server, "/healthz", None).await;
        assert_eq!(status, axum::http::StatusCode::OK);
    }

    /// Sends `method uri` with `headers` and `body`, returns the response.
    async fn send(
        server: &Arc<RestServer>,
        method: &str,
        uri: &str,
        headers: &[(&str, &str)],
        body: &str,
    ) -> axum::response::Response {
        let mut request = axum::http::Request::builder().method(method).uri(uri);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        Arc::clone(server)
            .router()
            .oneshot(
                request
                    .body(axum::body::Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap()
    }

    fn session_server(db_path: String, base: &str) -> Arc<RestServer> {
        let (sender, _) = broadcast::channel(4);
        Arc::new(
            RestServer::new(db_path, sender)
                .with_base_pathname(base)
                .with_web_auth("alice", "secret", web_auth::AuthMode::Session),
        )
    }

    /// Logs in and returns the `Set-Cookie` header.
    async fn login(server: &Arc<RestServer>, prefix: &str, body: &str) -> (u16, Option<String>) {
        let response = send(
            server,
            "POST",
            &format!("{prefix}/api/login"),
            &[("content-type", "application/json")],
            body,
        )
        .await;
        let cookie = response
            .headers()
            .get("set-cookie")
            .map(|v| v.to_str().unwrap().to_string());
        (response.status().as_u16(), cookie)
    }

    #[tokio::test]
    async fn test_session_mode_keeps_the_ui_open_and_guards_mail_data() {
        let (_temp_dir, db_path) = setup_test_db();
        let server = session_server(db_path, "");
        for uri in ["/", "/mail/3", "/api/auth", "/healthz"] {
            let (status, _) = status_with_auth(&server, uri, None).await;
            assert_eq!(status, axum::http::StatusCode::OK, "{uri}");
        }
        for uri in ["/api/unknown", "/assets/missing.js"] {
            let (status, _) = status_with_auth(&server, uri, None).await;
            assert_eq!(status, axum::http::StatusCode::NOT_FOUND, "{uri}");
        }
        for uri in [
            "/api/mails",
            "/api/config",
            "/api/events",
            "/api/attachments/missing.png",
            "/email",
            "/reloadMailsFromDirectory",
        ] {
            // Scripts get the Basic challenge; the browser's own requests don't, so no dialog.
            let (status, challenge) = status_with_auth(&server, uri, None).await;
            assert_eq!(status, axum::http::StatusCode::UNAUTHORIZED, "{uri}");
            assert!(challenge.is_some_and(|c| c.starts_with("Basic")), "{uri}");
            let response = send(&server, "GET", uri, &[("sec-fetch-mode", "cors")], "").await;
            assert_eq!(response.status(), axum::http::StatusCode::UNAUTHORIZED);
            assert!(
                !response.headers().contains_key("www-authenticate"),
                "{uri}"
            );
        }
        // Basic still works for the API
        let (status, _) =
            status_with_auth(&server, "/api/mails", Some("Basic YWxpY2U6c2VjcmV0")).await;
        assert_eq!(status, axum::http::StatusCode::OK);
    }

    #[tokio::test]
    async fn test_session_login_sets_a_cookie_that_grants_access() {
        let (_temp_dir, db_path) = setup_test_db();
        let server = session_server(db_path, "");
        for wrong in [
            r#"{"user":"alice","pass":"wrong"}"#,
            r#"{"user":"bob","pass":"secret"}"#,
        ] {
            let (status, cookie) = login(&server, "", wrong).await;
            assert_eq!(status, 401, "{wrong}");
            assert_eq!(cookie, None);
        }
        let (status, cookie) = login(&server, "", r#"{"user":"alice","pass":"secret"}"#).await;
        assert_eq!(status, 204);
        let cookie = cookie.unwrap();
        assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict"));
        assert!(cookie.contains("Path=/;") && !cookie.contains("Secure"));
        let pair = cookie.split(';').next().unwrap();
        for uri in ["/api/mails", "/api/events", "/api/config"] {
            let response = send(&server, "GET", uri, &[("cookie", pair)], "").await;
            assert_eq!(response.status(), axum::http::StatusCode::OK, "{uri}");
        }
        let auth = send(&server, "GET", "/api/auth", &[("cookie", pair)], "").await;
        let body = axum::body::to_bytes(auth.into_body(), 1024).await.unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&body).unwrap(),
            serde_json::json!({ "mode": "session", "authenticated": true })
        );
        let tampered = format!("{pair}x");
        let response = send(&server, "GET", "/api/mails", &[("cookie", &tampered)], "").await;
        assert_eq!(response.status(), axum::http::StatusCode::UNAUTHORIZED);

        let response = send(&server, "POST", "/api/logout", &[], "").await;
        assert_eq!(response.status(), axum::http::StatusCode::NO_CONTENT);
        let cleared = response
            .headers()
            .get("set-cookie")
            .unwrap()
            .to_str()
            .unwrap();
        assert!(cleared.starts_with("msd_session=;") && cleared.contains("Max-Age=0"));
    }

    #[tokio::test]
    async fn test_session_cookie_is_scoped_to_the_base_pathname() {
        let (_temp_dir, db_path) = setup_test_db();
        let server = session_server(db_path, "/mail");
        let (status, cookie) = login(&server, "/mail", r#"{"user":"alice","pass":"secret"}"#).await;
        assert_eq!(status, 204);
        assert!(cookie.unwrap().contains("Path=/mail/;"));
    }

    #[tokio::test]
    async fn test_basic_mode_ignores_session_cookies_and_has_no_login() {
        let (_temp_dir, db_path) = setup_test_db();
        let (sender, _) = broadcast::channel(4);
        let server = Arc::new(RestServer::new(db_path, sender).with_web_auth(
            "alice",
            "secret",
            web_auth::AuthMode::Basic,
        ));
        let (status, _) = login(&server, "", r#"{"user":"alice","pass":"secret"}"#).await;
        assert_eq!(status, 401, "the login route sits behind Basic");
        let response = send(
            &server,
            "GET",
            "/api/mails",
            &[("sec-fetch-mode", "cors")],
            "",
        )
        .await;
        assert!(response.headers().contains_key("www-authenticate"));
    }

    #[tokio::test]
    async fn test_auth_status_without_credentials_configured() {
        let (_temp_dir, db_path) = setup_test_db();
        let (sender, _) = broadcast::channel(4);
        let server = Arc::new(RestServer::new(db_path, sender));
        let response = send(&server, "GET", "/api/auth", &[], "").await;
        let body = axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&body).unwrap(),
            serde_json::json!({ "mode": null, "authenticated": true })
        );
        let (status, _) = login(&server, "", r#"{"user":"a","pass":"b"}"#).await;
        assert_ne!(status, 204, "no login without credentials configured");
    }

    #[tokio::test]
    async fn test_base_pathname_serves_everything_under_the_prefix() {
        let (_temp_dir, db_path) = setup_test_db();
        let (sender, _) = broadcast::channel(4);
        let server = Arc::new(RestServer::new(db_path, sender).with_base_pathname("/mail"));
        for uri in [
            "/mail/",
            "/mail/api/mails",
            "/mail/api/config",
            "/mail/api/events",
            "/mail/email",
            "/mail/healthz",
        ] {
            let (status, _) = status_with_auth(&server, uri, None).await;
            assert_eq!(status, axum::http::StatusCode::OK, "{uri}");
        }
        for uri in ["/api/mails", "/api/config", "/email", "/healthz", "/"] {
            let (status, _) = status_with_auth(&server, uri, None).await;
            assert_eq!(status, axum::http::StatusCode::NOT_FOUND, "{uri}");
        }
    }

    #[tokio::test]
    async fn test_client_routes_get_200_and_missing_files_404() {
        let (_temp_dir, db_path) = setup_test_db();
        let (sender, _) = broadcast::channel(4);
        let server = Arc::new(RestServer::new(db_path, sender));
        for uri in ["/mail/3", "/mail/3/", "/anything"] {
            let (status, _) = status_with_auth(&server, uri, None).await;
            assert_eq!(status, axum::http::StatusCode::OK, "{uri}");
        }
        for uri in ["/assets/missing.js", "/favicon.ico", "/api/unknown", "/api"] {
            let (status, _) = status_with_auth(&server, uri, None).await;
            assert_eq!(status, axum::http::StatusCode::NOT_FOUND, "{uri}");
        }

        // Under BASE_PATHNAME the same rules apply after the prefix.
        let (_prefixed_dir, db_path) = setup_test_db();
        let (sender, _) = broadcast::channel(4);
        let prefixed = Arc::new(RestServer::new(db_path, sender).with_base_pathname("/inbox"));
        let (status, _) = status_with_auth(&prefixed, "/inbox/mail/3", None).await;
        assert_eq!(status, axum::http::StatusCode::OK);
        let (status, _) = status_with_auth(&prefixed, "/inbox/api/unknown", None).await;
        assert_eq!(status, axum::http::StatusCode::NOT_FOUND);
    }

    #[test]
    fn test_base_href_follows_the_base_pathname() {
        let index = r#"<head><base href="/" /><link href="./a.css"></head>"#;
        assert_eq!(
            rest_server::with_base_href(index, "/mail"),
            r#"<head><base href="/mail/" /><link href="./a.css"></head>"#
        );
        assert_eq!(rest_server::with_base_href(index, ""), index);
    }

    #[test]
    fn test_attachment_urls_follow_the_base_pathname_even_unquoted() {
        let (_temp_dir, db_path) = setup_test_db();
        let (sender, _) = broadcast::channel(4);
        let html = r#"<img src=/api/attachments/1_0_a.png><img src="/api/attachments/1_1_b.png">"#;
        let root = RestServer::new(db_path.clone(), sender.clone()).with_base_pathname("");
        assert_eq!(root.with_base_pathname_urls(html.to_string()), html);
        let server = RestServer::new(db_path, sender).with_base_pathname("/mail");
        let out = server.with_base_pathname_urls(html.to_string());
        assert_eq!(out, html.replace("/api/", "/mail/api/"));
    }

    #[test]
    fn test_base_pathname_is_normalized() {
        for (raw, expected) in [("", ""), ("/", ""), ("mail", "/mail"), (" /a/b/ ", "/a/b")] {
            assert_eq!(
                rest_server::normalize_base_pathname(raw),
                expected,
                "{raw:?}"
            );
        }
    }

    #[tokio::test]
    async fn test_config_reports_version_and_ports() {
        let (_temp_dir, db_path) = setup_test_db();
        let (sender, _) = broadcast::channel(4);
        let server = Arc::new(RestServer::new(db_path, sender));
        let response = server
            .router()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/config")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), axum::http::StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), 4096)
            .await
            .unwrap();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["version"], env!("CARGO_PKG_VERSION"));
        assert!(json["smtpPort"].is_string());
        assert!(json["apiPort"].is_string());
        assert!(json["options"]["staticDir"].is_string());
        assert_eq!(json["options"]["relay"], false);
        assert_eq!(json["options"]["autoRelay"], false);
        assert!(json["options"]["smtpTls"].is_boolean());
        assert!(json["options"]["smtpAuth"].is_boolean());
    }

    /// Serves one canned response on a free port and returns the port.
    fn serve_once(response: &'static str) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port().to_string();
        std::thread::spawn(move || {
            use std::io::{Read, Write};
            let (mut stream, _) = listener.accept().unwrap();
            let mut buf = [0u8; 1024];
            let _ = stream.read(&mut buf);
            let _ = stream.write_all(response.as_bytes());
        });
        port
    }

    #[test]
    fn test_healthcheck_succeeds_on_200() {
        let port = serve_once("HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\ntrue");
        assert!(healthcheck("127.0.0.1", &port, false, ""));
    }

    #[test]
    fn test_healthcheck_follows_the_listening_host() {
        let listener = std::net::TcpListener::bind("[::1]:0").unwrap();
        let port = listener.local_addr().unwrap().port().to_string();
        std::thread::spawn(move || {
            use std::io::{Read, Write};
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.read(&mut [0; 512]);
            stream.write_all(b"HTTP/1.1 200 OK\r\n\r\n").unwrap();
        });
        assert!(healthcheck(&listen::probe_host("::1"), &port, false, ""));
    }

    #[test]
    fn test_healthcheck_fails_on_non_200() {
        let port = serve_once("HTTP/1.1 500 Internal Server Error\r\n\r\n");
        assert!(!healthcheck("127.0.0.1", &port, false, ""));
    }

    #[test]
    fn test_healthcheck_fails_when_nothing_listens() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port().to_string();
        drop(listener);
        assert!(!healthcheck("127.0.0.1", &port, false, ""));
    }

    #[test]
    fn test_mark_mail_as_read() {
        let (_temp_dir, db_path) = setup_test_db();
        let conn = Connection::open(&db_path).unwrap();

        conn.execute(
            "INSERT INTO mails (from_address, from_name, to_address, to_name, subject, html, text, date, is_read) 
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            [
                "test@example.com",
                "Test",
                "recipient@example.com",
                "Recipient",
                "Subject",
                "<html>Test</html>",
                "Test",
                "2024-01-01T00:00:00Z",
                "0",
            ],
        )
        .unwrap();

        let mail_id = conn.last_insert_rowid();

        let is_read: i64 = conn
            .query_row("SELECT is_read FROM mails WHERE id = ?", [mail_id], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(is_read, 0);

        conn.execute("UPDATE mails SET is_read = 1 WHERE id = ?", [mail_id])
            .unwrap();

        let is_read: i64 = conn
            .query_row("SELECT is_read FROM mails WHERE id = ?", [mail_id], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(is_read, 1);
    }

    #[test]
    fn test_list_mails_ordered_by_date() {
        let (_temp_dir, db_path) = setup_test_db();
        let conn = Connection::open(&db_path).unwrap();

        conn.execute(
            "INSERT INTO mails (from_address, from_name, to_address, to_name, subject, html, text, date, is_read) 
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            [
                "test1@example.com",
                "Test 1",
                "recipient@example.com",
                "Recipient",
                "Subject 1",
                "<html>Test 1</html>",
                "Text 1",
                "2024-01-01T00:00:00Z",
                "0",
            ],
        )
        .unwrap();

        conn.execute(
            "INSERT INTO mails (from_address, from_name, to_address, to_name, subject, html, text, date, is_read) 
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            [
                "test2@example.com",
                "Test 2",
                "recipient@example.com",
                "Recipient",
                "Subject 2",
                "<html>Test 2</html>",
                "Text 2",
                "2024-01-02T00:00:00Z",
                "0",
            ],
        )
        .unwrap();

        let mut stmt = conn
            .prepare("SELECT id, subject FROM mails ORDER BY date DESC")
            .unwrap();
        let mails: Vec<(i64, String)> = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();

        assert_eq!(mails.len(), 2);
        assert_eq!(mails[0].1, "Subject 2");
        assert_eq!(mails[1].1, "Subject 1");
    }

    #[tokio::test]
    async fn test_deleting_mails_broadcasts_delete_events() {
        let (temp_dir, db_path) = setup_test_db();
        let conn = Connection::open(&db_path).unwrap();
        conn.execute("INSERT INTO mails (subject, is_read) VALUES ('a', 0)", [])
            .unwrap();
        let mail_id = conn.last_insert_rowid();
        drop(conn);

        let (sender, mut rx) = broadcast::channel(4);
        let server = Arc::new(RestServer::with_attachments_dir(
            db_path,
            sender,
            temp_dir.path().join("attachments"),
        ));
        for (uri, expected) in [
            (
                format!("/api/mails/{mail_id}"),
                ("delete", serde_json::json!({ "id": mail_id })),
            ),
            (
                "/api/mails".to_string(),
                ("delete", serde_json::json!({ "id": "all" })),
            ),
        ] {
            let response = Arc::clone(&server)
                .router()
                .oneshot(
                    axum::http::Request::builder()
                        .method(axum::http::Method::DELETE)
                        .uri(uri)
                        .body(axum::body::Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), axum::http::StatusCode::OK);
            let (name, json) = rx.try_recv().unwrap().to_sse();
            assert_eq!(
                (
                    name,
                    serde_json::from_str::<serde_json::Value>(&json).unwrap()
                ),
                expected
            );
        }
    }

    async fn get_headers(
        db_path: &str,
        mail_id: i64,
    ) -> (axum::http::StatusCode, serde_json::Value) {
        let (sender, _) = broadcast::channel(4);
        let server = Arc::new(RestServer::new(db_path.to_string(), sender));
        let response = server
            .router()
            .oneshot(
                axum::http::Request::builder()
                    .uri(format!("/api/mails/{mail_id}/headers"))
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        (status, serde_json::from_slice(&bytes).unwrap_or_default())
    }

    #[tokio::test]
    async fn test_checks_api_reports_the_checks_of_the_raw_message() {
        let (_temp_dir, db_path) = setup_test_db();
        let conn = Connection::open(&db_path).unwrap();
        let raw: &[u8] = b"From: a@example.com\r\nTo: b@example.com\r\nSubject: Hi\r\nContent-Type: text/html\r\n\r\n<html lang=\"en\"><a href=\"http://localhost:3000\">x</a></html>\r\n";
        conn.execute(
            "INSERT INTO mails (from_address, from_name, to_address, to_name, subject, html, text, date, is_read, raw) VALUES ('a','a','b','b','s','','','2024-01-01T00:00:00Z',0,?)",
            [raw],
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        drop(conn);

        let (sender, _) = broadcast::channel(4);
        let server = Arc::new(RestServer::new(db_path.clone(), sender));
        let get = |id: i64| {
            let server = Arc::clone(&server);
            async move {
                let response = server
                    .router()
                    .oneshot(
                        axum::http::Request::builder()
                            .uri(format!("/api/mails/{id}/checks"))
                            .body(axum::body::Body::empty())
                            .unwrap(),
                    )
                    .await
                    .unwrap();
                let status = response.status();
                let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
                    .await
                    .unwrap();
                (
                    status,
                    serde_json::from_slice::<serde_json::Value>(&bytes).unwrap_or_default(),
                )
            }
        };
        let (status, body) = get(id).await;
        assert_eq!(status, axum::http::StatusCode::OK);
        let ids: Vec<&str> = body
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["id"].as_str().unwrap())
            .collect();
        assert_eq!(
            ids,
            [
                "local-link",
                "no-text-part",
                "message-id-missing",
                "date-missing",
                "list-unsubscribe"
            ]
        );
        assert_eq!(body[0]["niveau"], "error");
        assert_eq!(body[0]["détail"], "http://localhost:3000");
        assert_eq!(get(id + 1).await.0, axum::http::StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn test_headers_api_returns_every_header_of_the_raw_message() {
        let (_temp_dir, db_path) = setup_test_db();
        let conn = Connection::open(&db_path).unwrap();
        let raw: &[u8] = b"Received: from a.example.com\r\nReceived: from b.example.com\r\nSubject: A very long\r\n subject\r\n\tfolded twice\r\nX-Custom:  value \r\n\r\nSubject: not a header\r\n";
        conn.execute(
            "INSERT INTO mails (from_address, from_name, to_address, to_name, subject, html, text, date, is_read, raw) VALUES ('a','a','b','b','s','','','2024-01-01T00:00:00Z',0,?)",
            [raw],
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        drop(conn);

        let (status, body) = get_headers(&db_path, id).await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(
            body,
            serde_json::json!([
                {"key": "Received", "value": "from a.example.com"},
                {"key": "Received", "value": "from b.example.com"},
                {"key": "Subject", "value": "A very long subject folded twice"},
                {"key": "X-Custom", "value": "value"},
            ])
        );
    }

    #[tokio::test]
    async fn test_headers_api_returns_an_empty_list_for_a_mail_without_raw() {
        let (_temp_dir, db_path) = setup_test_db();
        let conn = Connection::open(&db_path).unwrap();
        conn.execute(
            "INSERT INTO mails (from_address, from_name, to_address, to_name, subject, html, text, date, is_read) VALUES ('a','a','b','b','s','','','2024-01-01T00:00:00Z',0)",
            [],
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        drop(conn);

        let (status, body) = get_headers(&db_path, id).await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(body, serde_json::json!([]));

        let (status, _) = get_headers(&db_path, id + 100).await;
        assert_eq!(status, axum::http::StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn test_html_cid_references_point_to_the_attachments() {
        let (temp_dir, db_path) = setup_test_db();
        std::fs::create_dir_all("./attachments").unwrap();
        let (sender, _) = broadcast::channel(4);
        let mut handler = mail_handler::MailinHandler::new(db_path.clone(), sender.clone());
        let raw = "From: a@example.com\r\nTo: b@example.com\r\nSubject: cid\r\n\
MIME-Version: 1.0\r\nContent-Type: multipart/related; boundary=\"b\"\r\n\r\n\
--b\r\nContent-Type: text/html\r\n\r\n<img src=\"cid:logo@acme\"><img src=\"cid:unknown\">\r\n\
--b\r\nContent-Type: image/png; name=\"logo.png\"\r\nContent-Disposition: inline; filename=\"logo.png\"\r\n\
Content-ID: <logo@acme>\r\nContent-Transfer-Encoding: base64\r\n\r\niVBORw0KGgo=\r\n--b--\r\n";
        handler.data_start("example.com", "a@example.com", false, &[]);
        handler.data(raw.as_bytes()).unwrap();
        assert_eq!(handler.data_end().code, 250);

        let server = Arc::new(RestServer::with_attachments_dir(
            db_path,
            sender,
            temp_dir.path().join("attachments"),
        ));
        let response = server
            .router()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/api/mails/1")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let mail: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let file_url = mail["attachments"][0]["file_url"].as_str().unwrap();
        assert_eq!(mail["attachments"][0]["content_id"], "logo@acme");
        let html = mail["html"].as_str().unwrap();
        assert!(html.contains(&format!("src=\"/api{file_url}\"")), "{html}");
        assert!(html.contains("cid:unknown"), "{html}");
    }

    #[tokio::test]
    async fn test_mail_lists_give_each_mail_its_own_attachments() {
        let (temp_dir, db_path) = setup_test_db();
        std::fs::create_dir_all("./attachments").unwrap();
        let (sender, _) = broadcast::channel(4);
        let mut handler = mail_handler::MailinHandler::new(db_path.clone(), sender.clone());
        // Both mails use the same Content-ID, so a mix-up would point one at the other's file
        for name in ["first", "", "third"] {
            let raw = if name.is_empty() {
                "From: a@example.com\r\nTo: b@example.com\r\nSubject: none\r\n\r\nHello\r\n"
                    .to_string()
            } else {
                format!(
                    "From: a@example.com\r\nTo: b@example.com\r\nSubject: {name}\r\n\
MIME-Version: 1.0\r\nContent-Type: multipart/related; boundary=\"b\"\r\n\r\n\
--b\r\nContent-Type: text/html\r\n\r\n<img src=\"cid:logo@acme\">\r\n\
--b\r\nContent-Type: image/png; name=\"{name}.png\"\r\nContent-Disposition: inline; filename=\"{name}.png\"\r\n\
Content-ID: <logo@acme>\r\nContent-Transfer-Encoding: base64\r\n\r\niVBORw0KGgo=\r\n--b--\r\n"
                )
            };
            handler.data_start("example.com", "a@example.com", false, &[]);
            handler.data(raw.as_bytes()).unwrap();
            assert_eq!(handler.data_end().code, 250);
        }

        let server = Arc::new(RestServer::with_attachments_dir(
            db_path,
            sender,
            temp_dir.path().join("attachments"),
        ));
        let get = |uri: &'static str| {
            let server = Arc::clone(&server);
            async move {
                let response = server
                    .router()
                    .oneshot(
                        axum::http::Request::builder()
                            .uri(uri)
                            .body(axum::body::Body::empty())
                            .unwrap(),
                    )
                    .await
                    .unwrap();
                let body = axum::body::to_bytes(response.into_body(), usize::MAX)
                    .await
                    .unwrap();
                serde_json::from_slice::<serde_json::Value>(&body).unwrap()
            }
        };

        let filenames = |mail: &serde_json::Value| -> Vec<String> {
            mail["attachments"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| a["filename"].as_str().unwrap().to_string())
                .collect()
        };
        let list = get("/api/mails").await;
        let by_subject: std::collections::HashMap<_, _> = list
            .as_array()
            .unwrap()
            .iter()
            .map(|m| (m["subject"].as_str().unwrap().to_string(), m.clone()))
            .collect();
        assert_eq!(filenames(&by_subject["first"]), ["first.png"]);
        assert!(filenames(&by_subject["none"]).is_empty());
        assert_eq!(filenames(&by_subject["third"]), ["third.png"]);

        for mail in get("/email").await.as_array().unwrap() {
            let subject = mail["subject"].as_str().unwrap();
            if subject == "none" {
                continue;
            }
            let file_url = by_subject[subject]["attachments"][0]["file_url"]
                .as_str()
                .unwrap();
            let html = mail["html"].as_str().unwrap();
            assert!(html.contains(&format!("src=\"/api{file_url}\"")), "{html}");
        }
    }

    #[tokio::test]
    async fn test_mail_lists_point_inline_images_under_the_base_pathname() {
        let (temp_dir, db_path) = setup_test_db();
        std::fs::create_dir_all("./attachments").unwrap();
        let (sender, _) = broadcast::channel(4);
        let mut handler = mail_handler::MailinHandler::new(db_path.clone(), sender.clone());
        let raw = "From: a@example.com\r\nTo: b@example.com\r\nSubject: cid\r\n\
MIME-Version: 1.0\r\nContent-Type: multipart/related; boundary=\"b\"\r\n\r\n\
--b\r\nContent-Type: text/html\r\n\r\n<img src=cid:logo@acme>\r\n\
--b\r\nContent-Type: image/png; name=\"logo.png\"\r\nContent-Disposition: inline; filename=\"logo.png\"\r\n\
Content-ID: <logo@acme>\r\nContent-Transfer-Encoding: base64\r\n\r\niVBORw0KGgo=\r\n--b--\r\n";
        handler.data_start("example.com", "a@example.com", false, &[]);
        handler.data(raw.as_bytes()).unwrap();
        assert_eq!(handler.data_end().code, 250);

        let server = Arc::new(
            RestServer::with_attachments_dir(db_path, sender, temp_dir.path().join("attachments"))
                .with_base_pathname("/mail"),
        );
        for uri in ["/mail/api/mails/1", "/mail/email", "/mail/email/1/html"] {
            let response = Arc::clone(&server)
                .router()
                .oneshot(
                    axum::http::Request::builder()
                        .uri(uri)
                        .body(axum::body::Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), axum::http::StatusCode::OK, "{uri}");
            let body = axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap();
            let body = String::from_utf8(body.to_vec()).unwrap();
            assert!(body.contains("src=/mail/api/attachments/"), "{uri}: {body}");
        }
    }

    const SAMPLE_EML: &str =
        "From: a@example.com\r\nTo: b@example.com\r\nSubject: fixture\r\n\r\nHello\r\n";

    #[test]
    fn test_data_dir_holds_database_and_attachments() {
        let temp_dir = TempDir::new().unwrap();
        let data_dir = temp_dir.path().join("data");
        let (db_path, attachments_dir) = prepare_data_dir(&data_dir);
        assert_eq!(db_path, data_dir.join("mails.db").to_str().unwrap());
        assert!(data_dir.join("mails.db").is_file());
        assert_eq!(attachments_dir, data_dir.join("attachments"));
        assert!(attachments_dir.is_dir());
    }

    async fn reload(server: &Arc<RestServer>) -> serde_json::Value {
        let response = Arc::clone(server)
            .router()
            .oneshot(
                axum::http::Request::builder()
                    .uri("/reloadMailsFromDirectory")
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        serde_json::from_slice(&body).unwrap()
    }

    fn mail_count(db_path: &str) -> i64 {
        Connection::open(db_path)
            .unwrap()
            .query_row("SELECT COUNT(*) FROM mails", [], |r| r.get(0))
            .unwrap()
    }

    #[tokio::test]
    async fn test_eml_files_are_imported_once() {
        let temp_dir = TempDir::new().unwrap();
        let data_dir = temp_dir.path();
        let (db_path, attachments_dir) = prepare_data_dir(data_dir);
        std::fs::create_dir_all(data_dir.join("eml")).unwrap();
        std::fs::write(data_dir.join("eml/one.eml"), SAMPLE_EML).unwrap();
        std::fs::write(data_dir.join("eml/notes.txt"), "not a mail").unwrap();
        let (sender, _) = broadcast::channel(4);
        let mut handler = mail_handler::MailinHandler::new(db_path.clone(), sender.clone())
            .with_attachments_dir(attachments_dir);

        // Startup import, then a second startup
        assert_eq!(
            eml_import::import_dir(&data_dir.join("eml"), &db_path, &mut handler),
            1
        );
        assert_eq!(mail_count(&db_path), 1);
        assert_eq!(
            eml_import::import_dir(&data_dir.join("eml"), &db_path, &mut handler),
            0
        );
        assert_eq!(mail_count(&db_path), 1);

        // The route picks up a new file and ignores the known one
        let server = Arc::new(RestServer::new(db_path.clone(), sender).with_data_dir(data_dir));
        assert_eq!(reload(&server).await["imported"], 0);
        std::fs::write(
            data_dir.join("eml/two.eml"),
            SAMPLE_EML.replace("fixture", "second"),
        )
        .unwrap();
        assert_eq!(reload(&server).await["imported"], 1);
        assert_eq!(reload(&server).await["imported"], 0);
        assert_eq!(mail_count(&db_path), 2);
    }

    #[test]
    fn test_eml_import_messages_follow_the_log_level() {
        let temp_dir = TempDir::new().unwrap();
        let data_dir = temp_dir.path();
        let (db_path, attachments_dir) = prepare_data_dir(data_dir);
        std::fs::create_dir_all(data_dir.join("eml")).unwrap();
        std::fs::write(data_dir.join("eml/empty.eml"), "").unwrap();
        let (sender, _) = broadcast::channel(4);
        let import = |level, name: &str| {
            std::fs::write(
                data_dir.join("eml").join(name),
                SAMPLE_EML.replace("fixture", name),
            )
            .unwrap();
            let (logger, lines) = log::Logger::capturing(level, false);
            let mut handler = mail_handler::MailinHandler::new(db_path.clone(), sender.clone())
                .with_attachments_dir(attachments_dir.clone())
                .with_logger(logger);
            eml_import::import_dir(&data_dir.join("eml"), &db_path, &mut handler);
            lines.lock().unwrap().clone()
        };

        assert!(import(log::Level::Silent, "one.eml").is_empty());
        let lines = import(log::Level::Normal, "two.eml");
        assert!(lines.iter().any(|l| l.starts_with("Could not import ")));
        assert!(
            lines
                .iter()
                .any(|l| l.starts_with("Imported 1 .eml file(s) from "))
        );
    }

    #[test]
    fn test_concurrent_imports_do_not_duplicate() {
        let temp_dir = TempDir::new().unwrap();
        let data_dir = temp_dir.path();
        let (db_path, attachments_dir) = prepare_data_dir(data_dir);
        std::fs::create_dir_all(data_dir.join("eml")).unwrap();
        for i in 0..30 {
            std::fs::write(
                data_dir.join(format!("eml/{i}.eml")),
                SAMPLE_EML.replace("fixture", &format!("mail {i}")),
            )
            .unwrap();
        }
        let (sender, _) = broadcast::channel(4);
        let threads: Vec<_> = (0..3)
            .map(|_| {
                let (db_path, dir, sender) =
                    (db_path.clone(), attachments_dir.clone(), sender.clone());
                let eml = data_dir.join("eml");
                std::thread::spawn(move || {
                    let mut handler = mail_handler::MailinHandler::new(db_path.clone(), sender)
                        .with_attachments_dir(dir);
                    eml_import::import_dir(&eml, &db_path, &mut handler)
                })
            })
            .collect();
        let total: usize = threads.into_iter().map(|t| t.join().unwrap()).sum();
        assert_eq!(total, 30);
        assert_eq!(mail_count(&db_path), 30);
    }

    /// Fake SMTP server for one message: returns its port and a handle yielding the
    /// `MAIL FROM`/`RCPT TO` lines and the DATA payload.
    async fn fake_smtp() -> (u16, tokio::task::JoinHandle<(Vec<String>, String)>) {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let handle = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let (read, mut write) = stream.into_split();
            let mut read = BufReader::new(read);
            write.write_all(b"220 fake ESMTP\r\n").await.unwrap();
            let (mut envelope, mut data, mut in_data) = (Vec::new(), String::new(), false);
            let mut line = String::new();
            loop {
                line.clear();
                if read.read_line(&mut line).await.unwrap() == 0 {
                    break;
                }
                if in_data {
                    if line == ".\r\n" {
                        in_data = false;
                        write.write_all(b"250 queued\r\n").await.unwrap();
                    } else {
                        data.push_str(&line);
                    }
                    continue;
                }
                let upper = line.to_uppercase();
                if upper.starts_with("EHLO") {
                    write.write_all(b"250 fake\r\n").await.unwrap();
                } else if upper.starts_with("DATA") {
                    in_data = true;
                    write.write_all(b"354 go\r\n").await.unwrap();
                } else if upper.starts_with("QUIT") {
                    write.write_all(b"221 bye\r\n").await.unwrap();
                    break;
                } else {
                    if upper.starts_with("MAIL FROM") || upper.starts_with("RCPT TO") {
                        envelope.push(line.trim().to_string());
                    }
                    write.write_all(b"250 ok\r\n").await.unwrap();
                }
            }
            (envelope, data)
        });
        (port, handle)
    }

    async fn post_relay(server: Arc<RestServer>, uri: String) -> axum::http::StatusCode {
        server
            .router()
            .oneshot(
                axum::http::Request::builder()
                    .method("POST")
                    .uri(uri)
                    .body(axum::body::Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap()
            .status()
    }

    fn relay_fixture() -> (TempDir, String, i64) {
        let (temp_dir, db_path) = setup_test_db();
        let raw: &[u8] = b"From: a@example.com\r\nTo: b@example.com\r\nSubject: Hi\r\n\r\nBody\r\n";
        let conn = Connection::open(&db_path).unwrap();
        conn.execute(
            "INSERT INTO mails (from_address, from_name, to_address, to_name, subject, html, text, date, is_read, raw, to_list, cc_list)
             VALUES ('a@example.com', 'A', 'b@example.com', 'B', 'Hi', '', 'Body', '2024-01-01T00:00:00Z', 0, ?,
             '[{\"address\":\"b@example.com\",\"name\":\"B\"}]', '[{\"address\":\"c@example.com\",\"name\":\"C\"}]')",
            [raw],
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        (temp_dir, db_path, id)
    }

    fn outgoing(port: u16) -> crate::relay::OutgoingConfig {
        crate::relay::OutgoingConfig {
            host: "127.0.0.1".to_string(),
            port,
            user: None,
            pass: None,
            secure: false,
        }
    }

    #[tokio::test]
    async fn test_relay_sends_raw_message_to_original_recipients() {
        let (temp_dir, db_path, id) = relay_fixture();
        let (port, smtp) = fake_smtp().await;
        let (sender, _) = broadcast::channel(4);
        let server = Arc::new(
            RestServer::with_attachments_dir(db_path, sender, temp_dir.path().join("a"))
                .with_outgoing(outgoing(port)),
        );
        let status = post_relay(server, format!("/api/mails/{id}/relay")).await;
        assert_eq!(status, axum::http::StatusCode::OK);
        let (envelope, data) = smtp.await.unwrap();
        assert_eq!(envelope[0], "MAIL FROM:<a@example.com>");
        assert_eq!(
            envelope[1..],
            ["RCPT TO:<b@example.com>", "RCPT TO:<c@example.com>"]
        );
        assert!(data.contains("Subject: Hi\r\n"), "{data}");
        assert!(data.ends_with("Body\r\n"), "{data}");
    }

    #[tokio::test]
    async fn test_relay_to_sends_only_to_the_given_address() {
        let (temp_dir, db_path, id) = relay_fixture();
        let (port, smtp) = fake_smtp().await;
        let (sender, _) = broadcast::channel(4);
        let server = Arc::new(
            RestServer::with_attachments_dir(db_path, sender, temp_dir.path().join("a"))
                .with_outgoing(outgoing(port)),
        );
        let status = post_relay(server, format!("/api/mails/{id}/relay/z@example.com")).await;
        assert_eq!(status, axum::http::StatusCode::OK);
        let (envelope, _) = smtp.await.unwrap();
        assert_eq!(
            envelope,
            ["MAIL FROM:<a@example.com>", "RCPT TO:<z@example.com>"]
        );
    }

    #[tokio::test]
    async fn test_relay_errors_when_not_configured_unknown_or_unreachable() {
        let (temp_dir, db_path, id) = relay_fixture();
        let new_server = |outgoing: Option<crate::relay::OutgoingConfig>| {
            let (sender, _) = broadcast::channel(4);
            let server = RestServer::with_attachments_dir(
                db_path.clone(),
                sender,
                temp_dir.path().join("a"),
            );
            Arc::new(match outgoing {
                Some(o) => server.with_outgoing(o),
                None => server,
            })
        };
        let status = post_relay(new_server(None), format!("/api/mails/{id}/relay")).await;
        assert_eq!(status, axum::http::StatusCode::CONFLICT);

        let configured = new_server(Some(outgoing(1)));
        let status = post_relay(Arc::clone(&configured), "/api/mails/9999/relay".to_string()).await;
        assert_eq!(status, axum::http::StatusCode::NOT_FOUND);
        let status = post_relay(
            Arc::clone(&configured),
            format!("/api/mails/{id}/relay/nope"),
        )
        .await;
        assert_eq!(status, axum::http::StatusCode::BAD_REQUEST);
        let status = post_relay(configured, format!("/api/mails/{id}/relay")).await;
        assert_eq!(status, axum::http::StatusCode::BAD_GATEWAY);
    }

    #[test]
    fn test_auto_relay_rules_last_matching_rule_wins() {
        let rules = relay::parse_rules(
            r#"[{"allow": "*@example.com"}, {"deny": "*@Blocked.example.com"}, {"allow": "ok@blocked.example.com"}]"#,
        )
        .unwrap();
        let auto = relay::AutoRelay {
            target: None,
            rules,
        };
        assert!(auto.allows("a@example.com"));
        assert!(!auto.allows("a@blocked.example.com"));
        assert!(auto.allows("OK@blocked.example.com"));
        // No rule matches: allowed, as in MailDev
        assert!(auto.allows("a@other.org"));
        assert!(relay::AutoRelay::default().allows("a@other.org"));
        let target = relay::AutoRelay {
            target: Some("t@example.com".to_string()),
            ..auto.clone()
        };
        let all = [
            "a@example.com".to_string(),
            "b@blocked.example.com".to_string(),
        ];
        assert_eq!(auto.recipients(&all), ["a@example.com"]);
        assert_eq!(target.recipients(&all), ["t@example.com"]);
        let only_denied = ["b@blocked.example.com".to_string()];
        assert!(auto.recipients(&only_denied).is_empty());
    }

    #[test]
    fn test_auto_relay_rejects_an_invalid_rules_file() {
        for bad in [
            "not json",
            r#"{"allow": "*"}"#,
            r#"["*"]"#,
            r#"[{"allow": "*", "deny": "*"}]"#,
            r#"[{"permit": "*"}]"#,
            r#"[{"allow": 1}]"#,
        ] {
            assert!(relay::parse_rules(bad).is_err(), "{bad}");
        }
        assert!(relay::parse_rules("[]").unwrap().is_empty());
        let message = relay::parse_rules(r#"[{"allow": "*"}, {"nope": "*"}]"#).unwrap_err();
        assert!(message.starts_with("rule 2:"), "{message}");

        let temp_dir = TempDir::new().unwrap();
        let path = temp_dir.path().join("rules.json");
        std::fs::write(&path, "oops").unwrap();
        // SAFETY: no other test reads these variables
        unsafe {
            std::env::set_var("AUTO_RELAY", "true");
            std::env::set_var("AUTO_RELAY_RULES", &path);
        }
        let error = relay::AutoRelay::from_env().unwrap_err();
        assert!(
            error.contains("AUTO_RELAY_RULES") && error.contains("invalid JSON"),
            "{error}"
        );
        unsafe {
            std::env::remove_var("AUTO_RELAY");
            std::env::remove_var("AUTO_RELAY_RULES");
        }
    }

    /// Sends one text mail by SMTP to the server listening on `port`.
    async fn send_text_mail(port: u16, subject: &str, body: &str) {
        use std::io::{BufRead, BufReader, Write};
        let script = format!(
            "EHLO test\r\nMAIL FROM:<a@example.com>\r\nRCPT TO:<b@example.com>\r\nDATA\r\nFrom: a@example.com\r\nTo: b@example.com\r\nSubject: {subject}\r\n\r\n{body}\r\n.\r\nQUIT\r\n"
        );
        tokio::task::spawn_blocking(move || {
            let stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut writer = stream;
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            writer.write_all(script.as_bytes()).unwrap();
            let mut all = String::new();
            while reader.read_line(&mut line).unwrap_or(0) > 0 {
                all.push_str(&line);
                line.clear();
            }
            assert!(all.contains("250"), "{all}");
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn test_wait_answers_when_the_mail_arrives_and_expires_with_204() {
        let (temp_dir, db_path) = setup_test_db();
        let (sender, _) = broadcast::channel(16);
        let handler = mail_handler::MailinHandler::new(db_path.clone(), sender.clone())
            .with_attachments_dir(temp_dir.path().join("a"));
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || smtp_server::serve(listener, handler, None, None, Vec::new()));
        let server = Arc::new(RestServer::new(db_path, sender));
        let get = |uri: &str| {
            let router = Arc::clone(&server).router();
            let uri = uri.to_string();
            async move {
                let response = router
                    .oneshot(
                        axum::http::Request::builder()
                            .uri(uri)
                            .body(axum::body::Body::empty())
                            .unwrap(),
                    )
                    .await
                    .unwrap();
                let status = response.status();
                let body = axum::body::to_bytes(response.into_body(), usize::MAX)
                    .await
                    .unwrap();
                (status, body.to_vec())
            }
        };

        // A request sent before the mail is answered by it, and only by a mail that matches
        let waiting = tokio::spawn(get("/api/mails/wait?subject=magic&timeout=10"));
        tokio::time::sleep(Duration::from_millis(300)).await;
        send_text_mail(port, "Other", "Nothing here").await;
        send_text_mail(
            port,
            "Your magic link",
            "Sign in: https://app.example.com/magic?token=abc\r\nCode 482913",
        )
        .await;
        let (status, body) = tokio::time::timeout(Duration::from_secs(10), waiting)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(status, axum::http::StatusCode::OK);
        let mail: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(mail["subject"], "Your magic link");
        assert_eq!(mail["id"], 2);
        assert_eq!(mail["links"][0], "https://app.example.com/magic?token=abc");
        assert_eq!(mail["codes"][0], "482913");

        // A mail already stored after `since` comes back at once
        let started = std::time::Instant::now();
        let (status, body) = get("/api/mails/wait?since=1&timeout=30").await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&body).unwrap()["id"],
            2
        );
        assert!(started.elapsed() < Duration::from_secs(2));

        // Nothing newer: 204 once the timeout has passed, never an error
        let started = std::time::Instant::now();
        let (status, body) = get("/api/mails/wait?since=2&timeout=1").await;
        assert_eq!(status, axum::http::StatusCode::NO_CONTENT);
        assert!(body.is_empty());
        assert!(started.elapsed() >= Duration::from_millis(900));
        let (status, _) = get("/api/mails/wait?subject=absent&timeout=0").await;
        assert_eq!(status, axum::http::StatusCode::NO_CONTENT);

        // Links of one mail
        let (status, body) = get("/api/mails/2/links").await;
        assert_eq!(status, axum::http::StatusCode::OK);
        assert_eq!(body, br#"["https://app.example.com/magic?token=abc"]"#);
        assert_eq!(
            get("/api/mails/99/links").await.0,
            axum::http::StatusCode::NOT_FOUND
        );
        drop(temp_dir);
    }

    /// Receives one mail by SMTP on a server that auto-relays to `outgoing`.
    async fn receive_with_auto_relay(
        auto: relay::AutoRelay,
        outgoing_port: u16,
        recipients: &[&str],
    ) {
        use std::io::{BufRead, BufReader, Write};
        let (temp_dir, db_path) = setup_test_db();
        let (sender, _) = broadcast::channel(4);
        let handler = mail_handler::MailinHandler::new(db_path, sender)
            .with_attachments_dir(temp_dir.path().join("a"))
            .with_auto_relay(auto, outgoing(outgoing_port));
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || smtp_server::serve(listener, handler, None, None, Vec::new()));
        let to = recipients.join(", ");
        let rcpt: String = recipients
            .iter()
            .map(|r| format!("RCPT TO:<{r}>\r\n"))
            .collect();
        tokio::task::spawn_blocking(move || {
            let stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut writer = stream;
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let script = format!(
                "EHLO test\r\nMAIL FROM:<a@example.com>\r\n{rcpt}DATA\r\nFrom: a@example.com\r\nTo: {to}\r\nSubject: Hi\r\n\r\nBody\r\n.\r\nQUIT\r\n"
            );
            writer.write_all(script.as_bytes()).unwrap();
            let mut all = String::new();
            while reader.read_line(&mut line).unwrap_or(0) > 0 {
                all.push_str(&line);
                line.clear();
            }
            assert!(all.contains("250 Ok") || all.contains("250"), "{all}");
        })
        .await
        .unwrap();
        drop(temp_dir);
    }

    #[tokio::test]
    async fn test_auto_relay_sends_received_mail_and_skips_denied_recipients() {
        let rules = relay::parse_rules(r#"[{"allow": "*"}, {"deny": "*@blocked.test"}]"#).unwrap();
        let (port, smtp) = fake_smtp().await;
        let auto = relay::AutoRelay {
            target: None,
            rules: rules.clone(),
        };
        receive_with_auto_relay(auto, port, &["b@example.com", "c@blocked.test"]).await;
        let (envelope, data) = tokio::time::timeout(Duration::from_secs(5), smtp)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            envelope,
            ["MAIL FROM:<a@example.com>", "RCPT TO:<b@example.com>"]
        );
        assert!(data.contains("Subject: Hi\r\n"), "{data}");

        // Given an address, mails go there instead of to their recipients
        let (port, smtp) = fake_smtp().await;
        let auto = relay::AutoRelay {
            target: Some("z@example.com".to_string()),
            rules: rules.clone(),
        };
        receive_with_auto_relay(auto, port, &["b@example.com"]).await;
        let (envelope, _) = tokio::time::timeout(Duration::from_secs(5), smtp)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            envelope,
            ["MAIL FROM:<a@example.com>", "RCPT TO:<z@example.com>"]
        );

        // Every recipient denied: nothing is relayed
        let (port, smtp) = fake_smtp().await;
        let auto = relay::AutoRelay {
            target: None,
            rules,
        };
        receive_with_auto_relay(auto, port, &["c@blocked.test"]).await;
        assert!(
            tokio::time::timeout(Duration::from_millis(500), smtp)
                .await
                .is_err()
        );
    }

    #[tokio::test]
    async fn https_serves_the_web_interface_over_tls() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let dir = tempfile::tempdir().unwrap();
        let cert = rcgen::generate_simple_self_signed(vec!["localhost".to_string()]).unwrap();
        let (cert_path, key_path) = (dir.path().join("cert.pem"), dir.path().join("key.pem"));
        std::fs::write(&cert_path, cert.cert.pem()).unwrap();
        std::fs::write(&key_path, cert.signing_key.serialize_pem()).unwrap();
        let config =
            smtp_server::load_tls(&cert_path, &key_path, "HTTPS_CERT", "HTTPS_KEY").unwrap();

        let (db_path, _) = prepare_data_dir(dir.path());
        let (sender, _) = broadcast::channel(4);
        let app = Arc::new(RestServer::with_attachments_dir(
            db_path,
            sender,
            dir.path().join("a"),
        ))
        .router();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(rest_server::serve_tls(
            listener,
            app,
            config,
            std::future::pending(),
        ));

        let mut roots = rustls::RootCertStore::empty();
        roots.add(cert.cert.der().clone()).unwrap();
        let client = Arc::new(
            rustls::ClientConfig::builder()
                .with_root_certificates(roots)
                .with_no_client_auth(),
        );
        let tcp = tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .unwrap();
        let mut tls = tokio_rustls::TlsConnector::from(client)
            .connect("localhost".try_into().unwrap(), tcp)
            .await
            .unwrap();
        tls.write_all(b"GET /healthz HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .await
            .unwrap();
        let mut response = String::new();
        let _ = tls.read_to_string(&mut response).await;
        assert!(response.starts_with("HTTP/1.1 200"), "{response}");

        // `server healthcheck` with HTTPS on: TLS request, certificate not verified
        let port = port.to_string();
        assert!(
            tokio::task::spawn_blocking(move || healthcheck("127.0.0.1", &port, true, ""))
                .await
                .unwrap()
        );
    }

    #[test]
    fn https_from_env_is_off_by_default_and_fails_clearly() {
        let error = |r: Result<_, String>| r.err().unwrap();
        let clear = || {
            for name in ["HTTPS", "HTTPS_CERT", "HTTPS_KEY"] {
                unsafe { std::env::remove_var(name) };
            }
        };
        clear();
        assert!(rest_server::https_from_env().unwrap().is_none());
        unsafe { std::env::set_var("HTTPS", "1") };
        assert!(error(rest_server::https_from_env()).contains("HTTPS_CERT"));
        unsafe { std::env::set_var("HTTPS_CERT", "/nonexistent/cert.pem") };
        assert!(error(rest_server::https_from_env()).contains("HTTPS_KEY"));
        unsafe { std::env::set_var("HTTPS_KEY", "/nonexistent/key.pem") };
        let message = error(rest_server::https_from_env());
        assert!(message.contains("cannot read HTTPS_CERT"), "{message}");
        clear();
    }
}
