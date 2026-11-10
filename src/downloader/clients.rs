//! Download clients: SABnzbd, NZBGet, qBittorrent, Transmission, Deluge, rTorrent and Blackhole folders.
//! Each client can add a release and report its status so completed downloads get post-processed.

use crate::db::Db;
use crate::secrets;
use base64::Engine;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Client {
    pub id: i64,
    pub name: String,
    pub kind: String,
    pub url: String,
    pub username: String,
    #[serde(skip_serializing)]
    pub password: String,
    #[serde(skip_serializing)]
    pub api_key: String,
    pub category: String,
    /// Blackhole folder, or the save path to ask torrent clients for.
    pub directory: String,
    pub enabled: bool,
    pub priority: i64,
}

pub const KINDS: [(&str, &str, &str); 7] = [
    ("sabnzbd", "SABnzbd", "nzb"),
    ("nzbget", "NZBGet", "nzb"),
    ("qbittorrent", "qBittorrent", "torrent"),
    ("transmission", "Transmission", "torrent"),
    ("deluge", "Deluge", "torrent"),
    ("rtorrent", "rTorrent", "torrent"),
    ("blackhole", "Blackhole folder", "any"),
];

pub fn handles(kind: &str, release_kind: &str) -> bool {
    KINDS.iter().find(|k| k.0 == kind).map(|k| k.2 == "any" || k.2 == release_kind).unwrap_or(false)
}

pub fn list(db: &Db) -> Vec<Client> {
    db.with(|c| {
        let mut st = c.prepare("SELECT id,name,kind,url,username,password,api_key,category,directory,enabled,priority FROM download_clients ORDER BY priority DESC, name")?;
        let v = st
            .query_map([], |r| {
                Ok(Client {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    kind: r.get(2)?,
                    url: r.get(3)?,
                    username: r.get(4)?,
                    password: secrets::decrypt(&r.get::<_, String>(5)?),
                    api_key: secrets::decrypt(&r.get::<_, String>(6)?),
                    category: r.get(7)?,
                    directory: r.get(8)?,
                    enabled: r.get(9)?,
                    priority: r.get(10)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(v)
    })
    .unwrap_or_default()
}

pub fn save(db: &Db, cl: &Client) -> Result<i64, String> {
    if cl.name.trim().is_empty() {
        return Err("A download client needs a name".into());
    }
    if cl.kind == "blackhole" && cl.directory.trim().is_empty() {
        return Err("Choose the blackhole folder".into());
    }
    let (pw, key) = (secrets::encrypt(&cl.password), secrets::encrypt(&cl.api_key));
    db.with(|c| {
        if cl.id == 0 {
            c.execute(
                "INSERT INTO download_clients(name,kind,url,username,password,api_key,category,directory,enabled,priority) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
                params![cl.name.trim(), cl.kind, cl.url.trim(), cl.username, pw, key, cl.category, cl.directory, cl.enabled, cl.priority],
            )?;
            Ok(c.last_insert_rowid())
        } else {
            c.execute(
                "UPDATE download_clients SET name=?2,kind=?3,url=?4,username=?5,password=?6,api_key=?7,category=?8,directory=?9,enabled=?10,priority=?11 WHERE id=?1",
                params![cl.id, cl.name.trim(), cl.kind, cl.url.trim(), cl.username, pw, key, cl.category, cl.directory, cl.enabled, cl.priority],
            )?;
            Ok(cl.id)
        }
    })
    .map_err(|e| e.to_string())
}

pub fn delete(db: &Db, id: i64) {
    let _ = db.with(|c| c.execute("DELETE FROM download_clients WHERE id=?1", [id]));
}

#[derive(Clone, Debug, PartialEq)]
pub enum RemoteStatus {
    Queued,
    Downloading(f32),
    Completed(PathBuf),
    Failed(String),
    Unknown,
}

fn base(cl: &Client) -> String {
    cl.url.trim().trim_end_matches('/').to_string()
}

fn err(cl: &Client, e: impl std::fmt::Display) -> String {
    format!("{} ({}): {}", cl.name, cl.kind, crate::logging::redact(&e.to_string()))
}

/// Sends a release to the client. Returns the client's reference (job id / torrent hash / file name).
pub fn add(cl: &Client, title: &str, link: &str, tag: &str) -> Result<String, String> {
    let agent = crate::http::agent();
    match cl.kind.as_str() {
        "sabnzbd" => {
            let url = format!(
                "{}/api?mode=addurl&output=json&name={}&nzbname={}&cat={}&apikey={}",
                base(cl),
                urlencoding::encode(link),
                urlencoding::encode(title),
                urlencoding::encode(&cl.category),
                urlencoding::encode(&cl.api_key)
            );
            let v: Value = agent.get(&url).call().map_err(|e| err(cl, e))?.into_json().map_err(|e| err(cl, e))?;
            if v["status"].as_bool() == Some(true) {
                Ok(v["nzo_ids"][0].as_str().unwrap_or("").to_string())
            } else {
                Err(err(cl, v["error"].as_str().unwrap_or("refused the NZB")))
            }
        }
        "nzbget" => {
            let body = json!({"method": "append", "params": [format!("{title}.nzb"), link, cl.category, 0, false, false, "", 0, "SCORE", []], "id": 1});
            let v: Value = nzbget_call(cl, body)?;
            match v["result"].as_i64() {
                Some(id) if id > 0 => Ok(id.to_string()),
                _ => Err(err(cl, "refused the NZB")),
            }
        }
        "qbittorrent" => {
            let session = qbit_session(cl)?;
            let mut form = vec![("urls", link.to_string()), ("category", cl.category.clone()), ("tags", tag.to_string())];
            if !cl.directory.is_empty() {
                form.push(("savepath", cl.directory.clone()));
            }
            let pairs: Vec<(&str, &str)> = form.iter().map(|(k, v)| (*k, v.as_str())).collect();
            let r = with_auth(agent.post(&format!("{}/api/v2/torrents/add", base(cl))), &session).set("Referer", &base(cl)).send_form(&pairs).map_err(|e| err(cl, e))?;
            let text = r.into_string().unwrap_or_default();
            if text.trim().eq_ignore_ascii_case("fails.") {
                Err(err(cl, "refused the torrent"))
            } else {
                Ok(tag.to_string())
            }
        }
        "transmission" => {
            let mut args = json!({"filename": link});
            if !cl.directory.is_empty() {
                args["download-dir"] = json!(cl.directory);
            }
            let v = transmission_call(cl, json!({"method": "torrent-add", "arguments": args}))?;
            let t = if v["arguments"]["torrent-added"].is_object() { &v["arguments"]["torrent-added"] } else { &v["arguments"]["torrent-duplicate"] };
            t["hashString"].as_str().map(|s| s.to_string()).ok_or_else(|| err(cl, v["result"].as_str().unwrap_or("refused the torrent")))
        }
        "deluge" => {
            let cookie = deluge_login(cl)?;
            let mut opts = json!({});
            if !cl.directory.is_empty() {
                opts["download_location"] = json!(cl.directory);
            }
            let method = if link.starts_with("magnet:") { "core.add_torrent_magnet" } else { "core.add_torrent_url" };
            let v = deluge_call(cl, &cookie, method, json!([link, opts]))?;
            v["result"].as_str().map(|s| s.to_string()).ok_or_else(|| err(cl, v["error"]["message"].as_str().unwrap_or("refused the torrent")))
        }
        "rtorrent" => {
            let xml = format!(
                "<?xml version=\"1.0\"?><methodCall><methodName>load.start</methodName><params><param><value><string></string></value></param><param><value><string>{}</string></value></param><param><value><string>d.custom1.set={}</string></value></param></params></methodCall>",
                crate::metadata::comicinfo::xml_escape(link),
                crate::metadata::comicinfo::xml_escape(tag)
            );
            let req = with_auth(agent.post(&base(cl)).set("Content-Type", "text/xml"), &auth_headers(cl));
            let r = req.send_string(&xml).map_err(|e| err(cl, e))?.into_string().unwrap_or_default();
            if r.contains("<fault>") {
                Err(err(cl, "refused the torrent"))
            } else {
                Ok(tag.to_string())
            }
        }
        "blackhole" => {
            let dir = PathBuf::from(&cl.directory);
            std::fs::create_dir_all(&dir).map_err(|e| err(cl, e))?;
            let safe = crate::naming::sanitize_path_component(title);
            if link.starts_with("magnet:") {
                let p = dir.join(format!("{safe}.magnet"));
                std::fs::write(&p, link).map_err(|e| err(cl, e))?;
                return Ok(p.to_string_lossy().to_string());
            }
            let bytes = crate::http::get_bytes(link)?;
            let ext = if bytes.starts_with(b"d8:announce") || bytes.starts_with(b"d") && !bytes.starts_with(b"<") { "torrent" } else { "nzb" };
            let p = dir.join(format!("{safe}.{ext}"));
            std::fs::write(&p, bytes).map_err(|e| err(cl, e))?;
            Ok(p.to_string_lossy().to_string())
        }
        other => Err(format!("Unknown client type {other}")),
    }
}

/// Torrent clients sign in with an API key when one is set (sent as a Bearer token, plus `X-Api-Key`
/// for setups behind a key-checking proxy); otherwise with the username and password.
pub fn uses_api_key(cl: &Client) -> bool {
    !cl.api_key.trim().is_empty() && matches!(cl.kind.as_str(), "qbittorrent" | "transmission" | "deluge" | "rtorrent")
}

/// Headers that authenticate a request to a torrent client.
pub fn auth_headers(cl: &Client) -> Vec<(String, String)> {
    if uses_api_key(cl) {
        let k = cl.api_key.trim();
        vec![("Authorization".into(), format!("Bearer {k}")), ("X-Api-Key".into(), k.to_string())]
    } else if !cl.username.is_empty() {
        vec![("Authorization".into(), basic(cl))]
    } else {
        vec![]
    }
}

fn with_auth(mut req: ureq::Request, headers: &[(String, String)]) -> ureq::Request {
    for (k, v) in headers {
        req = req.set(k, v);
    }
    req
}

fn basic(cl: &Client) -> String {
    format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", cl.username, cl.password)))
}

fn nzbget_call(cl: &Client, body: Value) -> Result<Value, String> {
    crate::http::agent()
        .post(&format!("{}/jsonrpc", base(cl)))
        .set("Authorization", &basic(cl))
        .send_json(body)
        .map_err(|e| err(cl, e))?
        .into_json()
        .map_err(|e| err(cl, e))
}

/// qBittorrent session: the API key header, or the cookie from a username/password login.
fn qbit_session(cl: &Client) -> Result<Vec<(String, String)>, String> {
    if uses_api_key(cl) {
        return Ok(auth_headers(cl));
    }
    qbit_login(cl).map(|sid| vec![("Cookie".to_string(), format!("SID={sid}"))])
}

fn qbit_login(cl: &Client) -> Result<String, String> {
    let r = crate::http::agent()
        .post(&format!("{}/api/v2/auth/login", base(cl)))
        .set("Referer", &base(cl))
        .send_form(&[("username", &cl.username), ("password", &cl.password)])
        .map_err(|e| err(cl, e))?;
    let cookie = r.header("set-cookie").unwrap_or("").to_string();
    let body = r.into_string().unwrap_or_default();
    if !body.contains("Ok") {
        return Err(err(cl, "wrong username or password"));
    }
    cookie.split(';').next().and_then(|c| c.strip_prefix("SID=")).map(|s| s.to_string()).ok_or_else(|| err(cl, "didn't start a session"))
}

fn transmission_call(cl: &Client, body: Value) -> Result<Value, String> {
    let url = if cl.url.contains("/transmission/") { base(cl) } else { format!("{}/transmission/rpc", base(cl)) };
    let send = |sid: &str| {
        with_auth(crate::http::agent().post(&url).set("X-Transmission-Session-Id", sid), &auth_headers(cl)).send_json(body.clone())
    };
    match send("") {
        Ok(r) => r.into_json().map_err(|e| err(cl, e)),
        // Transmission answers 409 with the session id to use.
        Err(ureq::Error::Status(409, r)) => {
            let sid = r.header("X-Transmission-Session-Id").unwrap_or("").to_string();
            send(&sid).map_err(|e| err(cl, e))?.into_json().map_err(|e| err(cl, e))
        }
        Err(e) => Err(err(cl, e)),
    }
}

/// Deluge session headers: the API key, or the cookie from logging in with the password.
fn deluge_login(cl: &Client) -> Result<Vec<(String, String)>, String> {
    if uses_api_key(cl) {
        return Ok(auth_headers(cl));
    }
    let r = crate::http::agent()
        .post(&format!("{}/json", base(cl)))
        .send_json(json!({"method": "auth.login", "params": [cl.password], "id": 1}))
        .map_err(|e| err(cl, e))?;
    let cookie = r.header("set-cookie").unwrap_or("").split(';').next().unwrap_or("").to_string();
    let v: Value = r.into_json().map_err(|e| err(cl, e))?;
    if v["result"].as_bool() != Some(true) {
        return Err(err(cl, "wrong password"));
    }
    Ok(vec![("Cookie".to_string(), cookie)])
}

fn deluge_call(cl: &Client, session: &[(String, String)], method: &str, params_v: Value) -> Result<Value, String> {
    with_auth(crate::http::agent().post(&format!("{}/json", base(cl))), session)
        .send_json(json!({"method": method, "params": params_v, "id": 2}))
        .map_err(|e| err(cl, e))?
        .into_json()
        .map_err(|e| err(cl, e))
}

/// Asks the client how a download is doing.
pub fn status(cl: &Client, reference: &str) -> Result<RemoteStatus, String> {
    let agent = crate::http::agent();
    match cl.kind.as_str() {
        "sabnzbd" => {
            let q = |mode: &str| -> Result<Value, String> {
                agent.get(&format!("{}/api?mode={mode}&output=json&apikey={}", base(cl), urlencoding::encode(&cl.api_key))).call().map_err(|e| err(cl, e))?.into_json().map_err(|e| err(cl, e))
            };
            let queue = q("queue")?;
            if let Some(slot) = queue["queue"]["slots"].as_array().and_then(|a| a.iter().find(|s| s["nzo_id"].as_str() == Some(reference))) {
                let pct: f32 = slot["percentage"].as_str().and_then(|p| p.parse().ok()).unwrap_or(0.0);
                return Ok(RemoteStatus::Downloading(pct / 100.0));
            }
            let hist = q("history")?;
            if let Some(slot) = hist["history"]["slots"].as_array().and_then(|a| a.iter().find(|s| s["nzo_id"].as_str() == Some(reference))) {
                return Ok(match slot["status"].as_str().unwrap_or("") {
                    "Completed" => RemoteStatus::Completed(PathBuf::from(slot["storage"].as_str().unwrap_or(""))),
                    "Failed" => RemoteStatus::Failed(slot["fail_message"].as_str().unwrap_or("Download failed").to_string()),
                    _ => RemoteStatus::Downloading(1.0),
                });
            }
            Ok(RemoteStatus::Unknown)
        }
        "nzbget" => {
            let groups = nzbget_call(cl, json!({"method": "listgroups", "params": [0], "id": 1}))?;
            if let Some(g) = groups["result"].as_array().and_then(|a| a.iter().find(|g| g["NZBID"].to_string() == reference)) {
                let total = g["FileSizeMB"].as_f64().unwrap_or(1.0).max(1.0);
                let left = g["RemainingSizeMB"].as_f64().unwrap_or(0.0);
                return Ok(RemoteStatus::Downloading((1.0 - left / total) as f32));
            }
            let hist = nzbget_call(cl, json!({"method": "history", "params": [false], "id": 1}))?;
            if let Some(h) = hist["result"].as_array().and_then(|a| a.iter().find(|g| g["NZBID"].to_string() == reference)) {
                let st = h["Status"].as_str().unwrap_or("");
                return Ok(if st.starts_with("SUCCESS") {
                    RemoteStatus::Completed(PathBuf::from(h["DestDir"].as_str().unwrap_or("")))
                } else if st.starts_with("FAILURE") || st.starts_with("DELETED") {
                    RemoteStatus::Failed(format!("NZBGet reported {st}"))
                } else {
                    RemoteStatus::Downloading(1.0)
                });
            }
            Ok(RemoteStatus::Unknown)
        }
        "qbittorrent" => {
            let session = qbit_session(cl)?;
            let v: Value = with_auth(agent.get(&format!("{}/api/v2/torrents/info?tag={}", base(cl), urlencoding::encode(reference))), &session)
                .call()
                .map_err(|e| err(cl, e))?
                .into_json()
                .map_err(|e| err(cl, e))?;
            let Some(t) = v.as_array().and_then(|a| a.first()).cloned() else { return Ok(RemoteStatus::Unknown) };
            let state = t["state"].as_str().unwrap_or("");
            let progress = t["progress"].as_f64().unwrap_or(0.0) as f32;
            Ok(if state == "error" || state == "missingFiles" {
                RemoteStatus::Failed(format!("qBittorrent state: {state}"))
            } else if progress >= 1.0 {
                RemoteStatus::Completed(PathBuf::from(t["content_path"].as_str().or(t["save_path"].as_str()).unwrap_or("")))
            } else {
                RemoteStatus::Downloading(progress)
            })
        }
        "transmission" => {
            let v = transmission_call(cl, json!({"method": "torrent-get", "arguments": {"ids": [reference], "fields": ["percentDone", "error", "errorString", "downloadDir", "name"]}}))?;
            let Some(t) = v["arguments"]["torrents"].as_array().and_then(|a| a.first()).cloned() else { return Ok(RemoteStatus::Unknown) };
            Ok(if t["error"].as_i64().unwrap_or(0) != 0 {
                RemoteStatus::Failed(t["errorString"].as_str().unwrap_or("error").to_string())
            } else if t["percentDone"].as_f64().unwrap_or(0.0) >= 1.0 {
                RemoteStatus::Completed(PathBuf::from(t["downloadDir"].as_str().unwrap_or("")).join(t["name"].as_str().unwrap_or("")))
            } else {
                RemoteStatus::Downloading(t["percentDone"].as_f64().unwrap_or(0.0) as f32)
            })
        }
        "deluge" => {
            let cookie = deluge_login(cl)?;
            let v = deluge_call(cl, &cookie, "core.get_torrent_status", json!([reference, ["progress", "state", "save_path", "name"]]))?;
            let t = &v["result"];
            if !t.is_object() || t.as_object().map(|o| o.is_empty()).unwrap_or(true) {
                return Ok(RemoteStatus::Unknown);
            }
            Ok(match t["state"].as_str().unwrap_or("") {
                "Error" => RemoteStatus::Failed("Deluge reported an error".into()),
                "Seeding" | "Paused" if t["progress"].as_f64().unwrap_or(0.0) >= 100.0 => RemoteStatus::Completed(PathBuf::from(t["save_path"].as_str().unwrap_or("")).join(t["name"].as_str().unwrap_or(""))),
                _ => RemoteStatus::Downloading((t["progress"].as_f64().unwrap_or(0.0) / 100.0) as f32),
            })
        }
        // rTorrent and blackholes don't report back; finished files are picked up by folder monitoring.
        _ => Ok(RemoteStatus::Unknown),
    }
}

/// Checks the connection and credentials.
pub fn test(cl: &Client) -> Result<String, String> {
    let agent = crate::http::agent();
    match cl.kind.as_str() {
        "sabnzbd" => {
            let v: Value = agent.get(&format!("{}/api?mode=version&output=json&apikey={}", base(cl), urlencoding::encode(&cl.api_key))).call().map_err(|e| err(cl, e))?.into_json().map_err(|e| err(cl, e))?;
            Ok(format!("Connected to SABnzbd {}", v["version"].as_str().unwrap_or("")))
        }
        "nzbget" => {
            let v = nzbget_call(cl, json!({"method": "version", "params": [], "id": 1}))?;
            Ok(format!("Connected to NZBGet {}", v["result"].as_str().unwrap_or("")))
        }
        "qbittorrent" => {
            let session = qbit_session(cl)?;
            let v = with_auth(agent.get(&format!("{}/api/v2/app/version", base(cl))), &session).call().map_err(|e| err(cl, e))?.into_string().unwrap_or_default();
            Ok(format!("Connected to qBittorrent {}{}", v.trim(), if uses_api_key(cl) { " with the API key" } else { "" }))
        }
        "transmission" => transmission_call(cl, json!({"method": "session-get"})).map(|v| format!("Connected to Transmission {}", v["arguments"]["version"].as_str().unwrap_or(""))),
        "deluge" => {
            let session = deluge_login(cl)?;
            let v = deluge_call(cl, &session, "daemon.info", json!([]))?;
            Ok(format!("Connected to Deluge {}{}", v["result"].as_str().unwrap_or(""), if uses_api_key(cl) { " with the API key" } else { "" }))
        }
        "rtorrent" => {
            let xml = "<?xml version=\"1.0\"?><methodCall><methodName>system.client_version</methodName></methodCall>";
            let req = with_auth(agent.post(&base(cl)).set("Content-Type", "text/xml"), &auth_headers(cl));
            req.send_string(xml).map_err(|e| err(cl, e))?;
            Ok("Connected to rTorrent".into())
        }
        "blackhole" => {
            let p = PathBuf::from(&cl.directory);
            if p.is_dir() {
                Ok("The blackhole folder exists".into())
            } else {
                Err(format!("The folder {} doesn't exist", p.display()))
            }
        }
        _ => Err("Unknown client type".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_routing() {
        assert!(handles("sabnzbd", "nzb"));
        assert!(!handles("sabnzbd", "torrent"));
        assert!(handles("blackhole", "torrent"));
        assert!(handles("deluge", "torrent"));
    }

    #[test]
    fn api_key_replaces_username_and_password() {
        let with_key = Client { kind: "qbittorrent".into(), username: "me".into(), password: "pw".into(), api_key: " k123 ".into(), ..Default::default() };
        assert!(uses_api_key(&with_key));
        let h = auth_headers(&with_key);
        assert_eq!(h[0], ("Authorization".to_string(), "Bearer k123".to_string()));
        assert_eq!(h[1], ("X-Api-Key".to_string(), "k123".to_string()));
        let without = Client { kind: "transmission".into(), username: "me".into(), password: "pw".into(), ..Default::default() };
        assert!(!uses_api_key(&without));
        assert!(auth_headers(&without)[0].1.starts_with("Basic "));
        // Usenet clients keep their own key handling.
        assert!(!uses_api_key(&Client { kind: "sabnzbd".into(), api_key: "x".into(), ..Default::default() }));
    }

    #[test]
    fn blackhole_writes_magnets() {
        let dir = tempfile::tempdir().unwrap();
        let cl = Client { name: "Hole".into(), kind: "blackhole".into(), directory: dir.path().to_string_lossy().to_string(), enabled: true, ..Default::default() };
        let r = add(&cl, "Saga 001", "magnet:?xt=urn:btih:abc", "cc-1").unwrap();
        assert!(std::fs::read_to_string(r).unwrap().starts_with("magnet:"));
        assert!(test(&cl).is_ok());
    }

    #[test]
    fn secrets_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open_temp(dir.path()).unwrap();
        save(&db, &Client { name: "Q".into(), kind: "qbittorrent".into(), password: "pw123456".into(), enabled: true, ..Default::default() }).unwrap();
        assert_eq!(list(&db)[0].password, "pw123456");
    }
}
