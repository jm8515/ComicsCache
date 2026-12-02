//! The built-in Help & troubleshooting guide. The same content is shown in the desktop window
//! (Help page) and in the web app (`#/help`). Pictures are screenshots of ComicsCache's own screens.

pub struct Step {
    pub text: &'static str,
    /// File name of a picture from `help/` (embedded in the program).
    pub image: Option<&'static str>,
}

pub struct Section {
    pub id: &'static str,
    pub title: &'static str,
    pub group: &'static str,
    pub summary: &'static str,
    pub steps: &'static [Step],
    /// (problem, what to do)
    pub trouble: &'static [(&'static str, &'static str)],
}

const fn s(text: &'static str) -> Step {
    Step { text, image: None }
}

const fn si(text: &'static str, image: &'static str) -> Step {
    Step { text, image: Some(image) }
}

/// Download-client kinds that have their own guide section (same ids as the client kinds).
pub const CLIENT_SECTIONS: [&str; 9] = ["sabnzbd", "nzbget", "qbittorrent", "transmission", "deluge", "rtorrent", "blackhole", "jdownloader", "jdownloader_folder"];

pub const SECTIONS: &[Section] = &[
    Section {
        id: "overview",
        title: "How downloading works",
        group: "Start here",
        summary: "ComicsCache finds wanted issues on indexers, hands them to a download client, then files the finished comic into your library by itself.",
        steps: &[
            s("Add a library (Settings › Libraries) so ComicsCache knows where your comics live. New series are created inside the library chosen under Settings › Downloader › “Put new series in”."),
            s("Add your ComicVine API key (Settings › Metadata). It lets ComicsCache know which issues exist, so it can watch series and fill the wanted list. See “ComicVine API key” below."),
            s("Add at least one indexer (Settings › Indexers): a Newznab site for Usenet or a Torznab feed for torrents, or sync them from Prowlarr."),
            s("Add a download client (Settings › Download clients): SABnzbd or NZBGet for Usenet, qBittorrent, Transmission, Deluge or rTorrent for torrents, or a blackhole folder. Torrents also work with no client at all, through the built-in torrent client. Each client has its own step-by-step guide in this help."),
            s("Watch a series (Downloader › Add series). Missing or new issues become Wanted; ComicsCache searches for them on a schedule, or straight away with “Search now”."),
            s("When the client reports a finished download, ComicsCache renames it, tags it, converts CBR to CBZ (if you allow it), moves it into the series folder and scans that folder. The book shows up in the library and the issue turns Downloaded."),
        ],
        trouble: &[
            ("Nothing ever gets downloaded", "Open Downloader › Wanted: if it's empty, nothing is wanted yet (watch a series and choose “Want every issue I'm missing”). Then press “Search now” on one issue and look at Jobs: the finished job says why nothing matched."),
            ("“No enabled download client can take nzb/torrent releases”", "Your indexer returns Usenet releases but you only have a torrent client (or the other way round). Add a client of the matching kind, or a blackhole folder, which takes both."),
        ],
    },
    Section {
        id: "comicvine",
        title: "ComicVine API key",
        group: "Start here",
        summary: "ComicVine is the free comic database ComicsCache uses to list every issue of a series and the weekly releases.",
        steps: &[
            s("Create a free account at comicvine.gamespot.com and open comicvine.gamespot.com/api while signed in. Your API key is shown on that page."),
            s("In ComicsCache open Settings › Metadata, paste the key into “ComicVine API key” and press Save. The key is stored encrypted."),
            s("Leave “Time between ComicVine requests” at 1100 ms or more: ComicVine blocks keys that ask too quickly. Answers are kept for the hours you choose, so repeated look-ups are free."),
        ],
        trouble: &[
            ("“ComicVine error: Invalid API Key”", "Copy the key again from comicvine.gamespot.com/api without spaces, save it, and try again."),
            ("Searches are slow or answer 420/429", "ComicVine is rate-limiting you. ComicsCache waits and retries by itself; raise the time between requests if it keeps happening."),
        ],
    },
    Section {
        id: "indexers",
        title: "Indexers (Newznab and Torznab)",
        group: "Finding comics",
        summary: "Indexers are the search engines ComicsCache asks for releases.",
        steps: &[
            s("Open your indexer's website, sign in and find your API key (usually under Profile, My Account or API)."),
            si("In ComicsCache open Settings › Indexers › “Add an indexer”. Choose Newznab (Usenet) or Torznab (torrents), give it a name, paste the site's address (for example https://indexer.example) and the API key.", "indexer.png"),
            s("Keep the category 7030 (Comics) unless your indexer uses a different comics category. Several categories can be separated with commas."),
            s("Press Save, then Test. “answered correctly” means ComicsCache can search it."),
            s("For a plain RSS feed or a direct-download site choose “Raw RSS feed” or “Direct download”, and put {query} in the address where the search words go."),
        ],
        trouble: &[
            ("Test says “refused: check the API key”", "The site rejected the key. Copy it again, and check that your account is allowed to use the API."),
            ("Test says it answered “but not like a newznab indexer”", "The address is probably the website's home page. Use the API address the site gives for apps (Sonarr/Mylar settings usually show it)."),
        ],
    },
    Section {
        id: "prowlarr",
        title: "Sync indexers from Prowlarr",
        group: "Finding comics",
        summary: "If you already manage indexers in Prowlarr, ComicsCache can copy them in.",
        steps: &[
            s("In Prowlarr open Settings › General and copy the API key."),
            s("In ComicsCache open Settings › Indexers, fill in the Prowlarr address (for example http://localhost:9696) and the API key, press Save, then “Sync indexers from Prowlarr”."),
            s("Synced indexers are marked “from Prowlarr”. Syncing again replaces them, so change them in Prowlarr rather than in ComicsCache."),
        ],
        trouble: &[("Sync fails with “Couldn't reach Prowlarr”", "Open the Prowlarr address in a browser on this computer. If it doesn't load, fix the address or port first.")],
    },
    Section {
        id: "sabnzbd",
        title: "SABnzbd",
        group: "Download clients",
        summary: "SABnzbd downloads Usenet (NZB) releases.",
        steps: &[
            s("In SABnzbd open the settings (gear icon) › General. Copy the “API Key” from the Security section."),
            s("Still in SABnzbd, open Categories and add a category called “comics”. This keeps comics apart from your other downloads."),
            si("In ComicsCache open Settings › Download clients › “Add a download client”. Choose SABnzbd, enter the address you use to open SABnzbd (for example http://localhost:8080), paste the API key and type the category “comics”.", "client-sabnzbd.png"),
            s("Press Save, then Test. You should see “Connected to SABnzbd” and the version."),
            s("Finished downloads are post-processed from the folder SABnzbd reports. ComicsCache must be able to open that folder (same computer, or the same path inside Docker)."),
        ],
        trouble: &[
            ("Test fails with error 403 or “API Key Incorrect”", "Use the full “API Key”, not the “NZB Key”. Copy it again from SABnzbd › General."),
            ("Downloads finish but never reach the library", "Check Downloader › Activity. If the message says no comic files were found, the folder SABnzbd reports isn't visible to ComicsCache: run both on the same computer or mount the folder at the same path."),
        ],
    },
    Section {
        id: "nzbget",
        title: "NZBGet",
        group: "Download clients",
        summary: "NZBGet downloads Usenet (NZB) releases.",
        steps: &[
            s("In NZBGet open Settings › Security. Note ControlUsername and ControlPassword (they start as nzbget / tegbzn6789; change them)."),
            s("Open Settings › Categories and add a category named “comics”."),
            si("In ComicsCache open Settings › Download clients › “Add a download client”. Choose NZBGet, enter its address (for example http://localhost:6789), the control username and password, and the category “comics”.", "client-nzbget.png"),
            s("Press Save, then Test. You should see “Connected to NZBGet”."),
        ],
        trouble: &[
            ("Test fails with error 401", "The username or password is wrong. Use the Control username and password from NZBGet › Settings › Security."),
            ("Downloads finish but never reach the library", "ComicsCache post-processes from NZBGet's destination folder; it must be readable from this computer."),
        ],
    },
    Section {
        id: "builtin-torrent",
        title: "Built-in torrent client",
        group: "Download clients",
        summary: "ComicsCache has its own torrent client (rqbit's engine), so torrents need no separate program. Finished comics and books go into your library by themselves.",
        steps: &[
            s("It's on unless you switch it off: Settings › Downloader › “Built-in torrent client”. Torrent releases found by your indexers go to it when no other torrent client is set up. Tick “Use the built-in client first” to prefer it even when one is."),
            s("To download something yourself, open Downloader › Activity, paste a magnet link (or the web address of a .torrent file) and press Add, or press “.torrent file…”. On the web page it's under Settings › Download clients; in the Android app, Wanted and downloads › ⋮ › Add a torrent."),
            s("The queue shows each torrent's progress, speed and peers, with Pause, Resume and Remove. A magnet link first fetches the torrent's details from other peers, which can take a minute."),
            s("When a torrent finishes, ComicsCache copies its comics and books out and files them like any download: into the watched series' folder when the name matches one, otherwise into the library chosen under “Put new series in”, in a folder named after the series. Other files (pictures, .nfo, text) are left out."),
            s("Downloads land in the torrent folder (Settings › Downloader; empty means the torrents folder inside ComicsCache's data folder). The torrent keeps its own copy there to seed until it has uploaded the share you set (100% by default); then that copy is deleted. The library's copy is never touched."),
            s("Torrents only download and seed while ComicsCache is open (or its server is running). They carry on where they left off the next time it starts."),
        ],
        trouble: &[
            ("Downloads are slow or never start", "Other peers may not be able to reach you. Allow ComicsCache through the firewall, tick “Open the port on the router”, or forward the torrent port (4240 by default) on your router. In Docker, publish that port too (TCP)."),
            ("“IPv6 is switched off on this computer”", "rqbit's engine needs the computer's IPv6 support, even on an IPv4-only network. Turn IPv6 back on in the network settings (it doesn't have to be used), or use another torrent client from this list."),
            ("“No one sent the torrent's details in time”", "No one with that magnet link was online for ten minutes. Try again later, or use a .torrent file."),
            ("The torrent finished but nothing was added", "It held no comics or books ComicsCache can read (CBZ, CBR, PDF, EPUB, MOBI), or the library already has the file. The download's message in the queue says which."),
        ],
    },
    Section {
        id: "qbittorrent",
        title: "qBittorrent",
        group: "Download clients",
        summary: "qBittorrent downloads torrents. ComicsCache talks to its Web UI.",
        steps: &[
            s("In qBittorrent open Tools › Options › Web UI and tick “Web User Interface (Remote control)”. Note the port (8080 by default)."),
            s("Under Authentication set a username and password, or, if your qBittorrent version offers an API key on that page, create one and copy it."),
            si("In ComicsCache open Settings › Download clients › “Add a download client”. Choose qBittorrent, enter the Web UI address (for example http://localhost:8080) and either the API key or the username and password. If you fill in an API key, the username and password are ignored.", "client-qbittorrent.png"),
            s("Optional: type a category (for example “comics”) and a save path. ComicsCache tags each torrent so it can follow it."),
            s("Press Save, then Test. You should see “Connected to qBittorrent” and the version."),
        ],
        trouble: &[
            ("Test fails with error 401 or 403", "Check the username/password or API key. If “Enable Host header validation” is ticked in Web UI options, add the address you use (or untick it for local use)."),
            ("“wrong username or password” even though they're right", "qBittorrent temporarily bans an address after several failed logins. Wait a few minutes, or restart qBittorrent."),
            ("Torrents finish but never reach the library", "The torrent must be fully downloaded (100%). Check that the save path is readable from this computer."),
        ],
    },
    Section {
        id: "transmission",
        title: "Transmission",
        group: "Download clients",
        summary: "Transmission downloads torrents. ComicsCache uses its remote-control (RPC) interface.",
        steps: &[
            s("In Transmission open Preferences › Remote and tick “Allow remote access”. Note the port (9091 by default)."),
            s("Tick “Use authentication” and set a username and password. If ComicsCache runs on another computer, add its address under “Only allow these IP addresses”."),
            si("In ComicsCache open Settings › Download clients › “Add a download client”. Choose Transmission and enter its address (for example http://localhost:9091), plus the username and password. Transmission has no API keys of its own; fill one in only if Transmission sits behind a proxy that checks an API key.", "client-transmission.png"),
            s("Press Save, then Test. You should see “Connected to Transmission”."),
        ],
        trouble: &[
            ("Test fails with error 403", "Transmission's address allow-list is blocking ComicsCache. Add this computer's address under Preferences › Remote, or turn the list off."),
            ("Error 409", "That is normal on the first request; ComicsCache retries with the session id automatically. If it persists, check a proxy isn't removing the X-Transmission-Session-Id header."),
        ],
    },
    Section {
        id: "deluge",
        title: "Deluge",
        group: "Download clients",
        summary: "Deluge downloads torrents. ComicsCache uses the Deluge Web UI.",
        steps: &[
            s("Make sure the Deluge Web UI is running: in the desktop app open Preferences › Plugins and enable “WebUi”. It listens on port 8112."),
            s("Open the Web UI in a browser, sign in (the first password is “deluge”; change it), and in Connection Manager connect it to your Deluge daemon and tick “always connect”."),
            si("In ComicsCache open Settings › Download clients › “Add a download client”. Choose Deluge, enter the Web UI address (for example http://localhost:8112) and the Web UI password. Fill in an API key only if Deluge sits behind a proxy that checks one; it then replaces the password.", "client-deluge.png"),
            s("Press Save, then Test. You should see “Connected to Deluge”."),
        ],
        trouble: &[
            ("“wrong password”", "Use the Web UI password, not the daemon's user file."),
            ("Test works but adding torrents fails", "The Web UI isn't connected to a daemon. Open the Web UI › Connection Manager and connect."),
        ],
    },
    Section {
        id: "rtorrent",
        title: "rTorrent (ruTorrent)",
        group: "Download clients",
        summary: "rTorrent is controlled over XML-RPC, usually through ruTorrent or a web server.",
        steps: &[
            s("rTorrent itself only speaks SCGI. Use the XML-RPC address your setup exposes over HTTP: with ruTorrent it is usually http://<host>/RPC2, or the path your web server forwards to rTorrent."),
            si("In ComicsCache open Settings › Download clients › “Add a download client”. Choose rTorrent and paste the full XML-RPC address, plus the username and password your web server asks for (or an API key if your proxy uses one).", "client-rtorrent.png"),
            s("Press Save, then Test. You should see “Connected to rTorrent”."),
            s("rTorrent doesn't report finished downloads back, so point rTorrent's completed folder at ComicsCache's watch folder (see “Watch folder”)."),
        ],
        trouble: &[("Test fails with error 404", "The address isn't the XML-RPC endpoint. Try adding /RPC2, or check your web server's rTorrent location.")],
    },
    Section {
        id: "blackhole",
        title: "Blackhole folder",
        group: "Download clients",
        summary: "The simplest option: ComicsCache drops .nzb/.torrent files into a folder your download program watches.",
        steps: &[
            s("In your download program, find its “watched folder” option (SABnzbd: Settings › Folders › Watched Folder; qBittorrent: Options › Downloads › “Automatically add torrents from”; Transmission: “Automatically add .torrent files from”)."),
            si("In ComicsCache open Settings › Download clients › “Add a download client”, choose “Blackhole folder” and pick that same folder.", "client-blackhole.png"),
            s("Set your download program to save finished downloads into ComicsCache's watch folder, and turn on folder monitoring (Settings › Downloader). Finished comics are then post-processed automatically."),
            s("Press Test: it checks that the folder exists."),
        ],
        trouble: &[("Files appear in the folder but nothing downloads", "The download program isn't watching that folder. Check the path in its settings matches exactly.")],
    },
    Section {
        id: "jdownloader",
        title: "JDownloader 2",
        group: "Download clients",
        summary: "Send direct downloads (MediaFire, Pixeldrain and other file hosts) to JDownloader 2 instead of letting ComicsCache fetch them itself.",
        steps: &[
            s("In JDownloader open Settings › Advanced Settings and type RemoteAPI in the search box."),
            s("Tick “RemoteAPI: Deprecated Api Enabled”. If ComicsCache runs on another computer or in a Docker container, also untick “RemoteAPI: Deprecated Api Localhost Only”. The port is “Deprecated Api Port” (3128 unless you changed it). Restart JDownloader."),
            s("If JDownloader runs in Docker, publish port 3128 from its container."),
            s("In ComicsCache open Settings › Download clients › “Add a download client”, choose “JDownloader 2” and enter its address, for example http://localhost:3128. Leave “Save path” empty to use JDownloader's own download folder."),
            s("Press Test: it shows JDownloader's version when it can connect."),
            s("Set JDownloader to save into ComicsCache's watch folder (or the same folder as “Save path”), and turn on folder monitoring under Settings › Downloader, so finished comics are filed into your library."),
            s("Choose which file hosts to try first under Settings › Downloader › Direct-download host order."),
        ],
        trouble: &[
            ("Test says “answered, but not like JDownloader's API”", "The Deprecated API is off, or the address points at something else. Check the two RemoteAPI settings and restart JDownloader."),
            ("Test can't connect from Docker", "Untick “Deprecated Api Localhost Only”, publish port 3128, and use the JDownloader container's name or the host's address instead of localhost."),
            ("Downloads stay in the LinkGrabber", "Releases are added with auto-start on. If they still wait, check JDownloader's LinkGrabber settings and Packagizer rules for anything that holds links back."),
        ],
    },
    Section {
        id: "jdownloader_folder",
        title: "JDownloader 2 (folder watch)",
        group: "Download clients",
        summary: "No network settings needed: ComicsCache drops a small .crawljob file into JDownloader's watched folder and JDownloader starts the download.",
        steps: &[
            s("In JDownloader open Settings › Extension Modules (Plugins), find Folder Watch and turn it on."),
            s("Note the folder it watches. By default that's the folderwatch folder inside JDownloader's install folder."),
            s("In ComicsCache open Settings › Download clients › “Add a download client”, choose “JDownloader 2 (folder watch)” and pick that folder."),
            s("Set JDownloader to save into ComicsCache's watch folder, and turn on folder monitoring (Settings › Downloader). Finished comics are then post-processed automatically."),
            s("Press Test: it checks that the folder exists."),
        ],
        trouble: &[
            ("The .crawljob file stays in the folder", "Folder Watch is off, or JDownloader watches a different folder. Check the path in its Folder Watch settings."),
            ("ComicsCache shows the download as snatched but never finished", "Folder watch can't report progress. ComicsCache sees the comic only when it lands in the watch folder, so check where JDownloader saves finished files."),
        ],
    },
    Section {
        id: "watch-folder",
        title: "Watch folder and manual post-processing",
        group: "Download clients",
        summary: "Any comic dropped into the watch folder is filed into your library, even ones you downloaded yourself.",
        steps: &[
            s("Open Settings › Downloader, tick “Folder monitoring” and choose the watch folder. Save."),
            s("Files are picked up after they've stopped changing for 30 seconds, matched to a watched series by name and issue number, renamed and moved into the series folder."),
            s("To process a folder once, open Downloader › Activity › Manual post-processing, choose the folder and press Process."),
        ],
        trouble: &[("A file stays in the watch folder", "It didn't match a watched series. Check Downloader › Activity: the message says “no watched series matches”. Watch the series first, or import the file with Series › Manage › Import files.")],
    },
    Section {
        id: "web-app",
        title: "The web app and other devices",
        group: "Other help",
        summary: "Everything in the desktop window is also available in a browser, on this computer or on your phone.",
        steps: &[
            s("Click the “Open the web app” link at the bottom of the left-hand menu, or open http://localhost:8585 in a browser on this computer."),
            s("On a phone or tablet on the same network, open http://<this computer's name or address>:8585 and sign in with your ComicsCache username and password."),
            s("Admins find every setting under Settings in the web app, plus Help (this guide)."),
            s("Reader apps can use OPDS at /opds/v1.2/catalog, and KOReader can sync progress at /koreader/<your API key>."),
        ],
        trouble: &[
            ("The page doesn't open from another device", "Allow ComicsCache through this computer's firewall on port 8585, and check Settings › Server & sign-in: “Listen on address” should be 0.0.0.0."),
            ("I forgot the admin password", "Another admin can set a new one under Settings › Users. If you're the only admin, start ComicsCache on this computer: the desktop window is always signed in as an admin."),
        ],
    },
    Section {
        id: "troubleshooting",
        title: "General troubleshooting",
        group: "Other help",
        summary: "Where to look when something doesn't work.",
        steps: &[
            s("Jobs shows every background task: running, waiting and finished, with its result message. Failed jobs say why."),
            s("Downloader › Activity lists every download with its status and message, and the history of snatches, downloads and failures."),
            s("Maintenance › Show log displays the latest log lines (passwords and keys are removed)."),
            s("For a support request, use Maintenance › “Save diagnostic bundle”: it collects settings without secrets, system details and logs into one zip."),
        ],
        trouble: &[
            ("Files aren't renamed, tagged or converted", "Changing files in your libraries is off by default. Turn on Settings › Safety › “Allow ComicsCache to change my files”."),
            ("A library shows no books", "Check the folder under Settings › Libraries, then press “Scan now” and look at the scan job in Jobs."),
        ],
    },
];

pub fn section(id: &str) -> Option<&'static Section> {
    SECTIONS.iter().find(|s| s.id == id)
}

/// Screenshots embedded in the program.
pub fn image(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "client-sabnzbd.png" => include_bytes!("../help/client-sabnzbd.png"),
        "client-nzbget.png" => include_bytes!("../help/client-nzbget.png"),
        "client-qbittorrent.png" => include_bytes!("../help/client-qbittorrent.png"),
        "client-transmission.png" => include_bytes!("../help/client-transmission.png"),
        "client-deluge.png" => include_bytes!("../help/client-deluge.png"),
        "client-rtorrent.png" => include_bytes!("../help/client-rtorrent.png"),
        "client-blackhole.png" => include_bytes!("../help/client-blackhole.png"),
        "indexer.png" => include_bytes!("../help/indexer.png"),
        _ => return None,
    })
}

/// The guide as JSON for the web app.
pub fn to_json() -> serde_json::Value {
    serde_json::Value::Array(
        SECTIONS
            .iter()
            .map(|s| {
                serde_json::json!({
                    "id": s.id, "title": s.title, "group": s.group, "summary": s.summary,
                    "steps": s.steps.iter().map(|st| serde_json::json!({"text": st.text, "image": st.image.map(|i| format!("/help/img/{i}"))})).collect::<Vec<_>>(),
                    "trouble": s.trouble.iter().map(|(p, f)| serde_json::json!({"problem": p, "fix": f})).collect::<Vec<_>>(),
                })
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_client_kind_has_a_guide_and_every_picture_exists() {
        for (kind, _, _) in crate::downloader::clients::KINDS {
            assert!(super::section(kind).is_some(), "no help section for {kind}");
        }
        assert!(super::section("builtin-torrent").is_some());
        for s in super::SECTIONS {
            for st in s.steps {
                if let Some(img) = st.image {
                    assert!(super::image(img).is_some(), "missing picture {img}");
                }
            }
        }
    }
}
