//! One window per data folder. The first copy listens on a local-only port (written to `instance.port` in the
//! data folder). A second copy started on the same folder asks the first to show its window, or with
//! `--quit` to quit, and then exits. This matters once the window can hide in the tray: starting
//! ComicsCache again from the Start menu brings the hidden window back instead of running a second server.

use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

const PORT_FILE: &str = "instance.port";
/// The first copy's answer, so a stray program on the saved port isn't mistaken for ComicsCache.
const HELLO: &str = "comicscache";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Show,
    Quit,
}

impl Request {
    fn word(self) -> &'static str {
        match self {
            Request::Show => "show",
            Request::Quit => "quit",
        }
    }
}

type Handler = Box<dyn Fn(Request) + Send + Sync>;
static HANDLER: Mutex<Option<Handler>> = Mutex::new(None);

/// What the first copy does when another copy asks. Set once the window exists.
pub fn on_request(f: impl Fn(Request) + Send + Sync + 'static) {
    *HANDLER.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(f));
}

/// Sends a request to a copy already running on this data folder. True if one answered.
pub fn send(data_dir: &Path, req: Request) -> bool {
    let Some(port) = std::fs::read_to_string(data_dir.join(PORT_FILE))
        .ok()
        .and_then(|s| s.trim().parse::<u16>().ok())
    else {
        return false;
    };
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_millis(500)) else {
        return false;
    };
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    if writeln!(s, "{}", req.word()).is_err() {
        return false;
    }
    let mut line = String::new();
    BufReader::new(s).read_line(&mut line).is_ok() && line.trim() == HELLO
}

/// Whether a copy is still answering on this data folder.
fn running(data_dir: &Path) -> bool {
    let Some(port) = std::fs::read_to_string(data_dir.join(PORT_FILE))
        .ok()
        .and_then(|s| s.trim().parse::<u16>().ok())
    else {
        return false;
    };
    TcpStream::connect_timeout(
        &SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
        Duration::from_millis(300),
    )
    .is_ok()
}

/// `--quit`: asks a running copy to quit and waits (up to `wait`) for it to finish. True if one was running.
pub fn quit_running(data_dir: &Path, wait: Duration) -> bool {
    if !send(data_dir, Request::Quit) {
        return false;
    }
    let start = Instant::now();
    while running(data_dir) && start.elapsed() < wait {
        std::thread::sleep(Duration::from_millis(200));
    }
    true
}

/// Becomes the copy that answers for this data folder. Returns false if another copy already does (it has
/// been asked to show its window).
pub fn claim(data_dir: &Path) -> bool {
    if send(data_dir, Request::Show) {
        return false;
    }
    match TcpListener::bind((Ipv4Addr::LOCALHOST, 0)) {
        Ok(listener) => {
            if let Ok(addr) = listener.local_addr() {
                let _ = std::fs::write(data_dir.join(PORT_FILE), addr.port().to_string());
            }
            std::thread::Builder::new()
                .name("instance".into())
                .spawn(move || {
                    for conn in listener.incoming().flatten() {
                        serve(conn);
                    }
                })
                .ok();
        }
        // Without the port a second copy just starts as before; nothing else depends on it.
        Err(e) => log::warn!(target: "comicscache", "Couldn't listen for other copies: {e}"),
    }
    true
}

fn serve(mut conn: TcpStream) {
    let _ = conn.set_read_timeout(Some(Duration::from_secs(2)));
    let mut line = String::new();
    if BufReader::new(&conn).read_line(&mut line).is_err() {
        return;
    }
    let req = match line.trim() {
        "show" => Request::Show,
        "quit" => Request::Quit,
        _ => return,
    };
    let _ = writeln!(conn, "{HELLO}");
    let _ = conn.flush();
    drop(conn);
    if let Some(h) = HANDLER.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        h(req);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    #[test]
    fn a_second_copy_asks_the_first_to_show_itself() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!send(dir.path(), Request::Show), "nothing is running yet");
        assert!(claim(dir.path()), "the first copy claims the folder");
        let shows = Arc::new(AtomicUsize::new(0));
        let s2 = shows.clone();
        on_request(move |r| {
            if r == Request::Show {
                s2.fetch_add(1, Ordering::SeqCst);
            }
        });
        assert!(!claim(dir.path()), "a second copy finds the first");
        let start = Instant::now();
        while shows.load(Ordering::SeqCst) == 0 && start.elapsed() < Duration::from_secs(3) {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(
            shows.load(Ordering::SeqCst),
            1,
            "the first copy was asked to show its window"
        );
    }

    #[test]
    fn a_stale_port_file_is_ignored() {
        let dir = tempfile::tempdir().unwrap();
        // A port nobody listens on (bind and release one).
        let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        std::fs::write(dir.path().join(PORT_FILE), port.to_string()).unwrap();
        assert!(!send(dir.path(), Request::Show));
        assert!(
            !quit_running(dir.path(), Duration::from_millis(100)),
            "--quit with nothing running returns at once"
        );
        std::fs::write(dir.path().join(PORT_FILE), "not a port").unwrap();
        assert!(!send(dir.path(), Request::Show));
    }
}
