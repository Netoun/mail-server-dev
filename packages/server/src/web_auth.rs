//! Authentication of the web interface, on when `WEB_USER` and `WEB_PASS` are set.
//!
//! `WEB_AUTH=session` (default): a login page sets a signed session cookie, and HTTP Basic keeps
//! working for API clients. `WEB_AUTH=basic`: the browser's Basic dialog guards everything, as
//! before the login page existed.

use crate::log::Logger;
use axum::{
    Json,
    extract::Request,
    http::{HeaderMap, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD as BASE64, URL_SAFE_NO_PAD as BASE64_URL},
};
use ring::{hmac, rand::SystemRandom};
use serde::Deserialize;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

const COOKIE: &str = "msd_session";
const SESSION_SECONDS: u64 = 7 * 24 * 60 * 60;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AuthMode {
    Session,
    Basic,
}

impl AuthMode {
    /// `WEB_AUTH`: `basic` keeps the browser's Basic dialog; unset or anything else is `session`.
    fn from_env() -> Self {
        match std::env::var("WEB_AUTH").ok().as_deref() {
            Some("basic") => Self::Basic,
            None | Some("" | "session") => Self::Session,
            Some(other) => {
                Logger::global().error(format!(
                    "WEB_AUTH={other} is not session or basic, using session"
                ));
                Self::Session
            }
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Session => "session",
            Self::Basic => "basic",
        }
    }
}

/// Credentials of the web interface and the key that signs session cookies. The key is drawn at
/// startup, so a restart signs every session out.
#[derive(Clone)]
pub struct WebCredentials {
    mode: AuthMode,
    key: hmac::Key,
    /// MAC of `user:pass`, so a candidate is compared in constant time with `hmac::verify`.
    expected: Vec<u8>,
}

impl WebCredentials {
    pub fn new(user: &str, pass: &str, mode: AuthMode) -> Self {
        let key = hmac::Key::generate(hmac::HMAC_SHA256, &SystemRandom::new())
            .expect("system random generator");
        let expected = hmac::sign(&key, format!("{user}:{pass}").as_bytes())
            .as_ref()
            .to_vec();
        Self {
            mode,
            key,
            expected,
        }
    }

    /// Both variables set and non-empty, like MailDev; otherwise the web interface is open.
    pub fn from_env() -> Option<Self> {
        let var = |name| std::env::var(name).ok().filter(|v: &String| !v.is_empty());
        Some(Self::new(
            &var("WEB_USER")?,
            &var("WEB_PASS")?,
            AuthMode::from_env(),
        ))
    }

    pub fn mode(&self) -> AuthMode {
        self.mode
    }

    fn matches(&self, user: &str, pass: &str) -> bool {
        self.matches_bytes(format!("{user}:{pass}").as_bytes())
    }

    fn matches_bytes(&self, user_pass: &[u8]) -> bool {
        hmac::verify(&self.key, user_pass, &self.expected).is_ok()
    }

    /// True when the `Authorization` header is `Basic` with these credentials.
    fn accepts_basic(&self, headers: &HeaderMap) -> bool {
        headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Basic "))
            .and_then(|encoded| BASE64.decode(encoded.trim()).ok())
            .is_some_and(|decoded| self.matches_bytes(&decoded))
    }

    /// `<expiry>.<mac>`: the expiry in Unix seconds, signed with the startup key.
    fn issue_token(&self, now: u64) -> String {
        let expiry = (now + SESSION_SECONDS).to_string();
        let mac = hmac::sign(&self.key, expiry.as_bytes());
        format!("{expiry}.{}", BASE64_URL.encode(mac.as_ref()))
    }

    fn token_valid(&self, token: &str, now: u64) -> bool {
        let Some((expiry, mac)) = token.split_once('.') else {
            return false;
        };
        let (Ok(expires_at), Ok(mac)) = (expiry.parse::<u64>(), BASE64_URL.decode(mac)) else {
            return false;
        };
        expires_at > now && hmac::verify(&self.key, expiry.as_bytes(), &mac).is_ok()
    }

    /// True when a `Cookie` header carries a valid session (`session` mode only).
    fn has_session(&self, headers: &HeaderMap) -> bool {
        self.mode == AuthMode::Session
            && headers
                .get_all(header::COOKIE)
                .iter()
                .filter_map(|value| value.to_str().ok())
                .flat_map(|value| value.split(';'))
                .filter_map(|pair| pair.trim().strip_prefix(COOKIE)?.strip_prefix('='))
                .any(|token| self.token_valid(token, now()))
    }

    fn authorized(&self, headers: &HeaderMap) -> bool {
        self.accepts_basic(headers) || self.has_session(headers)
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The credentials plus what the session cookie needs from the server: its path and `Secure`.
pub(crate) struct Guard {
    pub credentials: WebCredentials,
    /// `<BASE_PATHNAME>/`, so the cookie covers the UI and API and nothing else on the host.
    pub cookie_path: String,
    /// Set when the web interface is served over HTTPS.
    pub secure: bool,
}

impl Guard {
    fn cookie(&self, value: &str, max_age: u64) -> String {
        let secure = if self.secure { "; Secure" } else { "" };
        format!(
            "{COOKIE}={value}; Path={}; Max-Age={max_age}; HttpOnly; SameSite=Strict{secure}",
            self.cookie_path
        )
    }
}

/// Rejects with 401 every request without valid credentials or session.
pub(crate) async fn require_auth(guard: Arc<Guard>, request: Request, next: Next) -> Response {
    if guard.credentials.authorized(request.headers()) {
        return next.run(request).await;
    }
    // In session mode the browser's own requests (fetch, EventSource, iframes) carry
    // `Sec-Fetch-Mode` and get no challenge, or the browser would open its Basic dialog over the
    // login page. Scripts don't send it and keep the challenge, which some clients wait for.
    let challenge = guard.credentials.mode == AuthMode::Basic
        || !request.headers().contains_key("sec-fetch-mode");
    if challenge {
        (
            StatusCode::UNAUTHORIZED,
            [(header::WWW_AUTHENTICATE, "Basic realm=\"mail-server-dev\"")],
        )
            .into_response()
    } else {
        StatusCode::UNAUTHORIZED.into_response()
    }
}

/// `GET /api/auth`, open: whether a login is required and whether this request has one.
pub(crate) async fn auth_status(guard: Option<Arc<Guard>>, headers: HeaderMap) -> Response {
    let body = match guard {
        None => serde_json::json!({ "mode": null, "authenticated": true }),
        Some(guard) => serde_json::json!({
            "mode": guard.credentials.mode.name(),
            "authenticated": guard.credentials.authorized(&headers),
        }),
    };
    Json(body).into_response()
}

#[derive(Deserialize)]
pub(crate) struct Login {
    user: String,
    pass: String,
}

/// `POST /api/login` (session mode): sets the session cookie when the credentials match.
pub(crate) async fn login(guard: Arc<Guard>, Json(body): Json<Login>) -> Response {
    if !guard.credentials.matches(&body.user, &body.pass) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let token = guard.credentials.issue_token(now());
    (
        StatusCode::NO_CONTENT,
        [(header::SET_COOKIE, guard.cookie(&token, SESSION_SECONDS))],
    )
        .into_response()
}

/// `POST /api/logout` (session mode): expires the session cookie in the browser. The token itself
/// stays valid until its expiry: sessions are not stored server side.
pub(crate) async fn logout(guard: Arc<Guard>) -> Response {
    (
        StatusCode::NO_CONTENT,
        [(header::SET_COOKIE, guard.cookie("", 0))],
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tokens_expire_and_resist_tampering() {
        let credentials = WebCredentials::new("alice", "secret", AuthMode::Session);
        let token = credentials.issue_token(1_000);
        assert!(credentials.token_valid(&token, 1_000));
        assert!(!credentials.token_valid(&token, 1_000 + SESSION_SECONDS));
        let (_, mac) = token.split_once('.').unwrap();
        let forged = format!("{}.{mac}", 1_000 + 10 * SESSION_SECONDS);
        assert!(!credentials.token_valid(&forged, 1_000));
        let other = WebCredentials::new("alice", "secret", AuthMode::Session);
        assert!(!other.token_valid(&token, 1_000), "another key rejects it");
        for junk in ["", ".", "x.y", "1000"] {
            assert!(!credentials.token_valid(junk, 0), "{junk}");
        }
    }
}
