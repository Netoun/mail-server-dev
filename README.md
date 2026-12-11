# <img src="packages/web/public/favicon.svg" width="32" height="32" alt="" align="top"> mail-server-dev

[![CI](https://github.com/Netoun/mail-server-dev/actions/workflows/ci.yml/badge.svg)](https://github.com/Netoun/mail-server-dev/actions/workflows/ci.yml)
[![Docker Pulls](https://img.shields.io/docker/pulls/netoun/mail-server-dev)](https://hub.docker.com/r/netoun/mail-server-dev)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](./LICENSE)

A local SMTP server and web inbox for development. Point your app at it, and every mail it sends
lands in a browser tab instead of a real mailbox. It ships as a single static binary in a ~10 MB
Docker image.

## Features

- **SMTP on port 1025** accepts every message, with no relaying. AUTH PLAIN/LOGIN is offered and
  accepts any credentials, or only yours when `INCOMING_USER` and `INCOMING_PASS` are set.
- **Web inbox on port 1080** shows each mail's HTML body, sender, recipient and attachments, with
  a plain-text preview in the list.
- **Live updates**: new mail appears without a reload (server-sent events), with an optional
  desktop notification and an unread count in the tab title.
- **Attachments** are stored and downloadable.
- **Delete** mail from the inbox. Light and dark themes.

## Quick start

```bash
docker run --rm -p 127.0.0.1:1080:1080 -p 127.0.0.1:1025:1025 netoun/mail-server-dev
```

Open <http://localhost:1080> and configure your app's SMTP client:

| Setting  | Value                                             |
| -------- | ------------------------------------------------- |
| Host     | `localhost`                                       |
| Port     | `1025`                                            |
| Security | none (no TLS; any username and password, or none) |

Images are on Docker Hub (`netoun/mail-server-dev`), and on GHCR
(`ghcr.io/netoun/mail-server-dev`) from the next release on, for `linux/amd64` and `linux/arm64`. Tags: `latest` and `X.Y.Z` / `X.Y` / `X` for releases,
`edge` for the current `main`.

With Docker Compose, next to your app:

```yaml
services:
  mail:
    image: netoun/mail-server-dev
    ports:
      - "127.0.0.1:1080:1080"
      - "127.0.0.1:1025:1025"
```

From another container in the same Compose project, the SMTP host is `mail`, port `1025`.

> [!WARNING]
> The inbox is open unless you set `WEB_USER` and `WEB_PASS` (a login page, see `WEB_AUTH`). Anyone who can
> reach port 1080 can read the captured mail, so publish the ports on `127.0.0.1` as above and
> never expose them to the internet.
>
> With the default `WEB_AUTH=session`, a browser gets a login page and no Basic dialog. Browser
> tests that answer the Basic challenge (Playwright `httpCredentials`, Cypress `auth`) need
> `WEB_AUTH=basic`, or Playwright's `send: "always"`.

## Waiting for a mail in tests

`GET /api/mails/wait` holds the request until a mail matches, so an end-to-end test needs no
`sleep` and no polling. It takes the filters of `/api/mails` (`subject=`, `to.address=`,
`headers.x-tag=`), `since=<id>` (only mails with a greater id; default: any) and `timeout=<s>`
(default 30, at most 60). It answers `200` with the mail, or `204` with no body when the timeout
passes. Every mail JSON also has `links` (the `http(s)` URLs of the HTML and the text, without
duplicates) and `codes` (runs of 4 to 8 digits standing alone in the text, a heuristic: a year
counts, `12:30` or `abc1234` do not). `GET /api/mails/:id/links` returns the links alone.

```ts
// Playwright: read the last id first so only the mail sent by the test counts
const mails = await (await request.get("http://localhost:1080/api/mails?summary=true")).json();
const since = Math.max(0, ...mails.map((m) => m.id));
await page.getByRole("button", { name: "Send magic link" }).click();
const res = await request.get(
  `http://localhost:1080/api/mails/wait?to.address=bob@example.com&since=${since}&timeout=30`,
);
expect(res.status()).toBe(200);
const { links, codes } = await res.json();
await page.goto(links[0]); // or: await page.fill("#otp", codes[0]);
```

## MCP server for coding agents

`POST /mcp` speaks the Model Context Protocol (Streamable HTTP, no session) so Claude Code, Cursor
or a Playwright agent can sign up, wait for the mail and follow the magic link or type the code by
itself. Tools: `list_mails`, `search_mails` (`from`, `to`, `subject`), `wait_for_mail` (same
filters, `since`, `timeout`), `get_links` (`id`) and `delete_mails` (`id` or `all`). They return
sender, subject, links, codes and headers; the body of a mail is written by its sender, so it comes
back only with `include_body: true`, under `body.untrusted`. With `WEB_USER`/`WEB_PASS` the
endpoint asks for Basic credentials; it lives under `BASE_PATHNAME` and is off with `DISABLE_WEB`.

```bash
claude mcp add --transport http mail http://localhost:1080/mcp
# with credentials: --header "Authorization: Basic $(printf 'user:pass' | base64)"
```

```json
{ "mcpServers": { "mail": { "url": "http://localhost:1080/mcp" } } }
```

## Configuration

| Variable                         | Default       | Purpose                                                                                       |
| -------------------------------- | ------------- | --------------------------------------------------------------------------------------------- |
| `SMTP_HOST`                      | `::`          | SMTP listening address (`::` is IPv4 and IPv6; `127.0.0.1` keeps it local)                    |
| `WEB_HOST`                       | `SMTP_HOST`   | Web inbox and REST API listening address                                                      |
| `SMTP_PORT`                      | `1025`        | SMTP listening port                                                                           |
| `API_PORT`                       | `1080`        | Web inbox and REST API port                                                                   |
| `STATIC_DIR`                     | `/app/public` | Directory of the built web UI to serve                                                        |
| `DISABLE_WEB`                    | `false`       | `true` runs SMTP only: no web inbox, no REST API, no HTTP port (see below)                    |
| `DATA_DIR`                       | `.`           | Directory holding `mails.db`, `attachments/` and `eml/`                                       |
| `LOG_LEVEL`                      | `normal`      | `silent` (no output), `normal`, `verbose` (adds one line per received mail)                   |
| `LOG_MAIL_CONTENTS`              | `false`       | `true` logs the JSON of each received mail (never when `silent`)                              |
| `OUTGOING_HOST`                  | unset         | Outgoing SMTP server for relaying; unset disables the "Relay" buttons                         |
| `OUTGOING_PORT`                  | `25`          | Outgoing port (`465` when `OUTGOING_SECURE` is true)                                          |
| `OUTGOING_USER`, `OUTGOING_PASS` | unset         | Credentials of the outgoing server                                                            |
| `OUTGOING_SECURE`                | `false`       | `true` uses TLS on connect                                                                    |
| `AUTO_RELAY`                     | unset         | `true` relays every received mail; an address relays them all to it (needs `OUTGOING_HOST`)   |
| `AUTO_RELAY_RULES`               | unset         | JSON file of `{"allow": pattern}` / `{"deny": pattern}` (`*` wildcard, last match wins)       |
| `SMTP_FAULT_RULES`               | unset         | JSON file of SMTP faults per recipient (see below); unset, every recipient is accepted        |
| `INCOMING_USER`, `INCOMING_PASS` | unset         | SMTP AUTH (PLAIN or LOGIN) required with these; unset, AUTH accepts anything                  |
| `INCOMING_SECURE`                | `false`       | `true` serves SMTP over TLS on connect (needs the two below); STARTTLS is never offered       |
| `INCOMING_CERT`, `INCOMING_KEY`  | unset         | PEM certificate chain and private key for `INCOMING_SECURE`; unreadable files stop startup    |
| `HIDE_EXTENSIONS`                | unset         | comma-separated SMTP extensions to leave out of EHLO (`8BITMIME`, `AUTH`); others ignored     |
| `BASE_PATHNAME`                  | unset         | Prefix (`/mail`) under which the UI, API, events, attachments and `/healthz` are served       |
| `HTTPS`                          | `false`       | `true` serves the web interface and API over HTTPS (needs the two below)                      |
| `HTTPS_CERT`, `HTTPS_KEY`        | unset         | PEM certificate chain and private key for `HTTPS`; unreadable files stop startup              |
| `WEB_USER`, `WEB_PASS`           | unset         | Credentials guarding the UI, API, events and attachments (not `/healthz`); unset, all open    |
| `WEB_AUTH`                       | `session`     | `session`: login page and session cookie, API also takes Basic; `basic`: browser Basic dialog |

### SMTP fault injection

To test how an application handles SMTP rejections, retries and timeouts, point `SMTP_FAULT_RULES`
at a JSON file. Each rule applies to the `RCPT TO` address (`*` wildcard, case-insensitive) and
gives a `reply` code (400 to 599), a `delay_ms` before the answer, or both. The last rule that
matches wins, and an address no rule matches is accepted. A rejected recipient is not stored, and
each fault is logged at the `normal` level. An invalid file stops the server at startup, and the
file shows in `GET /api/config` (`options.faultRules`) and on the home page.

```json
[
  { "match": "fail@example.com", "reply": 550 },
  { "match": "temp@*", "reply": 451 },
  { "match": "*@slow.example.com", "delay_ms": 5000 }
]
```

### MailDev aliases and flags

To replace a MailDev image directly, every variable above also reads its `MAILDEV_` name
(`MAILDEV_SMTP_PORT` for `SMTP_PORT`, `MAILDEV_WEB_PORT` for `API_PORT`, `MAILDEV_IP` for
`SMTP_HOST`, `MAILDEV_WEB_IP` for `WEB_HOST`, `MAILDEV_BASE_PATHNAME`, `MAILDEV_INCOMING_USER`, ...),
and the binary takes MailDev's flags: `-s`/`--smtp`, `-w`/`--web`, `--ip`, `--web-ip`,
`--base-pathname`, `--web-user`, `--web-pass`, `--https`, `--https-cert`, `--https-key`,
`--incoming-user|pass|secure|cert|key`, `--outgoing-host|port|user|pass|secure`, `--auto-relay`,
`--auto-relay-rules`, `--hide-extensions`, `--disable-web`, `--log-mail-contents`, `--verbose`,
`--silent`. Priority: the server's own variable, then the flag, then the `MAILDEV_*` alias. Options
with no equivalent here (`--mail-directory`, `--open`) and unknown ones are ignored with a warning. The Docker image runs the binary as its entrypoint, so
`docker run netoun/mail-server-dev --smtp 25 --web 80` (or `command:` in Compose) works, and its
healthcheck reads those flags back from the running server.

Mail is stored in SQLite (`mails.db`) and attachments in `attachments/`, both in `DATA_DIR` (the
working directory by default, `/app` in the image). Mount a volume there to keep them. The database
runs in WAL mode, so recent mail can sit in `mails.db-wal` next to it: mount the directory rather
than `mails.db` alone, and copy the three `mails.db*` files together.

`DISABLE_WEB=true` (or `1`) starts the SMTP server alone, as MailDev's `--disable-web`: no port
1080 is opened, so the Docker `HEALTHCHECK` checks that SMTP accepts connections instead of
`GET /healthz`. Useful for unit tests that send mail and only inspect the database.

Every `.eml` file in `DATA_DIR/eml/` is imported at startup, with the same parsing as a mail
received over SMTP, and `GET /reloadMailsFromDirectory` imports the new ones (answers
`{"imported": n}`). A file whose content is already stored is never imported twice.

## Development

Prerequisites: [Bun](https://bun.sh) and [rustup](https://rustup.rs) (the Rust toolchain is
pinned in `rust-toolchain.toml`).

```bash
bun install
bun run dev
```

`bun run dev` starts the server with `cargo watch` (install it with `cargo install cargo-watch`),
the web UI on <http://localhost:5173> (it proxies `/api` to port 1080), and the email previews
on <http://localhost:3000>. To send sample mail with attachments:

```bash
bun run --filter examples send
```

`bun run verify` runs everything CI checks: lint, format, type check, knip, the web build,
rustfmt, clippy and the Rust tests.

### Structure

```
packages/server     Rust: SMTP server, SQLite storage, REST API and SSE (axum, mailin)
packages/web        Preact + Vite UI (vanilla-extract, TanStack Query, zustand)
packages/examples   Sample React Email templates and a script that sends them
```

## Contributing

Issues and pull requests are welcome: see [CONTRIBUTING.md](./CONTRIBUTING.md). Report
vulnerabilities privately as described in [SECURITY.md](./SECURITY.md).

## License

[MIT](./LICENSE)
