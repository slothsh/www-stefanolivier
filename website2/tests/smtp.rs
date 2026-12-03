//! Tests for the `smtp` mailer, which send through a throwaway SMTP relay in this file instead of
//! the production one. The relay is deliberately minimal: it speaks enough ESMTP for lettre to
//! deliver, records the envelope and MIME it receives, and can refuse a command to exercise
//! failure handling.

use std::cell::RefCell;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use app::support::mail::{Encryption, Smtp, SmtpTransport, Timeout};
use laravel::mail::{self, Attachment, Message, Transport};
use laravel::testing::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Failure {
    Rcpt,
    Data,
}

#[derive(Clone)]
struct RelayConfig {
    /// Advertise `AUTH LOGIN` and refuse a `MAIL FROM` that comes before it, as a relay that
    /// requires authentication does.
    require_auth: bool,
    /// Answer this command with this SMTP status instead of `250`.
    fail: Option<(Failure, u16)>,
}

impl RelayConfig {
    fn local() -> Self {
        Self {
            require_auth: false,
            fail: None,
        }
    }
}

#[derive(Clone)]
struct Delivery {
    sender: String,
    recipients: Vec<String>,
    mime: Vec<u8>,
}

/// The throwaway relay this file's tests send to, running on its own thread.
#[derive(Clone)]
struct Relay {
    port: u16,
    deliveries: Arc<Mutex<Vec<Delivery>>>,
    commands: Arc<Mutex<Vec<String>>>,
    authentications: Arc<Mutex<Vec<(String, String)>>>,
}

impl Relay {
    /// Starts the relay, which serves connections until the test process ends.
    fn start(config: RelayConfig) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("the test relay binds a local port");
        let port = listener.local_addr().expect("the test relay reports its port").port();
        let relay = Self {
            port,
            deliveries: Arc::new(Mutex::new(Vec::new())),
            commands: Arc::new(Mutex::new(Vec::new())),
            authentications: Arc::new(Mutex::new(Vec::new())),
        };

        std::thread::spawn({
            let relay = relay.clone();
            move || {
                for stream in listener.incoming() {
                    let Ok(stream) = stream else { break };
                    stream
                        .set_read_timeout(Some(Duration::from_secs(30)))
                        .expect("the test relay times out stuck clients");
                    let relay = relay.clone();
                    let config = config.clone();
                    std::thread::spawn(move || relay.serve(stream, config));
                }
            }
        });

        relay
    }

    fn serve(&self, mut stream: TcpStream, config: RelayConfig) {
        let respond = |stream: &mut TcpStream, reply: &str| {
            let _ = stream.write_all(format!("{reply}\r\n").as_bytes());
        };
        respond(&mut stream, "220 test-relay ESMTP ready");

        let mut reader = BufReader::new(match stream.try_clone() {
            Ok(stream) => stream,
            Err(_) => return,
        });
        let mut delivery = Delivery {
            sender: String::new(),
            recipients: Vec::new(),
            mime: Vec::new(),
        };
        let mut line = Vec::new();
        loop {
            line.clear();
            if reader.read_until(b'\n', &mut line).unwrap_or(0) == 0 {
                return;
            }
            let command = String::from_utf8_lossy(&line).trim_end().to_owned();
            self.commands.lock().unwrap().push(command.clone());
            let upper = command.to_ascii_uppercase();

            if upper.starts_with("EHLO") {
                if config.require_auth {
                    respond(&mut stream, "250-test-relay\r\n250-AUTH LOGIN\r\n250 8BITMIME");
                } else {
                    respond(&mut stream, "250-test-relay\r\n250 8BITMIME");
                }
            } else if upper == "AUTH LOGIN" {
                respond(&mut stream, "334 VXNlcm5hbWU6");
                let username = decode_base64(&read_line(&mut reader));
                respond(&mut stream, "334 UGFzc3dvcmQ6");
                let password = decode_base64(&read_line(&mut reader));
                self.authentications.lock().unwrap().push((username, password));
                respond(&mut stream, "235 2.7.0 authenticated");
            } else if upper.starts_with("MAIL FROM:") {
                if config.require_auth && self.authentications.lock().unwrap().is_empty() {
                    respond(&mut stream, "530 5.7.0 authentication required");
                    return;
                }
                delivery.sender = envelope_address(&command);
                respond(&mut stream, "250 ok");
            } else if upper.starts_with("RCPT TO:") {
                if let Some((Failure::Rcpt, code)) = config.fail {
                    respond(&mut stream, &format!("{code} no"));
                    return;
                }
                delivery.recipients.push(envelope_address(&command));
                respond(&mut stream, "250 ok");
            } else if upper == "DATA" {
                if let Some((Failure::Data, code)) = config.fail {
                    respond(&mut stream, &format!("{code} no"));
                    return;
                }
                respond(&mut stream, "354 end with <CRLF>.<CRLF>");
                let mut mime = Vec::new();
                let mut data_line = Vec::new();
                loop {
                    data_line.clear();
                    if reader.read_until(b'\n', &mut data_line).unwrap_or(0) == 0 {
                        return;
                    }
                    if data_line == b".\r\n" || data_line == b".\n" {
                        break;
                    }
                    mime.extend_from_slice(&data_line);
                }
                delivery.mime = mime;
                self.deliveries.lock().unwrap().push(delivery.clone());
                respond(&mut stream, "250 2.0.0 queued");
                // Close the connection, so a pooled client opens a fresh one for each email.
                return;
            } else if upper == "QUIT" {
                respond(&mut stream, "221 bye");
                return;
            } else if upper.starts_with("STARTTLS") {
                respond(&mut stream, "454 4.7.0 TLS not available");
            } else {
                respond(&mut stream, "250 ok");
            }
        }
    }

    /// Waits for the relay to record a delivery, or panics when none arrives.
    fn delivery(&self) -> Delivery {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(delivery) = self.deliveries.lock().unwrap().first() {
                return delivery.clone();
            }
            if Instant::now() > deadline {
                panic!("the test relay received no delivery");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn command_log(&self) -> Vec<String> {
        self.commands.lock().unwrap().clone()
    }

    fn authentications(&self) -> Vec<(String, String)> {
        self.authentications.lock().unwrap().clone()
    }
}

/// The address inside `MAIL FROM:<address>` or `RCPT TO:<address>`.
fn envelope_address(command: &str) -> String {
    command
        .split('<')
        .nth(1)
        .unwrap_or_default()
        .trim_end_matches('>')
        .to_owned()
}

fn read_line(reader: &mut BufReader<TcpStream>) -> String {
    let mut line = Vec::new();
    reader.read_until(b'\n', &mut line).expect("the relay reads a line");

    String::from_utf8_lossy(&line).trim().to_owned()
}

fn decode_base64(value: &str) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bits = 0u32;
    let mut collected = 0u32;
    let mut decoded = Vec::new();
    for byte in value.bytes().filter(|byte| *byte != b'=') {
        let Some(index) = ALPHABET.iter().position(|letter| *letter == byte) else {
            continue;
        };
        bits = (bits << 6) | index as u32;
        collected += 6;
        if collected >= 8 {
            collected -= 8;
            decoded.push((bits >> collected) as u8);
        }
    }

    String::from_utf8(decoded).unwrap_or_default()
}

thread_local! {
    /// The relay the test's application factory started, waiting for the test body to take it.
    static RELAY: RefCell<Option<Relay>> = const { RefCell::new(None) };
}

/// Creates an application that delivers through the throwaway relay, on top of the shared test
/// environment. `extra` names more variables, such as `MAIL_ENCRYPTION` or credentials.
fn smtp_app(config: RelayConfig, extra: &[(&str, &str)]) -> Application {
    let relay = Relay::start(config);
    let vars: Vec<(String, String)> = [
        ("MAIL_MAILER", "smtp"),
        ("MAIL_HOST", "127.0.0.1"),
        ("MAIL_PORT", &relay.port.to_string()),
        ("MAIL_ENCRYPTION", "none"),
    ]
    .into_iter()
    .chain(extra.iter().map(|(key, value)| (*key, *value)))
    .map(|(key, value)| (key.to_owned(), value.to_owned()))
    .collect();

    RELAY.with_borrow_mut(|slot| *slot = Some(relay));

    app::testing::configure().with_envs(vars).create()
}

/// An application whose `smtp` mailer points at settings this test controls, without a relay,
/// for tests that check configuration and failure messages.
fn smtp_app_without_relay(extra: &[(&str, &str)]) -> Application {
    let vars: Vec<(String, String)> = [("MAIL_MAILER", "smtp")]
        .into_iter()
        .chain(extra.iter().map(|(key, value)| (*key, *value)))
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .collect();

    app::testing::configure().with_envs(vars).create()
}

/// The relay the test's application factory started.
fn take_relay() -> Relay {
    RELAY
        .with_borrow_mut(Option::take)
        .expect("the test's application started the relay")
}

fn local_smtp_app() -> Application {
    smtp_app(RelayConfig::local(), &[])
}

#[laravel::test(app = local_smtp_app)]
async fn the_smtp_mailer_delivers_the_laravel_mime_with_an_explicit_envelope() -> laravel::Result<()> {
    let relay = take_relay();

    let message = Message::new()
        .subject("Contact request from Alex")
        .reply_to("reply@example.com")
        .header("X-Website-Source", "contact-form")
        .attach(Attachment::from_bytes(b"PDF BYTES".to_vec(), "invoice.pdf"))
        .text("Name: Alex\nEmail: alex@example.com\n\nHello");

    mail::to(("to@example.com", "To Recipient"))
        .cc("cc@example.com")
        .bcc("bcc@example.com")
        .send(message)
        .await?;

    let delivery = relay.delivery();
    assert_eq!(delivery.sender, "hello@example.com");
    assert_eq!(
        delivery.recipients,
        ["to@example.com", "cc@example.com", "bcc@example.com"]
    );

    let mime = String::from_utf8(delivery.mime).expect("the relay receives UTF-8 MIME");
    assert!(mime.contains("Subject: Contact request from Alex"), "{mime}");
    assert!(mime.contains("\"To Recipient\" <to@example.com>"), "{mime}");
    assert!(mime.contains("Cc: <cc@example.com>"), "{mime}");
    // Bcc travels in the envelope only, never in the headers the relay passes on.
    assert!(!mime.contains("Bcc:"), "{mime}");
    assert!(mime.contains("Reply-To: <reply@example.com>"), "{mime}");
    assert!(mime.contains("X-Website-Source: contact-form"), "{mime}");
    assert!(mime.contains("Name: Alex"), "{mime}");
    assert!(mime.contains("filename=\"invoice.pdf\""), "{mime}");

    Ok(())
}

#[laravel::test(app = local_smtp_app)]
async fn the_contact_form_sends_through_the_smtp_mailer_unchanged(app: Application) -> laravel::Result<()> {
    let relay = take_relay();

    app.post("/contact")
        .from("/")
        .form([("name", "Alex"), ("email", "alex@example.com"), ("message", "Hello")])
        .await
        .assert_redirect_back();

    let delivery = relay.delivery();
    assert_eq!(delivery.recipients, ["hello@stefanolivier.com"]);
    assert_eq!(delivery.sender, "hello@example.com");
    let mime = String::from_utf8(delivery.mime).expect("the relay receives UTF-8 MIME");
    assert!(mime.contains("Subject: Contact request from Alex"), "{mime}");

    Ok(())
}

/// The `smtp` mailer's configuration keeps plaintext unauthenticated, so the AUTH flow is
/// proven against a local relay that demands it by driving the transport directly, with
/// credentials the configured path would reject over plaintext.
#[laravel::test]
async fn the_transport_authenticates_with_credentials_a_relay_demands(_app: Application) -> laravel::Result<()> {
    let relay = Relay::start(RelayConfig {
        require_auth: true,
        fail: None,
    });
    let email = mail::render(
        Message::new()
            .subject("Authenticated")
            .text("Hello")
            .to("to@example.com"),
    )?;
    let transport = SmtpTransport::new(&Smtp {
        host: "127.0.0.1".to_owned(),
        port: Some(relay.port),
        encryption: Encryption::None,
        username: Some("website@stefanolivier.com".to_owned()),
        password: Some("super-secret".to_owned()),
        timeout: Timeout::DEFAULT,
    })?;

    transport.send(&email).await?;

    let delivery = relay.delivery();
    let mime = String::from_utf8(delivery.mime).expect("the relay receives UTF-8 MIME");
    assert!(mime.contains("Subject: Authenticated"), "{mime}");
    assert_eq!(
        relay.authentications(),
        [("website@stefanolivier.com".to_owned(), "super-secret".to_owned())]
    );

    Ok(())
}

fn unauthenticated_smtp_app() -> Application {
    smtp_app(
        RelayConfig {
            require_auth: true,
            fail: None,
        },
        &[],
    )
}

#[laravel::test(app = unauthenticated_smtp_app)]
async fn a_relay_that_requires_authentication_refuses_missing_credentials() -> laravel::Result<()> {
    let relay = take_relay();

    let sent = mail::to("to@example.com")
        .send(Message::new().subject("No credentials").text("Hello"))
        .await;

    let error = sent.expect_err("the relay refuses an unauthenticated sender");
    assert!(
        error.to_string().contains("530") || error.to_string().contains("authentication"),
        "the error reports the relay's refusal: {error}"
    );
    assert!(
        relay.deliveries.lock().unwrap().is_empty(),
        "nothing is delivered without credentials"
    );

    Ok(())
}

#[laravel::test(app = local_smtp_app)]
async fn queued_mail_resolves_the_registered_smtp_transport() -> laravel::Result<()> {
    let relay = take_relay();

    mail::to("queued@example.com")
        .queue(Message::new().subject("Queued").text("Hello"))
        .await?;

    let delivery = relay.delivery();
    assert_eq!(delivery.recipients, ["queued@example.com"]);
    let mime = String::from_utf8(delivery.mime).expect("the relay receives UTF-8 MIME");
    assert!(mime.contains("Subject: Queued"), "{mime}");

    Ok(())
}

fn temporary_failure_app() -> Application {
    smtp_app(
        RelayConfig {
            require_auth: false,
            fail: Some((Failure::Data, 451)),
        },
        &[],
    )
}

#[laravel::test(app = temporary_failure_app)]
async fn a_temporary_relay_error_fails_the_send() -> laravel::Result<()> {
    take_relay();

    let sent = mail::to("to@example.com")
        .send(Message::new().subject("Temporary").text("Hello"))
        .await;

    let error = sent.expect_err("the relay answers DATA with 451");
    assert!(
        error.to_string().contains("451"),
        "the error keeps the relay's answer: {error}"
    );

    Ok(())
}

fn permanent_failure_app() -> Application {
    smtp_app(
        RelayConfig {
            require_auth: false,
            fail: Some((Failure::Rcpt, 550)),
        },
        &[],
    )
}

#[laravel::test(app = permanent_failure_app)]
async fn a_permanent_relay_error_fails_the_send() -> laravel::Result<()> {
    take_relay();

    let sent = mail::to("to@example.com")
        .send(Message::new().subject("Permanent").text("Hello"))
        .await;

    let _ = sent.expect_err("the relay answers RCPT TO with 550");

    Ok(())
}

/// An application whose `smtp` mailer points at a port nothing listens on, which the application
/// factory binds and then drops before the relay could ever answer.
fn down_relay_app() -> Application {
    let listener = TcpListener::bind("127.0.0.1:0").expect("the closed port binds");
    let port = listener
        .local_addr()
        .expect("the closed port reports its address")
        .port();
    drop(listener);

    let vars: Vec<(String, String)> = [
        ("MAIL_MAILER", "smtp"),
        ("MAIL_HOST", "127.0.0.1"),
        ("MAIL_PORT", &port.to_string()),
        ("MAIL_ENCRYPTION", "none"),
    ]
    .into_iter()
    .map(|(key, value)| (key.to_owned(), value.to_owned()))
    .collect();

    app::testing::configure().with_envs(vars).create()
}

#[laravel::test(app = down_relay_app)]
async fn a_relay_that_is_down_fails_the_send() -> laravel::Result<()> {
    let sent = mail::to("to@example.com")
        .send(Message::new().subject("Down").text("Hello"))
        .await;

    let error = sent.expect_err("no relay listens on the port");
    assert!(
        error.to_string().contains("didn't accept the email"),
        "the error keeps the relay's address: {error}"
    );

    Ok(())
}

fn smtps_against_plaintext_app() -> Application {
    smtp_app(RelayConfig::local(), &[("MAIL_ENCRYPTION", "smtps")])
}

#[laravel::test(app = smtps_against_plaintext_app)]
async fn implicit_tls_refuses_a_relay_without_tls() -> laravel::Result<()> {
    take_relay();

    let sent = mail::to("to@example.com")
        .send(Message::new().subject("TLS").text("Hello"))
        .await;

    let _ = sent.expect_err("the relay never completes the TLS handshake");

    Ok(())
}

fn starttls_app() -> Application {
    smtp_app(RelayConfig::local(), &[("MAIL_ENCRYPTION", "tls")])
}

#[laravel::test(app = starttls_app)]
async fn required_starttls_never_downgrades_to_plaintext() -> laravel::Result<()> {
    let relay = take_relay();

    let sent = mail::to("to@example.com")
        .send(Message::new().subject("STARTTLS").text("Hello"))
        .await;

    let _ = sent.expect_err("the relay doesn't offer STARTTLS");
    assert!(
        !relay
            .command_log()
            .iter()
            .any(|command| command.to_ascii_uppercase().starts_with("MAIL FROM")),
        "no message or credential crosses the plaintext connection"
    );

    Ok(())
}

fn smtp_without_host_app() -> Application {
    smtp_app_without_relay(&[])
}

#[laravel::test(app = smtp_without_host_app)]
async fn a_missing_host_fails_clearly() -> laravel::Result<()> {
    let sent = mail::to("to@example.com")
        .send(Message::new().subject("No host").text("Hello"))
        .await;

    let error = sent.expect_err("the smtp mailer has no host");
    assert!(
        error.to_string().contains("`MAIL_HOST` isn't set"),
        "the error names the variable: {error}"
    );

    Ok(())
}

fn plaintext_with_credentials_app() -> Application {
    smtp_app_without_relay(&[
        ("MAIL_HOST", "127.0.0.1"),
        ("MAIL_ENCRYPTION", "none"),
        ("MAIL_USERNAME", "user"),
        ("MAIL_PASSWORD", "super-secret"),
    ])
}

#[laravel::test(app = plaintext_with_credentials_app)]
async fn plaintext_with_credentials_is_rejected_without_leaking_them() -> laravel::Result<()> {
    let sent = mail::to("to@example.com")
        .send(Message::new().subject("Rejected").text("Hello"))
        .await;

    let error = sent.expect_err("plaintext mode forbids credentials");
    assert!(
        error.to_string().contains("unauthenticated local relay"),
        "the error explains the restriction: {error}"
    );
    assert!(
        !error.to_string().contains("super-secret"),
        "the error never echoes the password: {error}"
    );

    Ok(())
}

fn smtp_without_password_app() -> Application {
    smtp_app_without_relay(&[("MAIL_HOST", "127.0.0.1"), ("MAIL_USERNAME", "user")])
}

#[laravel::test(app = smtp_without_password_app)]
async fn credentials_without_a_password_fail_clearly() -> laravel::Result<()> {
    let sent = mail::to("to@example.com")
        .send(Message::new().subject("Half").text("Hello"))
        .await;

    let error = sent.expect_err("the username has no password");
    assert!(
        error
            .to_string()
            .contains("`MAIL_USERNAME` and `MAIL_PASSWORD` must be set together"),
        "the error names both variables: {error}"
    );

    Ok(())
}

#[laravel::test(app = down_relay_app)]
async fn the_mail_fake_still_intercepts_sends_with_the_smtp_mailer_selected() -> laravel::Result<()> {
    let fake = mail::fake();

    mail::to("to@example.com")
        .send(Message::new().subject("Faked").text("Hello"))
        .await?;

    fake.assert_sent_where::<Message>(|sent| sent.has_to("to@example.com") && sent.subject() == "Faked");

    Ok(())
}

#[laravel::test]
async fn the_default_log_mailer_sends_without_any_smtp_settings(_app: Application) -> laravel::Result<()> {
    mail::to("to@example.com")
        .send(Message::new().subject("Logged").text("Hello"))
        .await?;

    Ok(())
}
