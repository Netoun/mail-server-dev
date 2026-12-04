//! End-to-end check of `DISABLE_WEB`: the real binary accepts mail over SMTP and opens no HTTP
//! port, and `server healthcheck` follows it instead of failing on a missing `/healthz`.

use rusqlite::Connection;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// A port nothing listens on right now; the server binds it straight after.
fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// True once something accepts connections on `port`.
fn wait_until_open(port: u16, within: Duration) -> bool {
    let deadline = Instant::now() + within;
    while Instant::now() < deadline {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    false
}

/// The server process under test, killed when the test ends.
struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start(dir: &Path, smtp_port: u16, api_port: u16) -> Server {
    let child = Command::new(env!("CARGO_BIN_EXE_server"))
        .env_clear()
        .env("DISABLE_WEB", "true")
        .env("SMTP_PORT", smtp_port.to_string())
        .env("API_PORT", api_port.to_string())
        .env("DATA_DIR", dir)
        .env("LOG_LEVEL", "silent")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("start server binary");
    Server(child)
}

fn read_reply(reader: &mut BufReader<TcpStream>) -> String {
    let mut reply = String::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        reply.push_str(&line);
        // A hyphen in fourth position means more lines follow.
        if line.as_bytes().get(3) != Some(&b'-') {
            return reply;
        }
    }
}

fn command(stream: &mut TcpStream, reader: &mut BufReader<TcpStream>, line: &str) -> String {
    stream.write_all(format!("{line}\r\n").as_bytes()).unwrap();
    read_reply(reader)
}

/// Sends one mail and checks the final reply, after EHLO, MAIL, RCPT and DATA.
fn send_mail(port: u16) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).expect("connect to SMTP");
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    read_reply(&mut reader); // greeting
    assert!(command(&mut stream, &mut reader, "EHLO test.example.com").starts_with("250"));
    assert!(command(&mut stream, &mut reader, "MAIL FROM:<a@example.com>").starts_with("250"));
    assert!(command(&mut stream, &mut reader, "RCPT TO:<b@example.com>").starts_with("250"));
    assert!(command(&mut stream, &mut reader, "DATA").starts_with("354"));
    let final_reply = command(
        &mut stream,
        &mut reader,
        "Subject: DISABLE_WEB\r\n\r\nhello\r\n.",
    );
    assert!(final_reply.starts_with("250"), "got {final_reply}");
}

/// Reads `mails.db` until one mail is stored, then returns the count.
fn stored_mails(dir: &Path) -> i64 {
    let db_path = dir.join("mails.db");
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Ok(conn) = Connection::open(&db_path)
            && let Ok(count) = conn.query_row("SELECT COUNT(*) FROM mails", [], |r| r.get(0))
            && count > 0
        {
            return count;
        }
        assert!(
            Instant::now() < deadline,
            "no mail stored in {}",
            db_path.display()
        );
        std::thread::sleep(Duration::from_millis(40));
    }
}

#[test]
fn disable_web_keeps_smtp_and_opens_no_http_port() {
    let dir = tempfile::tempdir().unwrap();
    let smtp_port = free_port();
    let mut api_port = free_port();
    // The kernel can hand back the port just released, which would make SMTP answer on both.
    while api_port == smtp_port {
        api_port = free_port();
    }
    let _server = start(dir.path(), smtp_port, api_port);

    assert!(
        wait_until_open(smtp_port, Duration::from_secs(10)),
        "SMTP port {smtp_port} never opened"
    );
    send_mail(smtp_port);
    assert_eq!(stored_mails(dir.path()), 1);

    assert!(
        TcpStream::connect(("127.0.0.1", api_port)).is_err(),
        "API port {api_port} accepted a connection with DISABLE_WEB"
    );

    // The Docker HEALTHCHECK must still succeed: with no web server it checks SMTP instead.
    let healthcheck = Command::new(env!("CARGO_BIN_EXE_server"))
        .args(["healthcheck"])
        .env_clear()
        .env("DISABLE_WEB", "true")
        .env("SMTP_PORT", smtp_port.to_string())
        .env("API_PORT", api_port.to_string())
        .status()
        .unwrap();
    assert!(healthcheck.success(), "healthcheck failed with DISABLE_WEB");
}
