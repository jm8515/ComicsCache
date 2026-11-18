//! Help & troubleshooting: step-by-step setup guides (one per download client) with screenshots.

use super::widgets::*;
use super::{App, Page};
use crate::help::{self, SECTIONS};
use crate::i18n::t;
use egui::{RichText, Vec2};
use std::collections::HashMap;

#[derive(Default)]
pub struct State {
    images: HashMap<&'static str, egui::TextureHandle>,
    scroll_reset: bool,
}

/// A clearly visible button that opens the guide at a section.
pub fn help_link(app: &mut App, ui: &mut egui::Ui, section: &str, label: &str) {
    let b = egui::Button::new(RichText::new(format!("❓ {label}")).color(pal().accent).strong()).fill(pal().accent_dim.gamma_multiply(0.5)).stroke(egui::Stroke::new(1.0_f32, pal().accent));
    if ui.add(b).on_hover_text(t("help.open_guide")).clicked() {
        app.open_help(section);
    }
}

impl App {
    pub fn open_help(&mut self, section: &str) {
        self.help.scroll_reset = true;
        self.go(Page::Help(section.to_string()));
    }
}

fn image(app: &mut App, ctx: &egui::Context, name: &'static str) -> Option<egui::TextureHandle> {
    if let Some(t) = app.help.images.get(name) {
        return Some(t.clone());
    }
    let bytes = help::image(name)?;
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let ci = egui::ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw());
    let tex = ctx.load_texture(format!("help-{name}"), ci, egui::TextureOptions::LINEAR);
    app.help.images.insert(name, tex.clone());
    Some(tex)
}

pub fn show(app: &mut App, ui: &mut egui::Ui, id: &str) {
    let current = help::section(id).unwrap_or(&SECTIONS[0]);
    let ctx = ui.ctx().clone();
    ui.horizontal(|ui| {
        section_title(ui, t("help.title"));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let has_server = app.core.server_url.lock().unwrap().is_some();
            if has_server && ui.link(RichText::new(format!("{} ↗", t("help.in_browser"))).color(pal().accent)).clicked() {
                app.open_web(&format!("#/help/{}", current.id));
            }
        });
    });
    ui.horizontal_top(|ui| {
        // Table of contents
        ui.vertical(|ui| {
            ui.set_width(230.0);
            let mut group = "";
            for s in SECTIONS {
                if s.group != group {
                    group = s.group;
                    ui.add_space(6.0);
                    ui.label(RichText::new(group.to_uppercase()).size(11.5).color(pal().muted));
                }
                let active = s.id == current.id;
                let b = egui::Button::new(RichText::new(s.title).color(if active { pal().on_highlight } else { pal().text })).fill(if active { pal().highlight } else { egui::Color32::TRANSPARENT }).min_size(egui::vec2(222.0, 28.0));
                if ui.add(b).clicked() && !active {
                    app.help.scroll_reset = true;
                    app.page = Page::Help(s.id.to_string());
                }
            }
        });
        ui.separator();
        let mut sa = egui::ScrollArea::vertical().id_salt("help-body").auto_shrink([false, false]);
        if app.help.scroll_reset {
            sa = sa.vertical_scroll_offset(0.0);
            app.help.scroll_reset = false;
        }
        sa.show(ui, |ui| ui.vertical(|ui| {
            ui.set_max_width(820.0);
            ui.label(RichText::new(current.title).size(22.0).strong().color(pal().text));
            ui.label(RichText::new(current.summary).color(pal().muted));
            ui.add_space(10.0);
            for (n, step) in current.steps.iter().enumerate() {
                ui.horizontal_top(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(26.0), egui::Sense::hover());
                    ui.painter().circle_filled(r.center(), 12.0, pal().highlight);
                    ui.painter().circle_stroke(r.center(), 12.0, egui::Stroke::new(pal().border_thin, pal().line));
                    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, (n + 1).to_string(), egui::FontId::proportional(13.0), pal().on_highlight);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(step.text).size(15.0));
                        if let Some(name) = step.image {
                            if let Some(tex) = image(app, &ctx, name) {
                                let s = tex.size_vec2();
                                let w = s.x.min(ui.available_width()).min(760.0);
                                ui.add_space(4.0);
                                egui::Frame::NONE.stroke(egui::Stroke::new(1.0_f32, pal().line)).corner_radius(6).show(ui, |ui| {
                                    ui.add(egui::Image::new(egui::load::SizedTexture::new(tex.id(), Vec2::new(w, s.y * w / s.x))).corner_radius(6));
                                });
                                ui.label(RichText::new(t("help.screenshot_note")).size(11.5).color(pal().muted));
                            }
                        }
                    });
                });
                ui.add_space(10.0);
            }
            if help::CLIENT_SECTIONS.contains(&current.id) && app.is_admin() {
                if primary_button(ui, &format!("{} ›", t("help.go_clients"))).clicked() {
                    app.settings_ui.tab = super::settings::Tab::Clients;
                    app.go(Page::Settings);
                }
                ui.add_space(10.0);
            }
            if !current.trouble.is_empty() {
                ui.label(RichText::new(t("help.trouble")).size(18.0).strong().color(pal().text));
                ui.add_space(4.0);
                for (problem, fix) in current.trouble {
                    frame_panel().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(format!("⚠ {problem}")).strong().color(pal().accent));
                        ui.label(*fix);
                    });
                    ui.add_space(6.0);
                }
            }
        }));
    });
}
