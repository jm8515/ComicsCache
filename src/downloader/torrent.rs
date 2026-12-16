//! The built-in torrent client: rqbit's engine (librqbit, Apache-2.0) running inside ComicsCache.
//!
//! It downloads magnet links and .torrent files into the torrent folder (Settings › Downloader), and the
//! downloader's regular check hands finished downloads to post-processing, which files them into the
//! library. Finished torrents keep seeding while ComicsCache is open, from their own copy in the torrent
//! folder, until they have uploaded the share set in Settings; then they are removed together with that
//! copy (the library keeps its own).
//!
//! librqbit is async (tokio); everything here is plain blocking code that runs the engine on its own
//! small runtime, so the rest of the program stays as it is.

use crate::ctx::Core;
use crate::db::now;
use crate::jobs::JobCtx;
use librqbit::api::TorrentIdOrHash;
use librqbit::dht::DhtPersistenceConfig;
use librqbit::limits::LimitsConfig;
use librqbit::{
    AddTorrent, AddTorrentOptions, DhtSessionConfig, ListenerOptions, ManagedTorrent, Session,
    SessionOptions, SessionPersistenceConfig, TorrentStatsState,
};
use rusqlite::params;
use serde::Serialize;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

type ManagedTorrentHandle = Arc<ManagedTorrent>;

/// Downloads handled by the built-in client keep `rqbit:<info hash>` as their client reference.
pub const REF_PREFIX: &str = "rqbit:";

/// What to download: a magnet link or a web address of a .torrent file, or the file itself.
pub enum Source {
    Link(String),
    File(Vec<u8>),
}

/// One torrent as the window, the web page and the API show it.
#[derive(Clone, Debug, Default, Serialize, PartialEq)]
pub struct TorrentInfo {
    pub hash: String,
    pub name: String,
    /// initializing, live, paused or error
    pub state: String,
    /// 0.0 to 1.0
    pub progress: f32,
    pub total_bytes: u64,
    pub done_bytes: u64,
    pub uploaded_bytes: u64,
    pub down_bytes_per_sec: u64,
    pub up_bytes_per_sec: u64,
    pub peers: u32,
    pub finished: bool,
    pub error: String,
    /// Seconds left, when the engine can tell.
    pub eta_seconds: Option<u64>,
}

pub struct Engine {
    rt: tokio::runtime::Runtime,
    session: Arc<Session>,
    pub dir: PathBuf,
    /// The port other peers can reach this engine on.
    pub port: Option<u16>,
}

static ENGINE: Mutex<Option<Arc<Engine>>> = Mutex::new(None);

/// How long a magnet link may take to deliver the torrent's details.
const ADD_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10 * 60);

/// Where torrents download to: the setting, or `torrents` in the data folder.
pub fn download_dir(core: &Core) -> PathBuf {
    let s = core.settings().torrent_download_dir;
    if s.trim().is_empty() {
        core.data_dir.join("torrents")
    } else {
        PathBuf::from(s.trim())
    }
}

pub fn reference(hash: &str) -> String {
    format!("{REF_PREFIX}{hash}")
}

pub fn hash_of(reference: &str) -> Option<&str> {
    reference.strip_prefix(REF_PREFIX)
}

/// The engine, if it is running.
pub fn running() -> Option<Arc<Engine>> {
    ENGINE.lock().unwrap().clone()
}

/// The engine, started on first use.
pub fn engine(core: &Core) -> Result<Arc<Engine>, String> {
    let mut slot = ENGINE.lock().unwrap();
    if let Some(e) = slot.as_ref() {
        return Ok(e.clone());
    }
    if !core.settings().torrent_enabled {
        return Err("The built-in torrent client is switched off (Settings › Downloader)".into());
    }
    let e = Arc::new(Engine::start(core, true)?);
    *slot = Some(e.clone());
    Ok(e)
}

/// Stops the engine (when the window closes). Torrents pick up where they left off next time.
pub fn shutdown() {
    let e = ENGINE.lock().unwrap().take();
    if let Some(e) = e {
        let s = e.session.clone();
        e.rt.block_on(async move { s.stop().await });
        log::info!(target: "comicscache::torrent", "The built-in torrent client stopped");
    }
}

/// Starts the engine at launch when there are torrents to resume.
pub fn resume_if_needed(core: &Core) {
    // A torrent added just before ComicsCache closed may never have received its details.
    let _ = core.db.with(|c| {
        c.execute(
            "UPDATE downloads SET status='Failed', message='ComicsCache closed before the torrent''s details arrived; add it again', updated_at=?2 WHERE client_ref='' AND indexer=?1 AND status='Snatched'",
            params![MANUAL, now()],
        )
    });
    if !core.settings().torrent_enabled {
        return;
    }
    let pending: i64 = core
        .db
        .with(|c| c.query_row("SELECT COUNT(*) FROM downloads WHERE client_ref LIKE 'rqbit:%' AND status IN ('Snatched','Downloading','Seeding')", [], |r| r.get(0)))
        .unwrap_or(0);
    if pending > 0 {
        if let Err(e) = engine(core) {
            log::warn!(target: "comicscache::torrent", "Couldn't start the built-in torrent client: {e}");
        }
    }
}

impl Engine {
    /// `network`: false gives a quiet engine with no DHT, trackers or listening port (tests).
    fn start(core: &Core, network: bool) -> Result<Engine, String> {
        let st = core.settings();
        let dir = download_dir(core);
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("Can't create the torrent folder {}: {e}", dir.display()))?;
        let state = core.data_dir.join("torrent-state");
        std::fs::create_dir_all(&state).map_err(|e| e.to_string())?;
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("torrent")
            .build()
            .map_err(|e| format!("Couldn't start the torrent engine: {e}"))?;
        let limits = LimitsConfig {
            download_bps: NonZeroU32::new(st.torrent_max_down_kbps.saturating_mul(1024)),
            upload_bps: NonZeroU32::new(st.torrent_max_up_kbps.saturating_mul(1024)),
        };
        // `ipv4`: some computers and containers have IPv6 switched off, and the engine won't start
        // there unless it is told to stay on IPv4.
        let options = |port: Option<u16>, ipv4: bool| SessionOptions {
            fastresume: true,
            persistence: Some(SessionPersistenceConfig::Json {
                folder: Some(state.join("session")),
            }),
            dht: if network {
                Some(DhtSessionConfig {
                    bootstrap_addrs: None,
                    port: None,
                    persistence: Some(DhtPersistenceConfig {
                        dump_interval: None,
                        config_filename: Some(state.join("dht.json")),
                    }),
                })
            } else {
                None
            },
            disable_trackers: !network,
            disable_local_service_discovery: !network,
            ipv4_only: ipv4,
            listen: port.map(|p| ListenerOptions {
                listen_addr: if ipv4 {
                    (std::net::Ipv4Addr::UNSPECIFIED, p).into()
                } else {
                    (std::net::Ipv6Addr::UNSPECIFIED, p).into()
                },
                enable_upnp_port_forwarding: st.torrent_upnp,
                ..Default::default()
            }),
            ratelimits: limits,
            ..Default::default()
        };
        let first = if network { Some(st.torrent_port) } else { None };
        // The usual setup first; then IPv4 only; then (usually the port is taken by another program)
        // any free port, which still works for downloading.
        let mut attempts = vec![(first, false), (first, true)];
        if network {
            attempts.push((Some(0), true));
        }
        let mut last_err = String::new();
        let mut started = None;
        for (port, ipv4) in attempts {
            match rt.block_on(Session::new_with_opts(dir.clone(), options(port, ipv4))) {
                Ok(s) => {
                    started = Some(s);
                    break;
                }
                Err(e) => {
                    log::warn!(target: "comicscache::torrent", "The torrent engine didn't start{}{}: {e:#}", port.map(|p| format!(" on port {p}")).unwrap_or_default(), if ipv4 { " (IPv4 only)" } else { "" });
                    last_err = format!("{e:#}");
                }
            }
        }
        let session = started.ok_or_else(|| {
            if last_err.contains("os error 97") || last_err.contains("Address family not supported") {
                // rqbit's tracker client always opens an IPv6 socket.
                "Couldn't start the torrent engine: IPv6 is switched off on this computer, and the built-in torrent client needs it".to_string()
            } else {
                format!("Couldn't start the torrent engine: {last_err}")
            }
        })?;
        let port = session.announce_port();
        log::info!(target: "comicscache::torrent", "The built-in torrent client is running; downloads go to {}{}", dir.display(), port.map(|p| format!(", port {p}")).unwrap_or_default());
        Ok(Engine {
            rt,
            session,
            dir,
            port,
        })
    }

    fn handle(&self, hash: &str) -> Option<ManagedTorrentHandle> {
        let id = TorrentIdOrHash::parse(hash).ok()?;
        self.session.get(id)
    }

    /// Adds a torrent and returns its info hash and name.
    /// Adds a torrent and returns its info hash and name. A magnet link first has to find peers that
    /// send the torrent's details, which can take a while: this gives up after `ADD_TIMEOUT`, or as soon
    /// as `cancelled` says so.
    pub fn add(
        &self,
        src: Source,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<(String, String), String> {
        let add = match src {
            Source::Link(l) => AddTorrent::from_url(l),
            Source::File(b) => AddTorrent::from_bytes(b),
        };
        // `overwrite` lets a download resume from what is already in the torrent folder.
        let opts = AddTorrentOptions {
            overwrite: true,
            ..Default::default()
        };
        let session = self.session.clone();
        let r = self.rt.block_on(async move {
            let adding = session.add_torrent(add, Some(opts));
            tokio::pin!(adding);
            let deadline = tokio::time::Instant::now() + ADD_TIMEOUT;
            loop {
                tokio::select! {
                    r = &mut adding => return r.map_err(|e| format!("The torrent couldn't be added: {e:#}")),
                    _ = tokio::time::sleep(std::time::Duration::from_millis(500)) => {
                        if cancelled() {
                            return Err("Cancelled".to_string());
                        }
                        if tokio::time::Instant::now() >= deadline {
                            return Err("No one sent the torrent's details in time (the magnet link may have no seeders)".to_string());
                        }
                    }
                }
            }
        })?;
        let h = r.into_handle().ok_or("The torrent couldn't be added")?;
        Ok((h.info_hash().as_string(), h.name().unwrap_or_default()))
    }

    pub fn info(&self, hash: &str) -> Option<TorrentInfo> {
        self.handle(hash).map(|h| info_of(&h))
    }

    pub fn list(&self) -> Vec<TorrentInfo> {
        self.session
            .with_torrents(|it| it.map(|(_, h)| info_of(h)).collect())
    }

    /// The files the torrent wrote, with their full paths.
    pub fn files(&self, hash: &str) -> Vec<PathBuf> {
        let Some(h) = self.handle(hash) else {
            return vec![];
        };
        let base = h.output_folder().to_path_buf();
        h.with_metadata(|m| {
            m.file_infos
                .iter()
                .filter(|f| !f.attrs.padding)
                .map(|f| base.join(&f.relative_filename))
                .collect()
        })
        .unwrap_or_default()
    }

    pub fn pause(&self, hash: &str) -> Result<(), String> {
        let h = self
            .handle(hash)
            .ok_or("That torrent isn't in the built-in client")?;
        let s = self.session.clone();
        self.rt
            .block_on(async move { s.pause(&h).await })
            .map_err(|e| format!("{e:#}"))
    }

    pub fn resume(&self, hash: &str) -> Result<(), String> {
        let h = self
            .handle(hash)
            .ok_or("That torrent isn't in the built-in client")?;
        let s = self.session.clone();
        self.rt
            .block_on(async move { s.unpause(&h).await })
            .map_err(|e| format!("{e:#}"))
    }

    /// Removes a torrent; `delete_files` also deletes what it downloaded into the torrent folder.
    pub fn remove(&self, hash: &str, delete_files: bool) -> Result<(), String> {
        let id = TorrentIdOrHash::parse(hash).map_err(|e| e.to_string())?;
        if self.session.get(id).is_none() {
            return Ok(());
        }
        let s = self.session.clone();
        self.rt
            .block_on(async move { s.delete(id, delete_files).await })
            .map_err(|e| format!("{e:#}"))
    }
}

fn info_of(h: &ManagedTorrentHandle) -> TorrentInfo {
    let s = h.stats();
    let state = match s.state {
        TorrentStatsState::Initializing { .. } => "initializing",
        TorrentStatsState::Live => "live",
        TorrentStatsState::Paused => "paused",
        TorrentStatsState::Error => "error",
    };
    let mibps = |m: f64| (m * 1024.0 * 1024.0).max(0.0) as u64;
    let live = s.live.as_ref();
    TorrentInfo {
        hash: h.info_hash().as_string(),
        name: h
            .name()
            .unwrap_or_else(|| "Fetching the torrent's details…".into()),
        state: state.into(),
        progress: if s.total_bytes > 0 {
            (s.progress_bytes as f64 / s.total_bytes as f64).clamp(0.0, 1.0) as f32
        } else {
            0.0
        },
        total_bytes: s.total_bytes,
        done_bytes: s.progress_bytes,
        uploaded_bytes: s.uploaded_bytes,
        down_bytes_per_sec: live.map(|l| mibps(l.download_speed.mbps)).unwrap_or(0),
        up_bytes_per_sec: live.map(|l| mibps(l.upload_speed.mbps)).unwrap_or(0),
        peers: live.map(|l| l.snapshot.peer_stats.live).unwrap_or(0),
        finished: s.finished,
        error: s.error.unwrap_or_default(),
        eta_seconds: live
            .map(|l| mibps(l.download_speed.mbps))
            .filter(|b| *b > 0)
            .map(|b| s.total_bytes.saturating_sub(s.progress_bytes) / b),
    }
}

/// Live details of a download handled by the built-in client (None for other downloads, or when the
/// engine isn't running).
pub fn info_for_reference(reference: &str) -> Option<TorrentInfo> {
    running()?.info(hash_of(reference)?)
}

/// Checks a torrent someone gave the app by hand (a magnet link, the web address of a .torrent file, or
/// the file itself) and records it as a download, so it shows in the queue at once. The torrent itself
/// is added by [`finish_manual`], in a job, because a magnet link can take a while.
pub fn start_manual(core: &Core, src: &Source, label: &str) -> Result<i64, String> {
    if !core.settings().torrent_enabled {
        return Err("The built-in torrent client is switched off (Settings › Downloader)".into());
    }
    let url = match src {
        Source::Link(l) => {
            let l = l.trim();
            if !(l.starts_with("magnet:") || l.starts_with("http://") || l.starts_with("https://"))
            {
                return Err(
                    "Paste a magnet link (magnet:?xt=…) or the web address of a .torrent file"
                        .into(),
                );
            }
            crate::logging::redact(l)
        }
        Source::File(b) => {
            if !b.starts_with(b"d") || !b.windows(6).any(|w| w == b"4:info") {
                return Err("That file isn't a .torrent file".into());
            }
            format!(
                "torrent file: {}",
                if label.is_empty() { "uploaded" } else { label }
            )
        }
    };
    let title = if !label.trim().is_empty() {
        label.trim().to_string()
    } else {
        "New torrent".to_string()
    };
    let id = core
        .db
        .with(|c| {
            c.execute(
                "INSERT INTO downloads(issue_id,series_id,title,indexer,kind,url,status,size,client_ref,message,created_at,updated_at) VALUES(NULL,NULL,?1,?2,'torrent',?3,'Snatched',0,'',?4,?5,?5)",
                params![title, MANUAL, url, "Fetching the torrent's details", now()],
            )?;
            Ok(c.last_insert_rowid())
        })
        .map_err(|e| e.to_string())?;
    crate::db::bump_version();
    Ok(id)
}

/// Who added a download by hand, as the queue shows it.
pub const MANUAL: &str = "Added by hand";

/// Adds a torrent recorded by [`start_manual`] to the engine.
pub fn finish_manual(core: &Core, job: &JobCtx, did: i64, src: Source) -> Result<String, String> {
    job.message("Fetching the torrent's details");
    let result = engine(core).and_then(|e| e.add(src, &|| job.is_cancelled()));
    let (hash, name) = match result {
        Ok(v) => v,
        Err(err) => {
            let _ = core.db.with(|c| {
                c.execute(
                    "UPDATE downloads SET status='Failed', message=?2, updated_at=?3 WHERE id=?1",
                    params![did, err, now()],
                )
            });
            crate::db::bump_version();
            return Err(err);
        }
    };
    // Removed while its details were on their way.
    let still_wanted = core
        .db
        .with(|c| {
            c.query_row("SELECT status FROM downloads WHERE id=?1", [did], |r| {
                r.get::<_, String>(0)
            })
        })
        .map(|s| s == "Snatched")
        .unwrap_or(false);
    if !still_wanted {
        if let Some(e) = running() {
            let _ = e.remove(&hash, true);
        }
        return Ok("Removed before it started".into());
    }
    // The same torrent added twice keeps one row.
    let existing: Option<i64> = core
        .db
        .with(|c| c.query_row("SELECT id FROM downloads WHERE client_ref=?1 AND id<>?2 AND status IN ('Snatched','Downloading','Seeding')", params![reference(&hash), did], |r| r.get(0)))
        .ok();
    if existing.is_some() {
        let _ = core
            .db
            .with(|c| c.execute("DELETE FROM downloads WHERE id=?1", [did]));
        crate::db::bump_version();
        return Ok(format!("{name} is already downloading"));
    }
    let _ = core.db.with(|c| {
        c.execute(
            "UPDATE downloads SET client_ref=?2, status='Downloading', message='', title=CASE WHEN ?3<>'' THEN ?3 ELSE title END, updated_at=?4 WHERE id=?1",
            params![did, reference(&hash), name, now()],
        )
    });
    let msg = format!(
        "Added torrent {}",
        if name.is_empty() { &hash } else { &name }
    );
    crate::repo::add_history(&core.db, "Snatched", None, None, &msg);
    crate::db::bump_version();
    Ok(msg)
}

/// Both steps at once, for the API's callers that want to wait (and tests).
#[cfg(test)]
pub fn add_manual(core: &Core, src: Source, label: &str) -> Result<i64, String> {
    let did = start_manual(core, &src, label)?;
    finish_manual(core, &JobCtx::detached(), did, src)?;
    Ok(did)
}

/// Sends a release found by an indexer to the built-in client. Returns the client reference.
pub fn add_release(core: &Core, link: &str) -> Result<String, String> {
    let (hash, _) = engine(core)?.add(Source::Link(link.to_string()), &|| false)?;
    Ok(reference(&hash))
}

/// Whether the built-in client takes this torrent release, given the other clients set up.
pub fn takes_release(core: &Core, other_torrent_clients: usize) -> bool {
    let st = core.settings();
    st.torrent_enabled && (other_torrent_clients == 0 || st.torrent_builtin_first)
}

/// Called by the downloader's regular check: imports finished torrents, keeps progress up to date, and
/// stops seeding torrents that have uploaded their share. Returns how many downloads were imported.
pub fn check(core: &Core, job: &JobCtx) -> Result<usize, String> {
    let rows: Vec<(i64, String, Option<i64>, String)> = core
        .db
        .with(|c| {
            let mut st = c.prepare("SELECT id, client_ref, issue_id, status FROM downloads WHERE client_ref LIKE 'rqbit:%' AND status IN ('Snatched','Downloading','Seeding')")?;
            let v = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<Result<_, _>>()?;
            Ok(v)
        })
        .map_err(|e| e.to_string())?;
    if rows.is_empty() {
        return Ok(0);
    }
    let e = engine(core)?;
    let ratio = core.settings().torrent_seed_percent;
    let mut imported = 0;
    for (did, reference, issue_id, status) in rows {
        job.check()?;
        let Some(hash) = hash_of(&reference) else {
            continue;
        };
        let Some(t) = e.info(hash) else {
            // Gone from the engine (removed by hand, or its state was lost): it can't finish.
            if status != "Seeding" {
                super::handle_failure(core, did, "The torrent is no longer in the built-in client");
            } else {
                set_status(core, did, "PostProcessed", None);
            }
            continue;
        };
        let size = t.total_bytes as i64;
        if status == "Seeding" {
            if ratio > 0
                && t.total_bytes > 0
                && t.uploaded_bytes * 100 >= t.total_bytes * ratio as u64
            {
                // The library has its own copy; this one was only kept for seeding.
                e.remove(hash, true)?;
                set_status(core, did, "PostProcessed", Some("Finished seeding"));
            }
            continue;
        }
        if !t.error.is_empty() {
            super::handle_failure(core, did, &format!("Torrent error: {}", t.error));
            continue;
        }
        let _ = core.db.with(|c| c.execute("UPDATE downloads SET status='Downloading', size=?2, title=CASE WHEN indexer=?5 AND ?3<>'' THEN ?3 ELSE title END, updated_at=?4 WHERE id=?1", params![did, size, t.name, now(), MANUAL]));
        if !t.finished {
            continue;
        }
        let msg = import(core, job, &e, did, hash, issue_id)?;
        log::info!(target: "comicscache::torrent", "{msg}");
        imported += 1;
    }
    crate::db::bump_version();
    Ok(imported)
}

fn set_status(core: &Core, did: i64, status: &str, message: Option<&str>) {
    let _ = core.db.with(|c| match message {
        Some(m) => c.execute(
            "UPDATE downloads SET status=?2, message=?3, updated_at=?4 WHERE id=?1",
            params![did, status, m, now()],
        ),
        None => c.execute(
            "UPDATE downloads SET status=?2, updated_at=?3 WHERE id=?1",
            params![did, status, now()],
        ),
    });
}

/// Copies a finished torrent's comics and books into a staging folder and post-processes the copies, so
/// the originals can keep seeding. Downloads added by hand that match no watched series still go into
/// the library, in a folder named after the series their file names give.
fn import(
    core: &Core,
    job: &JobCtx,
    e: &Engine,
    did: i64,
    hash: &str,
    issue_id: Option<i64>,
) -> Result<String, String> {
    let files: Vec<PathBuf> = e
        .files(hash)
        .into_iter()
        .filter(|p| is_book(p) && p.is_file())
        .collect();
    if files.is_empty() {
        let msg = "The torrent finished, but it holds no comics or books ComicsCache can read";
        let _ = core.db.with(|c| {
            c.execute(
                "UPDATE downloads SET status='Failed', message=?2, updated_at=?3 WHERE id=?1",
                params![did, msg, now()],
            )
        });
        return Ok(msg.into());
    }
    let staging = e.dir.join(".import").join(did.to_string());
    std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    for (n, f) in files.iter().enumerate() {
        let name = f
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_string();
        // Two files with the same name in different sub-folders both keep their place.
        let dest = if staging.join(&name).exists() {
            staging.join(format!("{n} {name}"))
        } else {
            staging.join(&name)
        };
        std::fs::copy(f, &dest)
            .map_err(|err| format!("Couldn't copy {} for importing: {err}", f.display()))?;
    }
    let _ = core.db.with(|c| {
        c.execute(
            "UPDATE downloads SET status='Completed', path=?2, updated_at=?3 WHERE id=?1",
            params![did, e.dir.to_string_lossy(), now()],
        )
    });
    let hint = if files.len() == 1 { issue_id } else { None };
    let result = super::postprocess::process_path_with(
        core,
        job,
        &staging,
        hint,
        Some(did),
        issue_id.is_none(),
    );
    let _ = std::fs::remove_dir_all(&staging);
    let imported_ok = core
        .db
        .with(|c| {
            c.query_row("SELECT status FROM downloads WHERE id=?1", [did], |r| {
                r.get::<_, String>(0)
            })
        })
        .map(|s| s == "PostProcessed")
        .unwrap_or(false);
    if imported_ok
        && (core.settings().torrent_seed_percent == 0
            || e.info(hash).map(|t| t.total_bytes > 0).unwrap_or(false))
    {
        set_status(core, did, "Seeding", None);
    }
    result
}

fn is_book(p: &Path) -> bool {
    p.extension()
        .and_then(|x| x.to_str())
        .map(|x| crate::formats::Format::from_str(x).is_some())
        .unwrap_or(false)
}

/// Removes a download's torrent from the built-in client (the queue's Remove button).
pub fn remove_download(core: &Core, did: i64, delete_files: bool) -> Result<String, String> {
    let (reference, status): (String, String) = core
        .db
        .with(|c| {
            c.query_row(
                "SELECT client_ref, status FROM downloads WHERE id=?1",
                [did],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
        })
        .map_err(|_| "That download doesn't exist".to_string())?;
    if reference.is_empty() && status == "Snatched" {
        // Still fetching the torrent's details; the job drops it when they arrive.
        set_status(core, did, "Failed", Some("Removed by you"));
        crate::db::bump_version();
        return Ok("Removed by you".into());
    }
    let hash = hash_of(&reference).ok_or("That download isn't in the built-in torrent client")?;
    if let Some(e) = running() {
        e.remove(hash, delete_files)?;
    }
    let (new_status, msg) = match status.as_str() {
        "Seeding" => ("PostProcessed", "Stopped seeding"),
        "Snatched" | "Downloading" => ("Failed", "Removed by you"),
        _ => (status.as_str(), "Removed from the torrent client"),
    };
    set_status(core, did, new_status, Some(msg));
    crate::db::bump_version();
    Ok(msg.to_string())
}

/// Pauses or resumes a download's torrent.
pub fn set_paused(core: &Core, did: i64, paused: bool) -> Result<String, String> {
    let reference: String = core
        .db
        .with(|c| {
            c.query_row("SELECT client_ref FROM downloads WHERE id=?1", [did], |r| {
                r.get(0)
            })
        })
        .map_err(|_| "That download doesn't exist".to_string())?;
    let hash = hash_of(&reference).ok_or("That download isn't in the built-in torrent client")?;
    let e = engine(core)?;
    if paused {
        e.pause(hash)?;
        Ok("Paused".into())
    } else {
        e.resume(hash)?;
        Ok("Resumed".into())
    }
}

/// A short line for the queue: "42% · 1.2 MB/s down · 3 peers".
pub fn summary(t: &TorrentInfo) -> String {
    let mut parts = vec![format!("{:.0}%", t.progress * 100.0)];
    if t.state == "paused" {
        parts.push("paused".into());
    } else if t.state == "initializing" {
        parts.push("checking files".into());
    }
    if t.down_bytes_per_sec > 0 {
        parts.push(format!(
            "{}/s down",
            crate::repo::human_size(t.down_bytes_per_sec as i64)
        ));
    }
    if t.up_bytes_per_sec > 0 {
        parts.push(format!(
            "{}/s up",
            crate::repo::human_size(t.up_bytes_per_sec as i64)
        ));
    }
    if t.peers > 0 {
        parts.push(format!(
            "{} peer{}",
            t.peers,
            if t.peers == 1 { "" } else { "s" }
        ));
    }
    if let Some(s) = t.eta_seconds.filter(|_| !t.finished && t.state == "live") {
        parts.push(if s >= 3600 {
            format!("{}h {}m left", s / 3600, (s % 3600) / 60)
        } else {
            format!("{}m {}s left", s / 60, s % 60)
        });
    }
    if t.finished && t.uploaded_bytes > 0 {
        parts.push(format!(
            "{} uploaded",
            crate::repo::human_size(t.uploaded_bytes as i64)
        ));
    }
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formats;

    fn ipv6_available() -> bool {
        std::net::UdpSocket::bind("[::]:0").is_ok()
    }

    /// A quiet engine (no network) for one test, outside the shared one.
    fn quiet(core: &Core) -> Engine {
        Engine::start(core, false).unwrap()
    }

    #[test]
    fn references() {
        assert_eq!(reference("abc"), "rqbit:abc");
        assert_eq!(hash_of("rqbit:abc"), Some("abc"));
        assert_eq!(hash_of("SABnzbd_nzo_1"), None);
        let t = TorrentInfo {
            progress: 0.42,
            state: "live".into(),
            down_bytes_per_sec: 2048,
            peers: 3,
            ..Default::default()
        };
        assert_eq!(
            summary(&t),
            format!("42% · {}/s down · 3 peers", crate::repo::human_size(2048))
        );
    }

    #[test]
    fn refuses_what_isnt_a_torrent() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::for_test(dir.path());
        assert!(
            add_manual(&core, Source::Link("ftp://example.com/x".into()), "")
                .unwrap_err()
                .contains("magnet")
        );
        assert!(
            add_manual(&core, Source::File(b"<html>".to_vec()), "x.torrent")
                .unwrap_err()
                .contains("isn't a .torrent")
        );
    }

    #[test]
    fn hand_added_torrent_shows_at_once_and_is_cleared_if_never_fetched() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::for_test(dir.path());
        let did = start_manual(
            &core,
            &Source::Link(
                "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567&dn=x".into(),
            ),
            "",
        )
        .unwrap();
        let row: (String, String, String) = core
            .db
            .with(|c| {
                c.query_row(
                    "SELECT status, indexer, client_ref FROM downloads WHERE id=?1",
                    [did],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
            })
            .unwrap();
        assert_eq!(row, ("Snatched".into(), MANUAL.into(), String::new()));
        // Closed before its details arrived: the next start marks it failed instead of leaving it waiting.
        resume_if_needed(&core);
        let status: String = core
            .db
            .with(|c| {
                c.query_row("SELECT status FROM downloads WHERE id=?1", [did], |r| {
                    r.get(0)
                })
            })
            .unwrap();
        assert_eq!(status, "Failed");
        // Switched off: nothing is added.
        let mut st = core.settings();
        st.torrent_enabled = false;
        core.save_settings(st).unwrap();
        assert!(
            start_manual(&core, &Source::Link("magnet:?xt=urn:btih:00".into()), "")
                .unwrap_err()
                .contains("switched off")
        );
    }

    #[test]
    fn built_in_client_takes_torrents_only_when_it_should() {
        let dir = tempfile::tempdir().unwrap();
        let core = Core::for_test(dir.path());
        assert!(takes_release(&core, 0), "no other torrent client");
        assert!(!takes_release(&core, 1), "another client is set up");
        let mut st = core.settings();
        st.torrent_builtin_first = true;
        core.save_settings(st).unwrap();
        assert!(takes_release(&core, 1), "the built-in one comes first");
        let mut st = core.settings();
        st.torrent_enabled = false;
        core.save_settings(st).unwrap();
        assert!(!takes_release(&core, 0), "switched off");
    }

    /// A torrent whose files are already in the torrent folder finishes as soon as it is checked, so the
    /// whole path from "finished" to "in the library" runs without any network.
    #[test]
    fn finished_torrent_is_imported_and_keeps_seeding() {
        if !ipv6_available() {
            eprintln!(
                "Skipped: this machine has no IPv6, which the torrent engine needs (CI runs it)"
            );
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let core = Core::for_test(dir.path());
        let root = dir.path().join("library");
        std::fs::create_dir_all(&root).unwrap();
        let lib = crate::repo::create_library(
            &core.db,
            "Comics",
            root.to_str().unwrap(),
            &Default::default(),
        )
        .unwrap();
        let mut st = core.settings();
        st.destination_library_id = Some(lib);
        st.torrent_download_dir = dir.path().join("torrents").to_string_lossy().to_string();
        core.save_settings(st).unwrap();

        // The torrent's content: one comic in a folder, as release packs usually come.
        let tdir = dir.path().join("torrents").join("Invincible 001 (2003)");
        std::fs::create_dir_all(&tdir).unwrap();
        let png = crate::imaging::encode_png(&crate::imaging::generated_page(40, 60, 0.2, 3, true))
            .unwrap();
        formats::write_cbz(
            &tdir.join("Invincible 001 (2003).cbz"),
            &[("01.png".into(), png)],
            None,
        )
        .unwrap();
        std::fs::write(tdir.join("readme.nfo"), "not a comic").unwrap();

        let e = quiet(&core);
        let bytes = {
            let s = e.session.clone();
            let p = tdir.clone();
            let (made, _) =
                e.rt.block_on(async move {
                    s.create_and_serve_torrent(
                        &p,
                        librqbit::CreateTorrentOptions {
                            name: None,
                            trackers: vec![],
                            piece_length: None,
                        },
                    )
                    .await
                })
                .unwrap();
            let b = made.as_bytes().unwrap().to_vec();
            e.remove(&made.info_hash().as_string(), false).unwrap();
            b
        };
        assert!(
            tdir.join("Invincible 001 (2003).cbz").exists(),
            "removing without deleting keeps the files"
        );
        let (hash, name) = e.add(Source::File(bytes), &|| false).unwrap();
        assert_eq!(name, "Invincible 001 (2003)");
        let did = core
            .db
            .with(|c| {
                c.execute("INSERT INTO downloads(title,indexer,kind,url,status,size,client_ref,created_at,updated_at) VALUES('Invincible','Added by hand','torrent','x','Downloading',0,?1,?2,?2)", params![reference(&hash), now()])?;
                Ok(c.last_insert_rowid())
            })
            .unwrap();
        // Wait for the file check.
        let mut finished = false;
        for _ in 0..100 {
            if e.info(&hash).map(|t| t.finished).unwrap_or(false) {
                finished = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert!(finished, "{:?}", e.info(&hash));
        assert_eq!(e.files(&hash).len(), 2);

        let msg = import(&core, &JobCtx::detached(), &e, did, &hash, None).unwrap();
        assert!(msg.starts_with("Post-processed 1"), "{msg}");
        // No series is watched, so it lands in a folder named after the file's series.
        let filed = walkdir::WalkDir::new(&root)
            .into_iter()
            .filter_map(|x| x.ok())
            .filter(|x| x.path().extension().map(|e| e == "cbz").unwrap_or(false))
            .count();
        assert_eq!(filed, 1, "the comic is in the library");
        assert!(root.join("Invincible").is_dir() || root.join("Invincible (2003)").is_dir());
        let books: i64 = core
            .db
            .with(|c| c.query_row("SELECT COUNT(*) FROM books", [], |r| r.get(0)))
            .unwrap();
        assert_eq!(books, 1, "and scanned");
        let status: String = core
            .db
            .with(|c| {
                c.query_row("SELECT status FROM downloads WHERE id=?1", [did], |r| {
                    r.get(0)
                })
            })
            .unwrap();
        assert_eq!(status, "Seeding");
        assert!(
            tdir.join("Invincible 001 (2003).cbz").exists(),
            "the torrent's own copy stays to seed"
        );
        assert!(
            !e.dir.join(".import").join(did.to_string()).exists(),
            "no staging left behind"
        );

        e.remove(&hash, true).unwrap();
        assert!(
            !tdir.join("Invincible 001 (2003).cbz").exists(),
            "removing with files deletes the seeding copy"
        );
    }
}
