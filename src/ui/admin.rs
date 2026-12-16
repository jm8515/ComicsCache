//! The background job dashboard and the maintenance page (backups, diagnostics, trash, duplicates,
//! conversions, logs).

use super::widgets::*;
use super::{App, Confirm, ConfirmAction, Page};
use crate::i18n::t;
use crate::jobs::JobStatus;
use egui::RichText;

#[derive(Default)]
pub struct State {
    dupes: Option<Vec<crate::maintenance::DuplicateGroup>>,
    dupes_pending: Option<Pending<Vec<crate::maintenance::DuplicateGroup>>>,
    min_page_books: i64,
    show_logs: bool,
    sysinfo: Option<String>,
}

pub fn show_jobs(app: &mut App, ui: &mut egui::Ui) {
    let snap = app.core.jobs.snapshot();
    ui.horizontal(|ui| {
        section_title(ui, t("nav.jobs"));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if app.is_admin() && dex_button(ui, t("jobs.cancel_all")).clicked() {
                app.core.jobs.cancel_all();
            }
            if dex_button(ui, t("jobs.clear")).clicked() {
                app.core.jobs.clear_finished();
            }
        });
    });
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(500));
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.label(
                RichText::new(format!("{} ({})", t("jobs.running"), snap.running.len()))
                    .strong()
                    .color(pal().text),
            );
            if snap.running.is_empty() {
                muted(ui, t("jobs.none_running"));
            }
            for j in &snap.running {
                frame_panel().show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new(&j.title).strong().color(pal().text));
                        ui.label(RichText::new(&j.kind).color(pal().muted));
                        ui.label(
                            RichText::new(format!("{}s", j.elapsed.as_secs())).color(pal().muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if app.user.is_admin && dex_button(ui, t("action.cancel")).clicked() {
                                app.core.jobs.cancel(j.id);
                            }
                        });
                    });
                    ui.add(
                        egui::ProgressBar::new(j.progress)
                            .show_percentage()
                            .desired_height(10.0),
                    );
                    if !j.message.is_empty() {
                        muted(ui, &j.message);
                    }
                });
                ui.add_space(4.0);
            }
            ui.add_space(8.0);
            ui.label(
                RichText::new(format!("{} ({})", t("jobs.queued"), snap.queued.len()))
                    .strong()
                    .color(pal().text),
            );
            for j in &snap.queued {
                ui.horizontal(|ui| {
                    ui.label(&j.title);
                    ui.label(RichText::new(&j.kind).color(pal().muted));
                    if app.user.is_admin && small_dex_button(ui, t("action.cancel")).clicked() {
                        app.core.jobs.cancel(j.id);
                    }
                });
            }
            ui.add_space(8.0);
            ui.label(RichText::new(t("jobs.finished")).strong().color(pal().text));
            egui::Grid::new("finished")
                .striped(true)
                .num_columns(5)
                .spacing([14.0, 5.0])
                .show(ui, |ui| {
                    for j in snap.finished.iter().take(150) {
                        ui.label(
                            RichText::new(j.queued_at.format("%H:%M:%S").to_string())
                                .monospace()
                                .color(pal().muted),
                        );
                        let c = match j.status {
                            JobStatus::Done => pal().good,
                            JobStatus::Failed => pal().bad,
                            _ => pal().muted,
                        };
                        ui.label(RichText::new(j.status.label()).color(c));
                        ui.label(&j.title);
                        ui.label(
                            RichText::new(format!("{:.1}s", j.elapsed.as_secs_f32()))
                                .color(pal().muted),
                        );
                        ui.add(egui::Label::new(&j.message).truncate());
                        ui.end_row();
                    }
                });
        });
}

pub fn show_maintenance(app: &mut App, ui: &mut egui::Ui) {
    if !app.is_admin() {
        muted(ui, t("admin.only"));
        return;
    }
    if let Some(r) = app.admin.dupes_pending.as_ref().and_then(|p| p.take()) {
        app.admin.dupes_pending = None;
        match r {
            Ok(v) => app.admin.dupes = Some(v),
            Err(e) => app.toast_err(e),
        }
    }
    if app.admin.min_page_books == 0 {
        app.admin.min_page_books = 3;
    }
    let core = app.core.clone();
    section_title(ui, t("nav.maintenance"));
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.columns(2, |cols| {
                let ui = &mut cols[0];
                frame_panel().show(ui, |ui| {
                    ui.label(
                        RichText::new(t("maint.database"))
                            .strong()
                            .color(pal().text)
                            .size(16.0),
                    );
                    ui.horizontal_wrapped(|ui| {
                        if dex_button(ui, t("maint.backup")).clicked() {
                            let p = crate::maintenance::default_backup_path(&core);
                            let _ = std::fs::create_dir_all(p.parent().unwrap());
                            let r = crate::maintenance::backup_database(&core, &p);
                            app.report(r);
                        }
                        if dex_button(ui, t("maint.backup_to")).clicked() {
                            if let Some(p) = rfd::FileDialog::new()
                                .set_file_name("comicscache-backup.db")
                                .save_file()
                            {
                                let r = crate::maintenance::backup_database(&core, &p);
                                app.report(r);
                            }
                        }
                        if dex_button(ui, t("maint.restore")).clicked() {
                            if let Some(p) = rfd::FileDialog::new()
                                .add_filter("Backup", &["db"])
                                .pick_file()
                            {
                                app.confirm = Some(Confirm {
                                    title: t("maint.restore").into(),
                                    body: t("confirm.restore").into(),
                                    button: t("maint.restore").into(),
                                    action: ConfirmAction::RestoreBackup(p),
                                });
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui| {
                        if dex_button(ui, t("maint.export")).clicked() {
                            if let Some(p) = rfd::FileDialog::new()
                                .set_file_name("comicscache-export.json")
                                .save_file()
                            {
                                let r = crate::maintenance::export_json(&core, &p);
                                app.report(r);
                            }
                        }
                        if dex_button(ui, t("maint.import")).clicked() {
                            if let Some(p) = rfd::FileDialog::new()
                                .add_filter("Export", &["json"])
                                .pick_file()
                            {
                                let r = crate::maintenance::import_json(&core, &p);
                                app.report(r);
                            }
                        }
                        if dex_button(ui, t("maint.reindex")).clicked() {
                            let r = crate::repo::rebuild_index(&core.db)
                                .map(|_| "Search index rebuilt");
                            app.report(r);
                        }
                    });
                    let mut st = core.settings();
                    if ui
                        .checkbox(&mut st.maintenance_mode, t("maint.mode"))
                        .on_hover_text(t("maint.mode_help"))
                        .changed()
                    {
                        if st.maintenance_mode {
                            core.jobs.cancel_all();
                        }
                        let _ = core.save_settings(st);
                    }
                });
                ui.add_space(8.0);
                frame_panel().show(ui, |ui| {
                    ui.label(
                        RichText::new(t("maint.files"))
                            .strong()
                            .color(pal().text)
                            .size(16.0),
                    );
                    muted(
                        ui,
                        if core.settings().allow_file_changes {
                            t("maint.changes_on")
                        } else {
                            t("maint.changes_off")
                        },
                    );
                    ui.horizontal_wrapped(|ui| {
                        if dex_button(ui, t("maint.convert")).clicked() {
                            app.confirm = Some(Confirm {
                                title: t("maint.convert").into(),
                                body: t("confirm.convert").into(),
                                button: t("maint.convert").into(),
                                action: ConfirmAction::ConvertCbr(None),
                            });
                        }
                        if dex_button(ui, t("maint.fix_ext")).clicked() {
                            app.confirm = Some(Confirm {
                                title: t("maint.fix_ext").into(),
                                body: t("confirm.fix_ext").into(),
                                button: t("maint.fix_ext").into(),
                                action: ConfirmAction::FixExtensions(None),
                            });
                        }
                        if dex_button(ui, t("maint.thumbs")).clicked() {
                            let id = crate::tasks::regenerate_thumbnails(&core, None);
                            app.thumbs.invalidate();
                            app.queued(id, "Thumbnails");
                        }
                    });
                });
                ui.add_space(8.0);
                frame_panel().show(ui, |ui| {
                    ui.label(
                        RichText::new(t("maint.support"))
                            .strong()
                            .color(pal().text)
                            .size(16.0),
                    );
                    ui.horizontal_wrapped(|ui| {
                        if dex_button(ui, t("maint.diag")).clicked() {
                            if let Some(p) = rfd::FileDialog::new()
                                .set_file_name("comicscache-diagnostics.zip")
                                .save_file()
                            {
                                let r = crate::maintenance::diagnostic_bundle(&core, &p);
                                app.report(r);
                            }
                        }
                        if dex_button(ui, t("maint.update")).clicked() {
                            let id = crate::tasks::update_check(&core);
                            app.queued(id, "Update check");
                        }
                        if dex_button(ui, t("maint.sysinfo")).clicked() {
                            app.admin.sysinfo = Some(
                                serde_json::to_string_pretty(&crate::maintenance::system_info(
                                    &core,
                                ))
                                .unwrap_or_default(),
                            );
                        }
                        ui.checkbox(&mut app.admin.show_logs, t("maint.logs"));
                    });
                    if let Some(s) = &app.admin.sysinfo {
                        ui.label(RichText::new(s).monospace().size(12.0));
                    }
                    muted(
                        ui,
                        format!("{} {}", t("maint.data_dir"), core.data_dir.display()),
                    );
                });
                let ui = &mut cols[1];
                frame_panel().show(ui, |ui| {
                    ui.label(
                        RichText::new(t("maint.trash"))
                            .strong()
                            .color(pal().text)
                            .size(16.0),
                    );
                    let items = crate::maintenance::trash_items(&core);
                    let missing = crate::maintenance::missing_books(&core);
                    muted(
                        ui,
                        format!(
                            "{} {} · {} {}",
                            items.len(),
                            t("maint.trashed"),
                            missing.len(),
                            t("maint.missing")
                        ),
                    );
                    for it in items.iter().take(30) {
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::Label::new(RichText::new(&it.original_path).size(12.5))
                                    .truncate(),
                            );
                            if small_dex_button(ui, t("maint.restore_item")).clicked() {
                                let r = crate::maintenance::restore(&core, it.id);
                                app.report(r);
                            }
                        });
                    }
                    for (_, p) in missing.iter().take(10) {
                        ui.label(
                            RichText::new(format!("⚠ {p}"))
                                .size(12.0)
                                .color(pal().muted),
                        );
                    }
                    if (!items.is_empty() || !missing.is_empty())
                        && ui
                            .add(DexButton::outline(t("maint.empty_trash")).text_color(pal().bad))
                            .clicked()
                    {
                        app.confirm = Some(Confirm {
                            title: t("maint.empty_trash").into(),
                            body: t("confirm.empty_trash").into(),
                            button: t("maint.empty_trash").into(),
                            action: ConfirmAction::EmptyTrash,
                        });
                    }
                });
                ui.add_space(8.0);
                frame_panel().show(ui, |ui| {
                    ui.label(
                        RichText::new(t("maint.dupes"))
                            .strong()
                            .color(pal().text)
                            .size(16.0),
                    );
                    ui.horizontal(|ui| {
                        if dex_button(ui, t("maint.find_dupes")).clicked()
                            && app.admin.dupes_pending.is_none()
                        {
                            let c = crate::tasks::core_arc(&core);
                            app.admin.dupes_pending = Some(Pending::spawn(ui.ctx(), move || {
                                crate::maintenance::find_duplicate_files(
                                    &c,
                                    &crate::jobs::JobCtx::detached(),
                                )
                            }));
                        }
                        if app.admin.dupes_pending.is_some() {
                            ui.spinner();
                        }
                    });
                    if let Some(groups) = &app.admin.dupes {
                        if groups.is_empty() {
                            muted(ui, t("maint.no_dupes"));
                        }
                        let mut open = None;
                        for g in groups.iter().take(40) {
                            ui.label(
                                RichText::new(format!(
                                    "{} × {}",
                                    g.paths.len(),
                                    crate::repo::human_size(g.size)
                                ))
                                .color(pal().accent),
                            );
                            for (p, id) in g.paths.iter().zip(&g.book_ids) {
                                ui.horizontal(|ui| {
                                    if small_dex_button(ui, t("action.open")).clicked() {
                                        open = Some(*id);
                                    }
                                    ui.label(RichText::new(p).size(12.0).monospace());
                                });
                            }
                        }
                        if let Some(b) = open {
                            app.go(Page::Book(b));
                        }
                    }
                    ui.separator();
                    ui.horizontal(|ui| {
                        if dex_button(ui, t("maint.hash_pages")).clicked() {
                            let id = crate::tasks::hash_pages(&core);
                            app.queued(id, "Hashing pages");
                        }
                        ui.label(t("maint.min_books"));
                        ui.add(egui::DragValue::new(&mut app.admin.min_page_books).range(2..=100));
                    });
                    for d in crate::maintenance::duplicate_pages(&core, app.admin.min_page_books)
                        .iter()
                        .take(20)
                    {
                        ui.horizontal(|ui| {
                            ui.label(format!(
                                "{} {} · {}",
                                d.count,
                                t("stats.books"),
                                crate::repo::human_size(d.size)
                            ));
                            if small_dex_button(ui, t("maint.view")).clicked() {
                                let ctx = ui.ctx().clone();
                                app.open_reader(&ctx, d.example_book);
                                if let Some(r) = app.reader.as_mut() {
                                    r.jump(d.example_index as usize);
                                }
                            }
                            if ui
                                .add(
                                    DexButton::outline(t("maint.remove_page"))
                                        .small()
                                        .text_color(pal().bad),
                                )
                                .clicked()
                            {
                                app.confirm = Some(Confirm {
                                    title: t("maint.remove_page").into(),
                                    body: format!("{} {}", t("confirm.remove_page"), d.count),
                                    button: t("action.remove").into(),
                                    action: ConfirmAction::RemoveDuplicatePage(d.hash.clone()),
                                });
                            }
                        });
                    }
                });
            });
            if app.admin.show_logs {
                ui.add_space(8.0);
                frame_panel().show(ui, |ui| {
                    for l in crate::logging::tail().iter().rev().take(200) {
                        let c = match l.level.as_str() {
                            "ERROR" => pal().bad,
                            "WARN" => pal().accent,
                            _ => pal().muted,
                        };
                        ui.label(
                            RichText::new(format!(
                                "{} {:5} {}",
                                l.time.get(11..19).unwrap_or(""),
                                l.level,
                                l.message
                            ))
                            .monospace()
                            .size(12.0)
                            .color(c),
                        );
                    }
                });
            }
        });
}
