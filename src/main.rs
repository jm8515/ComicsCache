#![recursion_limit = "512"]
// Several helpers exist for the REST API and future screens before every caller does.
#![allow(dead_code)]
#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]
//! ComicsCache: comic/manga/eBook library server + reader + automated downloader in one program.

mod annotations;
mod auth;
mod autostart;
mod barcode;
mod covers;
mod ctx;
mod db;
mod design;
mod downloader;
mod formats;
mod groups;
mod help;
mod home;
mod http;
mod i18n;
mod imaging;
mod instance;
mod jobs;
mod legacy;
mod logging;
mod maker;
mod maintenance;
mod metadata;
mod models;
mod naming;
mod notify;
mod repo;
mod sample;
mod scanner;
mod secrets;
mod server;
mod settings;
mod sql;
mod storage;
mod tasks;
#[cfg(feature = "desktop")]
mod ui;

use std::path::PathBuf;

struct Args {
    screenshot: Option<PathBuf>,
    server_only: bool,
    data_dir: Option<PathBuf>,
    port: Option<u16>,
    no_sample: bool,
    page: Option<String>,
    /// Start hidden in the notification area (the sign-in entry passes this).
    tray: bool,
    /// Ask a running copy to quit, then exit (the installer uses this before upgrading).
    quit: bool,
}

fn parse_args() -> Args {
    let mut a = Args { screenshot: None, server_only: false, data_dir: None, port: None, no_sample: false, page: None, tray: false, quit: false };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--screenshot" => a.screenshot = it.next().map(PathBuf::from),
            "--server-only" | "--headless" => a.server_only = true,
            "--data-dir" => a.data_dir = it.next().map(PathBuf::from),
            "--port" => a.port = it.next().and_then(|p| p.parse().ok()),
            "--no-sample" => a.no_sample = true,
            "--page" => a.page = it.next(),
            "--tray" => a.tray = true,
            "--quit" => a.quit = true,
            "--openapi" => {
                let p = it.next().unwrap_or_else(|| "openapi.json".into());
                std::fs::write(&p, serde_json::to_string_pretty(&server::openapi::spec()).unwrap()).expect("write the OpenAPI file");
                println!("Wrote {p}");
                std::process::exit(0);
            }
            "--help" | "-h" => {
                println!(
                    "ComicsCache {}\n\nUsage: comicscache [options]\n  --server-only        run without a window (Docker, NAS, Raspberry Pi)\n  --data-dir <folder>  where the database, thumbnails and logs live\n  --port <n>           network server port (default 8585)\n  --no-sample          don't create the sample library on first start\n  --tray               start hidden in the notification area (Windows; used at sign-in)\n  --quit               ask a running ComicsCache to quit, then exit\n  --screenshot <png>   draw ~120 frames, save a picture of the window, exit
  --openapi <file>     write the REST API description (OpenAPI 3) and exit
  --page <name>        start on a page: home, browse, series:<id>, book:<id>, read:<id>,
                       collections, readlists, downloader, jobs, settings, settings:interface, maintenance,\n                       user-form:<id>, group-form:<id>\n\nEnvironment: COMICSCACHE_DATA (data folder), COMICSCACHE_ADMIN_PASSWORD (first admin password),\n             COMICSCACHE_DATABASE_URL (use PostgreSQL, such as postgres://user:password@host/comicscache);\n             the older COMICCOLLECT_* names still work",
                    env!("CARGO_PKG_VERSION")
                );
                std::process::exit(0);
            }
            _ => eprintln!("Ignoring unknown option {arg}"),
        }
    }
    a
}

fn data_dir(a: &Args) -> PathBuf {
    a.data_dir.clone().or_else(|| legacy::env_var_os("DATA").map(PathBuf::from)).unwrap_or_else(default_data_dir)
}

/// The data folder used when neither `--data-dir` nor COMICSCACHE_DATA says otherwise.
pub fn default_data_dir() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("ComicsCache")
}

/// Adds, updates or removes the "start when I sign in" entry to match the settings.
pub fn sync_autostart(core: &ctx::CoreRef) -> Result<(), String> {
    let st = core.settings();
    let custom_dir = (core.data_dir != default_data_dir()).then_some(core.data_dir.as_path());
    autostart::apply(st.start_at_login, st.start_in_tray, custom_dir)
}

/// Creates the generated sample library and registers it.
pub fn create_sample_library(core: &ctx::CoreRef) -> Result<String, String> {
    let root = sample::create(&core.data_dir)?;
    let mut s = models::LibrarySettings::default();
    s.read_isbn_barcodes = true;
    let id = repo::create_library(&core.db, "Sample Library", &root.to_string_lossy(), &s)?;
    tasks::scan_library(core, id);
    Ok("Created a sample library; scanning it now".into())
}

/// First start: an admin account, and (for desktop use) a small sample library with a little reading history.
fn first_run(core: &ctx::CoreRef, args: &Args) {
    if auth::user_count(&core.db) == 0 {
        let pw = legacy::env_var("ADMIN_PASSWORD").filter(|p| p.len() >= 6).unwrap_or_else(|| {
            use rand::RngExt;
            rand::rng().sample_iter(&rand::distr::Alphanumeric).take(12).map(char::from).collect()
        });
        match auth::create_user(&core.db, "admin", &pw, true) {
            Ok(_) => {
                log::info!(target: "comicscache", "Created the admin account");
                // Shown once in the window (and printed for headless installs) so other devices can sign in.
                let _ = core.db.set_setting("first_run_password", &secrets::encrypt(&pw));
                if args.server_only || !cfg!(feature = "desktop") {
                    println!("ComicsCache admin account: username \"admin\", password \"{pw}\" (change it after signing in)");
                }
            }
            Err(e) => log::warn!(target: "comicscache", "Couldn't create the admin account: {e}"),
        }
    }
    if repo::libraries(&core.db).is_empty() && core.db.setting("sample_created").is_none() && !args.no_sample && !args.server_only {
        let _ = core.db.set_setting("sample_created", "1");
        match sample::create(&core.data_dir) {
            Ok(root) => {
                let mut s = models::LibrarySettings::default();
                s.read_isbn_barcodes = true;
                if let Ok(id) = repo::create_library(&core.db, "Sample Library", &root.to_string_lossy(), &s) {
                    match scanner::scan_library(core, &jobs::JobCtx::detached(), id, None) {
                        Ok(r) => log::info!(target: "comicscache", "Sample library: {}", r.summary()),
                        Err(e) => log::warn!(target: "comicscache", "Sample library scan failed: {e}"),
                    }
                    seed_sample_progress(core);
                }
            }
            Err(e) => log::warn!(target: "comicscache", "Couldn't create the sample library: {e}"),
        }
    }
}

/// Docker-friendly set-up from the environment on first start:
/// COMICSCACHE_LIBRARIES="Comics=/comics;Manga=/manga", COMICSCACHE_COMICVINE_KEY=...
fn env_setup(core: &ctx::CoreRef) {
    if repo::libraries(&core.db).is_empty() {
        if let Some(spec) = legacy::env_var("LIBRARIES") {
            for part in spec.split(';').filter(|p| !p.trim().is_empty()) {
                let (name, path) = part.split_once('=').unwrap_or((part, part));
                match repo::create_library(&core.db, name.trim(), path.trim(), &models::LibrarySettings::default()) {
                    Ok(id) => {
                        tasks::scan_library(core, id);
                    }
                    Err(e) => log::warn!(target: "comicscache", "COMICSCACHE_LIBRARIES: {e}"),
                }
            }
        }
    }
    if let Some(key) = legacy::env_var("COMICVINE_KEY") {
        let mut st = core.settings();
        if st.comicvine_api_key.is_empty() && !key.trim().is_empty() {
            st.comicvine_api_key = key.trim().to_string();
            let _ = core.save_settings(st);
        }
    }
}

/// Gives the sample library a little reading history so the home shelves have something to show.
fn seed_sample_progress(core: &ctx::CoreRef) {
    let Some(admin) = auth::list_users(&core.db).into_iter().find(|u| u.is_admin) else { return };
    let access = auth::Access::for_user(&admin);
    let (series, _) = repo::list_series(&core.db, &access, &Default::default(), 0, 50).unwrap_or_default();
    for (name, done, page) in [("Starlight Rangers", 2usize, 4i64), ("Moonlit Garden", 1, 0), ("Iron Harbor", 0, 6)] {
        let Some(s) = series.iter().find(|s| s.series.name == name) else { continue };
        let books = repo::books_in_series(&core.db, s.series.id).unwrap_or_default();
        for (i, b) in books.iter().enumerate() {
            if i < done {
                let _ = repo::set_progress(&core.db, admin.id, b.id, b.page_count - 1, true, "", "sample");
            } else if i == done && page > 0 {
                let _ = repo::set_progress(&core.db, admin.id, b.id, page, false, "", "sample");
            }
        }
    }
}

/// Opens the database, or explains why it can't and stops.
fn open_database(dir: &std::path::Path, args: &Args) -> db::Db {
    let windowed = cfg!(feature = "desktop") && !args.server_only;
    // A container often starts before its database does; someone looking at a screen shouldn't wait as long.
    let patience = std::time::Duration::from_secs(if windowed { 5 } else { 60 });
    // Tool runs may work beside a running copy, as they always could.
    let exclusive = args.screenshot.is_none() && args.page.is_none();
    loop {
        let e = match storage::open(dir, patience, exclusive) {
            Ok((db, messages)) => {
                for m in messages {
                    log::info!(target: "comicscache", "{m}");
                }
                return db;
            }
            Err(e) => e,
        };
        log::error!(target: "comicscache", "Can't open the database: {e}");
        eprintln!("Can't open the database: {e}");
        #[cfg(feature = "desktop")]
        if windowed && exclusive && ask_to_leave_server(dir, &e) {
            continue;
        }
        std::process::exit(1);
    }
}

/// The program can't start without its database, so say so in a message box. When a PostgreSQL server was
/// chosen in the program, offer the way out that doesn't need the server.
#[cfg(feature = "desktop")]
fn ask_to_leave_server(dir: &std::path::Path, error: &str) -> bool {
    use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};
    let box_ = MessageDialog::new().set_level(MessageLevel::Error).set_title("ComicsCache");
    if !storage::can_forget_server(dir) {
        box_.set_description(format!("ComicsCache can't open its database.\n\n{error}")).show();
        return false;
    }
    let ask = format!(
        "ComicsCache can't open its PostgreSQL database.\n\n{error}\n\nUse the SQLite database on this computer instead? It holds your library as it was before you switched. Nothing on the server changes.\n\nChoose No to close ComicsCache and try again later."
    );
    box_.set_description(ask).set_buttons(MessageButtons::YesNo).show() == MessageDialogResult::Yes && storage::forget_server(dir)
}

fn main() {
    let args = parse_args();
    let dir = data_dir(&args);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        eprintln!("Can't create the data folder {}: {e}", dir.display());
        std::process::exit(1);
    }
    if args.quit {
        instance::quit_running(&dir, std::time::Duration::from_secs(20));
        std::process::exit(0);
    }
    // One window per data folder: a second start brings the first copy's (maybe hidden) window back.
    // Screenshots and `--page` runs are tools and checks, so they always run on their own.
    if cfg!(feature = "desktop") && !args.server_only && args.screenshot.is_none() && args.page.is_none() && !instance::claim(&dir) {
        println!("ComicsCache is already running; showing its window");
        std::process::exit(0);
    }
    logging::init(&dir.join("logs"));
    log::info!(target: "comicscache", "ComicsCache {} starting; data folder {}", env!("CARGO_PKG_VERSION"), dir.display());
    if let Some(msg) = legacy::migrate_data_dir(&dir) {
        log::info!(target: "comicscache", "{msg}");
    }
    if let Err(e) = secrets::init(&dir) {
        log::warn!(target: "comicscache", "Couldn't prepare the secrets key: {e}");
    }
    let db = open_database(&dir, &args);
    let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).clamp(2, 4);
    let core = ctx::Core::new(db, dir.clone(), workers);
    if let Some(p) = args.port {
        let mut st = core.settings();
        st.server_port = p;
        let _ = core.save_settings(st);
    }
    i18n::set_language(&dir, &core.settings().language);
    first_run(&core, &args);
    env_setup(&core);
    let status = server::start(core.clone());
    *core.server_status.lock().unwrap() = status.clone();
    tasks::start_scheduler(core.clone());

    if args.server_only {
        log::info!(target: "comicscache", "Running without a window. {status}");
        println!("{status}");
        loop {
            std::thread::sleep(std::time::Duration::from_secs(3600));
        }
    }

    #[cfg(feature = "desktop")]
    run_window(core, &args, status);
}

#[cfg(feature = "desktop")]
fn run_window(core: ctx::CoreRef, args: &Args, status: String) {
    let shot = args.screenshot.clone();
    let start_page = args.page.clone();
    ui::window_frame::set_custom(!core.settings().system_title_bar);
    let options = eframe::NativeOptions {
        // ComicsCache draws its own title bar (window buttons in the top bar) unless the setting asks for the system's.
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1360.0, 860.0])
            .with_min_inner_size([900.0, 600.0])
            .with_title("ComicsCache")
            .with_decorations(ui::window_frame::decorations()),
        persist_window: shot.is_none(),
        ..Default::default()
    };
    // Keep the sign-in entry pointing at this program (it may have moved), except in tool runs.
    if shot.is_none() && start_page.is_none() {
        autostart::manage_entry();
        if let Err(e) = sync_autostart(&core) {
            log::warn!(target: "comicscache", "{e}");
        }
    }
    let start_hidden = args.tray && shot.is_none();
    let c2 = core.clone();
    let result = eframe::run_native("ComicsCache", options, Box::new(move |cc| {
        let mut app = ui::App::new(cc, c2, shot, status, start_hidden);
        if let Some(p) = start_page {
            app.start_on(&cc.egui_ctx, &p);
        }
        Ok(Box::new(app))
    }));
    core.jobs.shutdown();
    downloader::torrent::shutdown();
    if let Err(e) = result {
        eprintln!("The window couldn't start: {e}");
        std::process::exit(1);
    }
}
