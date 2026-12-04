# AGENTS.md

Canonical instructions for AI coding agents; `CLAUDE.md` points here. Process for humans
(issues, pull requests, releases) is in [CONTRIBUTING.md](./CONTRIBUTING.md).

## Project overview

mail-server-dev is a mail sink for local development: one Rust binary receives SMTP on 1025,
stores mail in SQLite and serves a REST + SSE API and the built web UI on 1080. It ships as the
`netoun/mail-server-dev` Docker image (`FROM scratch`, static musl binary).

| Layer           | Choice                                                                                              |
| --------------- | --------------------------------------------------------------------------------------------------- |
| Server          | Rust (edition 2024), axum, mailin, mail-parser, rusqlite                                            |
| Web UI          | Preact, Vite+, vanilla-extract (`*.css.ts` next to each component), TanStack Query, zustand         |
| Examples        | React Email templates sent with nodemailer (`packages/examples`)                                    |
| Package manager | Bun workspaces; Cargo workspace with one member (`packages/server`)                                 |
| Toolchain       | Vite+ (oxlint, oxfmt), rustfmt, clippy; versions pinned in `package.json` and `rust-toolchain.toml` |

## Setup & commands

Use `bun` / `bunx`, never npm, yarn, pnpm or npx. The web app builds with Vite+ (`vp`).

```bash
bun install
bun run verify          # the CI gate: check, typecheck, knip, web build, rustfmt, clippy, cargo test
bun run check           # oxlint + oxfmt check; `bun run fmt` and `bun run lint:fix` fix them
cargo test              # server tests: mod tests at the bottom of packages/server/src/main.rs
bun run --filter web dev
bun run --filter examples send [welcome|magic-link|invoice]
```

Every change leaves `bun run verify` green: clippy runs with `-D warnings`, and the Husky
pre-commit hook runs `vp check --fix` on staged files.

## Running the server

- Run it from `packages/server` (`cargo run`): it writes `mails.db` and `attachments/` in its
  working directory, and `.gitignore` covers them anywhere.
- Env: `SMTP_PORT` (1025), `API_PORT` (1080), `STATIC_DIR` (`/app/public`, the image path),
  `DISABLE_WEB` (unset; `true` runs SMTP only, no HTTP port, and the healthcheck then checks SMTP).
- The Vite dev server on :5173 proxies `/api` to `localhost:1080`. On another `API_PORT`, run
  `bun run build:web` and start the server with `STATIC_DIR=../web/dist`.
- If 1025 or 1080 is taken (often by a running mail-server-dev container), pick other ports and
  pass `SMTP_PORT` to the examples send script.

## Rules

- Commits and pull request titles follow Conventional Commits in English, with a scope when one
  package is concerned: `feat(server): ...`, `fix(web): ...`, `ci: ...`.
- Every behavior change adds a line under `## [Unreleased]` in `CHANGELOG.md`.
- Keep `package.json` and `packages/server/Cargo.toml` on the same version, and commit
  `Cargo.lock` after bumping (`cargo update -p server`): CI builds with `--locked`, and the release
  workflow rejects a tag that differs from either version.
- A pushed `v*` tag publishes Docker images, so tags and releases are the maintainer's call.
- Sample mail uses the fictional Acme brand and `example.com` addresses, never a real company's
  name, logo or domain.
