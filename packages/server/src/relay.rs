use lettre::address::Envelope;
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{Address, AsyncSmtpTransport, AsyncTransport, Tokio1Executor};

/// Outgoing SMTP server mails are relayed to, as MailDev's `--outgoing-*` options.
#[derive(Debug, Clone)]
pub struct OutgoingConfig {
    pub host: String,
    pub port: u16,
    pub user: Option<String>,
    pub pass: Option<String>,
    pub secure: bool,
}

#[derive(Debug)]
pub enum RelayError {
    /// Bad recipient, sender or empty recipient list.
    Invalid(String),
    /// The outgoing server refused or could not be reached.
    Send(String),
}

impl OutgoingConfig {
    /// `OUTGOING_HOST/PORT/USER/PASS/SECURE`; no host means relaying is disabled.
    pub fn from_env() -> Option<Self> {
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        let host = var("OUTGOING_HOST")?;
        let secure = var("OUTGOING_SECURE").is_some_and(|v| v == "true" || v == "1");
        let port = var("OUTGOING_PORT")
            .and_then(|p| p.parse().ok())
            .unwrap_or(if secure { 465 } else { 25 });
        Some(Self {
            host,
            port,
            user: var("OUTGOING_USER"),
            pass: var("OUTGOING_PASS"),
            secure,
        })
    }

    /// Send the raw RFC 822 message from `from` to `recipients`.
    pub async fn relay(
        &self,
        from: &str,
        recipients: &[String],
        raw: &[u8],
    ) -> Result<(), RelayError> {
        let invalid = |what: &str, value: &str| RelayError::Invalid(format!("{what}: {value}"));
        let from = from
            .parse::<Address>()
            .map_err(|_| invalid("invalid sender", from))?;
        let to = recipients
            .iter()
            .map(|r| {
                r.parse::<Address>()
                    .map_err(|_| invalid("invalid recipient", r))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let envelope = Envelope::new(Some(from), to)
            .map_err(|e| RelayError::Invalid(format!("no recipient: {e}")))?;

        let mut builder =
            AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&self.host).port(self.port);
        if self.secure {
            let tls = TlsParameters::new(self.host.clone())
                .map_err(|e| RelayError::Send(e.to_string()))?;
            builder = builder.tls(Tls::Wrapper(tls));
        }
        if let (Some(user), Some(pass)) = (&self.user, &self.pass) {
            builder = builder.credentials(Credentials::new(user.clone(), pass.clone()));
        }
        builder
            .build()
            .send_raw(&envelope, raw)
            .await
            .map(|_| ())
            .map_err(|e| RelayError::Send(e.to_string()))
    }
}
