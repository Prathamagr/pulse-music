use egui::{vec2, CornerRadius, Frame, Margin, RichText, Stroke};
use pulse_core::{
    apply_sync_records, export_backup_json, format_relative_date, BridgeCommand, MergeStrategy,
    XIAOMI_SYNC_GUIDE,
};

use crate::theme::Palette;
use crate::ui::pill_chip;
use crate::PulseApp;

pub fn render(app: &mut PulseApp, ui: &mut egui::Ui, p: &Palette) {
    ui.label(RichText::new("Xiaomi Music Sync").size(19.0).strong().color(p.text));
    ui.label(
        RichText::new("Carry over your play counts from Xiaomi Mi Music (com.miui.player) & backups — 100% offline.")
            .size(12.5)
            .color(p.text_secondary),
    );
    ui.add_space(10.0);

    // Last sync status card
    Frame::NONE
        .fill(p.surface)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(14))
        .stroke(Stroke::new(1.0, p.divider))
        .show(ui, |ui| {
            let last_lbl = match app.state.settings.last_xiaomi_sync_at {
                Some(ts) => format!(
                    "Last synced {} ({} songs updated)",
                    format_relative_date(ts, app.now_sec()),
                    app.state.settings.last_xiaomi_sync_count
                ),
                None => "Not synced yet — import a Xiaomi .db, .csv, .json, or .m3u8 file below.".to_string(),
            };
            ui.label(RichText::new("Sync Status").size(12.0).color(p.text_secondary));
            ui.label(RichText::new(last_lbl).size(13.5).strong().color(p.text));
        });

    ui.add_space(10.0);

    // Merge strategy selector
    ui.label(RichText::new("Merge Mode").size(13.0).color(p.text_secondary));
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        for s in MergeStrategy::ALL {
            if pill_chip(ui, s.label(), app.sync_strategy == s, p).clicked() {
                app.sync_strategy = s;
                // Re-preview if we already loaded a file
                app.recompute_sync_preview();
            }
        }
    });
    ui.label(
        RichText::new(app.sync_strategy.description())
            .size(11.5)
            .color(p.text_muted),
    );

    ui.add_space(12.0);

    // Primary actions
    ui.horizontal(|ui| {
        if ui
            .add(
                egui::Button::new(RichText::new("Import Xiaomi File").size(13.5).color(p.on_accent).strong())
                    .fill(p.accent)
                    .corner_radius(CornerRadius::same(20))
                    .min_size(vec2(165.0, 40.0)),
            )
            .clicked()
        {
            app.send_command(BridgeCommand::OpenImportFilePicker);
        }

        if ui
            .add(
                egui::Button::new(RichText::new("Export Backup").size(13.0).color(p.text).strong())
                    .fill(p.surface_elevated)
                    .stroke(Stroke::new(1.0, p.divider))
                    .corner_radius(CornerRadius::same(20))
                    .min_size(vec2(126.0, 40.0)),
            )
            .clicked()
        {
            if let Ok(json) = export_backup_json(&app.state) {
                app.send_command(BridgeCommand::OpenExportBackupPicker {
                    suggested_name: "pulse_music_backup.json".to_string(),
                    json_payload: json,
                });
            }
        }
    });

    ui.add_space(12.0);

    // Preview card when a file has been parsed
    if let Some(report) = app.sync_preview.clone() {
        Frame::NONE
            .fill(p.surface)
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::same(14))
            .stroke(Stroke::new(1.0, p.success))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(format!("Preview: {}", report.source_label))
                        .size(14.5)
                        .strong()
                        .color(p.success),
                );
                ui.label(
                    RichText::new(format!(
                        "{} records parsed · {} matched ({} plays) · {} unmatched",
                        report.parsed_records,
                        report.matched.len(),
                        report.total_plays_imported,
                        report.unmatched_titles.len()
                    ))
                    .size(12.0)
                    .color(p.text_secondary),
                );
                ui.add_space(8.0);
                for item in report.matched.iter().take(6) {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&item.track_title).size(12.5).color(p.text));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{} → {} ({})",
                                    item.old_count,
                                    item.new_count,
                                    item.confidence.label()
                                ))
                                .size(11.5)
                                .color(p.badge_fg),
                            );
                        });
                    });
                }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Apply Sync").size(13.0).color(p.on_accent).strong())
                                .fill(p.success)
                                .corner_radius(CornerRadius::same(18))
                                .min_size(vec2(120.0, 34.0)),
                        )
                        .clicked()
                    {
                        let now = app.now_sec();
                        let n = apply_sync_records(&report, &mut app.state, &mut app.tracks, now);
                        app.sync_preview = None;
                        app.sync_raw_records.clear();
                        app.mark_dirty();
                        app.set_toast(&format!("Synced play counts for {n} tracks!"));
                    }
                    if pill_chip(ui, "Discard", false, p).clicked() {
                        app.sync_preview = None;
                        app.sync_raw_records.clear();
                    }
                });
            });
        ui.add_space(12.0);
    }

    // Transparent step-by-step guide
    Frame::NONE
        .fill(p.surface)
        .corner_radius(CornerRadius::same(14))
        .inner_margin(Margin::same(14))
        .stroke(Stroke::new(1.0, p.divider))
        .show(ui, |ui| {
            ui.label(RichText::new("Xiaomi / HyperOS Sync Guide").size(14.5).strong().color(p.text));
            ui.add_space(6.0);
            ui.label(RichText::new(XIAOMI_SYNC_GUIDE).size(12.0).color(p.text_secondary));
            ui.add_space(8.0);
            if pill_chip(ui, "Copy ADB Command", false, p).clicked() {
                app.send_command(BridgeCommand::CopyToClipboard(
                    "adb backup -f mi_music.ab -noapk com.miui.player".to_string(),
                ));
                app.set_toast("Copied ADB command");
            }
        });
}
