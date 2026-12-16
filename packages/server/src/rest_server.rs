use crate::headers::{Header, parse_headers};
use crate::log::Logger;
use crate::maildev::{self, ListQuery};
use crate::models::{
    Attachment, MailEvent, StoredMail, recipients_from_column, rewrite_cid_references,
};
use crate::relay::{OutgoingConfig, RelayError};
use crate::web_auth::{self, AuthMode, Guard, WebCredentials};
use async_stream::stream as async_stream;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::{
    Json, Router,
    extract::{Path, Query, RawQuery, Request},
    http::{StatusCode, header},
    middleware,
    response::{Html, IntoResponse, Response},
    routing::{delete, get, patch, post},
};
use futures_util::stream::Stream;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path as FsPath, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use std::{convert::Infallible, fs};
use tokio::net::TcpListener;
use tokio::sync::broadcast;
use tower::service_fn;
use tower_http::services::ServeDir;

/// HTTPS, set by `HTTPS`, `HTTPS_CERT` and `HTTPS_KEY`. `Ok(None)` keeps the web interface on HTTP.
pub fn https_from_env() -> Result<Option<Arc<rustls::ServerConfig>>, String> {
    let var = |name| std::env::var(name).ok().filter(|v: &String| !v.is_empty());
    if !var("HTTPS").is_some_and(|v| matches!(v.as_str(), "true" | "1")) {
        return Ok(None);
    }
    let cert = var("HTTPS_CERT").ok_or("HTTPS needs HTTPS_CERT")?;
    let key = var("HTTPS_KEY").ok_or("HTTPS needs HTTPS_KEY")?;
    crate::smtp_server::load_tls(
        FsPath::new(&cert),
        FsPath::new(&key),
        "HTTPS_CERT",
        "HTTPS_KEY",
    )
    .map(Some)
}

/// Accepts connections, runs the TLS handshake of each in its own task and serves `app` over it,
/// until `shutdown` resolves.
pub(crate) async fn serve_tls(
    listener: TcpListener,
    app: Router,
    config: Arc<rustls::ServerConfig>,
    shutdown: impl std::future::Future<Output = ()>,
) {
    use hyper_util::rt::TokioIo;
    use tower::Service;
    let acceptor = tokio_rustls::TlsAcceptor::from(config);
    tokio::pin!(shutdown);
    loop {
        let (stream, _) = tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok(connection) => connection,
                Err(_) => continue,
            },
            _ = &mut shutdown => return,
        };
        let (acceptor, app) = (acceptor.clone(), app.clone());
        tokio::spawn(async move {
            let Ok(tls) = acceptor.accept(stream).await else {
                return;
            };
            let service = hyper::service::service_fn(move |request| app.clone().call(request));
            let _ = hyper::server::conn::http1::Builder::new()
                .serve_connection(TokioIo::new(tls), service)
                .with_upgrades()
                .await;
        });
    }
}

/// Prefix of every route, from `BASE_PATHNAME`: empty, or `/prefix` without trailing slash.
pub fn base_pathname_from_env() -> String {
    normalize_base_pathname(&std::env::var("BASE_PATHNAME").unwrap_or_default())
}

pub(crate) fn normalize_base_pathname(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches('/');
    if trimmed.is_empty() {
        String::new()
    } else {
        format!("/{trimmed}")
    }
}

/// Default and ceiling of `GET /api/mails/wait`'s `timeout`, in seconds: under the 60 s idle
/// limit of common reverse proxies.
const DEFAULT_WAIT_SECS: u64 = 30;
const MAX_WAIT_SECS: u64 = 60;

pub struct RestServer {
    db_path: String,
    base_pathname: String,
    sender: broadcast::Sender<MailEvent>,
    attachments_dir: PathBuf,
    eml_dir: PathBuf,
    outgoing: Option<OutgoingConfig>,
    web_auth: Option<WebCredentials>,
    tls: Option<Arc<rustls::ServerConfig>>,
}

impl RestServer {
    pub fn new(db_path: String, sender: broadcast::Sender<MailEvent>) -> Self {
        Self {
            db_path,
            base_pathname: base_pathname_from_env(),
            sender,
            attachments_dir: PathBuf::from("./attachments"),
            eml_dir: PathBuf::from("./eml"),
            outgoing: OutgoingConfig::from_env(),
            web_auth: WebCredentials::from_env(),
            tls: None,
        }
    }

    /// Keeps attachments in `<dir>/attachments` and imports `.eml` files from `<dir>/eml`.
    pub fn with_data_dir(mut self, dir: &FsPath) -> Self {
        self.attachments_dir = dir.join("attachments");
        self.eml_dir = dir.join("eml");
        self
    }

    #[cfg(test)]
    pub(crate) fn with_attachments_dir(
        db_path: String,
        sender: broadcast::Sender<MailEvent>,
        attachments_dir: PathBuf,
    ) -> Self {
        Self {
            db_path,
            base_pathname: String::new(),
            sender,
            attachments_dir,
            eml_dir: PathBuf::from("./eml"),
            outgoing: None,
            web_auth: None,
            tls: None,
        }
    }

    /// Serves the web interface over HTTPS instead of HTTP.
    pub fn with_tls(mut self, config: Arc<rustls::ServerConfig>) -> Self {
        self.tls = Some(config);
        self
    }

    #[cfg(test)]
    pub(crate) fn with_base_pathname(mut self, prefix: &str) -> Self {
        self.base_pathname = prefix.to_string();
        self
    }

    #[cfg(test)]
    pub(crate) fn with_web_auth(mut self, user: &str, pass: &str, mode: AuthMode) -> Self {
        self.web_auth = Some(WebCredentials::new(user, pass, mode));
        self
    }

    #[cfg(test)]
    pub(crate) fn with_outgoing(mut self, outgoing: OutgoingConfig) -> Self {
        self.outgoing = Some(outgoing);
        self
    }

    pub async fn run(
        self: Arc<Self>,
        shutdown: impl std::future::Future<Output = ()> + Send + 'static,
    ) {
        let api_port = std::env::var("API_PORT").unwrap_or_else(|_| "1080".to_string());
        let tls = self.tls.clone();
        let app = self.router();
        let listener = crate::listen::bind(&crate::listen::web_host(), &api_port).unwrap();
        listener.set_nonblocking(true).unwrap();
        let listener = TcpListener::from_std(listener).unwrap();
        Logger::global().info(format!(
            "API REST listening on {}",
            listener.local_addr().unwrap()
        ));
        match tls {
            Some(config) => serve_tls(listener, app, config, shutdown).await,
            None => {
                let _ = axum::serve(listener, app.into_make_service())
                    .with_graceful_shutdown(shutdown)
                    .await;
            }
        }
    }

    pub(crate) fn router(self: Arc<Self>) -> Router {
        let static_path = std::env::var("STATIC_DIR").unwrap_or_else(|_| "/app/public".to_string());
        Logger::global().info(format!("[Static] Serving static files from: {static_path}"));

        // `index.html` goes through `spa_fallback` so it can carry the `<base href>`.
        let base = self.base_pathname.clone();
        let index = {
            let base = base.clone();
            move || {
                let base = base.clone();
                async move { spa_fallback(&base).await }
            }
        };
        // A path no file matches is a client route (`/mail/3`) and gets `index.html` with 200.
        // `fallback`, unlike `not_found_service`, keeps that status; `spa_fallback_status` still
        // answers 404 for a missing asset or API path.
        let static_files = ServeDir::new(&static_path)
            .append_index_html_on_directories(false)
            .fallback(service_fn(move |req: Request| {
                let base = base.clone();
                async move {
                    let status = spa_fallback_status(req.uri().path());
                    Ok::<_, Infallible>((status, spa_fallback(&base).await).into_response())
                }
            }));

        let guard = self.web_auth.clone().map(|credentials| {
            Arc::new(Guard {
                credentials,
                cookie_path: format!("{}/", self.base_pathname),
                secure: self.tls.is_some(),
            })
        });
        let data = Router::new()
            .route(
                "/api/config",
                get({
                    let relay = self.outgoing.is_some();
                    move || config(relay)
                }),
            )
            .route(
                "/reloadMailsFromDirectory",
                get({
                    let this = Arc::clone(&self);
                    move || {
                        let this = Arc::clone(&this);
                        async move { this.reload_from_directory().await }
                    }
                }),
            )
            .route(
                "/api/mails",
                get({
                    let this = Arc::clone(&self);
                    move |Query(pairs): Query<Vec<(String, String)>>| {
                        let this = Arc::clone(&this);
                        async move { this.list_mails(ListQuery::from_pairs(pairs)).await }
                    }
                }),
            )
            .route(
                "/api/mails",
                delete({
                    let this = Arc::clone(&self);
                    move |RawQuery(raw): RawQuery, Query(pairs): Query<Vec<(String, String)>>| {
                        let this = Arc::clone(&this);
                        async move {
                            match raw {
                                None => this
                                    .delete_all_mails()
                                    .await
                                    .map(IntoResponse::into_response),
                                Some(_) => this
                                    .delete_filtered_mails(ListQuery::from_pairs(pairs))
                                    .await
                                    .map(|count| Json(count).into_response()),
                            }
                        }
                    }
                }),
            )
            .route(
                "/api/mails/read-all",
                patch({
                    let this = Arc::clone(&self);
                    move || {
                        let this = Arc::clone(&this);
                        async move { this.mark_all_read().await }
                    }
                }),
            )
            .route(
                "/mcp",
                post({
                    let this = Arc::clone(&self);
                    move |headers: axum::http::HeaderMap, body: axum::body::Bytes| {
                        let this = Arc::clone(&this);
                        async move { crate::mcp::handle(&this, &headers, &body).await }
                    }
                }),
            )
            .route(
                "/api/mails/wait",
                get({
                    let this = Arc::clone(&self);
                    move |Query(pairs): Query<Vec<(String, String)>>| {
                        let this = Arc::clone(&this);
                        async move { this.wait_mail(pairs).await }
                    }
                }),
            )
            .route(
                "/api/mails/:id/links",
                get({
                    let this = Arc::clone(&self);
                    move |Path(id): Path<i64>| {
                        let this = Arc::clone(&this);
                        async move { this.get_links(id).await }
                    }
                }),
            )
            .route(
                "/api/mails/:id",
                get({
                    let this = Arc::clone(&self);
                    move |Path(id): Path<i64>| {
                        let this = Arc::clone(&this);
                        async move { this.get_mail(id).await }
                    }
                }),
            )
            .route(
                "/api/mails/:id",
                delete({
                    let this = Arc::clone(&self);
                    move |Path(id): Path<i64>| {
                        let this = Arc::clone(&this);
                        async move { this.delete_mail(id).await }
                    }
                }),
            )
            .route(
                "/api/mails/:id/headers",
                get({
                    let this = Arc::clone(&self);
                    move |Path(id): Path<i64>| {
                        let this = Arc::clone(&this);
                        async move { this.get_headers(id).await }
                    }
                }),
            )
            .route(
                "/api/mails/:id/checks",
                get({
                    let this = Arc::clone(&self);
                    move |Path(id): Path<i64>| {
                        let this = Arc::clone(&this);
                        async move { this.get_checks(id).await }
                    }
                }),
            )
            .route(
                "/api/mails/:id/source",
                get({
                    let this = Arc::clone(&self);
                    move |Path(id): Path<i64>| {
                        let this = Arc::clone(&this);
                        async move { this.get_source(id, false).await }
                    }
                }),
            )
            .route(
                "/api/mails/:id/download",
                get({
                    let this = Arc::clone(&self);
                    move |Path(id): Path<i64>| {
                        let this = Arc::clone(&this);
                        async move { this.get_source(id, true).await }
                    }
                }),
            )
            .route(
                "/api/mails/:id/relay",
                post({
                    let this = Arc::clone(&self);
                    move |Path(id): Path<i64>| {
                        let this = Arc::clone(&this);
                        async move { this.relay_mail(id, None).await }
                    }
                }),
            )
            .route(
                "/api/mails/:id/relay/:relay_to",
                post({
                    let this = Arc::clone(&self);
                    move |Path((id, to)): Path<(i64, String)>| {
                        let this = Arc::clone(&this);
                        async move { this.relay_mail(id, Some(to)).await }
                    }
                }),
            )
            .route(
                "/email",
                get({
                    let this = Arc::clone(&self);
                    move |Query(pairs): Query<Vec<(String, String)>>| {
                        let this = Arc::clone(&this);
                        async move { this.list_maildev(ListQuery::from_pairs(pairs)).await }
                    }
                }),
            )
            .route(
                "/email/:id",
                get({
                    let this = Arc::clone(&self);
                    move |Path(id): Path<i64>| {
                        let this = Arc::clone(&this);
                        async move { this.get_maildev(id).await }
                    }
                })
                .delete({
                    let this = Arc::clone(&self);
                    move |Path(id): Path<i64>| {
                        let this = Arc::clone(&this);
                        async move { this.delete_maildev(id).await }
                    }
                }),
            )
            .route(
                "/email/:id/html",
                get({
                    let this = Arc::clone(&self);
                    move |Path(id): Path<i64>| {
                        let this = Arc::clone(&this);
                        async move { this.get_maildev_html(id).await }
                    }
                }),
            )
            .route(
                "/email/:id/attachment/:filename",
                get({
                    let this = Arc::clone(&self);
                    move |Path((id, name)): Path<(i64, String)>| {
                        let this = Arc::clone(&this);
                        async move { this.get_maildev_attachment(id, name).await }
                    }
                }),
            )
            .route(
                "/config",
                get({
                    let outgoing_host = self.outgoing.as_ref().map(|o| o.host.clone());
                    move || config_maildev(outgoing_host.clone())
                }),
            )
            .route(
                "/email/all",
                delete({
                    let this = Arc::clone(&self);
                    move || {
                        let this = Arc::clone(&this);
                        async move { this.delete_all_mails().await.map(|()| Json(true)) }
                    }
                }),
            )
            .route(
                "/email/read-all",
                patch({
                    let this = Arc::clone(&self);
                    move || {
                        let this = Arc::clone(&this);
                        async move { this.mark_all_read().await }
                    }
                }),
            )
            .route(
                "/email/:id/source",
                get({
                    let this = Arc::clone(&self);
                    move |Path(id): Path<i64>| {
                        let this = Arc::clone(&this);
                        async move { this.get_source(id, false).await }
                    }
                }),
            )
            .route(
                "/email/:id/download",
                get({
                    let this = Arc::clone(&self);
                    move |Path(id): Path<i64>| {
                        let this = Arc::clone(&this);
                        async move { this.get_source(id, true).await }
                    }
                }),
            )
            .route(
                "/api/events",
                get({
                    let sender = self.sender.clone();
                    move || sse_events(sender.clone())
                }),
            )
            .nest_service("/api/attachments", ServeDir::new(&self.attachments_dir));
        let site = Router::new()
            .route("/", get(index))
            .fallback_service(static_files);
        let app = match &guard {
            None => data.merge(site),
            // Legacy: the browser's Basic dialog guards the UI files too.
            Some(guard) if guard.credentials.mode() == AuthMode::Basic => {
                let guard = Arc::clone(guard);
                data.merge(site)
                    .layer(middleware::from_fn(move |request, next| {
                        web_auth::require_auth(Arc::clone(&guard), request, next)
                    }))
            }
            // The UI files hold no mail and stay open, so the login page can load. `route_layer`
            // guards matched routes only: an unknown path still falls through to a 404.
            Some(guard) => {
                let login_guard = Arc::clone(guard);
                let logout_guard = Arc::clone(guard);
                let guard = Arc::clone(guard);
                data.route_layer(middleware::from_fn(move |request, next| {
                    web_auth::require_auth(Arc::clone(&guard), request, next)
                }))
                .route(
                    "/api/login",
                    post(move |body| web_auth::login(Arc::clone(&login_guard), body)),
                )
                .route(
                    "/api/logout",
                    post(move || web_auth::logout(Arc::clone(&logout_guard))),
                )
                .merge(site)
            }
        };
        // Left open: the Docker HEALTHCHECK needs no credentials, and the UI asks `/api/auth`
        // whether to show the login page.
        let app = Router::new()
            .route("/healthz", get(healthz))
            .route(
                "/api/auth",
                get(move |headers| web_auth::auth_status(guard.clone(), headers)),
            )
            .merge(app);
        if self.base_pathname.is_empty() {
            app
        } else {
            Router::new().nest_service(&self.base_pathname, app)
        }
    }

    /// Points the `/api/attachments/` URLs of a mail body under the base pathname.
    pub(crate) fn with_base_pathname_urls(&self, html: String) -> String {
        if self.base_pathname.is_empty() {
            return html;
        }
        // Replaces every occurrence, quoted or not: `<img src=cid:logo>` is stored without quotes.
        html.replace(
            "/api/attachments/",
            &format!("{}/api/attachments/", self.base_pathname),
        )
    }

    /// Imports the `.eml` files of the import directory that are not stored yet.
    async fn reload_from_directory(self: Arc<Self>) -> impl IntoResponse {
        let imported = tokio::task::spawn_blocking(move || {
            let mut handler =
                crate::mail_handler::MailinHandler::new(self.db_path.clone(), self.sender.clone())
                    .with_attachments_dir(self.attachments_dir.clone());
            crate::eml_import::import_dir(&self.eml_dir, &self.db_path, &mut handler)
        })
        .await
        .unwrap_or(0);
        axum::Json(serde_json::json!({ "imported": imported }))
    }

    /// Stored mails (all, or the one `id`), oldest first when `ascending`, with attachments
    /// and `cid:` references resolved. The raw message is read only when `with_raw`, the HTML
    /// body only when `with_html` (left empty otherwise).
    pub(crate) async fn load_mails(
        self: &Arc<Self>,
        id: Option<i64>,
        ascending: bool,
        with_raw: bool,
        with_html: bool,
    ) -> Vec<(StoredMail, Vec<u8>)> {
        let db_path = self.db_path.clone();
        let rows = tokio::task::spawn_blocking(move || {
            let conn = crate::db::open_db(&db_path).unwrap();
            let sql = format!(
                "SELECT id, from_address, from_name, to_address, to_name, subject, {}, text, date, is_read, to_list, cc_list, bcc_list, {} FROM mails WHERE (?1 IS NULL OR id = ?1) ORDER BY date {order}, id {order}",
                "html",
                if with_raw { "raw" } else { "x''" },
                order = if ascending { "ASC" } else { "DESC" },
            );
            let mut stmt = conn.prepare(&sql).unwrap();
            let mails_iter = stmt.query_map([id], |row| {
                Ok((
                    StoredMail {
                        id: row.get(0)?,
                        from_address: row.get(1)?,
                        from_name: row.get(2)?,
                        to_address: row.get(3)?,
                        to_name: row.get(4)?,
                        to: recipients_from_column(
                            row.get(10)?,
                            Some((&row.get::<_, String>(3)?, &row.get::<_, String>(4)?)),
                        ),
                        cc: recipients_from_column(row.get(11)?, None),
                        bcc: recipients_from_column(row.get(12)?, None),
                        subject: row.get(5)?,
                        html: row.get(6)?,
                        text: row.get(7)?,
                        date: row.get(8)?,
                        is_read: row.get::<_, i64>(9)? != 0,
                        attachments: Vec::new(), // Will be loaded below
                        links: Vec::new(),
                        codes: Vec::new(),
                    },
                    row.get::<_, Vec<u8>>(13)?,
                ))
            }).unwrap();
            let rows = mails_iter.map(|m| m.unwrap()).collect::<Vec<_>>();
            drop(stmt);
            (rows, read_attachments(&conn, id))
        })
        .await
        .unwrap();

        let (rows, mut attachments) = rows;
        let mut mails = Vec::new();
        for (mut mail, raw) in rows {
            mail.attachments = attachments.remove(&mail.id).unwrap_or_default();
            mail.extract();
            if !with_html {
                mail.html.clear();
            } else {
                mail.html = rewrite_cid_references(&mail.html, &mail.attachments);
                mail.html = self.with_base_pathname_urls(mail.html);
            }
            mails.push((mail, raw));
        }
        mails
    }

    /// `GET /api/mails`: every mail. With `?summary=true` the HTML body is left out (the web
    /// list uses it, `/api/mails/:id` returns the body); a `?html=` filter still reads it.
    async fn list_mails(self: Arc<Self>, query: ListQuery) -> impl IntoResponse {
        let with_html = !query.summary || query.reads_field("html");
        let mails = self
            .load_mails(None, false, query.needs_headers(), with_html)
            .await;
        let mails = query.apply(mails, |(mail, raw)| {
            let mut json = serde_json::to_value(mail).unwrap();
            if query.needs_headers() {
                json["headers"] = maildev::headers_map(raw).into();
            }
            json
        });
        let mails: Vec<Value> = mails
            .into_iter()
            .map(|(mail, _)| {
                let mut json = serde_json::to_value(mail).unwrap();
                if query.summary {
                    json.as_object_mut().unwrap().remove("html");
                }
                json
            })
            .collect();
        Json(mails)
    }

    /// `GET /api/mails/wait?<filters>&since=<id>&timeout=<s>`: the oldest mail with an id above
    /// `since` (default 0) that matches the filters, as soon as there is one: 200 and the mail,
    /// or 204 once `timeout` seconds (default 30, at most `MAX_WAIT_SECS`) have passed.
    ///
    /// The receiver is subscribed before the database is read, so a mail stored between the two
    /// steps is seen by one of them.
    async fn wait_mail(self: Arc<Self>, pairs: Vec<(String, String)>) -> Response {
        let mut since = 0;
        let mut timeout = DEFAULT_WAIT_SECS;
        let mut rest = Vec::new();
        for (key, value) in pairs {
            match key.as_str() {
                "since" => since = value.parse().unwrap_or(0),
                "timeout" => timeout = value.parse().unwrap_or(DEFAULT_WAIT_SECS),
                _ => rest.push((key, value)),
            }
        }
        let query = ListQuery::from_pairs(rest);
        match self.wait_first(since, &query, timeout, false).await {
            Some(mail) => Json(mail).into_response(),
            None => StatusCode::NO_CONTENT.into_response(),
        }
    }

    /// The oldest matching mail above `since`, waiting up to `timeout` seconds (capped at
    /// `MAX_WAIT_SECS`) for one to arrive; `None` once the time is up. With `with_headers` the
    /// mail carries its `headers` even when no filter reads them.
    pub(crate) async fn wait_first(
        self: &Arc<Self>,
        since: i64,
        query: &ListQuery,
        timeout: u64,
        with_headers: bool,
    ) -> Option<Value> {
        let deadline =
            tokio::time::Instant::now() + Duration::from_secs(timeout.min(MAX_WAIT_SECS));
        let mut receiver = self.sender.subscribe();
        let mut reread = true;
        loop {
            if reread && let Some(mail) = self.first_match_after(since, query, with_headers).await {
                return Some(mail);
            }
            reread = match tokio::time::timeout_at(deadline, receiver.recv()).await {
                Err(_) | Ok(Err(broadcast::error::RecvError::Closed)) => return None,
                // Missed events: any of them may be the mail, so read the database again.
                Ok(Err(broadcast::error::RecvError::Lagged(_))) => true,
                Ok(Ok(MailEvent::New(mail))) => mail.id > since,
                Ok(Ok(MailEvent::Delete(_))) => false,
            };
        }
    }

    /// The oldest stored mail above `since` that satisfies `query`, in the `/api/mails` shape.
    async fn first_match_after(
        self: &Arc<Self>,
        since: i64,
        query: &ListQuery,
        with_headers: bool,
    ) -> Option<Value> {
        let headers = with_headers || query.needs_headers();
        let mails = self.load_mails(None, true, headers, true).await;
        mails
            .into_iter()
            .filter(|(mail, _)| mail.id > since)
            .find_map(|(mail, raw)| {
                let mut json = serde_json::to_value(&mail).unwrap();
                if headers {
                    json["headers"] = maildev::headers_map(&raw).into();
                }
                query.matches(&json).then_some(json)
            })
    }

    /// `GET /api/mails/:id/links`: the URLs of a mail, without marking it read.
    async fn get_links(self: Arc<Self>, id: i64) -> Result<Json<Vec<String>>, StatusCode> {
        let mails = self.load_mails(Some(id), true, false, false).await;
        let (mail, _) = mails.into_iter().next().ok_or(StatusCode::NOT_FOUND)?;
        Ok(Json(mail.links))
    }

    /// MailDev `GET /email`: every mail in MailDev's shape, oldest first.
    async fn list_maildev(self: Arc<Self>, query: ListQuery) -> impl IntoResponse {
        let mails = self.load_mails(None, true, true, true).await;
        let mails: Vec<_> = mails.iter().map(|(m, raw)| maildev::mail(m, raw)).collect();
        let mails = query.apply(mails, Value::clone);
        Json(mails)
    }

    /// MailDev `GET /email/:id`.
    async fn get_maildev(self: Arc<Self>, id: i64) -> Result<Json<Value>, StatusCode> {
        let mails = self.load_mails(Some(id), true, true, true).await;
        let (mail, raw) = mails.first().ok_or(StatusCode::NOT_FOUND)?;
        Ok(Json(maildev::mail(mail, raw)))
    }

    /// MailDev `GET /email/:id/html`.
    async fn get_maildev_html(self: Arc<Self>, id: i64) -> Result<Html<String>, StatusCode> {
        let mails = self.load_mails(Some(id), true, false, true).await;
        let (mail, _) = mails.into_iter().next().ok_or(StatusCode::NOT_FOUND)?;
        Ok(Html(mail.html))
    }

    /// MailDev `GET /email/:id/attachment/:filename`.
    async fn get_maildev_attachment(
        self: Arc<Self>,
        id: i64,
        filename: String,
    ) -> Result<impl IntoResponse, StatusCode> {
        let attachments = self.load_attachments_for_mail(id).await;
        let found = attachments
            .into_iter()
            .find(|a| a.filename == filename)
            .ok_or(StatusCode::NOT_FOUND)?;
        let stored = found.file_url.rsplit('/').next().unwrap_or_default();
        let bytes =
            fs::read(self.attachments_dir.join(stored)).map_err(|_| StatusCode::NOT_FOUND)?;
        Ok((
            [
                (header::CONTENT_TYPE, found.content_type),
                (
                    header::CONTENT_DISPOSITION,
                    format!("inline; filename=\"{}\"", found.filename.replace('"', "")),
                ),
            ],
            bytes,
        ))
    }

    /// MailDev `DELETE /email/:id`: answers `true`, like MailDev.
    async fn delete_maildev(self: Arc<Self>, id: i64) -> Result<Json<bool>, StatusCode> {
        if self
            .load_mails(Some(id), true, false, false)
            .await
            .is_empty()
        {
            return Err(StatusCode::NOT_FOUND);
        }
        self.delete_mail(id).await?;
        Ok(Json(true))
    }

    async fn load_attachments_for_mail(&self, mail_id: i64) -> Vec<Attachment> {
        let db_path = self.db_path.clone();
        tokio::task::spawn_blocking(move || {
            let conn = crate::db::open_db(&db_path).unwrap();
            read_attachments(&conn, Some(mail_id))
                .remove(&mail_id)
                .unwrap_or_default()
        })
        .await
        .unwrap()
    }

    pub(crate) async fn delete_mail(
        self: Arc<Self>,
        id: i64,
    ) -> Result<(), axum::http::StatusCode> {
        let db_path = self.db_path.clone();
        let attachments_dir = self.attachments_dir.clone();
        tokio::task::spawn_blocking(move || {
            delete_mail_and_attachments(&db_path, &attachments_dir, id)
                .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)
        })
        .await
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)??;
        let _ = self.sender.send(MailEvent::Delete(Some(id)));
        Ok(())
    }

    /// Mark every mail as read and return how many were unread.
    async fn mark_all_read(self: Arc<Self>) -> Result<Json<usize>, axum::http::StatusCode> {
        let db_path = self.db_path.clone();
        tokio::task::spawn_blocking(move || {
            let conn = crate::db::open_db(&db_path)
                .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
            conn.execute("UPDATE mails SET is_read = 1 WHERE is_read = 0", [])
                .map(Json)
                .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)
        })
        .await
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?
    }

    async fn get_headers(
        self: Arc<Self>,
        id: i64,
    ) -> Result<Json<Vec<Header>>, axum::http::StatusCode> {
        let db_path = self.db_path.clone();
        tokio::task::spawn_blocking(move || {
            let conn = crate::db::open_db(&db_path)
                .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
            let raw: Vec<u8> = conn
                .query_row("SELECT raw FROM mails WHERE id = ?", [id], |row| row.get(0))
                .map_err(|_| axum::http::StatusCode::NOT_FOUND)?;
            Ok(Json(parse_headers(&raw)))
        })
        .await
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?
    }

    /// `DELETE /api/mails?<filters>`: deletes the mails `GET` with the same filters returns and
    /// answers how many. A query without a usable filter, or with an empty value, is a `400`.
    async fn delete_filtered_mails(
        self: Arc<Self>,
        query: ListQuery,
    ) -> Result<usize, axum::http::StatusCode> {
        if !query.has_filters() || query.has_empty_filter() {
            return Err(axum::http::StatusCode::BAD_REQUEST);
        }
        let mails = self
            .load_mails(
                None,
                false,
                query.needs_headers(),
                query.reads_field("html"),
            )
            .await;
        let ids: Vec<i64> = mails
            .iter()
            .filter(|(mail, raw)| {
                let mut json = serde_json::to_value(mail).unwrap();
                if query.needs_headers() {
                    json["headers"] = maildev::headers_map(raw).into();
                }
                query.matches(&json)
            })
            .map(|(mail, _)| mail.id)
            .collect();
        let db_path = self.db_path.clone();
        let attachments_dir = self.attachments_dir.clone();
        let to_delete = ids.clone();
        tokio::task::spawn_blocking(move || {
            to_delete
                .into_iter()
                .try_for_each(|id| delete_mail_and_attachments(&db_path, &attachments_dir, id))
                .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)
        })
        .await
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)??;
        for id in &ids {
            let _ = self.sender.send(MailEvent::Delete(Some(*id)));
        }
        Ok(ids.len())
    }

    async fn get_checks(
        self: Arc<Self>,
        id: i64,
    ) -> Result<Json<Vec<crate::checks::Check>>, axum::http::StatusCode> {
        let db_path = self.db_path.clone();
        tokio::task::spawn_blocking(move || {
            let conn = crate::db::open_db(&db_path)
                .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
            let raw: Vec<u8> = conn
                .query_row("SELECT raw FROM mails WHERE id = ?", [id], |row| row.get(0))
                .map_err(|_| axum::http::StatusCode::NOT_FOUND)?;
            Ok(Json(crate::checks::run(&raw)))
        })
        .await
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?
    }

    pub(crate) async fn delete_all_mails(self: Arc<Self>) -> Result<(), axum::http::StatusCode> {
        let db_path = self.db_path.clone();
        let attachments_dir = self.attachments_dir.clone();
        tokio::task::spawn_blocking(move || {
            delete_all_mails_and_attachments(&db_path, &attachments_dir)
                .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)
        })
        .await
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)??;
        let _ = self.sender.send(MailEvent::Delete(None));
        Ok(())
    }

    /// The raw RFC 822 message: inline text for the source view, an `<id>.eml` file for download.
    async fn get_source(
        self: Arc<Self>,
        id: i64,
        download: bool,
    ) -> Result<impl IntoResponse, axum::http::StatusCode> {
        let db_path = self.db_path.clone();
        let raw: Vec<u8> = tokio::task::spawn_blocking(move || {
            let conn = crate::db::open_db(&db_path)
                .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
            conn.query_row("SELECT raw FROM mails WHERE id = ?", [id], |row| row.get(0))
                .map_err(|err| match err {
                    rusqlite::Error::QueryReturnedNoRows => axum::http::StatusCode::NOT_FOUND,
                    _ => axum::http::StatusCode::INTERNAL_SERVER_ERROR,
                })
        })
        .await
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)??;

        let (content_type, disposition) = if download {
            (
                "message/rfc822",
                format!("attachment; filename=\"{id}.eml\""),
            )
        } else {
            ("text/plain; charset=utf-8", "inline".to_string())
        };
        Ok((
            [
                (axum::http::header::CONTENT_TYPE, content_type.to_string()),
                (axum::http::header::CONTENT_DISPOSITION, disposition),
            ],
            raw,
        ))
    }

    /// Send the raw message through the outgoing SMTP server: to `relay_to` when given, else to
    /// the original recipients (to, cc and bcc).
    async fn relay_mail(
        self: Arc<Self>,
        id: i64,
        relay_to: Option<String>,
    ) -> Result<(), (axum::http::StatusCode, String)> {
        use axum::http::StatusCode;
        let Some(outgoing) = self.outgoing.clone() else {
            return Err((
                StatusCode::CONFLICT,
                "Relay is not configured: set OUTGOING_HOST".to_string(),
            ));
        };
        let db_path = self.db_path.clone();
        let (from, raw, to_list, cc_list, bcc_list, to_address) =
            tokio::task::spawn_blocking(move || {
                let conn = crate::db::open_db(&db_path)?;
                conn.query_row(
                    "SELECT from_address, raw, to_list, cc_list, bcc_list, to_address FROM mails WHERE id = ?",
                    [id],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, Vec<u8>>(1)?,
                            row.get::<_, Option<String>>(2)?,
                            row.get::<_, Option<String>>(3)?,
                            row.get::<_, Option<String>>(4)?,
                            row.get::<_, String>(5)?,
                        ))
                    },
                )
            })
            .await
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
            .map_err(|e| match e {
                rusqlite::Error::QueryReturnedNoRows => {
                    (StatusCode::NOT_FOUND, "Mail not found".to_string())
                }
                e => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
            })?;

        let recipients = match relay_to {
            Some(to) => vec![to],
            None => {
                let mut all = recipients_from_column(to_list, Some((&to_address, "")));
                all.extend(recipients_from_column(cc_list, None));
                all.extend(recipients_from_column(bcc_list, None));
                all.into_iter().map(|r| r.address).collect()
            }
        };
        outgoing
            .relay(&from, &recipients, &raw)
            .await
            .map_err(|e| match e {
                RelayError::Invalid(msg) => (StatusCode::BAD_REQUEST, msg),
                RelayError::Send(msg) => (StatusCode::BAD_GATEWAY, msg),
            })
    }

    async fn get_mail(
        self: Arc<Self>,
        id: i64,
    ) -> Result<Json<StoredMail>, axum::http::StatusCode> {
        let db_path = self.db_path.clone();
        let mail_result = tokio::task::spawn_blocking(move || {
            let conn = crate::db::open_db(&db_path)
                .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
            let mut stmt = conn
                .prepare(
                    "SELECT id, from_address, from_name, to_address, to_name, subject, html, text, date, is_read, to_list, cc_list, bcc_list FROM mails WHERE id = ?",
                )
                .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
            let mail = stmt
                .query_row([id], |row| {
                    Ok(StoredMail {
                        id: row.get(0)?,
                        from_address: row.get(1)?,
                        from_name: row.get(2)?,
                        to_address: row.get(3)?,
                        to_name: row.get(4)?,
                        to: recipients_from_column(
                            row.get(10)?,
                            Some((&row.get::<_, String>(3)?, &row.get::<_, String>(4)?)),
                        ),
                        cc: recipients_from_column(row.get(11)?, None),
                        bcc: recipients_from_column(row.get(12)?, None),
                        subject: row.get(5)?,
                        html: row.get(6)?,
                        text: row.get(7)?,
                        date: row.get(8)?,
                        is_read: row.get::<_, i64>(9)? != 0,
                        attachments: Vec::new(), // Will be loaded below
                        links: Vec::new(),
                        codes: Vec::new(),
                    })
                })
                .map_err(|_| axum::http::StatusCode::NOT_FOUND)?;

            // Mark as read
            conn.execute("UPDATE mails SET is_read = 1 WHERE id = ?", [id])
                .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
            Ok::<StoredMail, axum::http::StatusCode>(mail)
        })
        .await
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;

        let mut mail = mail_result?;
        mail.extract();

        // Load attachments for this mail
        mail.attachments = self.load_attachments_for_mail(id).await;
        mail.html = rewrite_cid_references(&mail.html, &mail.attachments);
        mail.html = self.with_base_pathname_urls(mail.html);

        Ok(Json(mail))
    }
}

/// Attachments of every mail, or of the one `mail_id`, grouped by mail in one query. Within a
/// mail they keep insertion order, which `rewrite_cid_references` relies on.
fn read_attachments(
    conn: &rusqlite::Connection,
    mail_id: Option<i64>,
) -> HashMap<i64, Vec<Attachment>> {
    let mut stmt = conn
        .prepare(
            "SELECT id, mail_id, filename, content_type, content_disposition, size_bytes, file_url, content_id FROM attachments WHERE (?1 IS NULL OR mail_id = ?1) ORDER BY id",
        )
        .unwrap();
    let rows = stmt
        .query_map([mail_id], |row| {
            Ok(Attachment {
                id: row.get(0)?,
                mail_id: row.get(1)?,
                filename: row.get(2)?,
                content_type: row.get(3)?,
                content_disposition: row.get(4)?,
                size_bytes: row.get(5)?,
                file_url: row.get(6)?,
                content_id: row.get(7)?,
            })
        })
        .unwrap();
    let mut by_mail: HashMap<i64, Vec<Attachment>> = HashMap::new();
    for attachment in rows {
        let attachment = attachment.unwrap();
        by_mail
            .entry(attachment.mail_id)
            .or_default()
            .push(attachment);
    }
    by_mail
}

/// Delete a mail, its attachment rows and the attachment files on disk. Foreign keys are
/// enforced so the `attachments` rows go with the `mails` row.
fn delete_mail_and_attachments(
    db_path: &str,
    attachments_dir: &std::path::Path,
    id: i64,
) -> Result<(), rusqlite::Error> {
    let conn = crate::db::open_db(db_path)?;

    let file_urls: Vec<String> = {
        let mut stmt =
            conn.prepare("SELECT file_url, content_id FROM attachments WHERE mail_id = ?")?;
        let rows = stmt.query_map([id], |row| row.get(0))?;
        rows.collect::<Result<_, _>>()?
    };

    conn.execute("DELETE FROM mails WHERE id = ?", [id])?;

    for file_url in file_urls {
        let file_name = file_url.rsplit('/').next().unwrap_or_default();
        if file_name.is_empty() {
            continue;
        }
        let path = attachments_dir.join(file_name);
        if let Err(err) = fs::remove_file(&path)
            && err.kind() != std::io::ErrorKind::NotFound
        {
            Logger::global().error(format!(
                "Could not delete attachment {}: {err}",
                path.display()
            ));
        }
    }

    Ok(())
}

/// Empty the mails and attachments tables, then remove every file of the attachments directory.
fn delete_all_mails_and_attachments(
    db_path: &str,
    attachments_dir: &std::path::Path,
) -> Result<(), rusqlite::Error> {
    let conn = crate::db::open_db(db_path)?;
    conn.execute("DELETE FROM mails", [])?;

    let entries = match fs::read_dir(attachments_dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(err) => {
            Logger::global().error(format!(
                "Could not read {}: {err}",
                attachments_dir.display()
            ));
            return Ok(());
        }
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && let Err(err) = fs::remove_file(&path)
        {
            Logger::global().error(format!(
                "Could not delete attachment {}: {err}",
                path.display()
            ));
        }
    }
    Ok(())
}

/// Points the page's own `<base href="/">` at the base pathname, so the relative `api/...` URLs
/// of the UI follow the prefix.
pub(crate) fn with_base_href(index_html: &str, base_pathname: &str) -> String {
    index_html.replacen(
        "<base href=\"/\"",
        &format!("<base href=\"{base_pathname}/\""),
        1,
    )
}

/// 200 for a client route of the web UI, 404 for a path that names a file (its last segment has
/// an extension, like `/assets/app.js`) or the API.
pub(crate) fn spa_fallback_status(path: &str) -> StatusCode {
    let is_api = path == "/api" || path.starts_with("/api/");
    let names_a_file = path
        .rsplit('/')
        .next()
        .is_some_and(|last| last.contains('.'));
    if is_api || names_a_file {
        StatusCode::NOT_FOUND
    } else {
        StatusCode::OK
    }
}

async fn spa_fallback(base_pathname: &str) -> Html<String> {
    let static_path = std::env::var("STATIC_DIR").unwrap_or_else(|_| "/app/public".to_string());
    let index_path = format!("{}/index.html", static_path);

    match fs::read_to_string(&index_path) {
        Ok(content) => Html(with_base_href(&content, base_pathname)),
        Err(_) => Html(
            "<!DOCTYPE html><html><head><title>404 - Not Found</title></head><body><h1>404 - Not Found</h1><p>The requested page could not be found.</p></body></html>"
                .to_string(),
        ),
    }
}

async fn sse_events(
    sender: broadcast::Sender<MailEvent>,
) -> Sse<impl Stream<Item = Result<Event, axum::Error>>> {
    let mut rx = sender.subscribe();
    let stream = async_stream! {
        while let Ok(event) = rx.recv().await {
            let (name, json) = event.to_sse();
            yield Ok(Event::default().event(name).data(json));
        }
    };
    Sse::new(stream).keep_alive(KeepAlive::default())
}

/// Liveness probe, same answer as MailDev: the JSON value `true`.
async fn healthz() -> impl IntoResponse {
    (
        [(axum::http::header::CONTENT_TYPE, "application/json")],
        "true",
    )
}

/// Runtime settings the web UI shows on its home page: version, real ports and active options.
/// `smtpTls`, `smtpAuth` and `autoRelay` read the variables startup already validated.
async fn config(relay: bool) -> impl IntoResponse {
    let var =
        |name: &str, default: &str| std::env::var(name).unwrap_or_else(|_| default.to_string());
    let on = |name: &str| matches!(var(name, "").as_str(), "true" | "1");
    let auto_relay = !matches!(var("AUTO_RELAY", "").as_str(), "" | "false" | "0");
    Json(serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "smtpPort": var("SMTP_PORT", "1025"),
        "apiPort": var("API_PORT", "1080"),
        "options": {
            "staticDir": var("STATIC_DIR", "/app/public"),
            "relay": relay,
            "autoRelay": relay && auto_relay,
            "smtpTls": on("INCOMING_SECURE"),
            "smtpAuth": crate::smtp_server::Credentials::from_env().is_some(),
            "faultRules": crate::faults::FaultRules::path_from_env(),
        },
    }))
}

/// `GET /config` as MailDev 2.2.1 answers it.
async fn config_maildev(outgoing_host: Option<String>) -> impl IntoResponse {
    let smtp_port = std::env::var("SMTP_PORT")
        .ok()
        .and_then(|port| port.parse::<u16>().ok())
        .unwrap_or(1025);
    Json(serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "smtpPort": smtp_port,
        "isOutgoingEnabled": outgoing_host.is_some(),
        "outgoingHost": outgoing_host,
    }))
}
