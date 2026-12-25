use egui::{vec2, CornerRadius, Frame, Margin, RichText, Stroke};
use pulse_core::EqPreset;

use crate::theme::Palette;
use crate::ui::{pill_chip, SheetOverlay};
use crate::PulseApp;

const BAND_LABELS: [&str; 5] = ["60 Hz", "230 Hz", "910 Hz", "3.6 kHz", "14 kHz"];

pub fn render(app: &mut PulseApp, ui: &mut egui::Ui, p: &Palette) {
    ui.horizontal(|ui| {
        if pill_chip(ui, "‹ Back", false, p).clicked() {
            app.sheet = SheetOverlay::NowPlaying;
        }
        ui.label(RichText::new("Equalizer & Sound").size(17.0).strong().color(p.text));
    });
    ui.add_space(10.0);

    // Master EQ toggle
    Frame::NONE
        .fill(p.surface)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(14, 12))
        .stroke(Stroke::new(1.0, p.divider))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("5-Band Equalizer").size(14.5).strong().color(p.text));
                    ui.label(RichText::new("Hardware Android audiofx DSP (0 KB bloat)").size(11.5).color(p.text_secondary));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let on = app.state.settings.eq_enabled;
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(if on { "ON" } else { "OFF" })
                                    .size(12.0)
                                    .strong()
                                    .color(if on { p.on_accent } else { p.text_secondary }),
                            )
                            .fill(if on { p.accent } else { p.surface_elevated })
                            .corner_radius(CornerRadius::same(14))
                            .min_size(vec2(54.0, 28.0)),
                        )
                        .clicked()
                    {
                        app.state.settings.eq_enabled = !on;
                        app.push_equalizer();
                        app.mark_dirty();
                    }
                });
            });
        });

    ui.add_space(10.0);

    // Preset chips
    ui.label(RichText::new("Presets").size(13.0).color(p.text_secondary));
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for preset in EqPreset::PRESETS {
            if pill_chip(ui, preset.label(), app.state.settings.eq_preset == preset, p).clicked() {
                app.state.settings.eq_preset = preset;
                app.state.settings.eq_bands_mb = preset.bands_mb();
                app.state.settings.eq_enabled = true;
                app.push_equalizer();
                app.mark_dirty();
            }
        }
    });

    ui.add_space(12.0);

    // 5-band sliders
    let mut changed = false;
    Frame::NONE
        .fill(p.surface)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            for (i, label) in BAND_LABELS.iter().enumerate() {
                let mut db = app.state.settings.eq_bands_mb[i] as f32 / 100.0;
                ui.horizontal(|ui| {
                    ui.label(RichText::new(*label).size(12.5).color(p.text_secondary));
                    let r = ui.add_sized(
                        vec2((ui.available_width() - 56.0).max(100.0), 22.0),
                        egui::Slider::new(&mut db, -12.0..=12.0).show_value(false),
                    );
                    ui.label(RichText::new(format!("{:+.1} dB", db)).size(11.5).color(p.text));
                    if r.changed() {
                        app.state.settings.eq_bands_mb[i] = (db * 100.0) as i16;
                        app.state.settings.eq_preset = EqPreset::Custom;
                        app.state.settings.eq_enabled = true;
                        changed = true;
                    }
                });
                ui.add_space(4.0);
            }

            ui.separator();
            ui.add_space(4.0);

            // Bass boost slider
            let mut bass = app.state.settings.bass_boost as f32 / 10.0;
            ui.horizontal(|ui| {
                ui.label(RichText::new("Bass Boost").size(12.5).color(p.text_secondary));
                let r = ui.add_sized(
                    vec2((ui.available_width() - 56.0).max(100.0), 22.0),
                    egui::Slider::new(&mut bass, 0.0..=100.0).show_value(false),
                );
                ui.label(RichText::new(format!("{:.0}%", bass)).size(11.5).color(p.text));
                if r.changed() {
                    app.state.settings.bass_boost = (bass * 10.0) as u16;
                    changed = true;
                }
            });
        });

    if changed {
        app.push_equalizer();
        app.mark_dirty();
    }

    ui.add_space(12.0);

    // Playback speed
    ui.label(RichText::new("Playback Speed").size(13.0).color(p.text_secondary));
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        for s in [0.5_f32, 0.75, 1.0, 1.25, 1.5, 2.0] {
            let active = (app.state.settings.playback_speed - s).abs() < 0.05;
            if pill_chip(ui, &format!("{s:.2}x"), active, p).clicked() {
                app.set_speed(s);
            }
        }
    });
}
