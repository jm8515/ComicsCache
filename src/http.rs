//! Shared HTTP client with per-host rate limiting and back-off.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub const USER_AGENT: &str = concat!("ComicsCache/", env!("CARGO_PKG_VERSION"));

pub fn agent() -> ureq::Agent {
    static A: OnceLock<ureq::Agent> = OnceLock::new();
    A.get_or_init(|| {
        ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(30))
            .user_agent(USER_AGENT)
            .build()
    })
    .clone()
}

fn host_of(url: &str) -> String {
    url.split("://")
        .nth(1)
        .unwrap_or(url)
        .split('/')
        .next()
        .unwrap_or("")
        .to_string()
}

/// Waits so requests to the same host are at least `min_interval` apart.
pub fn throttle(url: &str, min_interval: Duration) {
    static LAST: OnceLock<Mutex<HashMap<String, Instant>>> = OnceLock::new();
    let m = LAST.get_or_init(|| Mutex::new(HashMap::new()));
    let host = host_of(url);
    loop {
        let wait = {
            let mut map = m.lock().unwrap();
            let now = Instant::now();
            match map.get(&host) {
                Some(last) if now.duration_since(*last) < min_interval => {
                    Some(min_interval - now.duration_since(*last))
                }
                _ => {
                    map.insert(host.clone(), now);
                    None
                }
            }
        };
        match wait {
            Some(d) => std::thread::sleep(d),
            None => return,
        }
    }
}

/// The URL as it may appear in logs and error messages: no query string (API keys live there) and no
/// `user:password@` part.
pub fn safe_url(url: &str) -> String {
    let no_query = url.split(['?', '#']).next().unwrap_or(url);
    match no_query.split_once("://") {
        Some((scheme, rest)) => {
            let (authority, path) = rest
                .split_once('/')
                .map(|(a, p)| (a, format!("/{p}")))
                .unwrap_or((rest, String::new()));
            let host = authority
                .rsplit_once('@')
                .map(|(_, h)| h)
                .unwrap_or(authority);
            format!("{scheme}://{host}{path}")
        }
        None => no_query.to_string(),
    }
}

/// GET with throttling and exponential back-off on 420/429/5xx. Errors never include the URL's query
/// string or credentials, so API keys don't leak into messages.
pub fn get_text(url: &str, min_interval: Duration) -> Result<String, String> {
    let mut delay = Duration::from_secs(2);
    let safe = safe_url(url);
    for attempt in 0..4 {
        throttle(url, min_interval);
        match agent().get(url).call() {
            Ok(r) => {
                return r
                    .into_string()
                    .map_err(|e| format!("Couldn't read reply from {safe}: {e}"))
            }
            Err(ureq::Error::Status(code, r))
                if (code == 420 || code == 429 || code >= 500) && attempt < 3 =>
            {
                let retry = r
                    .header("Retry-After")
                    .and_then(|v| v.parse::<u64>().ok())
                    .map(Duration::from_secs)
                    .unwrap_or(delay);
                log::warn!(target: "comicscache::http", "{safe} answered {code}; retrying in {}s", retry.as_secs());
                std::thread::sleep(retry.min(Duration::from_secs(60)));
                delay *= 2;
            }
            Err(ureq::Error::Status(code, _)) => {
                return Err(format!("{safe} answered with error {code}"))
            }
            Err(e) => {
                if attempt < 1 {
                    std::thread::sleep(delay);
                    continue;
                }
                return Err(format!(
                    "Couldn't reach {safe}: {}",
                    crate::logging::redact(&e.to_string())
                ));
            }
        }
    }
    Err(format!("{safe} kept refusing requests; try again later"))
}

pub fn get_bytes(url: &str) -> Result<Vec<u8>, String> {
    let safe = safe_url(url);
    let r = agent().get(url).call().map_err(|e| {
        format!(
            "Couldn't download from {safe}: {}",
            crate::logging::redact(&e.to_string())
        )
    })?;
    let mut buf = Vec::new();
    use std::io::Read;
    r.into_reader()
        .take(512 * 1024 * 1024)
        .read_to_end(&mut buf)
        .map_err(|e| e.to_string())?;
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn throttle_spaces_requests() {
        let start = Instant::now();
        throttle("http://example.test/a", Duration::from_millis(60));
        throttle("http://example.test/b", Duration::from_millis(60));
        assert!(start.elapsed() >= Duration::from_millis(55));
        assert_eq!(host_of("https://h.example:8080/x?y"), "h.example:8080");
    }

    #[test]
    fn safe_url_drops_keys_and_credentials() {
        assert_eq!(
            safe_url("https://comicvine.gamespot.com/api/search/?api_key=abc&q=x"),
            "https://comicvine.gamespot.com/api/search/"
        );
        assert_eq!(
            safe_url("https://bob:hunter2@nzb.example:5075/api?apikey=k"),
            "https://nzb.example:5075/api"
        );
        assert_eq!(safe_url("http://user@host.example"), "http://host.example");
        assert_eq!(
            safe_url("https://host.example/a#frag"),
            "https://host.example/a"
        );
        assert_eq!(
            safe_url("https://user:p%40ss@h.example/x"),
            "https://h.example/x"
        );
    }
}
