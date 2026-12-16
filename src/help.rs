//! Help lives on the ComicsCache website, https://comicscache.app, instead of inside the program. The window's
//! Help buttons and the web app's Help link open the site's wiki in the browser, at the page for what you're
//! setting up. The pages themselves are in `site/content/wiki/` and are built by `site/build.py`.
//!
//! The address can be changed with the `COMICSCACHE_HELP_URL` environment variable (the older
//! `COMICCOLLECT_HELP_URL` also works), for example to point at a copy of the site on your own network.

/// The help website.
pub const SITE: &str = "https://comicscache.app";

/// The wiki pages the program links to. Each one is `site/content/wiki/<page>.md`.
/// Download-client kinds use their own page, with `_` written as `-` (`jdownloader_folder` → `jdownloader-folder`).
pub const PAGES: &[&str] = &[
    "install",
    "docker",
    "android",
    "downloading",
    "comicvine",
    "indexers",
    "prowlarr",
    "sabnzbd",
    "nzbget",
    "builtin-torrent",
    "qbittorrent",
    "transmission",
    "deluge",
    "rtorrent",
    "blackhole",
    "jdownloader",
    "jdownloader-folder",
    "watch-folder",
    "web-app",
    "troubleshooting",
    "home-page",
];

/// The help website's address: `COMICSCACHE_HELP_URL` if it's set to a plain http(s) address, otherwise [`SITE`].
pub fn site_url() -> String {
    pick_site(crate::legacy::env_var("HELP_URL").as_deref())
}

fn pick_site(value: Option<&str>) -> String {
    let v = value.unwrap_or("").trim().trim_end_matches('/');
    let rest = v
        .strip_prefix("https://")
        .or_else(|| v.strip_prefix("http://"))
        .unwrap_or("");
    // Only a plain address: it ends up in a link on the web page, so no quotes, spaces, queries or markup.
    let plain = !rest.is_empty()
        && rest
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-._~:/%@".contains(c));
    if plain {
        v.to_string()
    } else {
        SITE.to_string()
    }
}

/// The page for a part of the program, such as a download-client kind (`"sabnzbd"`), `"comicvine"` or
/// `"downloading"`. Anything else, `"overview"` included, opens the wiki's front page.
pub fn guide_url(page: &str) -> String {
    url_for(&site_url(), page)
}

fn url_for(site: &str, page: &str) -> String {
    let slug = page.replace('_', "-");
    if PAGES.contains(&slug.as_str()) {
        format!("{site}/wiki/{slug}/")
    } else {
        format!("{site}/wiki/")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_client_kind_has_a_page() {
        for (kind, _, _) in crate::downloader::clients::KINDS {
            assert!(
                url_for(SITE, kind).ends_with(&format!("/wiki/{}/", kind.replace('_', "-"))),
                "no wiki page for {kind}"
            );
        }
    }

    #[test]
    fn every_page_exists_on_the_site() {
        let wiki = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("site/content/wiki");
        for page in PAGES {
            assert!(
                wiki.join(format!("{page}.md")).is_file(),
                "site/content/wiki/{page}.md is missing"
            );
        }
    }

    #[test]
    fn addresses() {
        assert_eq!(
            url_for(SITE, "sabnzbd"),
            "https://comicscache.app/wiki/sabnzbd/"
        );
        assert_eq!(
            url_for(SITE, "jdownloader_folder"),
            "https://comicscache.app/wiki/jdownloader-folder/"
        );
        assert_eq!(url_for(SITE, "overview"), "https://comicscache.app/wiki/");
        assert_eq!(
            url_for(SITE, "no-such-page"),
            "https://comicscache.app/wiki/"
        );
    }

    #[test]
    fn override_must_be_a_plain_address() {
        assert_eq!(pick_site(None), SITE);
        assert_eq!(pick_site(Some("")), SITE);
        assert_eq!(
            pick_site(Some("http://192.168.1.5:8080/help/")),
            "http://192.168.1.5:8080/help"
        );
        assert_eq!(
            pick_site(Some("https://docs.example.org")),
            "https://docs.example.org"
        );
        assert_eq!(pick_site(Some("javascript:alert(1)")), SITE);
        assert_eq!(pick_site(Some("https://x.org\" onclick=\"y")), SITE);
        assert_eq!(pick_site(Some("https://x.org/?a=<b>")), SITE);
        assert_eq!(pick_site(Some("ftp://x.org")), SITE);
    }
}
