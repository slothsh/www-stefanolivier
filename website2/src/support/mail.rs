//! The `smtp` mail driver, which delivers Laravel's rendered email through an authenticated
//! SMTP relay.

use std::fmt;
use std::str::FromStr;
use std::time::Duration;

use laravel::config::Env;
use laravel::mail::{Email, SentMessage, Transport};
use laravel::{Error, Result};
use lettre::Tokio1Executor;
use lettre::address::Envelope;
use lettre::transport::smtp::Error as SmtpError;
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Certificate, Tls, TlsParameters};
use lettre::transport::smtp::extension::ClientId;
use lettre::{AsyncSmtpTransport, AsyncTransport};

/// How the `smtp` mailer secures its connection, read from `MAIL_ENCRYPTION`.
///
/// The secure default is [`Smtps`](Encryption::Smtps), matching the production relay. Plaintext
/// is only for an unauthenticated local test relay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encryption {
    /// Implicit TLS, the `smtps` protocol on port 465.
    Smtps,
    /// `STARTTLS` on the submission port 587, required before any message or credential is sent.
    StartTls,
    /// No TLS, restricted by the transport to mailers without credentials.
    None,
}

impl FromStr for Encryption {
    type Err = &'static str;

    fn from_str(value: &str) -> std::result::Result<Self, Self::Err> {
        match value.to_ascii_lowercase().as_str() {
            "smtps" | "ssl" => Ok(Self::Smtps),
            "tls" | "starttls" => Ok(Self::StartTls),
            "none" | "null" | "(null)" | "false" | "off" | "no" | "" => Ok(Self::None),
            _ => Err("must be one of `smtps`, `tls`, or `none`"),
        }
    }
}

/// How long one SMTP command may take, read from `MAIL_TIMEOUT` in seconds.
///
/// The bounds keep a wedged relay from holding a queue worker or request forever.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeout(Duration);

impl Timeout {
    pub const DEFAULT: Self = Self(Duration::from_secs(10));
    const MAX_SECONDS: u64 = 60;

    #[must_use]
    pub const fn duration(self) -> Duration {
        self.0
    }
}

impl FromStr for Timeout {
    type Err = &'static str;

    fn from_str(value: &str) -> std::result::Result<Self, Self::Err> {
        let seconds: u64 = value.parse().map_err(|_| "must be a number of seconds")?;

        if seconds == 0 || seconds > Self::MAX_SECONDS {
            return Err("must be a number of seconds between 1 and 60");
        }

        Ok(Self(Duration::from_secs(seconds)))
    }
}

/// The `smtp` mailer's settings, which `MAIL_MAILER=smtp` reads from the environment.
///
/// Typed settings let an invalid `MAIL_ENCRYPTION` or `MAIL_TIMEOUT` fail at startup through
/// `Env::validate`, while settings that only matter when the mailer sends, such as a missing
/// `MAIL_HOST`, fail on the mailer's first send so the default `log` mailer needs no SMTP
/// credentials.
#[derive(Clone)]
pub struct Smtp {
    pub host: String,
    pub ehlo_host: Option<String>,
    pub port: Option<u16>,
    pub encryption: Encryption,
    pub username: Option<String>,
    pub password: Option<String>,
    pub ca_certificate: Option<String>,
    pub timeout: Timeout,
}

impl Smtp {
    /// Reads the settings from the environment, recording parse failures for
    /// [`Env::validate`](laravel::config::Env::validate).
    #[must_use]
    pub fn from_env(env: &Env) -> Self {
        Self {
            host: env.get::<String>("MAIL_HOST").unwrap_or_default(),
            ehlo_host: env.get::<String>("MAIL_EHLO_HOST").map(|value| if value.is_empty() { "localhost".into() } else { value }),
            port: env.get::<u16>("MAIL_PORT"),
            encryption: env.get::<Encryption>("MAIL_ENCRYPTION").unwrap_or(Encryption::Smtps),
            username: env.get::<String>("MAIL_USERNAME").filter(|value| !value.is_empty()),
            password: env.get::<String>("MAIL_PASSWORD").filter(|value| !value.is_empty()),
            ca_certificate: env.get::<String>("MAIL_CA_CERT").filter(|value| !value.is_empty()),
            timeout: env.get::<Timeout>("MAIL_TIMEOUT").unwrap_or(Timeout::DEFAULT),
        }
    }

    /// The port the relay listens on, from `MAIL_PORT` or the encryption's standard port.
    #[must_use]
    pub const fn port(&self) -> u16 {
        match self.port {
            Some(port) => port,
            None => match self.encryption {
                Encryption::Smtps => 465,
                Encryption::StartTls => 587,
                Encryption::None => 25,
            },
        }
    }

    /// Checks the settings that only matter when the mailer sends, naming the variable that's
    /// wrong without echoing its value. The mailer's driver factory runs this before building a
    /// transport, so a misconfigured `smtp` mailer fails its first send instead of silently
    /// falling back.
    ///
    /// # Errors
    ///
    /// Fails when the host is missing, credentials come without their pair, or plaintext mode
    /// carries credentials.
    pub fn validate(&self) -> Result<()> {
        if self.host.is_empty() {
            return Err(Error::msg("the `smtp` mailer is selected, but `MAIL_HOST` isn't set"));
        }
        if self.encryption == Encryption::None && (self.username.is_some() || self.password.is_some()) {
            return Err(Error::msg(
                "`MAIL_ENCRYPTION=none` only supports an unauthenticated local relay, but \
                 `MAIL_USERNAME` or `MAIL_PASSWORD` is set",
            ));
        }
        if self.username.is_some() != self.password.is_some() {
            return Err(Error::msg("`MAIL_USERNAME` and `MAIL_PASSWORD` must be set together"));
        }

        Ok(())
    }
}

/// The `Debug` output never includes the password.
impl fmt::Debug for Smtp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Smtp")
            .field("host", &self.host)
            .field("port", &self.port())
            .field("ehlo_host", &self.ehlo_host)
            .field("encryption", &self.encryption)
            .field("username", &self.username)
            .field("password", &self.password.as_ref().map(|_| "[redacted]"))
            .field("timeout", &self.timeout)
            .finish()
    }
}

/// Sends Laravel's rendered email as raw MIME through an SMTP relay, as the `smtp` mailer's
/// transport.
///
/// Lettre handles the SMTP protocol, authentication, and TLS, whose hostname and certificate
/// verification stay on: a relay with a bad certificate is rejected rather than bypassed. The
/// email's MIME is sent unchanged with an envelope built from the sender and the `To`, `Cc`, and
/// `Bcc` addresses, so `Bcc` stays out of the headers the relay passes on. An SMTP relay returns
/// no message ID, so the send reports the email's own `Message-ID` as its ID.
pub struct SmtpTransport {
    relay: AsyncSmtpTransport<Tokio1Executor>,
    server: String,
}

impl SmtpTransport {
    /// Builds the transport from the mailer's settings. The driver factory checks the settings
    /// with [`Smtp::validate`] first, keeping this constructor free to build transports for
    /// settings a caller owns, such as a test's local relay.
    ///
    /// # Errors
    ///
    /// Fails when lettre rejects the host as a TLS server name.
    pub fn new(settings: &Smtp) -> Result<Self> {
        let builder = match settings.encryption {
            Encryption::Smtps => AsyncSmtpTransport::<Tokio1Executor>::relay(&settings.host),
            Encryption::StartTls => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&settings.host),
            Encryption::None => Ok(AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&settings.host)),
        }
        .map_err(|error| Error::new(500, error))?;

        let mut builder = builder.port(settings.port()).timeout(Some(settings.timeout.duration()));

        if let (Some(username), Some(password)) = (&settings.username, &settings.password) {
            builder = builder.credentials(Credentials::new(username.clone(), password.clone()));
        }

        if let Some(ehlo_host) = &settings.ehlo_host {
            builder = builder.hello_name(ClientId::Domain(ehlo_host.clone()));
        }

        if let Some(ca_certificate) = &settings.ca_certificate {
            let ca_certificate = Certificate::from_pem(
                ca_certificate
                    .trim()
                    .trim_matches('"')
                    .replace("\\r\\n", "\n")
                    .replace("\\n", "\n")
                    .as_bytes()
            )?;

            let tls_parameters = TlsParameters::builder(settings.host.clone())
                .add_root_certificate(ca_certificate)
                .build()?;

            builder = builder.tls(Tls::Required(tls_parameters));
        }

        let port = settings.port();
        let host = settings.host.clone();

        Ok(Self {
            relay: builder.build(),
            server: format!("{host}:{port}"),
        })
    }

    /// Reports a relay failure, keeping the relay's address and its response but not the
    /// credentials.
    fn rejection(&self, error: SmtpError) -> Error {
        Error::new(500, error).context(format!("the SMTP relay `{}` didn't accept the email", self.server))
    }

    /// The envelope's sender and recipients, with `Bcc` delivered only here.
    fn envelope(email: &Email) -> Result<Envelope> {
        let sender = email
            .from()
            .clone()
            .into_ascii()
            .email()
            .parse::<lettre::Address>()
            .map_err(|error| {
                Error::new(500, error).context(format!(
                    "the SMTP envelope can't use the sender `{}`",
                    email.from().email()
                ))
            })?;
        let recipients = email
            .to()
            .iter()
            .chain(email.cc())
            .chain(email.bcc())
            .map(|address| {
                address
                    .clone()
                    .into_ascii()
                    .email()
                    .parse::<lettre::Address>()
                    .map_err(|error| {
                        Error::new(500, error).context(format!(
                            "the SMTP envelope can't use the recipient `{}`",
                            address.email()
                        ))
                    })
            })
            .collect::<std::result::Result<Vec<_>, _>>()?;

        Envelope::new(Some(sender), recipients).map_err(|error| Error::new(500, error))
    }
}

impl Transport for SmtpTransport {
    async fn send(&self, email: &Email) -> Result<SentMessage> {
        let mime = email.to_mime().await?;
        let envelope = Self::envelope(email)?;

        #[cfg(debug_assertions)]
        {
            let from = envelope
                .from()
                .map_or_else(|| "<none>".to_string(), |addr| addr.to_string());
            let to: Vec<String> = envelope.to().iter().map(ToString::to_string).collect();
            let header_part = String::from_utf8_lossy(&mime)
                .split("\r\n\r\n")
                .next()
                .unwrap_or("")
                .to_string();

            tracing::debug!(
                server = %self.server,
                envelope_from = %from,
                envelope_to = ?to,
                mime_bytes = mime.len(),
                headers = %header_part,
                "preparing raw SMTP send"
            );
        }

        self.relay
            .send_raw(&envelope, &mime)
            .await
            .map_err(|error| self.rejection(error))?;

        Ok(SentMessage::new(email.id().to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use laravel::config::Env;

    fn settings(values: &[(&str, &str)]) -> Smtp {
        Smtp::from_env(&Env::from_iter(
            values.iter().map(|(key, value)| (key.to_string(), value.to_string())),
        ))
    }

    #[test]
    fn reads_typed_settings_from_the_environment() {
        let smtp = settings(&[
            ("MAIL_HOST", "smtp.example.com"),
            ("MAIL_PORT", "2525"),
            ("MAIL_ENCRYPTION", "starttls"),
            ("MAIL_USERNAME", "website"),
            ("MAIL_PASSWORD", "secret"),
            ("MAIL_TIMEOUT", "30"),
        ]);

        assert_eq!(smtp.host, "smtp.example.com");
        assert_eq!(smtp.port(), 2525);
        assert_eq!(smtp.encryption, Encryption::StartTls);
        assert_eq!(smtp.username.as_deref(), Some("website"));
        assert_eq!(smtp.password.as_deref(), Some("secret"));
        assert_eq!(smtp.timeout, Timeout::from_str("30").unwrap());
    }

    #[test]
    fn the_secure_defaults_need_no_environment() {
        let smtp = settings(&[]);

        assert_eq!(smtp.host, "");
        assert_eq!(smtp.encryption, Encryption::Smtps);
        assert_eq!(smtp.port(), 465);
        assert_eq!(smtp.timeout, Timeout::DEFAULT);
        assert!(smtp.validate().is_err(), "a selected mailer still needs a host");
    }

    #[test]
    fn the_port_follows_the_encryption() {
        assert_eq!(settings(&[("MAIL_ENCRYPTION", "tls")]).port(), 587);
        assert_eq!(settings(&[("MAIL_ENCRYPTION", "none")]).port(), 25);
    }

    #[test]
    fn invalid_variables_fail_validation() {
        let env = Env::from_iter([
            ("MAIL_ENCRYPTION", "carrier-pigeon".to_string()),
            ("MAIL_TIMEOUT", "0".to_string()),
        ]);
        let _ = Smtp::from_env(&env);
        let problems = env.validate().unwrap_err().to_string();

        assert!(
            problems.contains("`MAIL_ENCRYPTION` is set to `carrier-pigeon`"),
            "{problems}"
        );
        assert!(problems.contains("between 1 and 60"), "{problems}");
    }

    #[test]
    fn plaintext_rejects_credentials() {
        let smtp = settings(&[
            ("MAIL_HOST", "localhost"),
            ("MAIL_ENCRYPTION", "none"),
            ("MAIL_USERNAME", "user"),
            ("MAIL_PASSWORD", "secret"),
        ]);

        assert!(
            smtp.validate()
                .unwrap_err()
                .to_string()
                .contains("`MAIL_ENCRYPTION=none` only supports an unauthenticated local relay")
        );
    }

    #[test]
    fn credentials_come_in_pairs() {
        let smtp = settings(&[("MAIL_HOST", "smtp.example.com"), ("MAIL_USERNAME", "user")]);

        assert!(
            smtp.validate()
                .unwrap_err()
                .to_string()
                .contains("`MAIL_USERNAME` and `MAIL_PASSWORD` must be set together")
        );
    }

    #[test]
    fn a_missing_host_names_the_variable() {
        let smtp = settings(&[("MAIL_ENCRYPTION", "none")]);

        assert!(
            smtp.validate()
                .unwrap_err()
                .to_string()
                .contains("`MAIL_HOST` isn't set")
        );
    }

    #[test]
    fn debug_output_redacts_the_password() {
        let smtp = settings(&[("MAIL_HOST", "smtp.example.com"), ("MAIL_PASSWORD", "secret")]);

        assert!(!format!("{smtp:?}").contains("secret"));
        assert!(format!("{smtp:?}").contains("[redacted]"));
    }

    #[tokio::test]
    async fn a_valid_transport_builds() {
        let transport = SmtpTransport::new(&settings(&[("MAIL_HOST", "localhost"), ("MAIL_ENCRYPTION", "none")]));

        assert!(transport.is_ok());
    }

    #[test]
    fn settings_without_a_host_fail_validation() {
        let empty_host = settings(&[]);
        assert!(
            empty_host.validate().is_err(),
            "the settings validation reports the host"
        );
    }
}
