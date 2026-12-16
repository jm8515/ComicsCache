//! "Start when I sign in": a `Run` entry in the Windows registry (HKCU, no admin needed), or an XDG
//! autostart file on Linux. Other systems don't offer the setting.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// Only a copy with a window manages the entry: a server-only copy (Docker, NAS) never touches it.
static ACTIVE: AtomicBool = AtomicBool::new(false);

/// Called when the desktop window starts.
pub fn manage_entry() {
    ACTIVE.store(true, Ordering::SeqCst);
}

/// The option the entry passes so ComicsCache starts hidden in the notification area.
pub const TRAY_ARG: &str = "--tray";
/// The registry value name (Windows) and file name (Linux) of the entry.
const ENTRY_NAME: &str = "ComicsCache";

/// Whether this system can start ComicsCache at sign-in.
pub const SUPPORTED: bool = cfg!(any(windows, target_os = "linux"));

/// Quotes one argument for a Windows command line: wrapped in double quotes, with backslashes before a
/// quote (or before the closing quote) doubled, as the C runtime's argument parser expects.
fn win_quote(arg: &str) -> String {
    let mut out = String::from("\"");
    let mut slashes = 0;
    for c in arg.chars() {
        match c {
            '\\' => slashes += 1,
            '"' => {
                out.push_str(&"\\".repeat(slashes * 2 + 1));
                slashes = 0;
            }
            _ => {
                out.push_str(&"\\".repeat(slashes));
                slashes = 0;
            }
        }
        if c != '\\' {
            out.push(c);
        }
    }
    out.push_str(&"\\".repeat(slashes * 2));
    out.push('"');
    out
}

/// Quotes one argument for a desktop entry's `Exec` key (freedesktop spec): double quotes, with `"`, `` ` ``,
/// `$` and `\` escaped, and `%` doubled so it isn't read as a field code.
fn desktop_quote(arg: &str) -> String {
    let mut out = String::from("\"");
    for c in arg.chars() {
        match c {
            '"' | '`' | '$' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '%' => out.push_str("%%"),
            _ => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The program and options the entry runs: the .exe, `--tray` when it should start hidden, and
/// `--data-dir` when this copy doesn't use the default data folder.
fn args(exe: &Path, in_tray: bool, data_dir: Option<&Path>) -> Vec<String> {
    let mut v = vec![exe.to_string_lossy().to_string()];
    if in_tray {
        v.push(TRAY_ARG.into());
    }
    if let Some(d) = data_dir {
        v.push("--data-dir".into());
        v.push(d.to_string_lossy().to_string());
    }
    v
}

/// The command line stored in the Windows registry.
pub fn windows_command(exe: &Path, in_tray: bool, data_dir: Option<&Path>) -> String {
    args(exe, in_tray, data_dir)
        .iter()
        .map(|a| {
            if a.starts_with("--") {
                a.clone()
            } else {
                win_quote(a)
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The Linux autostart file. There is no tray icon on Linux, so the window always opens.
pub fn desktop_entry(exe: &Path, data_dir: Option<&Path>) -> String {
    let exec = args(exe, false, data_dir)
        .iter()
        .map(|a| {
            if a.starts_with("--") {
                a.clone()
            } else {
                desktop_quote(a)
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        "[Desktop Entry]\nType=Application\nName=ComicsCache\nComment=Comic library server, reader and downloader\nExec={exec}\nTerminal=false\nX-GNOME-Autostart-enabled=true\n"
    )
}

/// Adds, updates or removes the sign-in entry to match the settings. `data_dir` is `None` for the default
/// data folder. Run again at every start so the entry follows the program if it moves.
pub fn apply(enabled: bool, in_tray: bool, data_dir: Option<&Path>) -> Result<(), String> {
    if !SUPPORTED {
        return Ok(());
    }
    if cfg!(test) || !ACTIVE.load(Ordering::SeqCst) {
        // Tests never touch the real registry or autostart folder, and neither does a server-only copy.
        return Ok(());
    }
    let exe =
        std::env::current_exe().map_err(|e| format!("Couldn't find the program file: {e}"))?;
    #[cfg(windows)]
    {
        if enabled {
            windows::set(&windows_command(&exe, in_tray, data_dir))
        } else {
            windows::remove()
        }
    }
    #[cfg(not(windows))]
    {
        let _ = in_tray;
        let dir = dirs::config_dir()
            .ok_or("Couldn't find the settings folder")?
            .join("autostart");
        let file = dir.join("comicscache.desktop");
        if enabled {
            std::fs::create_dir_all(&dir)
                .map_err(|e| format!("Couldn't create {}: {e}", dir.display()))?;
            std::fs::write(&file, desktop_entry(&exe, data_dir))
                .map_err(|e| format!("Couldn't write {}: {e}", file.display()))
        } else {
            match std::fs::remove_file(&file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    Err(format!("Couldn't remove {}: {e}", file.display()))
                }
                _ => Ok(()),
            }
        }
    }
}

#[cfg(windows)]
mod windows {
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        RegDeleteKeyValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ,
    };

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn set(command: &str) -> Result<(), String> {
        let (key, name, data) = (wide(RUN_KEY), wide(super::ENTRY_NAME), wide(command));
        // SAFETY: every pointer is a NUL-terminated UTF-16 buffer that lives across the call.
        let rc = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                data.as_ptr().cast(),
                (data.len() * 2) as u32,
            )
        };
        if rc == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(format!(
                "Couldn't add ComicsCache to the sign-in programs (error {rc})"
            ))
        }
    }

    pub fn remove() -> Result<(), String> {
        let (key, name) = (wide(RUN_KEY), wide(super::ENTRY_NAME));
        // SAFETY: as above.
        let rc = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr()) };
        if rc == ERROR_SUCCESS || rc == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            Err(format!(
                "Couldn't remove ComicsCache from the sign-in programs (error {rc})"
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn windows_command_quotes_the_path_and_adds_options() {
        let exe = PathBuf::from(r"C:\Program Files\ComicsCache\comicscache.exe");
        assert_eq!(
            windows_command(&exe, true, None),
            r#""C:\Program Files\ComicsCache\comicscache.exe" --tray"#
        );
        assert_eq!(
            windows_command(&exe, false, None),
            r#""C:\Program Files\ComicsCache\comicscache.exe""#
        );
        let data = PathBuf::from(r"D:\Comics Data\");
        assert_eq!(
            windows_command(&exe, true, Some(&data)),
            r#""C:\Program Files\ComicsCache\comicscache.exe" --tray --data-dir "D:\Comics Data\\""#,
            "a trailing backslash is doubled so it doesn't escape the closing quote"
        );
    }

    #[test]
    fn windows_quotes_escape_embedded_quotes() {
        assert_eq!(win_quote(r#"a"b"#), r#""a\"b""#);
        assert_eq!(win_quote(r#"a\"b"#), r#""a\\\"b""#);
        assert_eq!(win_quote(r"a\b"), r#""a\b""#);
    }

    #[test]
    fn desktop_entry_escapes_the_exec_line() {
        let e = desktop_entry(
            &PathBuf::from("/opt/Comics Cache/comicscache"),
            Some(&PathBuf::from("/home/me/100% $data")),
        );
        assert!(e.starts_with("[Desktop Entry]\n"));
        assert!(
            e.contains(
                "\nExec=\"/opt/Comics Cache/comicscache\" --data-dir \"/home/me/100%% \\$data\"\n"
            ),
            "{e}"
        );
        assert!(
            !e.contains(TRAY_ARG),
            "Linux has no tray, so the window opens"
        );
    }

    #[test]
    fn apply_is_a_no_op_in_tests() {
        assert!(apply(true, true, None).is_ok());
        assert!(apply(false, true, None).is_ok());
    }
}
