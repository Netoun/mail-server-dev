# examples

Sample emails for trying mail-server-dev: a welcome mail, a sign-in link and an invoice with CSV and JSON attachments, built with [React Email](https://react.email). They use the fictional "Acme" brand and `example.com` addresses.

```bash
bun run --filter examples send            # send all samples to 127.0.0.1:1025
bun run --filter examples send invoice    # send one sample
SMTP_PORT=2525 bun run --filter examples send
bun run --filter examples dev             # preview the templates on http://localhost:3000
```
