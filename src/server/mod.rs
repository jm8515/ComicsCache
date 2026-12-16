//! Built-in HTTP server: REST API (+ OpenAPI), OPDS v1/v2 with
//! page streaming, KOReader sync, single sign-on, and a small responsive web reader.

pub mod api;
pub mod koreader;
pub mod oidc;
pub mod opds;
pub mod openapi;
pub mod schema;
pub mod web;

use crate::auth::{self, Access};
use crate::ctx::CoreRef;
use crate::formats::BookSource;
use crate::models::User;
use std::collections::HashMap;
use std::io::Read;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

pub struct Req<'a> {
    pub method: String,
    pub path: String,
    pub segs: Vec<String>,
    pub query: HashMap<String, String>,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
    pub user: Option<User>,
    pub core: &'a CoreRef,
    pub base_url: String,
}

impl Req<'_> {
    pub fn q(&self, k: &str) -> Option<&str> {
        self.query
            .get(k)
            .map(|s| s.as_str())
            .filter(|s| !s.is_empty())
    }
    pub fn q_i64(&self, k: &str) -> Option<i64> {
        self.q(k).and_then(|v| v.parse().ok())
    }
    pub fn header(&self, k: &str) -> Option<&str> {
        self.headers
            .get(&k.to_ascii_lowercase())
            .map(|s| s.as_str())
    }
    pub fn json(&self) -> Result<serde_json::Value, Reply> {
        if self.body.is_empty() {
            return Ok(serde_json::json!({}));
        }
        serde_json::from_slice(&self.body)
            .map_err(|e| Reply::error(400, &format!("The request body isn't valid JSON: {e}")))
    }
    pub fn user(&self) -> Result<&User, Reply> {
        self.user
            .as_ref()
            .ok_or_else(|| Reply::error(401, "Sign in first (session, API key or Basic auth)"))
    }
    pub fn admin(&self) -> Result<&User, Reply> {
        let u = self.user()?;
        if u.is_admin {
            Ok(u)
        } else {
            Err(Reply::error(403, "Only admins can do that"))
        }
    }
    pub fn access(&self) -> Result<Access, Reply> {
        Ok(Access::for_user(self.user()?))
    }
    pub fn accepts_webp(&self) -> bool {
        self.header("accept")
            .map(|a| a.contains("image/webp"))
            .unwrap_or(false)
    }
}

pub enum Body {
    Bytes(Vec<u8>),
    File(std::fs::File, u64),
}

pub struct Reply {
    pub status: u16,
    pub content_type: String,
    pub headers: Vec<(String, String)>,
    pub body: Body,
}

impl Reply {
    pub fn bytes(status: u16, ct: &str, b: Vec<u8>) -> Reply {
        Reply {
            status,
            content_type: ct.into(),
            headers: vec![],
            body: Body::Bytes(b),
        }
    }
    pub fn json(v: &serde_json::Value) -> Reply {
        Reply::bytes(
            200,
            "application/json; charset=utf-8",
            serde_json::to_vec(v).unwrap_or_default(),
        )
    }
    pub fn json_with(status: u16, v: &serde_json::Value) -> Reply {
        Reply::bytes(
            status,
            "application/json; charset=utf-8",
            serde_json::to_vec(v).unwrap_or_default(),
        )
    }
    pub fn ok() -> Reply {
        Reply::json(&serde_json::json!({"ok": true}))
    }
    pub fn no_content() -> Reply {
        Reply::bytes(204, "text/plain", vec![])
    }
    pub fn text(status: u16, ct: &str, s: String) -> Reply {
        Reply::bytes(status, ct, s.into_bytes())
    }
    pub fn error(status: u16, msg: &str) -> Reply {
        Reply::json_with(status, &serde_json::json!({"error": msg, "status": status}))
    }
    pub fn not_found() -> Reply {
        Reply::error(404, "Not found")
    }
    pub fn file(path: &std::path::Path, ct: &str, download_name: Option<&str>) -> Reply {
        match std::fs::File::open(path) {
            Ok(f) => {
                let len = f.metadata().map(|m| m.len()).unwrap_or(0);
                let mut r = Reply {
                    status: 200,
                    content_type: ct.into(),
                    headers: vec![],
                    body: Body::File(f, len),
                };
                if let Some(n) = download_name {
                    let ascii: String = n
                        .chars()
                        .map(|c| if c.is_ascii() && c != '"' { c } else { '_' })
                        .collect();
                    r.headers.push((
                        "Content-Disposition".into(),
                        format!(
                            "attachment; filename=\"{ascii}\"; filename*=UTF-8''{}",
                            urlencoding::encode(n)
                        ),
                    ));
                }
                r
            }
            Err(_) => Reply::error(404, "The file is missing on disk"),
        }
    }
    pub fn redirect(to: &str) -> Reply {
        let mut r = Reply::bytes(302, "text/plain", vec![]);
        r.headers.push(("Location".into(), to.into()));
        r
    }
    pub fn with_header(mut self, k: &str, v: &str) -> Reply {
        self.headers.push((k.into(), v.into()));
        self
    }
}

pub type Handled = Result<Reply, Reply>;

/// Keeps a few books open so page-by-page streaming doesn't reopen archives every request.
pub fn with_book_source<T>(
    book_id: i64,
    path: &str,
    f: impl FnOnce(&mut dyn BookSource) -> T,
) -> Result<T, String> {
    static CACHE: OnceLock<Mutex<Vec<(i64, Instant, Arc<Mutex<Box<dyn BookSource>>>)>>> =
        OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(Vec::new()));
    let src = {
        let mut c = cache.lock().unwrap();
        if let Some(e) = c.iter_mut().find(|e| e.0 == book_id) {
            e.1 = Instant::now();
            e.2.clone()
        } else {
            let s = Arc::new(Mutex::new(crate::formats::open(std::path::Path::new(
                path,
            ))?));
            if c.len() >= 8 {
                c.sort_by_key(|e| std::cmp::Reverse(e.1));
                c.truncate(7);
            }
            c.push((book_id, Instant::now(), s.clone()));
            s
        }
    };
    let mut guard = src.lock().unwrap();
    Ok(f(guard.as_mut()))
}

/// Remembers recent Basic-auth logins so OPDS clients don't pay for a password hash on every page.
fn basic_auth(core: &CoreRef, header: &str) -> Option<User> {
    use base64::Engine;
    static CACHE: OnceLock<Mutex<HashMap<String, (i64, Instant)>>> = OnceLock::new();
    let raw = header
        .strip_prefix("Basic ")
        .or_else(|| header.strip_prefix("basic "))?;
    let decoded = String::from_utf8(
        base64::engine::general_purpose::STANDARD
            .decode(raw.trim())
            .ok()?,
    )
    .ok()?;
    let (user, pass) = decoded.split_once(':')?;
    let key = auth::sha256_hex(decoded.as_bytes());
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some((uid, at)) = cache.lock().unwrap().get(&key).copied() {
        if at.elapsed() < Duration::from_secs(600) {
            return auth::get_user(&core.db, uid);
        }
    }
    // An API key may also be sent as the password.
    let u = auth::login(&core.db, user, pass).or_else(|| auth::user_for_api_key(&core.db, pass))?;
    cache.lock().unwrap().insert(key, (u.id, Instant::now()));
    Some(u)
}

pub fn cookie(req_headers: &HashMap<String, String>, name: &str) -> Option<String> {
    req_headers
        .get("cookie")?
        .split(';')
        .filter_map(|c| c.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v.to_string())
}

fn authenticate(
    core: &CoreRef,
    headers: &HashMap<String, String>,
    query: &HashMap<String, String>,
) -> Option<User> {
    if let Some(k) = headers.get("x-api-key").or_else(|| query.get("api_key")) {
        return auth::user_for_api_key(&core.db, k);
    }
    if let Some(a) = headers.get("authorization") {
        if let Some(tok) = a.strip_prefix("Bearer ") {
            return auth::user_for_session(&core.db, tok.trim())
                .or_else(|| auth::user_for_api_key(&core.db, tok.trim()));
        }
        return basic_auth(core, a);
    }
    if let Some(tok) = cookie(headers, "cc_session") {
        return auth::user_for_session(&core.db, &tok);
    }
    None
}

fn parse_query(q: &str) -> HashMap<String, String> {
    q.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            let dec = |s: &str| {
                urlencoding::decode(&s.replace('+', " "))
                    .map(|c| c.to_string())
                    .unwrap_or_default()
            };
            (dec(k), dec(v))
        })
        .collect()
}

fn route(req: &Req) -> Handled {
    let core = req.core;
    if core.settings().maintenance_mode
        && !req.path.starts_with("/api/v2/login")
        && !req.user.as_ref().map(|u| u.is_admin).unwrap_or(false)
        && req.path != "/"
        && !req.path.starts_with("/design-system/")
    {
        return Err(Reply::error(
            503,
            "ComicsCache is in maintenance mode; try again soon",
        ));
    }
    let s: Vec<&str> = req.segs.iter().map(|s| s.as_str()).collect();
    match s.as_slice() {
        [] | ["index.html"] => Ok(web::index()),
        ["admin.js"] => Ok(web::admin_js()),
        ["lists.js"] => Ok(web::lists_js()),
        ["design-system", rest @ ..] => {
            web::design_system(&rest.join("/")).ok_or_else(Reply::not_found)
        }
        ["health"] => Ok(Reply::json(
            &serde_json::json!({"status": "ok", "version": env!("CARGO_PKG_VERSION")}),
        )),
        ["api", "v2", "openapi.json"] => Ok(Reply::json(&openapi::spec())),
        ["api", "docs"] => Ok(openapi::docs_page()),
        ["api", "v2", rest @ ..] => api::handle(req, rest),
        ["opds", rest @ ..] => opds::handle(req, rest),
        ["koreader", key, rest @ ..] => koreader::handle(req, key, rest),
        ["auth", "oidc", rest @ ..] => oidc::handle(req, rest),
        ["auth", "token"] => token_login(req),
        _ => Err(Reply::not_found()),
    }
}

fn respond(request: tiny_http::Request, reply: Reply) {
    let mut headers =
        vec![
            tiny_http::Header::from_bytes(&b"Content-Type"[..], reply.content_type.as_bytes())
                .unwrap(),
        ];
    headers.push(
        tiny_http::Header::from_bytes(&b"X-Content-Type-Options"[..], &b"nosniff"[..]).unwrap(),
    );
    for (k, v) in &reply.headers {
        if let Ok(h) = tiny_http::Header::from_bytes(k.as_bytes(), v.as_bytes()) {
            headers.push(h);
        }
    }
    let status = tiny_http::StatusCode(reply.status);
    let _ = match reply.body {
        Body::Bytes(b) => {
            let len = b.len();
            request.respond(tiny_http::Response::new(
                status,
                headers,
                std::io::Cursor::new(b),
                Some(len),
                None,
            ))
        }
        Body::File(f, len) => request.respond(tiny_http::Response::new(
            status,
            headers,
            f,
            Some(len as usize),
            None,
        )),
    };
}

fn handle_request(core: &CoreRef, mut request: tiny_http::Request) {
    let started = Instant::now();
    let method = request.method().as_str().to_uppercase();
    let url = request.url().to_string();
    let (path, qs) = url.split_once('?').unwrap_or((&url, ""));
    let path = urlencoding::decode(path)
        .map(|c| c.to_string())
        .unwrap_or_else(|_| path.to_string());
    let query = parse_query(qs);
    let headers: HashMap<String, String> = request
        .headers()
        .iter()
        .map(|h| {
            (
                h.field.as_str().as_str().to_ascii_lowercase(),
                h.value.as_str().to_string(),
            )
        })
        .collect();
    let mut body = Vec::new();
    let _ = request
        .as_reader()
        .take(64 * 1024 * 1024)
        .read_to_end(&mut body);
    let host = headers
        .get("host")
        .cloned()
        .unwrap_or_else(|| "localhost".into());
    let st = core.settings();
    let base_url = if st.public_url.is_empty() {
        format!("http://{host}")
    } else {
        st.public_url.trim_end_matches('/').to_string()
    };
    let segs: Vec<String> = path
        .split('/')
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .collect();
    // KOReader can't send headers we control, so its API key is part of the address.
    let user = match segs.first().map(|s| s.as_str()) {
        Some("koreader") if segs.len() > 1 => auth::user_for_api_key(&core.db, &segs[1]),
        _ => authenticate(core, &headers, &query),
    };
    let req = Req {
        method: method.clone(),
        path: path.clone(),
        segs,
        query,
        headers,
        body,
        user,
        core,
        base_url,
    };
    let reply = match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| route(&req))) {
        Ok(Ok(r)) | Ok(Err(r)) => r,
        Err(_) => Reply::error(500, "Something went wrong; see the log"),
    };
    let ms = started.elapsed().as_millis();
    if reply.status >= 500 {
        log::warn!(target: "comicscache::server", "{method} {path} -> {} ({ms} ms)", reply.status);
    } else {
        log::debug!(target: "comicscache::server", "{method} {path} -> {} ({ms} ms)", reply.status);
    }
    respond(request, reply);
}

/// One-time sign-in codes for the desktop window's "Open the web app" link: valid for 60 seconds,
/// usable once, kept only in memory (stored as hashes).
fn login_codes() -> &'static Mutex<HashMap<String, (i64, Instant)>> {
    static CODES: OnceLock<Mutex<HashMap<String, (i64, Instant)>>> = OnceLock::new();
    CODES.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Swaps a one-time code for a brand-new session cookie, then opens the requested page.
fn token_login(req: &Req) -> Handled {
    let code = req
        .q("t")
        .ok_or_else(|| Reply::error(400, "Missing sign-in code"))?;
    let entry = {
        let mut codes = login_codes().lock().unwrap();
        codes.retain(|_, (_, at)| at.elapsed() < Duration::from_secs(60));
        codes.remove(&auth::sha256_hex(code.as_bytes()))
    };
    let Some((user_id, _)) = entry else {
        return Ok(Reply::redirect("/#/login"));
    };
    let st = req.core.settings();
    let session = auth::create_session(
        &req.core.db,
        user_id,
        false,
        st.session_days,
        st.remember_me_days,
    );
    let next = req
        .q("next")
        .filter(|n| n.starts_with("#/"))
        .unwrap_or("#/");
    Ok(Reply::redirect(&format!("/{next}"))
        .with_header(
            "Set-Cookie",
            &format!("cc_session={session}; Path=/; HttpOnly; SameSite=Lax"),
        )
        .with_header("Cache-Control", "no-store"))
}

/// A link that opens the web app at `page` (e.g. "#/help/qbittorrent"), signed in as `user_id`.
pub fn signed_in_link(core: &CoreRef, user_id: i64, page: &str) -> Option<String> {
    use rand::RngExt;
    let base = core.server_url.lock().unwrap().clone()?;
    let code: String = rand::rng()
        .sample_iter(&rand::distr::Alphanumeric)
        .take(40)
        .map(char::from)
        .collect();
    login_codes()
        .lock()
        .unwrap()
        .insert(auth::sha256_hex(code.as_bytes()), (user_id, Instant::now()));
    Some(format!(
        "{base}auth/token?t={code}&next={}",
        urlencoding::encode(page)
    ))
}

/// Starts the server on its own threads. Returns a status line for the UI.
pub fn start(core: CoreRef) -> String {
    let st = core.settings();
    if !st.server_enabled {
        return "Network server is off".into();
    }
    let addr = format!("{}:{}", st.server_bind, st.server_port);
    match start_on(core.clone(), &addr) {
        Ok(_) => {
            let host = if st.server_bind == "0.0.0.0" || st.server_bind == "::" {
                "localhost"
            } else {
                &st.server_bind
            };
            *core_url_slot(&core) = Some(format!("http://{host}:{}/", st.server_port));
            let msg = format!("Serving on http://{host}:{}", st.server_port);
            log::info!(target: "comicscache::server", "{msg}");
            msg
        }
        Err(e) => {
            let msg = format!("Couldn't start the network server on {addr}: {e}");
            log::warn!(target: "comicscache::server", "{msg}");
            msg
        }
    }
}

fn core_url_slot(core: &CoreRef) -> std::sync::MutexGuard<'_, Option<String>> {
    core.server_url.lock().unwrap()
}

/// Binds an address and serves requests on worker threads; returns the bound port.
pub fn start_on(core: CoreRef, addr: &str) -> Result<u16, String> {
    let server = tiny_http::Server::http(addr).map_err(|e| e.to_string())?;
    let port = server.server_addr().to_ip().map(|a| a.port()).unwrap_or(0);
    let server = Arc::new(server);
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(2)
        .clamp(2, 8);
    for i in 0..threads {
        let s = server.clone();
        let c = core.clone();
        let _ = std::thread::Builder::new()
            .name(format!("http-{i}"))
            .spawn(move || {
                for request in s.incoming_requests() {
                    handle_request(&c, request);
                }
            });
    }
    Ok(port)
}

pub fn mime_for_format(fmt: &str) -> &'static str {
    match fmt {
        "cbz" => "application/vnd.comicbook+zip",
        "cbr" => "application/vnd.comicbook-rar",
        "pdf" => "application/pdf",
        "epub" => "application/epub+zip",
        "mobi" => "application/x-mobipocket-ebook",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_parsing() {
        let q = parse_query("a=1&b=hello+world&c=%26x");
        assert_eq!(q["a"], "1");
        assert_eq!(q["b"], "hello world");
        assert_eq!(q["c"], "&x");
    }

    /// Starts a real server over a scanned sample library and talks to it over HTTP.
    #[test]
    fn end_to_end_http() {
        let dir = tempfile::tempdir().unwrap();
        let core = crate::ctx::Core::for_test(dir.path());
        let root = crate::sample::create(dir.path()).unwrap();
        let lib = crate::repo::create_library(
            &core.db,
            "Sample",
            root.to_str().unwrap(),
            &Default::default(),
        )
        .unwrap();
        crate::scanner::scan_library(&core, &crate::jobs::JobCtx::detached(), lib, None).unwrap();
        let admin = crate::auth::create_user(&core.db, "admin", "secret123", true).unwrap();
        let reader = crate::auth::create_user(&core.db, "kid", "secret123", false).unwrap();
        let mut kid = crate::auth::get_user(&core.db, reader).unwrap();
        kid.age_rating_max = Some(13);
        crate::auth::update_user(&core.db, &kid).unwrap();
        let key = crate::auth::create_api_key(&core.db, admin, "test").unwrap();
        let port = start_on(core.clone(), "127.0.0.1:0").unwrap();
        let base = format!("http://127.0.0.1:{port}");
        let agent = ureq::AgentBuilder::new().build();
        let get = |path: &str| {
            agent
                .get(&format!("{base}{path}"))
                .set("X-Api-Key", &key)
                .call()
        };
        let json = |path: &str| -> serde_json::Value { get(path).unwrap().into_json().unwrap() };

        assert_eq!(json("/health")["status"], "ok");
        assert!(matches!(
            agent.get(&format!("{base}/api/v2/series")).call(),
            Err(ureq::Error::Status(401, _))
        ));
        assert_eq!(json("/api/v2/me")["username"], "admin");

        // Session login for a restricted user: Mature 17+ "Iron Harbor" is hidden from them.
        let login: serde_json::Value = agent
            .post(&format!("{base}/api/v2/login"))
            .send_json(
                serde_json::json!({"username": "kid", "password": "secret123", "remember": true}),
            )
            .unwrap()
            .into_json()
            .unwrap();
        let tok = login["token"].as_str().unwrap().to_string();
        let kid_series: serde_json::Value = agent
            .get(&format!("{base}/api/v2/series?size=100"))
            .set("Authorization", &format!("Bearer {tok}"))
            .call()
            .unwrap()
            .into_json()
            .unwrap();
        let names: Vec<String> = kid_series["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["series"]["name"].as_str().unwrap().to_string())
            .collect();
        assert!(names.contains(&"Starlight Rangers".to_string()));
        assert!(
            !names.contains(&"Iron Harbor".to_string()),
            "age restriction applies"
        );
        assert!(matches!(
            agent
                .get(&format!("{base}/api/v2/settings"))
                .set("Authorization", &format!("Bearer {tok}"))
                .call(),
            Err(ureq::Error::Status(403, _))
        ));
        // An app signs out with its Bearer token, and the token stops working.
        assert!(agent
            .post(&format!("{base}/api/v2/logout"))
            .set("Authorization", &format!("Bearer {tok}"))
            .call()
            .is_ok());
        assert!(matches!(
            agent
                .get(&format!("{base}/api/v2/me"))
                .set("Authorization", &format!("Bearer {tok}"))
                .call(),
            Err(ureq::Error::Status(401, _))
        ));

        // Browsing, search and page streaming.
        let all = json("/api/v2/series?q=starlight");
        assert_eq!(all["total"], 1);
        let sid = all["items"][0]["series"]["id"].as_i64().unwrap();
        let books = json(&format!("/api/v2/series/{sid}/books"));
        let bid = books["items"][0]["book"]["id"].as_i64().unwrap();
        let page = get(&format!("/api/v2/books/{bid}/pages/0")).unwrap();
        assert_eq!(page.content_type(), "image/jpeg");
        assert_eq!(
            get(&format!("/api/v2/books/{bid}/pages/0?convert=png"))
                .unwrap()
                .content_type(),
            "image/png"
        );
        agent
            .put(&format!("{base}/api/v2/books/{bid}/progress"))
            .set("X-Api-Key", &key)
            .send_json(serde_json::json!({"page": 3}))
            .unwrap();
        assert_eq!(json(&format!("/api/v2/books/{bid}/progress"))["page"], 3);
        assert_eq!(
            json("/api/v2/shelves")["keep_reading"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert!(
            json("/api/v2/openapi.json")["paths"]
                .as_object()
                .unwrap()
                .len()
                > 50
        );

        // MOBI books read through the same chapter API as EPUBs.
        let mobi = json("/api/v2/books?format=mobi");
        assert_eq!(mobi["total"], 1);
        let mid = mobi["items"][0]["book"]["id"].as_i64().unwrap();
        assert_eq!(mobi["items"][0]["book"]["is_text"], true);
        assert_eq!(mobi["items"][0]["book"]["writers"], "Mara Kestrel");
        assert_eq!(
            json(&format!("/api/v2/books/{mid}/epub/chapters"))["chapters"],
            2
        );
        assert_eq!(
            json(&format!("/api/v2/books/{mid}/epub/chapters/1"))[0]["text"],
            "Letter Two"
        );
        assert_eq!(
            get(&format!("/api/v2/books/{mid}/file"))
                .unwrap()
                .content_type(),
            "application/x-mobipocket-ebook"
        );
        assert_eq!(
            get(&format!("/api/v2/books/{mid}/thumbnail"))
                .unwrap()
                .content_type(),
            "image/jpeg"
        );

        // OPDS v1 with page streaming, OPDS v2 and Basic auth.
        let basic = format!(
            "Basic {}",
            base64::Engine::encode(
                &base64::engine::general_purpose::STANDARD,
                "admin:secret123"
            )
        );
        let feed = agent
            .get(&format!("{base}/opds/v1.2/series/{sid}"))
            .set("Authorization", &basic)
            .call()
            .unwrap()
            .into_string()
            .unwrap();
        assert!(feed.contains("pse:count=\"10\""));
        assert!(feed.contains("http://opds-spec.org/acquisition"));
        let v2: serde_json::Value = agent
            .get(&format!("{base}/opds/v2/catalog"))
            .set("Authorization", &basic)
            .call()
            .unwrap()
            .into_json()
            .unwrap();
        assert!(v2["navigation"].is_array());
        assert!(matches!(
            agent.get(&format!("{base}/opds/v1.2/catalog")).call(),
            Err(ureq::Error::Status(401, _))
        ));

        // KOReader sync with the API key in the address.
        let doc = crate::server::koreader::partial_md5(std::path::Path::new(
            &crate::repo::book(&core.db, bid).unwrap().path,
        ))
        .unwrap();
        agent.put(&format!("{base}/koreader/{key}/syncs/progress")).send_json(serde_json::json!({"document": doc, "progress": "5", "percentage": 0.5, "device": "KOReader"})).unwrap();
        let back: serde_json::Value = agent
            .get(&format!("{base}/koreader/{key}/syncs/progress/{doc}"))
            .call()
            .unwrap()
            .into_json()
            .unwrap();
        assert_eq!(back["percentage"], 0.5);

        // The removed Kobo and Mihon (Komga-style) endpoints are gone.
        assert!(matches!(
            get("/api/v1/series"),
            Err(ureq::Error::Status(404, _))
        ));
        assert!(matches!(
            agent
                .get(&format!("{base}/kobo/{key}/v1/initialization"))
                .call(),
            Err(ureq::Error::Status(404, _))
        ));

        // Web settings: schema, the settings script, and editing a client keeps its password.
        let sc = json("/api/v2/settings/schema");
        assert!(sc["groups"].as_array().unwrap().len() >= 8);
        assert!(sc["client_kinds"]
            .as_array()
            .unwrap()
            .iter()
            .any(|k| k["kind"] == "qbittorrent" && k["api_key"] == true));
        assert!(agent
            .get(&format!("{base}/admin.js"))
            .call()
            .unwrap()
            .into_string()
            .unwrap()
            .contains("settingsPage"));
        // Help is on the website now: the page links there, and the old help endpoints are gone.
        let page = agent
            .get(&format!("{base}/"))
            .call()
            .unwrap()
            .into_string()
            .unwrap();
        assert!(
            page.contains(&format!("const HELP_URL='{}'", crate::help::site_url()))
                && !page.contains("__HELP_URL__")
        );
        assert!(matches!(
            agent.get(&format!("{base}/api/v2/help")).call(),
            Err(ureq::Error::Status(404, _))
        ));
        let created: serde_json::Value = agent.post(&format!("{base}/api/v2/clients")).set("X-Api-Key", &key).send_json(serde_json::json!({"name": "Q", "kind": "qbittorrent", "url": "http://q", "username": "u", "password": "pw123456"})).unwrap().into_json().unwrap();
        let cid = created["id"].as_i64().unwrap();
        agent
            .request("PATCH", &format!("{base}/api/v2/clients/{cid}"))
            .set("X-Api-Key", &key)
            .send_json(serde_json::json!({"name": "Q2", "password": ""}))
            .unwrap();
        let cl = crate::downloader::clients::list(&core.db)
            .into_iter()
            .find(|c| c.id == cid)
            .unwrap();
        assert_eq!(
            (cl.name.as_str(), cl.password.as_str()),
            ("Q2", "pw123456"),
            "a saved password is kept"
        );
        let listed = json("/api/v2/clients");
        assert_eq!(listed[0]["has_password"], true);
        assert!(
            listed[0].get("password").is_none(),
            "secrets are never sent to the browser"
        );
        agent
            .request("PATCH", &format!("{base}/api/v2/clients/{cid}"))
            .set("X-Api-Key", &key)
            .send_json(serde_json::json!({"url": "http://elsewhere"}))
            .unwrap();
        let cl = crate::downloader::clients::list(&core.db)
            .into_iter()
            .find(|c| c.id == cid)
            .unwrap();
        assert!(
            cl.password.is_empty(),
            "a saved password is never sent to a new address"
        );
        agent
            .request("PATCH", &format!("{base}/api/v2/settings"))
            .set("X-Api-Key", &key)
            .send_json(serde_json::json!({"rss_interval_minutes": 45}))
            .unwrap();
        assert_eq!(core.settings().rss_interval_minutes, 45);

        // The desktop's "Open the web app" link signs the browser in.
        *core.server_url.lock().unwrap() = Some(format!("{base}/"));
        let link = signed_in_link(&core, admin, "#/settings/clients").unwrap();
        let no_redirect = ureq::AgentBuilder::new().redirects(0).build();
        let r = no_redirect.get(&link).call().unwrap();
        assert_eq!(r.status(), 302);
        assert_eq!(r.header("Location"), Some("/#/settings/clients"));
        let cookie = r.header("Set-Cookie").unwrap().to_string();
        assert!(cookie.starts_with("cc_session="));
        let code = link.split("t=").nth(1).unwrap().split('&').next().unwrap();
        assert!(
            !cookie.contains(code),
            "the session is new, not the code from the address"
        );
        let again = no_redirect.get(&link).call().unwrap();
        assert_eq!(
            again.header("Location"),
            Some("/#/login"),
            "codes work only once"
        );
        let tok = cookie
            .trim_start_matches("cc_session=")
            .split(';')
            .next()
            .unwrap();
        assert!(
            crate::auth::user_for_session(&core.db, tok).is_some(),
            "the new session works"
        );

        // The web reader page.
        assert!(agent
            .get(&format!("{base}/"))
            .call()
            .unwrap()
            .into_string()
            .unwrap()
            .contains("ComicsCache"));
    }

    /// The management routes that phone and tablet clients need (everything the desktop window offers).
    #[test]
    fn management_routes_for_clients() {
        use serde_json::json;
        let dir = tempfile::tempdir().unwrap();
        let core = crate::ctx::Core::for_test(dir.path());
        let root = crate::sample::create(dir.path()).unwrap();
        let lib = crate::repo::create_library(
            &core.db,
            "Sample",
            root.to_str().unwrap(),
            &Default::default(),
        )
        .unwrap();
        crate::scanner::scan_library(&core, &crate::jobs::JobCtx::detached(), lib, None).unwrap();
        let admin = crate::auth::create_user(&core.db, "admin", "secret123", true).unwrap();
        let reader = crate::auth::create_user(&core.db, "kid", "secret123", false).unwrap();
        let mut kid = crate::auth::get_user(&core.db, reader).unwrap();
        kid.age_rating_max = Some(13);
        crate::auth::update_user(&core.db, &kid).unwrap();
        let key = crate::auth::create_api_key(&core.db, admin, "test").unwrap();
        let kid_key = crate::auth::create_api_key(&core.db, reader, "kid").unwrap();
        let port = start_on(core.clone(), "127.0.0.1:0").unwrap();
        let base = format!("http://127.0.0.1:{port}");
        let agent = ureq::AgentBuilder::new().build();
        let url = |p: &str| format!("{base}/api/v2{p}");
        let get = |p: &str| -> serde_json::Value {
            agent
                .get(&url(p))
                .set("X-Api-Key", &key)
                .call()
                .unwrap()
                .into_json()
                .unwrap()
        };
        let send = |m: &str, p: &str, body: serde_json::Value| {
            agent
                .request(m, &url(p))
                .set("X-Api-Key", &key)
                .send_json(body)
        };
        let status = |r: Result<ureq::Response, ureq::Error>| match r {
            Ok(r) => r.status(),
            Err(ureq::Error::Status(c, _)) => c,
            Err(e) => panic!("{e}"),
        };

        // Stats: admins see everything, other users only what they can open.
        let st = get("/stats");
        assert_eq!(st["libraries"], 1);
        assert!(st["bytes"].as_i64().unwrap() > 0);
        let kid_st: serde_json::Value = agent
            .get(&url("/stats"))
            .set("X-Api-Key", &kid_key)
            .call()
            .unwrap()
            .into_json()
            .unwrap();
        assert!(kid_st.get("bytes").is_none() && kid_st.get("wanted").is_none());
        assert!(
            kid_st["books"].as_i64().unwrap() < st["books"].as_i64().unwrap(),
            "hidden books aren't counted"
        );

        // Next and previous books for the reader.
        let sid = get("/series?q=starlight")["items"][0]["series"]["id"]
            .as_i64()
            .unwrap();
        let books = get(&format!("/series/{sid}/books"));
        let b0 = books["items"][0]["book"]["id"].as_i64().unwrap();
        let b1 = books["items"][1]["book"]["id"].as_i64().unwrap();
        let adj = get(&format!("/books/{b0}/adjacent"));
        assert!(adj["previous"].is_null());
        assert_eq!(adj["next"]["id"], b1);
        assert_eq!(get(&format!("/books/{b1}/adjacent"))["previous"]["id"], b0);

        // Read list order.
        let rl = send("POST", "/readlists", json!({"name": "Order"}))
            .unwrap()
            .into_json::<serde_json::Value>()
            .unwrap()["id"]
            .as_i64()
            .unwrap();
        for b in [b0, b1] {
            send(
                "POST",
                &format!("/readlists/{rl}/books"),
                json!({"book_id": b}),
            )
            .unwrap();
        }
        send(
            "POST",
            &format!("/readlists/{rl}/books/{b1}/move"),
            json!({"direction": "up"}),
        )
        .unwrap();
        assert_eq!(
            get(&format!("/readlists/{rl}/books"))["items"][0]["book"]["id"],
            b1
        );
        assert_eq!(
            status(send(
                "POST",
                &format!("/readlists/{rl}/books/{b1}/move"),
                json!({})
            )),
            400
        );

        // An imported .cbl list keeps every issue in order, owned or not (UTF-16, as ComicRack saves it).
        let n0 = books["items"][0]["book"]["number"]
            .as_str()
            .unwrap()
            .to_string();
        let cbl = format!(
            r#"<?xml version="1.0" encoding="utf-16"?><ReadingList><Name>Rangers order</Name><Books><Book Series="Nowhere Comics" Number="5" Volume="1999" Year="1999"/><Book Series="Starlight Rangers" Number="{n0}"/><Book Series="Starlight Rangers" Number="7"/></Books></ReadingList>"#
        );
        let mut utf16 = vec![0xFF, 0xFE];
        utf16.extend(cbl.encode_utf16().flat_map(|u| u.to_le_bytes()));
        let imported: serde_json::Value = agent
            .post(&url("/readlists/import-cbl"))
            .set("X-Api-Key", &key)
            .send_bytes(&utf16)
            .unwrap()
            .into_json()
            .unwrap();
        assert!(
            imported["message"]
                .as_str()
                .unwrap()
                .contains("3 issues: 1 in your library, 2 missing"),
            "{imported}"
        );
        let crl = imported["id"].as_i64().unwrap();
        let entries = get(&format!("/readlists/{crl}/entries"));
        assert_eq!(
            (entries["total"].as_i64(), entries["owned"].as_i64()),
            (Some(3), Some(1))
        );
        let rows = entries["items"].as_array().unwrap();
        assert_eq!(
            rows.iter()
                .map(|r| r["owned"].as_bool().unwrap())
                .collect::<Vec<_>>(),
            [false, true, false]
        );
        assert_eq!(rows[0]["label"], "Nowhere Comics (1999) #5");
        assert_eq!(rows[1]["entry"]["book_id"], b0);
        assert_eq!(
            get(&format!("/readlists/{crl}/books"))["items"][0]["book"]["id"],
            b0,
            "owned books are readable in order"
        );
        let listed = get("/readlists");
        let listed = listed
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == crl)
            .unwrap()
            .clone();
        assert_eq!(
            (
                listed["book_count"].as_i64(),
                listed["entry_count"].as_i64()
            ),
            (Some(1), Some(3))
        );
        let missing = rows[0]["entry"]["id"].as_i64().unwrap();
        let seven = rows[2]["entry"]["id"].as_i64().unwrap();
        assert_eq!(
            status(send(
                "POST",
                &format!("/readlists/{crl}/entries/{missing}/search"),
                json!({})
            )),
            400,
            "no indexers yet"
        );
        assert_eq!(
            status(send(
                "POST",
                &format!("/readlists/{rl}/entries/{missing}/search"),
                json!({})
            )),
            404,
            "entry of another list"
        );
        assert_eq!(
            status(send(
                "POST",
                &format!("/readlists/{crl}/entries/{missing}/download"),
                json!({"index": 0})
            )),
            400,
            "search first"
        );
        assert_eq!(
            status(
                agent
                    .post(&url(&format!("/readlists/{crl}/entries/{missing}/search")))
                    .set("X-Api-Key", &kid_key)
                    .send_json(json!({}))
            ),
            403
        );

        // A series' collections, cover and metadata tools.
        let col = send("POST", "/collections", json!({"name": "Space"}))
            .unwrap()
            .into_json::<serde_json::Value>()
            .unwrap()["id"]
            .as_i64()
            .unwrap();
        send(
            "POST",
            &format!("/collections/{col}/series"),
            json!({"series_id": sid}),
        )
        .unwrap();
        assert_eq!(get(&format!("/series/{sid}/collections"))[0]["id"], col);
        send(
            "PATCH",
            &format!("/series/{sid}"),
            json!({"cover_book_id": b1}),
        )
        .unwrap();
        assert_eq!(
            crate::repo::series(&core.db, sid)
                .unwrap()
                .unwrap()
                .cover_book_id,
            Some(b1)
        );
        let other = get("/books?q=harbor")["items"][0]["book"]["id"]
            .as_i64()
            .unwrap();
        assert_eq!(
            status(send(
                "PATCH",
                &format!("/series/{sid}"),
                json!({"cover_book_id": other})
            )),
            400,
            "the cover comes from the series"
        );
        assert_eq!(
            status(send("POST", &format!("/series/{sid}/rollup"), json!({}))),
            200
        );
        assert_eq!(
            status(send("POST", &format!("/series/{sid}/tag"), json!({}))),
            400,
            "tagging every file needs ?confirm=true"
        );
        assert_eq!(
            status(send(
                "POST",
                &format!("/series/{sid}/tag?confirm=true"),
                json!({})
            )),
            400,
            "file changes are off"
        );
        send("PATCH", "/settings", json!({"gcd_enabled": false})).unwrap();
        assert_eq!(
            status(send("POST", &format!("/series/{sid}/gcd"), json!({}))),
            400
        );
        assert_eq!(
            status(send(
                "POST",
                &format!("/series/{sid}/thumbnails"),
                json!({})
            )),
            202
        );

        // Adding a file to a series from the phone.
        let png = crate::imaging::encode_png(&image::RgbaImage::from_pixel(
            8,
            8,
            image::Rgba([1, 2, 3, 255]),
        ))
        .unwrap();
        let cbz = dir.path().join("upload.cbz");
        crate::formats::write_cbz(&cbz, &[("1.png".into(), png)], None).unwrap();
        let bytes = std::fs::read(&cbz).unwrap();
        let before = books["total"].as_i64().unwrap();
        let up = |name: &str, body: &[u8], k: &str| {
            agent
                .post(&url(&format!("/series/{sid}/files?name={name}")))
                .set("X-Api-Key", k)
                .send_bytes(body)
        };
        assert_eq!(
            status(up("Starlight%20Rangers%20007.cbz", &bytes, &kid_key)),
            403
        );
        assert_eq!(status(up("notes.txt", &bytes, &key)), 400);
        assert_eq!(status(up("fake.cbz", b"not a comic", &key)), 400);
        let msg: serde_json::Value = up("Starlight%20Rangers%20007.cbz", &bytes, &key)
            .unwrap()
            .into_json()
            .unwrap();
        assert!(msg["message"].as_str().unwrap().starts_with("Imported 1"));
        assert_eq!(
            get(&format!("/series/{sid}/books"))["total"]
                .as_i64()
                .unwrap(),
            before + 1
        );
        assert_eq!(
            status(up("Starlight%20Rangers%20007.cbz", &bytes, &key)),
            400,
            "nothing is overwritten"
        );
        // The read list picks up the new issue by itself.
        let entries = get(&format!("/readlists/{crl}/entries"));
        let row = entries["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["entry"]["id"] == seven)
            .unwrap()
            .clone();
        assert_eq!(row["owned"], true, "{entries}");
        assert_eq!(entries["owned"], 2);
        assert!(agent
            .get(&format!("{base}/lists.js"))
            .call()
            .unwrap()
            .into_string()
            .unwrap()
            .contains("findEntry"));
        assert!(
            std::fs::read_dir(dir.path().join("tmp"))
                .unwrap()
                .flatten()
                .all(|e| !e.file_name().to_string_lossy().starts_with("upload-")),
            "the upload is cleaned up"
        );

        // Story arcs.
        let aid = send("POST", "/arcs", json!({"name": "Nebula War"}))
            .unwrap()
            .into_json::<serde_json::Value>()
            .unwrap()["id"]
            .as_i64()
            .unwrap();
        send(
            "PATCH",
            &format!("/arcs/{aid}"),
            json!({"use_arc_folder": true, "want_missing": false}),
        )
        .unwrap();
        assert_eq!(get("/arcs")[0]["use_arc_folder"], true);
        assert_eq!(
            status(send("POST", &format!("/arcs/{aid}/readlist"), json!({}))),
            201
        );
        send("DELETE", &format!("/arcs/{aid}"), json!({})).unwrap();
        assert_eq!(get("/arcs").as_array().unwrap().len(), 0);
        assert_eq!(
            status(send("PATCH", &format!("/arcs/{aid}"), json!({"name": "x"}))),
            404
        );

        // Downloader actions.
        assert_eq!(status(send("POST", "/downloads/999/fail", json!({}))), 404);
        for p in ["/downloads/poll", "/rss-check", "/watchlist/refresh"] {
            assert_eq!(status(send("POST", p, json!({}))), 202, "{p}");
        }

        // Maintenance.
        assert!(get("/maintenance/missing").as_array().unwrap().is_empty());
        assert!(get("/maintenance/logs").is_array());
        assert!(get("/maintenance/backups").as_array().unwrap().is_empty());
        send("POST", "/maintenance/backup", json!({})).unwrap();
        let backups = get("/maintenance/backups");
        let name = backups[0]["name"].as_str().unwrap().to_string();
        assert_eq!(
            status(send(
                "POST",
                &format!("/maintenance/backups/{name}/restore"),
                json!({})
            )),
            400
        );
        assert_eq!(
            status(send(
                "POST",
                "/maintenance/backups/..%2Ft.db/restore?confirm=true",
                json!({})
            )),
            404
        );
        assert_eq!(
            status(send(
                "POST",
                "/maintenance/backups/nope.db/restore?confirm=true",
                json!({})
            )),
            404
        );
        assert_eq!(
            status(send(
                "POST",
                &format!("/maintenance/backups/{name}/restore?confirm=true"),
                json!({})
            )),
            200
        );
        assert!(dir.path().join("restore-pending.db").exists());
        let export = agent
            .get(&url("/maintenance/export"))
            .set("X-Api-Key", &key)
            .call()
            .unwrap()
            .into_string()
            .unwrap();
        let imported: serde_json::Value = agent
            .post(&url("/maintenance/import"))
            .set("X-Api-Key", &key)
            .send_string(&export)
            .unwrap()
            .into_json()
            .unwrap();
        assert!(imported["message"].is_string());
        assert_eq!(
            status(
                agent
                    .post(&url("/maintenance/import"))
                    .set("X-Api-Key", &key)
                    .send_string("nope")
            ),
            400
        );
        assert!(get("/maintenance/duplicates/pages?min_books=2").is_array());
        assert_eq!(
            status(send(
                "POST",
                "/maintenance/duplicates/pages/abc/remove?confirm=true",
                json!({})
            )),
            400
        );
        assert!(get("/maintenance/duplicates/files")["finished_at"].is_null());
        assert_eq!(
            status(send("POST", "/maintenance/duplicates/files", json!({}))),
            202
        );
        let t = std::time::Instant::now();
        while get("/maintenance/duplicates/files")["finished_at"].is_null() {
            assert!(t.elapsed().as_secs() < 20, "the duplicate search finishes");
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert!(get("/maintenance/duplicates/files")["groups"].is_array());

        // The built-in torrent client: its state, a refused link, a refused file, and a magnet link that is
        // queued at once (its details are fetched in a job).
        let t = get("/torrents");
        assert_eq!(t["enabled"], true);
        assert!(t["torrents"].as_array().unwrap().is_empty());
        assert_eq!(
            status(send(
                "POST",
                "/torrents",
                json!({"link": "ftp://example.com/x"})
            )),
            400
        );
        assert_eq!(
            status(
                agent
                    .post(&url("/torrents?name=x.torrent"))
                    .set("X-Api-Key", &key)
                    .set("Content-Type", "application/x-bittorrent")
                    .send_bytes(b"<html>")
            ),
            400
        );
        let mut st = core.settings();
        st.torrent_enabled = false;
        core.save_settings(st).unwrap();
        assert_eq!(
            status(send(
                "POST",
                "/torrents",
                json!({"link": "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567"})
            )),
            400,
            "switched off"
        );
        assert_eq!(get("/torrents")["enabled"], false);
        let downloads = get("/downloads");
        assert!(
            downloads
                .as_array()
                .unwrap()
                .iter()
                .all(|d| d.get("client_ref").is_none()),
            "client references stay private"
        );

        // Users who aren't admins can't use the management routes.
        for (m, p) in [
            ("POST", format!("/series/{sid}/rollup")),
            ("GET", "/maintenance/logs".to_string()),
            ("POST", "/rss-check".to_string()),
            ("PATCH", "/arcs/1".to_string()),
            ("GET", "/torrents".to_string()),
        ] {
            assert_eq!(
                status(
                    agent
                        .request(m, &url(&p))
                        .set("X-Api-Key", &kid_key)
                        .send_json(json!({}))
                ),
                403,
                "{m} {p}"
            );
        }
    }

    /// Groups and hide/allow rules, end to end: hidden comics vanish from every list and every
    /// address (pages, files, downloads, covers, OPDS, KOReader), hide beats allow, admins are exempt.
    #[test]
    fn hide_and_allow_rules_over_http() {
        use serde_json::json;
        let dir = tempfile::tempdir().unwrap();
        let core = crate::ctx::Core::for_test(dir.path());
        let root = crate::sample::create(dir.path()).unwrap();
        let lib = crate::repo::create_library(
            &core.db,
            "Sample",
            root.to_str().unwrap(),
            &Default::default(),
        )
        .unwrap();
        crate::scanner::scan_library(&core, &crate::jobs::JobCtx::detached(), lib, None).unwrap();
        let admin = crate::auth::create_user(&core.db, "admin", "secret123", true).unwrap();
        let tween = crate::auth::create_user(&core.db, "tween", "secret123", false).unwrap();
        let key = crate::auth::create_api_key(&core.db, admin, "test").unwrap();
        let tween_key = crate::auth::create_api_key(&core.db, tween, "kobo").unwrap();
        let port = start_on(core.clone(), "127.0.0.1:0").unwrap();
        let base = format!("http://127.0.0.1:{port}");
        let agent = ureq::AgentBuilder::new().build();
        let as_admin = |m: &str, path: &str| {
            agent
                .request(m, &format!("{base}{path}"))
                .set("X-Api-Key", &key)
        };
        let as_tween = |path: &str| {
            agent
                .get(&format!("{base}{path}"))
                .set("X-Api-Key", &tween_key)
                .call()
        };
        let status = |r: Result<ureq::Response, ureq::Error>| match r {
            Ok(r) => r.status(),
            Err(ureq::Error::Status(c, _)) => c,
            Err(e) => panic!("{e}"),
        };
        let names = |v: &serde_json::Value| -> Vec<String> {
            v["items"]
                .as_array()
                .unwrap()
                .iter()
                .map(|s| s["series"]["name"].as_str().unwrap().to_string())
                .collect()
        };
        let tween_series = || -> serde_json::Value {
            as_tween("/api/v2/series?size=100")
                .unwrap()
                .into_json()
                .unwrap()
        };
        let series_id = |name: &str| -> i64 {
            let all: serde_json::Value = as_admin("GET", "/api/v2/series?size=100")
                .call()
                .unwrap()
                .into_json()
                .unwrap();
            all["items"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["series"]["name"] == name)
                .unwrap()["series"]["id"]
                .as_i64()
                .unwrap()
        };
        let first_book = |sid: i64| -> i64 {
            let b: serde_json::Value = as_admin("GET", &format!("/api/v2/series/{sid}/books"))
                .call()
                .unwrap()
                .into_json()
                .unwrap();
            b["items"][0]["book"]["id"].as_i64().unwrap()
        };
        let everything: serde_json::Value = as_admin("GET", "/api/v2/series?size=100")
            .call()
            .unwrap()
            .into_json()
            .unwrap();
        let n = names(&everything).len();
        assert_eq!(
            names(&tween_series()).len(),
            n,
            "no rules yet: everything shows"
        );
        let moon = series_id("Moonlit Garden");
        let star = series_id("Starlight Rangers");
        let moon_book = first_book(moon);

        // A group that hides a genre.
        let g: serde_json::Value = as_admin("POST", "/api/v2/groups")
            .send_json(json!({"name": "Kids", "member_ids": [tween]}))
            .unwrap()
            .into_json()
            .unwrap();
        let gid = g["id"].as_i64().unwrap();
        assert_eq!(
            status(
                as_admin("POST", &format!("/api/v2/groups/{gid}/rules"))
                    .send_json(json!({"effect": "allow", "field": "age_rating", "value": "13"}))
            ),
            400,
            "an age rating can only be hidden"
        );
        assert_eq!(
            status(as_admin("POST", "/api/v2/groups").send_json(json!({"name": "kids"}))),
            400,
            "group names are unique"
        );
        as_admin("POST", &format!("/api/v2/groups/{gid}/rules"))
            .send_json(json!({"effect": "hide", "field": "genre", "value": "fantasy"}))
            .unwrap();
        let visible = names(&tween_series());
        assert!(
            !visible.contains(&"Moonlit Garden".to_string()),
            "the group's hide rule applies to its members"
        );
        assert_eq!(visible.len(), n - 1);

        // Hidden means unreachable, not just unlisted.
        for path in [
            format!("/api/v2/series/{moon}"),
            format!("/api/v2/series/{moon}/books"),
            format!("/api/v2/series/{moon}/download"),
            format!("/api/v2/series/{moon}/thumbnail"),
            format!("/api/v2/series/{moon}/issues"),
            format!("/api/v2/books/{moon_book}"),
            format!("/api/v2/books/{moon_book}/pages/0"),
            format!("/api/v2/books/{moon_book}/file"),
            format!("/api/v2/books/{moon_book}/thumbnail"),
            format!("/opds/v1.2/series/{moon}"),
            format!("/opds/v2/series/{moon}"),
        ] {
            assert_eq!(
                status(as_tween(&path)),
                404,
                "{path} must not reach a hidden comic"
            );
        }
        assert_eq!(
            status(
                agent
                    .post(&format!("{base}/api/v2/series/{moon}/read"))
                    .set("X-Api-Key", &tween_key)
                    .call()
            ),
            404
        );
        let doc = crate::server::koreader::partial_md5(std::path::Path::new(
            &crate::repo::book(&core.db, moon_book).unwrap().path,
        ))
        .unwrap();
        assert_eq!(
            status(
                agent
                    .put(&format!("{base}/koreader/{tween_key}/syncs/progress"))
                    .send_json(json!({"document": doc, "percentage": 0.5}))
            ),
            404,
            "KOReader can't sync a hidden book"
        );
        let search: serde_json::Value = as_tween("/api/v2/series?q=moonlit")
            .unwrap()
            .into_json()
            .unwrap();
        assert_eq!(search["total"], 0, "search doesn't find hidden comics");
        let all: serde_json::Value = as_admin("GET", "/api/v2/series?size=100")
            .call()
            .unwrap()
            .into_json()
            .unwrap();
        assert_eq!(names(&all).len(), n, "the admin isn't affected");

        // Collections and read lists only show what's visible inside them.
        let col: serde_json::Value = as_admin("POST", "/api/v2/collections")
            .send_json(json!({"name": "Garden only"}))
            .unwrap()
            .into_json()
            .unwrap();
        let cid = col["id"].as_i64().unwrap();
        as_admin("POST", &format!("/api/v2/collections/{cid}/series"))
            .send_json(json!({"series_id": moon}))
            .unwrap();
        let cols: serde_json::Value = as_tween("/api/v2/collections")
            .unwrap()
            .into_json()
            .unwrap();
        assert!(
            cols.as_array().unwrap().iter().all(|c| c["id"] != cid),
            "a collection of only hidden series is hidden"
        );
        let opds_cols = agent
            .get(&format!("{base}/opds/v1.2/collections"))
            .set("X-Api-Key", &tween_key)
            .call()
            .unwrap()
            .into_string()
            .unwrap();
        assert!(!opds_cols.contains("Garden only"));
        // A visible series' collections count only the series the reader can see.
        as_admin("POST", &format!("/api/v2/collections/{cid}/series"))
            .send_json(json!({"series_id": star}))
            .unwrap();
        let star_cols: serde_json::Value = as_tween(&format!("/api/v2/series/{star}/collections"))
            .unwrap()
            .into_json()
            .unwrap();
        assert_eq!(star_cols[0]["id"], cid);
        assert_eq!(
            star_cols[0]["series_count"], 1,
            "the hidden series isn't counted"
        );
        let admin_cols: serde_json::Value =
            as_admin("GET", &format!("/api/v2/series/{star}/collections"))
                .call()
                .unwrap()
                .into_json()
                .unwrap();
        assert_eq!(admin_cols[0]["series_count"], 2);

        // An allow rule turns on an allow list: only Starlight Rangers is left.
        let rid: serde_json::Value = as_admin("POST", &format!("/api/v2/users/{tween}/rules"))
            .send_json(json!({"effect": "allow", "field": "series", "value": star}))
            .unwrap()
            .into_json()
            .unwrap();
        assert_eq!(
            names(&tween_series()),
            vec!["Starlight Rangers".to_string()]
        );
        // Hide always beats allow.
        as_admin("POST", &format!("/api/v2/users/{tween}/rules"))
            .send_json(json!({"effect": "allow", "field": "series", "value": moon}))
            .unwrap();
        assert_eq!(
            names(&tween_series()),
            vec!["Starlight Rangers".to_string()],
            "the group still hides Moonlit Garden"
        );
        // One book of an allowed series can still be hidden.
        let star_book = first_book(star);
        as_admin("POST", &format!("/api/v2/users/{tween}/rules"))
            .send_json(json!({"effect": "hide", "field": "book", "value": star_book}))
            .unwrap();
        let books: serde_json::Value = as_tween(&format!("/api/v2/series/{star}/books"))
            .unwrap()
            .into_json()
            .unwrap();
        assert_eq!(books["total"], 5);
        assert_eq!(
            status(as_tween(&format!("/api/v2/books/{star_book}/pages/0"))),
            404
        );
        assert_eq!(
            status(as_tween(&format!("/api/v2/series/{star}/thumbnail"))),
            200,
            "the series picture falls back to a visible book"
        );
        let visible: serde_json::Value = as_admin("GET", &format!("/api/v2/users/{tween}/visible"))
            .call()
            .unwrap()
            .into_json()
            .unwrap();
        assert_eq!(
            (visible["series"].as_i64(), visible["books"].as_i64()),
            (Some(1), Some(5))
        );

        // Admins see each rule with a readable label; the restricted user never sees rule labels.
        let users: serde_json::Value = as_admin("GET", "/api/v2/users")
            .call()
            .unwrap()
            .into_json()
            .unwrap();
        let tu = users
            .as_array()
            .unwrap()
            .iter()
            .find(|u| u["id"] == tween)
            .unwrap();
        assert_eq!(tu["group_ids"], json!([gid]));
        assert!(tu["rules"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["label"] == "Genre: fantasy" && r["group_name"] == "Kids"));
        let me: serde_json::Value = as_tween("/api/v2/me").unwrap().into_json().unwrap();
        assert!(me.get("rules").is_none());
        assert_eq!(status(as_tween("/api/v2/groups")), 403);
        assert_eq!(status(as_tween("/api/v2/access/options")), 403);
        let opts: serde_json::Value = as_admin("GET", "/api/v2/access/options")
            .call()
            .unwrap()
            .into_json()
            .unwrap();
        assert_eq!(
            opts["fields"].as_array().unwrap().len(),
            crate::groups::RuleField::ALL.len()
        );
        assert!(opts["choices"]["genres"]
            .as_array()
            .unwrap()
            .iter()
            .any(|g| g == "Fantasy"));

        // Admins are never limited by rules, even as group members.
        as_admin("PATCH", &format!("/api/v2/groups/{gid}"))
            .send_json(json!({"member_ids": [tween, admin]}))
            .unwrap();
        let all: serde_json::Value = as_admin("GET", "/api/v2/series?size=100")
            .call()
            .unwrap()
            .into_json()
            .unwrap();
        assert_eq!(names(&all).len(), n);

        // Removing the rules gives everything back.
        let rid = rid["id"].as_i64().unwrap();
        assert_eq!(
            status(as_admin("DELETE", &format!("/api/v2/groups/{gid}/rules/{rid}")).call()),
            404,
            "a user's rule can't be removed through a group"
        );
        let tu: serde_json::Value = as_admin("GET", "/api/v2/users")
            .call()
            .unwrap()
            .into_json()
            .unwrap();
        for r in tu
            .as_array()
            .unwrap()
            .iter()
            .find(|u| u["id"] == tween)
            .unwrap()["rules"]
            .as_array()
            .unwrap()
        {
            if r["user_id"] == tween {
                as_admin(
                    "DELETE",
                    &format!("/api/v2/users/{tween}/rules/{}", r["id"]),
                )
                .call()
                .unwrap();
            }
        }
        as_admin("DELETE", &format!("/api/v2/groups/{gid}"))
            .call()
            .unwrap();
        assert_eq!(names(&tween_series()).len(), n);
        assert_eq!(
            status(as_tween(&format!("/api/v2/books/{moon_book}/pages/0"))),
            200
        );
    }

    #[test]
    fn home_layout_over_http() {
        let dir = tempfile::tempdir().unwrap();
        let core = crate::ctx::Core::for_test(dir.path());
        let root = crate::sample::create(dir.path()).unwrap();
        let lib = crate::repo::create_library(
            &core.db,
            "Sample",
            root.to_str().unwrap(),
            &Default::default(),
        )
        .unwrap();
        crate::scanner::scan_library(&core, &crate::jobs::JobCtx::detached(), lib, None).unwrap();
        let admin =
            crate::auth::create_user(&core.db, "admin", &crate::auth::random_token(16), true)
                .unwrap();
        let reader =
            crate::auth::create_user(&core.db, "kid", &crate::auth::random_token(16), false)
                .unwrap();
        let key = crate::auth::create_api_key(&core.db, admin, "test").unwrap();
        let kid_key = crate::auth::create_api_key(&core.db, reader, "kid").unwrap();
        let port = start_on(core.clone(), "127.0.0.1:0").unwrap();
        let base = format!("http://127.0.0.1:{port}");
        let agent = ureq::AgentBuilder::new().build();
        let url = |p: &str| format!("{base}/api/v2{p}");
        let get = |p: &str, k: &str| -> serde_json::Value {
            agent
                .get(&url(p))
                .set("X-Api-Key", k)
                .call()
                .unwrap()
                .into_json()
                .unwrap()
        };
        let put = |body: serde_json::Value, k: &str| {
            agent.put(&url("/home")).set("X-Api-Key", k).send_json(body)
        };

        // Everyone starts with the old Home page.
        let h = get("/home", &key);
        assert_eq!(h["layout"]["widgets"].as_array().unwrap().len(), 4);
        assert_eq!(h["layout"]["widgets"][0]["kind"], "keep_reading");
        assert_eq!(h["catalog"]["max"], 12);
        assert_eq!(
            get("/home", &kid_key)["catalog"]["kinds"]
                .as_array()
                .unwrap()
                .len(),
            8,
            "no downloader widgets for readers"
        );

        // Save a layout; it's per user.
        let mine = serde_json::json!({"widgets": [{"kind": "publishers", "size": "large"}, {"kind": "library_stats", "size": "small"}, {"kind": "this_week", "size": "medium"}]});
        put(mine.clone(), &key).unwrap();
        assert_eq!(get("/home", &key)["layout"], mine);
        assert_eq!(
            get("/home", &kid_key)["layout"]["widgets"]
                .as_array()
                .unwrap()
                .len(),
            4
        );
        // Too few widgets, unknown kinds and admin-only widgets for readers are refused.
        assert!(matches!(
            put(
                serde_json::json!({"widgets": [{"kind": "wanted", "size": "small"}]}),
                &key
            ),
            Err(ureq::Error::Status(400, _))
        ));
        assert!(matches!(
            put(
                serde_json::json!({"widgets": [{"kind": "nope", "size": "small"}, {"kind": "wanted", "size": "small"}]}),
                &key
            ),
            Err(ureq::Error::Status(400, _))
        ));
        assert!(matches!(
            put(mine.clone(), &kid_key),
            Err(ureq::Error::Status(400, _))
        ));

        // Widget data.
        let pubs = get("/home/widgets/publishers", &key);
        let total: i64 = pubs["publishers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["series"].as_i64().unwrap())
            .sum();
        assert!(total > 0);
        let stats = get("/home/widgets/library_stats", &key);
        assert!(stats["library"]["bytes"].as_i64().unwrap() > 0 && stats["full"] == true);
        let kid_stats = get("/home/widgets/library_stats", &kid_key);
        assert_eq!(
            kid_stats["library"]["bytes"], 0,
            "readers don't see library-wide numbers"
        );
        assert_eq!(get("/home/widgets/wanted", &kid_key)["admin_only"], true);
        assert!(get("/home/widgets/this_week", &key)["releases"].is_array());
        let cid = crate::repo::create_collection(&core.db, "Faves").unwrap();
        let sid = get("/series?q=starlight", &key)["items"][0]["series"]["id"]
            .as_i64()
            .unwrap();
        crate::repo::add_to_collection(&core.db, cid, sid).unwrap();
        assert_eq!(
            get("/home/widgets/collections", &key)["lists"][0]["name"],
            "Faves"
        );
        let one = get(&format!("/home/widgets/collections?target={cid}"), &key);
        assert_eq!(
            (one["name"].as_str(), one["total"].as_i64()),
            (Some("Faves"), Some(1))
        );
        assert_eq!(get("/home/widgets/collections/targets", &key)[0]["id"], cid);
        assert!(matches!(
            agent
                .get(&url("/home/widgets/nope"))
                .set("X-Api-Key", &key)
                .call(),
            Err(ureq::Error::Status(404, _))
        ));

        // Reset.
        agent
            .delete(&url("/home"))
            .set("X-Api-Key", &key)
            .call()
            .unwrap();
        assert_eq!(
            get("/home", &key)["layout"]["widgets"]
                .as_array()
                .unwrap()
                .len(),
            4
        );
    }

    #[test]
    fn cookies() {
        let mut h = HashMap::new();
        h.insert("cookie".to_string(), "x=1; cc_session=abc; y=2".to_string());
        assert_eq!(cookie(&h, "cc_session").as_deref(), Some("abc"));
    }
}
