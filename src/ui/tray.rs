//! The notification-area (system tray) icon on Windows, and showing or hiding the main window.
//!
//! A hidden window gets no frames, so nothing here waits for one: the tray's events arrive on the UI thread
//! through Windows' own message loop, and the window is shown or hidden with Win32 calls directly. The
//! server, jobs and downloads run on their own threads and keep going while the window is hidden.

use std::sync::atomic::{AtomicBool, Ordering};

static QUITTING: AtomicBool = AtomicBool::new(false);

/// Whether this system has the tray icon (and so offers "start in the tray" and "close to the tray").
pub const AVAILABLE: bool = cfg!(windows);

/// Set when the person chose Quit, so the window's close isn't turned into a hide.
pub fn quitting() -> bool {
    QUITTING.load(Ordering::SeqCst)
}

/// Stops the background work and ends the program (Quit while the window is hidden).
fn shut_down_and_exit(core: &crate::ctx::CoreRef) -> ! {
    log::info!(target: "comicscache::ui", "Quitting from the tray");
    core.jobs.shutdown();
    crate::downloader::torrent::shutdown();
    std::process::exit(0);
}

/// Quit: closes the window normally when it's showing (so its size and place are saved), otherwise
/// shuts down at once, since a hidden window gets no frame to close in.
pub fn quit(ctx: &egui::Context, core: &crate::ctx::CoreRef) {
    QUITTING.store(true, Ordering::SeqCst);
    if is_visible() {
        ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Close);
        ctx.request_repaint();
    } else {
        shut_down_and_exit(core);
    }
}

#[cfg(windows)]
mod platform {
    use std::sync::atomic::{AtomicIsize, Ordering};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        IsIconic, IsWindowVisible, SetForegroundWindow, ShowWindow, SW_HIDE, SW_RESTORE, SW_SHOW,
    };

    /// The main window's handle, saved when the window is created.
    static HWND: AtomicIsize = AtomicIsize::new(0);

    pub fn remember_window(cc: &eframe::CreationContext) {
        use raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if let Ok(h) = cc.window_handle() {
            if let RawWindowHandle::Win32(w) = h.as_raw() {
                HWND.store(w.hwnd.get(), Ordering::SeqCst);
            }
        }
    }

    fn hwnd() -> Option<windows_sys::Win32::Foundation::HWND> {
        let h = HWND.load(Ordering::SeqCst);
        (h != 0).then_some(h as _)
    }

    pub fn show(ctx: &egui::Context) {
        if let Some(h) = hwnd() {
            // SAFETY: `h` is our own top-level window, which lives as long as the program.
            unsafe {
                ShowWindow(h, SW_SHOW);
                if IsIconic(h) != 0 {
                    ShowWindow(h, SW_RESTORE);
                }
                SetForegroundWindow(h);
            }
        }
        ctx.request_repaint();
    }

    pub fn hide() {
        if let Some(h) = hwnd() {
            // SAFETY: as above.
            unsafe { ShowWindow(h, SW_HIDE) };
        }
    }

    pub fn is_visible() -> bool {
        // SAFETY: as above.
        hwnd()
            .map(|h| unsafe { IsWindowVisible(h) } != 0)
            .unwrap_or(true)
    }

    /// The icon: the ComicsCache badge, built into the program.
    fn icon() -> Option<tray_icon::Icon> {
        let img = image::load_from_memory(include_bytes!("../../assets/tray-icon.png"))
            .ok()?
            .into_rgba8();
        let (w, h) = img.dimensions();
        tray_icon::Icon::from_rgba(img.into_raw(), w, h).ok()
    }

    pub struct Tray {
        _icon: tray_icon::TrayIcon,
    }

    pub fn create(ctx: &egui::Context, core: &crate::ctx::CoreRef) -> Option<Tray> {
        use crate::i18n::t;
        use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
        use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

        let open = MenuItem::with_id("open", t("tray.open"), true, None);
        let quit = MenuItem::with_id("quit", t("tray.quit"), true, None);
        let menu = Menu::with_items(&[&open, &PredefinedMenuItem::separator(), &quit]).ok()?;
        let icon = match TrayIconBuilder::new()
            .with_tooltip("ComicsCache")
            .with_icon(icon()?)
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .build()
        {
            Ok(i) => i,
            Err(e) => {
                log::warn!(target: "comicscache::ui", "Couldn't add the tray icon: {e}");
                return None;
            }
        };
        let c = ctx.clone();
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| match e {
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            }
            | TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } => show(&c),
            _ => {}
        }));
        let (c, core) = (ctx.clone(), core.clone());
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            if e.id == "open" {
                show(&c);
            } else if e.id == "quit" {
                super::quit(&c, &core);
            }
        })));
        Some(Tray { _icon: icon })
    }
}

#[cfg(not(windows))]
mod platform {
    /// No tray icon here: the window never hides, so showing it just brings it to the front.
    pub struct Tray;

    pub fn remember_window(_cc: &eframe::CreationContext) {}

    pub fn show(ctx: &egui::Context) {
        ctx.send_viewport_cmd_to(
            egui::ViewportId::ROOT,
            egui::ViewportCommand::Minimized(false),
        );
        ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Focus);
        ctx.request_repaint();
    }

    pub fn hide() {}

    pub fn is_visible() -> bool {
        true
    }

    pub fn create(_ctx: &egui::Context, _core: &crate::ctx::CoreRef) -> Option<Tray> {
        None
    }
}

pub use platform::{create, hide, is_visible, remember_window, show, Tray};
