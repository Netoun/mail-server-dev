# Security Policy

## Supported versions

Security fixes land on `main` and ship in the next release. Only the latest release and the
`edge` image receive them.

## Reporting a vulnerability

Do not open a public issue. Report it privately through
[GitHub private vulnerability reporting](https://github.com/Netoun/mail-server-dev/security/advisories/new).
Include the affected version or commit, the steps to reproduce and the impact you observed.

You will get an answer within a week. Once a fix is released, the advisory is published with
credit to the reporter unless they prefer otherwise.

## Scope

mail-server-dev is a development tool: it accepts any mail without authentication and shows it
to anyone who can reach its web port. Run it on a developer machine or a private network, and
publish its ports on `127.0.0.1` only.

In scope: anything that lets a received mail or a web page you visit read, change or delete the
captured mail, or run code in the inbox (for example script injection through a message), a
crash or hang triggered by a message, and the Docker image. Out of scope: exposing the server
to the internet, and the lack of SMTP authentication or TLS.
