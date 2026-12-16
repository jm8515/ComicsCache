//! Direct downloads (DDL): which file host a link points at, the order to prefer hosts in, and turning a
//! host's share page (MediaFire, Pixeldrain) into the address of the file itself.

use std::time::Duration;

/// File hosts ComicsCache knows, as (id, display name). "direct" is any other link to a file.
pub const HOSTS: [(&str, &str); 3] = [
    ("pixeldrain", "Pixeldrain"),
    ("mediafire", "MediaFire"),
    ("direct", "Other direct links"),
];

/// The default host order (Settings › Downloader › Direct-download host order).
pub const DEFAULT_ORDER: &str = "pixeldrain, mediafire, direct";

fn host_name(url: &str) -> String {
    let rest = url.split("://").nth(1).unwrap_or(url);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host);
    host.split(':').next().unwrap_or("").to_ascii_lowercase()
}

fn is_domain(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

/// Which known host a link belongs to: "pixeldrain", "mediafire" or "direct".
pub fn host_of(url: &str) -> &'static str {
    let h = host_name(url);
    if is_domain(&h, "pixeldrain.com") || is_domain(&h, "pixeldra.in") {
        "pixeldrain"
    } else if is_domain(&h, "mediafire.com") {
        "mediafire"
    } else {
        "direct"
    }
}

/// Reads a comma-separated host order ("pixeldrain, mediafire, direct") into known host ids.
/// Unknown names are dropped; each host appears once.
pub fn parse_order(s: &str) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for part in s.split([',', ';', '\n']) {
        let p = part.trim().to_ascii_lowercase();
        let found = HOSTS.iter().find(|(id, name)| {
            p == *id || p == name.to_ascii_lowercase() || (p == "other" && *id == "direct")
        });
        if let Some((id, _)) = found {
            if !out.contains(id) {
                out.push(id);
            }
        }
    }
    out
}

/// Score bonus for a direct-download link: the first host in the order gets the most. Hosts left out
/// of the order get nothing, so they are still used, but only after every listed host.
pub fn host_bonus(url: &str, order: &[&str]) -> i64 {
    let host = host_of(url);
    match order.iter().position(|h| *h == host) {
        Some(i) => ((order.len() - i) as i64) * 15,
        None => 0,
    }
}

/// `https://pixeldrain.com/u/<id>` (a share page) → the file's download address.
pub fn pixeldrain_direct(url: &str) -> Option<String> {
    if host_of(url) != "pixeldrain" {
        return None;
    }
    let path = url.split("://").nth(1).unwrap_or(url);
    let path = path.split(['?', '#']).next().unwrap_or(path);
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    // parts[0] is the host.
    let id = match parts.get(1..) {
        Some(["u", id, ..]) => *id,
        Some(["api", "file", id, ..]) => *id,
        _ => return None,
    };
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    Some(format!("https://pixeldrain.com/api/file/{id}?download"))
}

/// Finds the file's download address in a MediaFire share page.
pub fn mediafire_link_from_html(html: &str) -> Option<String> {
    use base64::Engine;
    let direct = regex::Regex::new(r#"https?://download\d*\.mediafire\.com/[^"'\s<>]+"#).unwrap();
    if let Some(m) = direct.find(html) {
        return Some(m.as_str().replace("&amp;", "&"));
    }
    // Newer pages keep the address base64-encoded in the download button.
    let scrambled = regex::Regex::new(r#"data-scrambled-url="([A-Za-z0-9+/=]+)""#).unwrap();
    let enc = scrambled.captures(html)?.get(1)?.as_str();
    let bytes = base64::engine::general_purpose::STANDARD.decode(enc).ok()?;
    let url = String::from_utf8(bytes).ok()?;
    (host_of(&url) == "mediafire" && host_name(&url).starts_with("download")).then_some(url)
}

/// Turns a share-page link into the address of the file. Other links are returned unchanged.
pub fn resolve(url: &str) -> Result<String, String> {
    match host_of(url) {
        "pixeldrain" => pixeldrain_direct(url)
            .ok_or_else(|| format!("That Pixeldrain link isn't a single file: {url}")),
        "mediafire" if host_name(url).starts_with("download") => Ok(url.to_string()),
        "mediafire" => {
            let html = crate::http::get_text(url, Duration::from_millis(1000))?;
            mediafire_link_from_html(&html).ok_or_else(|| {
                "MediaFire didn't show a download button (the file may have been removed)"
                    .to_string()
            })
        }
        _ => Ok(url.to_string()),
    }
}

/// True when downloaded bytes are a web page rather than a comic, so a broken link isn't filed.
pub fn looks_like_web_page(bytes: &[u8]) -> bool {
    let head: Vec<u8> = bytes
        .iter()
        .take(512)
        .copied()
        .skip_while(|b| b.is_ascii_whitespace())
        .take(15)
        .collect();
    let head = String::from_utf8_lossy(&head).to_ascii_lowercase();
    head.starts_with("<!doctype html") || head.starts_with("<html") || head.starts_with("<head")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_hosts() {
        assert_eq!(host_of("https://pixeldrain.com/u/abc123"), "pixeldrain");
        assert_eq!(
            host_of("https://www.mediafire.com/file/xyz/Saga_001.cbz/file"),
            "mediafire"
        );
        assert_eq!(
            host_of("https://download1234.mediafire.com/a/b/Saga.cbz"),
            "mediafire"
        );
        assert_eq!(host_of("https://files.example.com/Saga.cbz"), "direct");
        // A look-alike domain isn't the host.
        assert_eq!(host_of("https://notmediafire.com/file"), "direct");
        assert_eq!(host_of("https://mediafire.com.evil.example/file"), "direct");
    }

    #[test]
    fn order_and_bonus() {
        let order = parse_order(" MediaFire, pixeldrain , nonsense, mediafire");
        assert_eq!(order, vec!["mediafire", "pixeldrain"]);
        assert!(
            host_bonus("https://www.mediafire.com/file/x", &order)
                > host_bonus("https://pixeldrain.com/u/a", &order)
        );
        assert!(
            host_bonus("https://pixeldrain.com/u/a", &order)
                > host_bonus("https://example.com/a.cbz", &order)
        );
        assert_eq!(host_bonus("https://example.com/a.cbz", &order), 0);
        assert_eq!(
            parse_order(DEFAULT_ORDER),
            vec!["pixeldrain", "mediafire", "direct"]
        );
        assert_eq!(parse_order("other"), vec!["direct"]);
    }

    #[test]
    fn pixeldrain_links() {
        assert_eq!(
            pixeldrain_direct("https://pixeldrain.com/u/aBc123?embed").as_deref(),
            Some("https://pixeldrain.com/api/file/aBc123?download")
        );
        assert_eq!(
            pixeldrain_direct("https://pixeldrain.com/api/file/aBc123").as_deref(),
            Some("https://pixeldrain.com/api/file/aBc123?download")
        );
        assert_eq!(
            pixeldrain_direct("https://pixeldrain.com/l/list1"),
            None,
            "lists hold several files"
        );
        assert_eq!(pixeldrain_direct("https://example.com/u/abc"), None);
    }

    #[test]
    fn mediafire_pages() {
        let page = r#"<a class="input popsok" aria-label="Download file" href="https://download2387.mediafire.com/abc/xyz/Saga+001.cbz" id="downloadButton">"#;
        assert_eq!(
            mediafire_link_from_html(page).as_deref(),
            Some("https://download2387.mediafire.com/abc/xyz/Saga+001.cbz")
        );
        use base64::Engine;
        let enc = base64::engine::general_purpose::STANDARD
            .encode("https://download99.mediafire.com/q/Saga.cbz");
        let page = format!(
            r#"<a id="downloadButton" href="javascript:void(0)" data-scrambled-url="{enc}">"#
        );
        assert_eq!(
            mediafire_link_from_html(&page).as_deref(),
            Some("https://download99.mediafire.com/q/Saga.cbz")
        );
        let evil = base64::engine::general_purpose::STANDARD.encode("https://evil.example/x.cbz");
        assert_eq!(
            mediafire_link_from_html(&format!(r#"data-scrambled-url="{evil}""#)),
            None
        );
        assert_eq!(mediafire_link_from_html("<html>File removed</html>"), None);
    }

    #[test]
    fn spots_web_pages() {
        assert!(looks_like_web_page(b"\n  <!DOCTYPE html><html>"));
        assert!(looks_like_web_page(b"<html><body>removed"));
        assert!(!looks_like_web_page(b"PK\x03\x04comic"));
        assert!(!looks_like_web_page(b"Rar!\x1a\x07"));
    }
}
