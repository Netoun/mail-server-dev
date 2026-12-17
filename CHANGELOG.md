# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.6.3] - 2026-12-17

### Changed

- Auto-open also opens the latest mail when the inbox is loaded on its home page.

## [0.6.2] - 2026-12-17

### Changed

- Deleting a mail opens the next one in the list (the previous one when it was the last) instead of
  going back to the home page. With a search, it stays within the results.

### Fixed

- The inbox no longer hangs after about six full page loads in Chrome: each page kept in the
  back/forward cache held its event stream open, until the browser's limit of 6 connections per
  host was reached. Up to 0.6.0, every click on a mail was such a page load.

## [0.6.1] - 2026-12-16

### Added

- The home page has a setup window, `.env` first, then Compose, a test mail sent with curl, and
  reading mail from tests through the REST API. Above each snippet sit the options it depends on
  (SMTP login, TLS, inbox login, open to the network, keeping mail, relay, auto-relay): they start
  as this server runs, rewrite every snippet, and the lines they add light up for a moment.
  Compose warns when the inbox is open to the network without a login. The page also shows how
  many mails came in, with a link to the latest. `GET /api/config` now reports `smtpTls`,
  `smtpAuth` and `autoRelay`.

### Changed

- The home page drops its gradient hero card, and no longer claims that nothing leaves your
  machine (the server is often shared across a team's machines).
- Every row of the mail list sits on a light tint, read or not.
- The mail preview sits on a flat dark field instead of a violet gradient, the subject is smaller,
  and the Source and Headers tabs lose their size and count (the size stays in the mail details).
- Notify and Auto-open show a tinted background when they are on.
- The view (HTML, Text, Source, Headers) and the preview width carry over from one mail to the next.

### Fixed

- Clicking a mail in the list no longer reloads the whole page, which flashed white: the sidebar
  stopped the click before the router could handle it.
- Opening another mail keeps the current one on screen until the next one has loaded, instead of
  flashing "Loading…" and rebuilding the preview.
- The preview no longer flashes white between two mails: the next one loads in a hidden frame and
  replaces the previous one once it is ready, or after 300 ms when an image is slow to answer.
- The mail list no longer shows "No mail yet." for a frame before its mails on load.
- The header's green dot follows the event stream: it turns grey with "Offline" when the connection
  to the server is lost, and the list reloads once it is back.

## [0.6.0] - 2026-12-16

### Added

- A Checks tab and `GET /api/mails/:id/checks`: static checks of a mail (links to localhost or private
  addresses, HTML over 102 KB, missing `List-Unsubscribe`, text part, `Message-ID` or `Date`, `img`
  without `alt`, `<html>` without `lang`, `cid:` without attachment). No network call.
- An MCP server on `POST /mcp` (Streamable HTTP, stateless) for coding agents: `list_mails`,
  `search_mails`, `wait_for_mail`, `get_links` and `delete_mails`. It returns structured data (sender,
  subject, links, codes, headers); the raw body only with `include_body`, flagged as untrusted. It
  follows `WEB_USER`/`WEB_PASS` and `BASE_PATHNAME`, and is absent with `DISABLE_WEB`.
- `GET /api/mails/wait?<filters>&since=<id>&timeout=<s>` answers as soon as a matching mail
  arrives (200 and the mail, or 204 after the timeout, 60 s at most), so tests stop polling.
  Mails also carry `links[]` and `codes[]` (one-time code candidates), and
  `GET /api/mails/:id/links` lists the URLs of a mail.
- SMTP fault injection: `SMTP_FAULT_RULES` points to a JSON file of `{"match", "reply", "delay_ms"}` rules applied to each `RCPT TO` (`*` wildcard, last match wins) to answer with an error code and/or after a delay. A rejected recipient is not stored. The file shows in `GET /api/config` and on the home page; an invalid file stops startup.
- `DELETE /api/mails?<filters>` deletes the mails `GET /api/mails?<filters>` returns (attachments included), answers how many and broadcasts a `delete` event per mail; a query without a filter or with an empty value is a `400`, and `DELETE /api/mails` alone still deletes everything.
- A `prefers-color-scheme: dark` toggle on the HTML view forces the mail's dark rules on and its light rules off, so a dark template can be checked; a mail without them looks the same in both positions.

## [0.5.0] - 2026-12-10

### Added

- A login page with a session cookie when `WEB_USER` and `WEB_PASS` are set, and a sign-out button.
  The API still accepts HTTP Basic. `WEB_AUTH=basic` keeps the browser's Basic dialog instead.
  The page shows sample mail beside the form, fades in and shakes on a wrong password (motion off
  with reduced motion).

### Changed

- With `WEB_USER` and `WEB_PASS` set, the UI files (not the mail) load without credentials so the
  login page can show, and the browser's own requests get a 401 without a Basic challenge.

## [0.4.0] - 2026-12-10

### Added

- The inbox list shows how many attachments a mail has, and says "No mail yet." when it is empty.
- The home page shows the SMTP host and port with `docker-compose.yml` and `.env` snippets, each with a Copy button where the browser allows clipboard access (https or localhost).

### Changed

- New look for the web UI:
  - A new mark, `<v>`: an envelope flap between two code chevrons, in the favicon, the README and the header.
  - Geist and Geist Mono replace Exo 2, bundled with the app (no font CDN). The image gains about 147 KB of font files; a browser loads only the Latin ones, about 52 KB.
  - The list and mail page are light, and the received mail is framed on a dark stage. Dark mode is unchanged in how it is chosen.
- The header shows the SMTP port the server listens on and its version. Notify and Auto-open are toggle buttons instead of a settings menu.
- The mail page shows the sender's name and address and the mail size, and no longer adds an invented "Signature" footer.
- Headers is a fourth view next to HTML, Text and Source, with the header count. Download .eml is available in every view.
- Attachments are download links showing name and size; the content type shows on hover.
- List times read "now", then the time today, then the date, instead of "a few seconds ago". A mail stays highlighted during its first minute while unread.
- The Delete all button reads "Delete all"; the browser notification title is "New mail".

### Fixed

- The HTML body of a mail shows at its full height and the page scrolls, instead of a small box that scrolled on its own.
- Mail rows are links: they take keyboard focus, open with Enter, and open in a new tab with a middle click.
- Opening a mail updates its unread dot and the unread count in the tab title right away.
- A mail deleted while open says so at once instead of loading for several seconds and then showing an error.
- The theme menu closes on Escape and when its button is clicked again.
- The "mail-server-dev" title in the header links back to the home page.
- Opening or reloading a mail's address (`/mail/3`) answers 200 instead of 404, so proxies, monitoring and browser tools no longer report an error. A missing file (`/assets/missing.js`) or API path still answers 404.
- The font is applied: Exo 2 was never loaded, so the UI fell back to the system font.

## [0.3.1] - 2026-12-05

### Changed

- Smaller server binary and Docker image: the release profile builds with `opt-level = "s"`, fat LTO and one codegen unit (static binary 8.6 MB → 4.8 MB on amd64, 7.6 MB → 4.3 MB on arm64, together with the change below; compressed image 3.9 MB → 2.4 MB).
- HTTPS (`HTTPS=true`) serves HTTP/1.1 only: HTTP/2 was never negotiated (no ALPN), and dropping it removes the `h2` crate from the binary. Plain HTTP is unchanged.
- `GET /api/mails?summary=true` leaves out each mail's `html` body (`?html=` filters still apply), and the inbox list uses it: about 11 times less JSON. Without `summary`, `GET /api/mails` still returns the bodies, as do `GET /api/mails/:id` and MailDev's `GET /email`.
- `GET /api/mails` and `GET /email` read every mail's attachments in one query instead of opening a database connection per mail: for 1000 mails, `GET /api/mails` is about 9 times faster and `GET /email` about twice as fast.

### Fixed

- Concurrent SMTP deliveries no longer fail with `451 Aborted: local error in processing` on a busy host. SQLite now runs in WAL mode with `synchronous=NORMAL` and a 30 s busy timeout, so reading the inbox no longer blocks storing a mail. The database gains `mails.db-wal` and `mails.db-shm` files next to it, and a power loss (not a server crash) can drop the last mails received.

## [0.3.0] - 2026-12-04

### Added

- MailDev configuration aliases: `MAILDEV_*` variables (`MAILDEV_SMTP_PORT`, `MAILDEV_WEB_PORT`, ...) and CLI flags (`--smtp`, `--web`, `--ip`, `--web-ip`, `--base-pathname`, ...) set the matching options; the server's own variables keep priority, options without an equivalent are ignored with a warning. The Docker image no longer pins `API_PORT` and `SMTP_PORT`, uses an `ENTRYPOINT` so flags can be passed to `docker run`, and its healthcheck follows them.
- `BASE_PATHNAME` (for example `/mail`) serves the UI, the API, the event stream, the attachments and `/healthz` under that prefix, as MailDev's `--base-pathname`; routes outside it answer 404 and the web UI uses only relative URLs. Unset, nothing changes.
- MailDev 2.2.1 routes `GET /email`, `GET /email/:id`, `GET /email/:id/html`, `GET /email/:id/attachment/:filename` and `DELETE /email/:id`, plus `skip` and `?field=value` filters (`subject=...`, `headers.x-tag=...`) on them and on `/api/mails`.
- MailDev routes `DELETE /email/all`, `PATCH /email/read-all`, `GET /email/:id/source`, `GET /email/:id/download` and `GET /config`, next to the `/api/` ones.
- HTTPS for the web interface: `HTTPS=true` with `HTTPS_CERT` and `HTTPS_KEY` (PEM files) serves the UI, API and event stream over TLS, as MailDev's `--https`, `--https-cert` and `--https-key`; a missing or unreadable file stops startup with a clear message. Without them it stays HTTP.
- `SMTP_HOST` and `WEB_HOST` (default `SMTP_HOST`) set the listening addresses, as MailDev's `--ip` and `--web-ip`; the default is now `::` (IPv4 and IPv6) instead of `0.0.0.0`, falling back to `0.0.0.0` where IPv6 is unavailable.
- `DISABLE_WEB` (`true` or `1`) starts the SMTP server alone, as MailDev's `--disable-web`: no web inbox, no REST API and no HTTP port; the Docker `HEALTHCHECK` then checks that SMTP accepts connections instead of `GET /healthz`.
- HTTP Basic auth on the web interface: `WEB_USER` and `WEB_PASS` protect the UI, the API, the event stream and the attachments (401 with `WWW-Authenticate: Basic` otherwise), as MailDev's `--web-user` and `--web-pass`. `/healthz` stays open for the Docker HEALTHCHECK. Without them nothing changes.
- `HIDE_EXTENSIONS` (comma separated, e.g. `8BITMIME,AUTH`) removes these extensions from the SMTP EHLO reply, as MailDev's `--hide-extensions`; names the server does not announce, such as `STARTTLS` or `PIPELINING`, are ignored.
- `INCOMING_SECURE`, `INCOMING_CERT` and `INCOMING_KEY` serve SMTP over implicit TLS (PEM files), as MailDev's `--incoming-secure`, `--incoming-cert` and `--incoming-key`. STARTTLS is never announced; a missing or unreadable certificate or key stops startup with a clear message.
- Auto-relay: `AUTO_RELAY` (`true`, or an address to relay every mail to) relays each received mail through the outgoing server, as MailDev's `--auto-relay`; `AUTO_RELAY_RULES` points to a JSON array of `{"allow": pattern}` / `{"deny": pattern}` with `*` wildcards, the last matching rule wins and an address matching none is allowed. An invalid rules file stops the server at startup.
- `DATA_DIR` sets where `mails.db` and `attachments/` live; `.eml` files in `DATA_DIR/eml/` are imported at startup and by `GET /reloadMailsFromDirectory`, without duplicates.
- SMTP AUTH (PLAIN and LOGIN, without TLS): `INCOMING_USER` and `INCOMING_PASS` require it with these credentials, as MailDev's `--incoming-user` and `--incoming-pass`. Without them, AUTH is offered and accepts any credentials, and mail without AUTH is still accepted. The SMTP server now runs on `mailin` directly instead of `mailin-embedded`.
- Relay: `OUTGOING_HOST`, `OUTGOING_PORT`, `OUTGOING_USER`, `OUTGOING_PASS`, `OUTGOING_SECURE` configure an outgoing SMTP server; `POST /api/mails/:id/relay[/:relay_to]` sends the raw message to the original recipients or to `relay_to`, and the mail view gets "Relay" (with confirmation) and "Relay to..." buttons. Without `OUTGOING_HOST` relaying is disabled (409, buttons disabled, `options.relay` false in `/api/config`).
- `LOG_LEVEL` (`silent`, `normal`, `verbose`; default `normal`, the previous output) and `LOG_MAIL_CONTENTS` (logs the JSON of each received mail), as MailDev's `--silent`, `--verbose` and `--log-mail-contents`.
- Settings menu in the header: "Browser notifications" (permission asked only when ticked, click on a notification opens the mail) and "Open new mail" (navigates to each new mail), both kept in localStorage. The notification permission is no longer requested on load.
- Width selector (100 %, 1440 to 320 px) on the HTML view, and `device-width` media queries rewritten to `width`.
- Inline images: the HTML of a mail has its `cid:` references rewritten to `/api/attachments/...`, and every attachment exposes its `content_id` (stored in a new column, added to existing databases on startup).
- `GET /api/config` (version, SMTP and API ports, active options); the home page now shows the real SMTP port, the version and SMTP client settings to copy.
- "Mark all as read" button in the inbox and `PATCH /api/mails/read-all`, which marks every mail read and returns how many were unread.
- `GET /healthz` (answers `true`, as MailDev does) and `server healthcheck`, which the Docker image
  now runs as its `HEALTHCHECK` every 10 s.
- SSE events are now typed: `mail` for a new mail, `delete` (`{"id": N}` or `{"id": "all"}`) for a deletion, so every open tab drops deleted mails without a reload.
- Web: a "Search..." field in the sidebar filters the mail list client-side on subject, sender, recipients and text.
- "Delete all emails" button in the inbox (second click within 2 s confirms) and
  `DELETE /api/mails`, which empties mails, attachment rows and attachment files.
- The raw RFC 822 message of every mail is stored (`raw` column, added to existing databases
  on startup; older mails have it empty).
- `GET /api/mails/:id/headers` returns every header of a mail (key/value, repeated and folded
  ones included) read from the stored raw message, and the mail detail has a Headers tab.
- HTML / Text switch in the mail detail; a button is disabled when the mail has no such part.
- `GET /api/mails/:id/source` (raw message) and `GET /api/mails/:id/download` (`<id>.eml`,
  `message/rfc822`), and a "Source (size)" tab with a Download button in the mail detail.
- Every To and Cc recipient is stored, and Bcc is derived from the SMTP envelope (`RCPT TO`
  absent from the headers); the API returns `to`, `cc` and `bcc`, the list shows « first To +N »
  and the detail shows Cc and Bcc when present. Older mails keep their first To.
- MIT `LICENSE` file, package metadata and community files (contributing guide, code of
  conduct, security policy, issue and pull request templates).
- Images are also published to `ghcr.io/netoun/mail-server-dev`, and every push to `main`
  publishes an `edge` tag.
- Neutral sample emails (`packages/examples`): welcome, sign-in link, and an invoice with CSV
  and JSON attachments.

### Changed

- The image builds from the locked Cargo workspace on a pinned stable Rust toolchain, and
  carries OCI labels.
- The web app is named mail-server-dev and ships its own favicon.
- CI runs rustfmt, clippy, tests, lint, format, type check and knip.

### Removed

- The branded sample templates copied from the react-email starter.

### Fixed

- The server stops cleanly on SIGTERM and SIGINT (exit code 0), so `docker stop` no longer waits
  for the 10 s SIGKILL.
- Deleting a mail removes its attachment rows and the attachment files from `attachments/`;
  before, the files stayed on disk and accumulated.
- Text and HTML attachments are stored under their file name; before, they took their body as
  the name, which broke the download link and could crash the SMTP worker.
- Messages without Subject, Date or To, or that fail to parse, get an SMTP error reply instead
  of panicking a worker thread; four such messages used to leave the server unresponsive.

### Security

- The API no longer sends `Access-Control-Allow-Origin: *`, which let any web page open in the
  browser read the captured mail.
- Mail HTML renders in a sandboxed iframe, so a received message can no longer run script in
  the inbox.

## [0.2.0] - 2025-10-31

### Changed

- Version bump only; first version published on Docker Hub (`0.2.0`, `0.2`, `0`, `latest`).

## [0.1.0] - 2025-10-31

### Added

- SMTP server on port 1025 that stores every message in SQLite.
- REST API and server-sent events on port 1080, and a web inbox to read and delete
  mail, with light and dark themes.
- Attachments stored on disk and served by the API.
- Multi-arch Docker image (`linux/amd64`, `linux/arm64`).

[Unreleased]: https://github.com/Netoun/mail-server-dev/compare/v0.6.3...HEAD
[0.6.3]: https://github.com/Netoun/mail-server-dev/compare/v0.6.2...v0.6.3
[0.6.2]: https://github.com/Netoun/mail-server-dev/compare/v0.6.1...v0.6.2
[0.6.1]: https://github.com/Netoun/mail-server-dev/compare/v0.6.0...v0.6.1
[0.6.0]: https://github.com/Netoun/mail-server-dev/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/Netoun/mail-server-dev/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/Netoun/mail-server-dev/compare/v0.3.1...v0.4.0
[0.3.1]: https://github.com/Netoun/mail-server-dev/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/Netoun/mail-server-dev/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/Netoun/mail-server-dev/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/Netoun/mail-server-dev/releases/tag/v0.1.0
