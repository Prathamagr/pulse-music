use egui::{vec2, CornerRadius, Frame, Margin, RichText, Stroke};
use pulse_core::format_ms;

use crate::theme::Palette;
use crate::ui::{pill_chip, SheetOverlay};
use crate::PulseApp;

pub fn render(app: &mut PulseApp, ui: &mut egui::Ui, p: &Palette) {
    ui.horizontal(|ui| {
        if pill_chip(ui, "‹ Player", false, p).clicked() {
            app.sheet = SheetOverlay::NowPlaying;
        }
        ui.label(RichText::new("Up Next Queue").size(17.0).strong().color(p.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if pill_chip(ui, "Clear", false, p).clicked() {
                app.state.playback.queue_ids.clear();
                app.mark_dirty();
            }
        });
    });
    ui.add_space(10.0);

    let queue = app.state.playback.queue_ids.clone();
    if queue.is_empty() {
        ui.label(RichText::new("Queue is empty. Play any song or playlist.").color(p.text_secondary));
        return;
    }

    let cur_id = app.current_track_id();
    let mut move_up: Option<usize> = None;
    let mut move_down: Option<usize> = None;
    let mut remove_idx: Option<usize> = None;
    let mut jump_id: Option<String> = None;

    for (idx, tid) in queue.iter().enumerate() {
        if let Some(t) = app.tracks.iter().find(|x| &x.id == tid).cloned() {
            let is_cur = cur_id.as_deref() == Some(tid.as_str());
            Frame::NONE
                .fill(if is_cur { p.accent_soft } else { p.surface })
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(10, 8))
                .stroke(if is_cur { Stroke::new(1.0, p.accent) } else { Stroke::NONE })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("{}.", idx + 1)).size(12.0).color(p.text_muted));
                        if ui
                            .add(
                                egui::Label::new(
                                    RichText::new(format!("{} — {}", t.display_title(), format_ms(t.duration_ms)))
                                        .size(13.0)
                                        .color(if is_cur { p.accent } else { p.text })
                                        .strong(),
                                )
                                .sense(egui::Sense::click()),
                            )
                            .clicked()
                        {
                            jump_id = Some(tid.clone());
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing = vec2(4.0, 0.0);
                            if ui.small_button("×").clicked() {
                                remove_idx = Some(idx);
                            }
                            if idx + 1 < queue.len() && ui.small_button("↓").clicked() {
                                move_down = Some(idx);
                            }
                            if idx > 0 && ui.small_button("↑").clicked() {
                                move_up = Some(idx);
                            }
                        });
                    });
                });
            ui.add_space(4.0);
        }
    }

    if let Some(i) = move_up {
        app.state.playback.queue_ids.swap(i, i - 1);
        app.mark_dirty();
    } else if let Some(i) = move_down {
        app.state.playback.queue_ids.swap(i, i + 1);
        app.mark_dirty();
    } else if let Some(i) = remove_idx {
        app.state.playback.queue_ids.remove(i);
        app.mark_dirty();
    } else if let Some(id) = jump_id {
        app.play_track_from_list(&id, queue);
    }
}
