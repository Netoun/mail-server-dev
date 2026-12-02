# Contributing

Thanks for considering a contribution to mail-server-dev. Engineering conventions live in
[AGENTS.md](./AGENTS.md); this page covers the process.

## Issues and pull requests

Open or pick a GitHub issue before starting: one issue per feature or bug, in English. Every pull
request links its issue (`Refs #123`, or `Closes #123` when it completes the work), except
dependency updates and releases.

Pull request titles follow [Conventional Commits](https://www.conventionalcommits.org/)
(`feat(server): ...`, `fix(web): ...`, `ci: ...`): pull requests are squash-merged and the title
becomes the commit on `main`.

## Development

Prerequisites: [Bun](https://bun.sh) (the version in `package.json` `packageManager`) and
[rustup](https://rustup.rs), which installs the toolchain pinned in `rust-toolchain.toml`.

```bash
bun install
bun run dev      # server (needs cargo-watch), web UI on :5173, example previews on :3000
bun run verify   # everything CI checks
```

Before opening a pull request, run `bun run verify` and add your change under `## [Unreleased]`
in [CHANGELOG.md](./CHANGELOG.md).

## Releases

Maintainer only. Pushing a `v*` tag is the release: CI publishes the Docker images.

1. In a pull request, rename `Unreleased` to `## [X.Y.Z] - YYYY-MM-DD`, open a new empty
   `Unreleased` section, update the links at the bottom, and set `X.Y.Z` as the version in
   `package.json` and `packages/server/Cargo.toml`, then run `cargo update -p server` so
   `Cargo.lock` follows (CI and the image build use `--locked`). Merge it into `main`.
2. Push the tag: `git tag vX.Y.Z && git push origin vX.Y.Z`.

The `Release` workflow rejects a tag that differs from either version, publishes `X.Y.Z`, `X.Y`,
`X` and `latest` to Docker Hub and GHCR, then creates the GitHub release from the changelog
section. A published tag is never moved or rewritten; a bad release is fixed by the next one.
