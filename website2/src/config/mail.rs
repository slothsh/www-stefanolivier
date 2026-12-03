use laravel::config::mail::{Mail, MailerConfig};
use laravel::config::{self, Env};

use crate::support::mail::Smtp;

/// Adds the `smtp` mailer, which delivers through an authenticated SMTP relay with the transport
/// registered under the `smtp` driver in `app.rs`. Its settings come from the environment, and a
/// malformed `MAIL_ENCRYPTION` or `MAIL_TIMEOUT` fails at startup, while the settings that only
/// matter when the mailer sends fail on its first send.
#[config::section]
fn mail(env: &Env) -> Mail {
    let mut mail = Mail::from_env(env);

    mail.add_mailer("smtp", MailerConfig::custom("smtp").settings(Smtp::from_env(env)));

    mail
}
