//! Help buttons. The guides live on the ComicsCache website (see `crate::help`); these open it in the browser.

use super::widgets::*;
use super::App;
use crate::help;
use crate::i18n::t;
use egui::RichText;

#[derive(Default)]
pub struct State {}

/// A clearly visible button that opens the website's guide for a part of the program.
pub fn help_link(app: &mut App, ui: &mut egui::Ui, page: &str, label: &str) {
    let b = DexButton::outline(format!("❓ {label} ↗")).small();
    if ui.add(b).on_hover_text(t("help.open_guide")).clicked() {
        app.open_help(page);
    }
}

impl App {
    /// Opens the help website in the browser, at the page for `page` (see `crate::help::guide_url`).
    pub fn open_help(&mut self, page: &str) {
        let url = help::guide_url(page);
        if let Err(e) = open_in_browser(&url) {
            self.toast_err(format!("{e}. {}: {url}", t("help.open_yourself")));
        }
    }
}

/// The Help page (only reached with `--page help`): says where the help is and links to it.
pub fn show(app: &mut App, ui: &mut egui::Ui, id: &str) {
    section_title(ui, t("help.title"));
    let url = help::guide_url(id);
    ui.label(RichText::new(t("help.moved")).size(15.0));
    ui.add_space(8.0);
    if primary_button(ui, &format!("{} ↗", t("help.open_site"))).clicked() {
        app.open_help(id);
    }
    ui.add_space(4.0);
    ui.label(RichText::new(url).color(pal().muted));
}
