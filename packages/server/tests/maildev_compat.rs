//! End-to-end check of the MailDev compatibility: `MAILDEV_*` variables and CLI flags start the
//! real binary on the requested ports, and the server's own variables win.

use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn free_ports() -> (u16, u16) {
    let a = TcpListener::bind("127.0.0.1:0").unwrap();
    let b = TcpListener::bind("127.0.0.1:0").unwrap();
    (
        a.local_addr().unwrap().port(),
        b.local_addr().unwrap().port(),
    )
}

fn wait_until_open(port: u16) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    false
}

struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start(dir: &std::path::Path, args: &[&str], env: &[(&str, String)]) -> Server {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_server"));
    cmd.args(args)
        .env_clear()
        .env("DATA_DIR", dir)
        .env("STATIC_DIR", dir)
        .env("SMTP_HOST", "127.0.0.1")
        .env("LOG_LEVEL", "silent");
    for (k, v) in env {
        cmd.env(k, v);
    }
    Server(
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("start server binary"),
    )
}

#[test]
fn maildev_variables_set_the_ports() {
    let dir = tempfile::tempdir().unwrap();
    let (smtp, web) = free_ports();
    let _s = start(
        dir.path(),
        &[],
        &[
            ("MAILDEV_SMTP_PORT", smtp.to_string()),
            ("MAILDEV_WEB_PORT", web.to_string()),
        ],
    );
    assert!(wait_until_open(smtp), "SMTP port {smtp} never opened");
    assert!(wait_until_open(web), "web port {web} never opened");
}

#[test]
fn maildev_flags_set_the_ports() {
    let dir = tempfile::tempdir().unwrap();
    let (smtp, web) = free_ports();
    let _s = start(
        dir.path(),
        &["--smtp", &smtp.to_string(), "--web", &web.to_string()],
        &[],
    );
    assert!(wait_until_open(smtp), "SMTP port {smtp} never opened");
    assert!(wait_until_open(web), "web port {web} never opened");
}

#[test]
fn own_variable_beats_maildev_alias() {
    let dir = tempfile::tempdir().unwrap();
    // Held for the whole test: a server started by a parallel test cannot take the alias port, and
    // this server could only open SMTP on `own` if it ignored the alias.
    let alias_guard = TcpListener::bind("127.0.0.1:0").unwrap();
    let alias = alias_guard.local_addr().unwrap().port();
    let (own, web) = free_ports();
    let _s = start(
        dir.path(),
        &[],
        &[
            ("SMTP_PORT", own.to_string()),
            ("MAILDEV_SMTP_PORT", alias.to_string()),
            ("API_PORT", web.to_string()),
        ],
    );
    assert!(
        wait_until_open(own),
        "SMTP_PORT {own} never opened: MAILDEV_SMTP_PORT {alias} was used over it"
    );
    drop(alias_guard);
}
