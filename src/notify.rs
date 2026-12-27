//! Notifications on snatches, downloads and failures: Discord, Slack, Telegram, Pushover, Gotify,
//! e-mail (SMTP with TLS), an Apprise API server, or any JSON webhook.

use crate::ctx::Core;
use crate::secrets;
use crate::sql::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Snatch,
    Download,
    Fail,
    Test,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Notifier {
    pub id: i64,
    pub kind: String,
    pub name: String,
    /// Kind-specific settings (webhook URL, tokens, SMTP server...). Stored encrypted.
    pub config: serde_json::Map<String, Value>,
    pub on_snatch: bool,
    pub on_download: bool,
    pub on_fail: bool,
    pub enabled: bool,
}

/// Each kind with the settings fields it needs (key, label, is_secret).
pub const KINDS: [(&str, &str, &[(&str, &str, bool)]); 8] = [
    ("discord", "Discord", &[("webhook_url", "Webhook URL", true)]),
    ("slack", "Slack", &[("webhook_url", "Webhook URL", true)]),
    ("telegram", "Telegram", &[("bot_token", "Bot token", true), ("chat_id", "Chat ID", false)]),
    ("pushover", "Pushover", &[("app_token", "Application token", true), ("user_key", "User key", true)]),
    ("gotify", "Gotify", &[("server_url", "Server URL", false), ("app_token", "Application token", true)]),
    ("email", "E-mail (SMTP)", &[("host", "SMTP server", false), ("port", "Port (465 or 587)", false), ("username", "Username", false), ("password", "Password", true), ("from", "From address", false), ("to", "To address", false)]),
    ("apprise", "Apprise API", &[("server_url", "Apprise API URL (…/notify)", false), ("urls", "Apprise URLs", true)]),
    ("webhook", "Generic webhook (JSON)", &[("url", "URL", true)]),
];

/// A settings field of this notification kind that isn't secret (safe to show in the browser).
pub fn is_public_field(kind: &str, key: &str) -> bool {
    KINDS.iter().find(|k| k.0 == kind).map(|k| k.2.iter().any(|f| f.0 == key && !f.2)).unwrap_or(false)
}

pub fn is_known_field(kind: &str, key: &str) -> bool {
    KINDS.iter().find(|k| k.0 == kind).map(|k| k.2.iter().any(|f| f.0 == key)).unwrap_or(false)
}

pub fn list(core: &Core) -> Vec<Notifier> {
    core.db
        .with(|c| {
            let mut st = c.prepare("SELECT id,kind,name,config,on_snatch,on_download,on_fail,enabled FROM notifications ORDER BY name")?;
            let v = st
                .query_map([], |r| {
                    let raw: String = r.get(3)?;
                    let plain = secrets::decrypt(&raw);
                    Ok(Notifier {
                        id: r.get(0)?,
                        kind: r.get(1)?,
                        name: r.get(2)?,
                        config: serde_json::from_str(&plain).unwrap_or_default(),
                        on_snatch: r.get(4)?,
                        on_download: r.get(5)?,
                        on_fail: r.get(6)?,
                        enabled: r.get(7)?,
                    })
                })?
                .collect::<Result<_, _>>()?;
            Ok(v)
        })
        .unwrap_or_default()
}

pub fn save(core: &Core, n: &Notifier) -> Result<i64, String> {
    let enc = secrets::encrypt(&Value::Object(n.config.clone()).to_string());
    core.db
        .with(|c| {
            if n.id == 0 {
                c.execute(
                    "INSERT INTO notifications(kind,name,config,on_snatch,on_download,on_fail,enabled) VALUES(?1,?2,?3,?4,?5,?6,?7)",
                    params![n.kind, n.name, enc, n.on_snatch, n.on_download, n.on_fail, n.enabled],
                )?;
                Ok(c.last_insert_rowid())
            } else {
                c.execute(
                    "UPDATE notifications SET kind=?2,name=?3,config=?4,on_snatch=?5,on_download=?6,on_fail=?7,enabled=?8 WHERE id=?1",
                    params![n.id, n.kind, n.name, enc, n.on_snatch, n.on_download, n.on_fail, n.enabled],
                )?;
                Ok(n.id)
            }
        })
        .map_err(|e| e.to_string())
}

pub fn delete(core: &Core, id: i64) {
    let _ = core.db.with(|c| c.execute("DELETE FROM notifications WHERE id=?1", [id]));
}

/// Sends to every enabled notifier subscribed to the event, in the background.
pub fn send(core: &Core, event: Event, message: &str) {
    let targets: Vec<Notifier> = list(core)
        .into_iter()
        .filter(|n| n.enabled && match event {
            Event::Snatch => n.on_snatch,
            Event::Download => n.on_download,
            Event::Fail => n.on_fail,
            Event::Test => true,
        })
        .collect();
    if targets.is_empty() {
        return;
    }
    let msg = message.to_string();
    std::thread::spawn(move || {
        for n in targets {
            if let Err(e) = deliver(&n, event, &msg) {
                log::warn!(target: "comicscache::notify", "{} notification failed: {e}", n.name);
            }
        }
    });
}

fn title_for(event: Event) -> &'static str {
    match event {
        Event::Snatch => "ComicsCache: snatched",
        Event::Download => "ComicsCache: downloaded",
        Event::Fail => "ComicsCache: download failed",
        Event::Test => "ComicsCache: test",
    }
}

pub fn deliver(n: &Notifier, event: Event, message: &str) -> Result<(), String> {
    let cfg = |k: &str| n.config.get(k).and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
    let agent = crate::http::agent();
    let title = title_for(event);
    let map_err = |e: ureq::Error| crate::logging::redact(&e.to_string());
    match n.kind.as_str() {
        "discord" => agent.post(&cfg("webhook_url")).send_json(json!({"content": format!("**{title}**\n{message}")})).map(|_| ()).map_err(map_err),
        "slack" => agent.post(&cfg("webhook_url")).send_json(json!({"text": format!("*{title}*\n{message}")})).map(|_| ()).map_err(map_err),
        "telegram" => agent
            .post(&format!("https://api.telegram.org/bot{}/sendMessage", cfg("bot_token")))
            .send_json(json!({"chat_id": cfg("chat_id"), "text": format!("{title}\n{message}")}))
            .map(|_| ())
            .map_err(map_err),
        "pushover" => agent
            .post("https://api.pushover.net/1/messages.json")
            .send_form(&[("token", &cfg("app_token")), ("user", &cfg("user_key")), ("title", title), ("message", message)])
            .map(|_| ())
            .map_err(map_err),
        "gotify" => agent
            .post(&format!("{}/message", cfg("server_url").trim_end_matches('/')))
            .set("X-Gotify-Key", &cfg("app_token"))
            .send_json(json!({"title": title, "message": message, "priority": 5}))
            .map(|_| ())
            .map_err(map_err),
        "apprise" => agent.post(&cfg("server_url")).send_json(json!({"urls": cfg("urls"), "title": title, "body": message})).map(|_| ()).map_err(map_err),
        "webhook" => agent.post(&cfg("url")).send_json(json!({"event": format!("{event:?}").to_lowercase(), "title": title, "message": message})).map(|_| ()).map_err(map_err),
        "email" => send_email(&cfg("host"), cfg("port").parse().unwrap_or(465), &cfg("username"), &cfg("password"), &cfg("from"), &cfg("to"), title, message),
        other => Err(format!("Unknown notification type {other}")),
    }
}

trait Stream: std::io::Read + Write {}
impl<T: std::io::Read + Write> Stream for T {}

/// TLS settings for the mail server connection: the aws-lc-rs provider (rustls' default, with
/// post-quantum key exchange), rustls' safe default TLS versions (1.2 and 1.3) and the Mozilla roots.
fn tls_config() -> Result<Arc<rustls::ClientConfig>, String> {
    let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(|e| format!("Couldn't set up TLS: {e}"))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Arc::new(config))
}

fn wrap_tls(tcp: TcpStream, host: &str) -> Result<Box<dyn Stream>, String> {
    let name = rustls::pki_types::ServerName::try_from(host.to_string()).map_err(|e| e.to_string())?;
    let conn = rustls::ClientConnection::new(tls_config()?, name).map_err(|e| e.to_string())?;
    Ok(Box::new(rustls::StreamOwned::new(conn, tcp)))
}

struct Smtp {
    reader: BufReader<Box<dyn Stream>>,
}

impl Smtp {
    fn read_reply(&mut self) -> Result<(u16, String), String> {
        let mut all = String::new();
        loop {
            let mut line = String::new();
            self.reader.read_line(&mut line).map_err(|e| format!("Mail server closed the connection: {e}"))?;
            if line.len() < 4 {
                return Err(format!("Unexpected reply from mail server: {line}"));
            }
            all.push_str(&line);
            if line.as_bytes()[3] == b' ' {
                let code = line[..3].parse().unwrap_or(0);
                return Ok((code, all));
            }
        }
    }

    fn cmd(&mut self, c: &str, expect: u16) -> Result<String, String> {
        self.reader.get_mut().write_all(format!("{c}\r\n").as_bytes()).map_err(|e| e.to_string())?;
        let (code, text) = self.read_reply()?;
        if code != expect {
            let shown = if c.starts_with("AUTH") || c.len() > 40 { "(login)" } else { c };
            return Err(format!("Mail server refused {shown}: {}", crate::logging::redact(text.trim())));
        }
        Ok(text)
    }
}

/// Minimal SMTP client: implicit TLS on 465, STARTTLS otherwise; AUTH LOGIN.
#[allow(clippy::too_many_arguments)]
pub fn send_email(host: &str, port: u16, user: &str, pass: &str, from: &str, to: &str, subject: &str, body: &str) -> Result<(), String> {
    use base64::Engine;
    if host.is_empty() || to.is_empty() || from.is_empty() {
        return Err("Fill in the SMTP server, From and To".into());
    }
    let tcp = TcpStream::connect((host, port)).map_err(|e| format!("Can't reach {host}:{port}: {e}"))?;
    tcp.set_read_timeout(Some(Duration::from_secs(30))).ok();
    let b64 = |s: &str| base64::engine::general_purpose::STANDARD.encode(s);
    let mut smtp = if port == 465 {
        Smtp { reader: BufReader::new(wrap_tls(tcp, host)?) }
    } else {
        let mut plain = Smtp { reader: BufReader::new(Box::new(tcp.try_clone().map_err(|e| e.to_string())?) as Box<dyn Stream>) };
        plain.read_reply()?;
        plain.cmd("EHLO comicscache", 250)?;
        plain.cmd("STARTTLS", 220)?;
        Smtp { reader: BufReader::new(wrap_tls(tcp, host)?) }
    };
    if port == 465 {
        smtp.read_reply()?;
    }
    smtp.cmd("EHLO comicscache", 250)?;
    if !user.is_empty() {
        smtp.cmd("AUTH LOGIN", 334)?;
        smtp.cmd(&b64(user), 334)?;
        smtp.cmd(&b64(pass), 235)?;
    }
    smtp.cmd(&format!("MAIL FROM:<{from}>"), 250)?;
    smtp.cmd(&format!("RCPT TO:<{to}>"), 250)?;
    smtp.cmd("DATA", 354)?;
    let date = chrono::Utc::now().to_rfc2822();
    let body = body.replace("\n.", "\n..");
    smtp.cmd(&format!("From: {from}\r\nTo: {to}\r\nSubject: {subject}\r\nDate: {date}\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n{body}\r\n."), 250)?;
    let _ = smtp.cmd("QUIT", 221);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_is_encrypted() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::for_test(dir.path());
        let mut cfg = serde_json::Map::new();
        cfg.insert("webhook_url".into(), json!("https://discord.example/hook/SECRET"));
        save(&core, &Notifier { kind: "discord".into(), name: "D".into(), config: cfg, enabled: true, on_fail: true, ..Default::default() }).unwrap();
        let raw: String = core.db.with(|c| c.query_row("SELECT config FROM notifications", [], |r| r.get(0))).unwrap();
        assert!(!raw.contains("SECRET"));
        assert_eq!(list(&core)[0].config["webhook_url"], "https://discord.example/hook/SECRET");
    }

    #[test]
    fn tls_config_builds_with_tls12_and_tls13() {
        let config = tls_config().expect("TLS config");
        // Same versions the old ClientConfig::builder() allowed, so older mail servers keep working.
        let versions: Vec<_> = config.crypto_provider().cipher_suites.iter().map(|s| s.version().version).collect();
        assert!(versions.contains(&rustls::ProtocolVersion::TLSv1_3));
        assert!(versions.contains(&rustls::ProtocolVersion::TLSv1_2));
        assert!(!config.crypto_provider().kx_groups.is_empty());
    }

    #[test]
    fn mail_connection_starts_a_tls_handshake() {
        use std::io::Read;
        // A local listener stands in for the mail server; it only reads what the client sends first.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let mut buf = vec![0u8; 4096];
            let n = sock.read(&mut buf).unwrap();
            buf.truncate(n);
            buf
        });
        let tcp = TcpStream::connect(addr).unwrap();
        tcp.set_read_timeout(Some(std::time::Duration::from_secs(2))).unwrap();
        let mut stream = wrap_tls(tcp, "mail.example.com").unwrap();
        // The first read sends the ClientHello; the fake server never answers, so the read fails.
        let _ = stream.read(&mut [0u8; 1]);
        let hello = server.join().unwrap();
        assert_eq!(hello.first(), Some(&0x16), "a TLS handshake record");
        assert!(hello.windows(16).any(|w| w == b"mail.example.com"), "the server name is sent (SNI)");
    }
}
