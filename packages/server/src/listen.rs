//! Listening addresses: `SMTP_HOST` for SMTP, `WEB_HOST` for the web inbox and API.

use std::net::TcpListener;

/// Dual stack: IPv4 and IPv6 on Linux, as MailDev's `--ip`.
const DEFAULT_HOST: &str = "::";

/// `SMTP_HOST`, default `::`.
pub fn smtp_host() -> String {
    std::env::var("SMTP_HOST").unwrap_or_else(|_| DEFAULT_HOST.to_string())
}

/// `WEB_HOST`, default the SMTP host (MailDev's `--web-ip`).
pub fn web_host() -> String {
    std::env::var("WEB_HOST").unwrap_or_else(|_| smtp_host())
}

/// `host:port`, with brackets around an IPv6 host.
pub fn bind_addr(host: &str, port: &str) -> String {
    if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

/// The address a local probe (the Docker healthcheck) connects to for a listening host: the
/// wildcards listen everywhere, so loopback reaches them; a precise host is reached on itself.
pub fn probe_host(host: &str) -> String {
    match host {
        "" | "::" | "0.0.0.0" => "127.0.0.1".to_string(),
        host => host.to_string(),
    }
}

/// Binds `host:port`. The default host falls back to `0.0.0.0` where IPv6 is unavailable
/// (a container without IPv6, for instance); an explicit host never falls back.
pub fn bind(host: &str, port: &str) -> std::io::Result<TcpListener> {
    match TcpListener::bind(bind_addr(host, port)) {
        Err(_) if host == DEFAULT_HOST => TcpListener::bind(bind_addr("0.0.0.0", port)),
        result => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpStream;

    fn port_of(listener: &TcpListener) -> u16 {
        listener.local_addr().unwrap().port()
    }

    #[test]
    fn brackets_ipv6_hosts_only() {
        assert_eq!(bind_addr("::", "1025"), "[::]:1025");
        assert_eq!(bind_addr("127.0.0.1", "1025"), "127.0.0.1:1025");
        assert_eq!(bind_addr("localhost", "1080"), "localhost:1080");
    }

    #[test]
    fn probe_host_targets_wildcards_on_loopback_only() {
        assert_eq!(probe_host("::"), "127.0.0.1");
        assert_eq!(probe_host("0.0.0.0"), "127.0.0.1");
        assert_eq!(probe_host("::1"), "::1");
        assert_eq!(probe_host("192.168.1.10"), "192.168.1.10");
    }

    #[test]
    fn default_host_accepts_ipv4_and_ipv6() {
        let listener = bind(DEFAULT_HOST, "0").unwrap();
        let port = port_of(&listener);
        assert!(TcpStream::connect(("127.0.0.1", port)).is_ok());
        assert!(TcpStream::connect(("::1", port)).is_ok());
    }

    #[test]
    fn ipv4_host_refuses_ipv6() {
        let listener = bind("127.0.0.1", "0").unwrap();
        let port = port_of(&listener);
        assert!(TcpStream::connect(("127.0.0.1", port)).is_ok());
        assert!(TcpStream::connect(("::1", port)).is_err());
    }
}
