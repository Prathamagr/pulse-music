use egui::{vec2, CornerRadius, Frame, Margin, RichText, Stroke};
use pulse_core::bridge::TextPromptPurpose;
use pulse_core::{UiDensity, UiTheme};

use crate::theme::{palette_for, Palette};
use crate::ui::pill_chip;
use crate::PulseApp;

pub fn render(app: &mut PulseApp, ui: &mut egui::Ui, p: &Palette) {
    ui.label(RichText::new("Settings").size(19.0).strong().color(p.text));
    ui.label(
        RichText::new("Dark mode only · Lightweight native Rust audio player")
            .size(12.0)
            .color(p.text_secondary),
    );
    ui.add_space(12.0);

    // 1) Playback — Background Play Toggle (like YouTube Music!)
    section_title(ui, "Playback", p);
    toggle_card(
        ui,
        "Background Play",
        if app.state.settings.background_play {
            "ON · Keeps playing with lock-screen & notification controls when you leave the app (YT Music style)"
        } else {
            "OFF · Automatically pauses playback when you switch away or minimize the app"
        },
        app.state.settings.background_play,
        p,
        || {
            app.set_background_play(!app.state.settings.background_play);
        },
    );
    ui.add_space(6.0);

    toggle_card(
        ui,
        "Pause on Headset Unplug",
        "Stops playback immediately if wired or Bluetooth headphones disconnect",
        app.state.settings.pause_on_headset_unplug,
        p,
        || {
            app.state.settings.pause_on_headset_unplug = !app.state.settings.pause_on_headset_unplug;
            app.send_command(pulse_core::BridgeCommand::SetNoisyPause(
                app.state.settings.pause_on_headset_unplug,
            ));
            app.mark_dirty();
        },
    );
    ui.add_space(6.0);

    toggle_card(
        ui,
        "Show Play Count Badges",
        "Displays the total play count pill on every song row",
        app.state.settings.show_play_count_badge,
        p,
        || {
            app.state.settings.show_play_count_badge = !app.state.settings.show_play_count_badge;
            app.mark_dirty();
        },
    );

    ui.add_space(14.0);

    // 2) UI Style Picker (All strictly Dark Mode!)
    section_title(ui, "Appearance · Dark Mode Styles", p);
    for theme in UiTheme::ALL {
        let preview = palette_for(theme);
        let selected = app.state.settings.theme == theme;
        let resp = Frame::NONE
            .fill(preview.surface)
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::symmetric(12, 10))
            .stroke(Stroke::new(
                if selected { 2.0 } else { 1.0 },
                if selected { p.accent } else { p.divider },
            ))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    // Live color swatch dots
                    let (sw_rect, _) = ui.allocate_exact_size(vec2(38.0, 24.0), egui::Sense::hover());
                    ui.painter().circle_filled(
                        egui::pos2(sw_rect.left() + 10.0, sw_rect.center().y),
                        10.0,
                        preview.bg,
                    );
                    ui.painter().circle_stroke(
                        egui::pos2(sw_rect.left() + 10.0, sw_rect.center().y),
                        10.0,
                        Stroke::new(1.0, preview.divider),
                    );
                    ui.painter().circle_filled(
                        egui::pos2(sw_rect.left() + 26.0, sw_rect.center().y),
                        9.0,
                        preview.accent,
                    );

                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(theme.label())
                                .size(14.0)
                                .strong()
                                .color(preview.text),
                        );
                        ui.label(
                            RichText::new(theme.description())
                                .size(11.5)
                                .color(preview.text_secondary),
                        );
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if selected {
                            ui.label(RichText::new("Active").size(11.5).strong().color(p.accent));
                        }
                    });
                });
            })
            .response;
        if resp.interact(egui::Sense::click()).clicked() {
            app.state.settings.theme = theme;
            app.mark_dirty();
        }
        ui.add_space(6.0);
    }

    ui.add_space(8.0);
    ui.label(RichText::new("Layout Density").size(12.5).color(p.text_secondary));
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        for d in [UiDensity::Comfortable, UiDensity::Compact] {
            if pill_chip(ui, d.label(), app.state.settings.density == d, p).clicked() {
                app.state.settings.density = d;
                app.mark_dirty();
            }
        }
    });

    ui.add_space(14.0);

    // 3) Library & Counting Rules
    section_title(ui, "Library & Play Counting", p);
    Frame::NONE
        .fill(p.surface)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(14))
        .stroke(Stroke::new(1.0, p.divider))
        .show(ui, |ui| {
            ui.label(RichText::new("MP3 Filter: Strictly > 1:00 (Always On)").size(13.5).strong().color(p.text));
            ui.label(
                RichText::new(format!(
                    "Hiding {} short audio clips (≤ 60s) and {} non-MP3 files.",
                    app.state.filtered_short_count, app.state.filtered_non_mp3_count
                ))
                .size(11.5)
                .color(p.text_secondary),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Count play after:").size(12.5).color(p.text_secondary));
                for pct in [30_u8, 40, 50, 75] {
                    if pill_chip(ui, &format!("{pct}%"), app.state.settings.play_count_threshold_pct == pct, p).clicked() {
                        app.state.settings.play_count_threshold_pct = pct;
                        app.mark_dirty();
                    }
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if pill_chip(ui, "Rescan Device MP3s", false, p).clicked() {
                    app.request_scan();
                }
                if pill_chip(ui, "Exclude Folder", false, p).clicked() {
                    app.open_text_prompt(
                        TextPromptPurpose::AddExcludedFolder,
                        "Exclude Folder Name",
                        "",
                        "e.g. CallRecordings or WhatsApp",
                    );
                }
            });

            if !app.state.settings.excluded_folders.is_empty() {
                ui.add_space(6.0);
                let mut remove_idx: Option<usize> = None;
                ui.horizontal_wrapped(|ui| {
                    for (i, f) in app.state.settings.excluded_folders.iter().enumerate() {
                        if pill_chip(ui, &format!("{f} ×"), false, p).clicked() {
                            remove_idx = Some(i);
                        }
                    }
                });
                if let Some(i) = remove_idx {
                    app.state.settings.excluded_folders.remove(i);
                    app.mark_dirty();
                }
            }
        });

    ui.add_space(16.0);
    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new("Pulse Music v1.0.0 · 100% Rust Core & UI")
                .size(11.5)
                .color(p.text_muted),
        );
    });
}

fn section_title(ui: &mut egui::Ui, label: &str, p: &Palette) {
    ui.label(RichText::new(label).size(13.5).strong().color(p.accent));
    ui.add_space(4.0);
}

fn toggle_card(
    ui: &mut egui::Ui,
    title: &str,
    desc: &str,
    on: bool,
    p: &Palette,
    on_toggle: impl FnOnce(),
) {
    let resp = Frame::NONE
        .fill(p.surface)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(14, 11))
        .stroke(Stroke::new(1.0, if on { p.accent } else { p.divider }))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(title).size(14.5).strong().color(p.text));
                    ui.label(RichText::new(desc).size(11.5).color(p.text_secondary));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let pill = egui::Rect::from_min_size(
                        ui.cursor().min,
                        vec2(46.0, 26.0),
                    );
                    let (r, _) = ui.allocate_exact_size(vec2(46.0, 26.0), egui::Sense::hover());
                    let _ = pill;
                    ui.painter().rect_filled(
                        r,
                        CornerRadius::same(13),
                        if on { p.accent } else { p.surface_elevated },
                    );
                    let knob_x = if on { r.right() - 13.0 } else { r.left() + 13.0 };
                    ui.painter().circle_filled(
                        egui::pos2(knob_x, r.center().y),
                        9.5,
                        if on { p.on_accent } else { p.text_secondary },
                    );
                });
            });
        })
        .response;
    if resp.interact(egui::Sense::click()).clicked() {
        on_toggle();
    }
}
