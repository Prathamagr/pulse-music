use egui::{vec2, CornerRadius, Frame, Margin, RichText, Stroke};
use pulse_core::bridge::TextPromptPurpose;

use crate::theme::Palette;
use crate::ui::{pill_chip, track_row, SheetOverlay};
use crate::PulseApp;

pub fn render(app: &mut PulseApp, ui: &mut egui::Ui, p: &Palette) {
    // If inspecting a playlist
    if let Some(pl_id) = app.active_playlist_id.clone() {
        let Some(pl) = app.state.playlists.iter().find(|x| x.id == pl_id).cloned() else {
            app.active_playlist_id = None;
            return;
        };

        ui.horizontal(|ui| {
            if pill_chip(ui, "‹ Back", false, p).clicked() {
                app.active_playlist_id = None;
            }
            ui.label(RichText::new(&pl.name).size(17.0).strong().color(p.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("Play").size(12.0).color(p.on_accent).strong())
                            .fill(p.accent)
                            .corner_radius(CornerRadius::same(16)),
                    )
                    .clicked()
                {
                    if let Some(first) = pl.track_ids.first() {
                        app.play_track_from_list(first, pl.track_ids.clone());
                    }
                }
                if pill_chip(ui, "Rename", false, p).clicked() {
                    app.open_text_prompt(
                        TextPromptPurpose::RenamePlaylist(pl.id.clone()),
                        "Rename Playlist",
                        &pl.name,
                        "Playlist name",
                    );
                }
            });
        });

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("{} songs", pl.track_ids.len())).size(12.0).color(p.text_secondary));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(egui::Button::new(RichText::new("Delete Playlist").size(11.5).color(p.accent)).fill(p.badge_bg).corner_radius(CornerRadius::same(12)))
                    .clicked()
                {
                    app.state.delete_playlist(&pl.id);
                    app.active_playlist_id = None;
                    app.mark_dirty();
                }
            });
        });
        ui.add_space(8.0);

        if pl.track_ids.is_empty() {
            Frame::NONE
                .fill(p.surface)
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::same(18))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Empty playlist. Tap the ⋮ menu on any song to add it here.")
                            .size(13.0)
                            .color(p.text_secondary),
                    );
                });
            return;
        }

        let cur_id = app.current_track_id();
        let show_badge = app.state.settings.show_play_count_badge;
        let density = app.state.settings.density;
        let mut to_remove: Option<String> = None;

        for tid in &pl.track_ids {
            if let Some(track) = app.tracks.iter().find(|t| &t.id == tid).cloned() {
                let is_cur = cur_id.as_deref() == Some(track.id.as_str());
                let (play, fav, menu) = track_row(ui, &track, None, is_cur, app.is_playing, show_badge, density, p);
                if play {
                    app.play_track_from_list(&track.id, pl.track_ids.clone());
                }
                if fav {
                    app.toggle_favorite(&track.id);
                }
                if menu {
                    app.selected_track_id = Some(track.id.clone());
                    app.sheet = SheetOverlay::TrackMenu;
                }
                ui.horizontal(|ui| {
                    ui.add_space(10.0);
                    if ui.small_button(RichText::new("Remove").size(10.5).color(p.text_muted)).clicked() {
                        to_remove = Some(track.id.clone());
                    }
                });
            }
        }
        if let Some(tid) = to_remove {
            app.state.remove_track_from_playlist(&pl.id, &tid, app.now_sec());
            app.mark_dirty();
        }
        return;
    }

    // Playlist hub header
    ui.horizontal(|ui| {
        ui.label(RichText::new("Playlists").size(18.0).strong().color(p.text));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(
                    egui::Button::new(RichText::new("+ New Playlist").size(12.5).color(p.on_accent).strong())
                        .fill(p.accent)
                        .corner_radius(CornerRadius::same(18))
                        .min_size(vec2(118.0, 32.0)),
                )
                .clicked()
            {
                app.open_text_prompt(
                    TextPromptPurpose::NewPlaylist,
                    "New Playlist",
                    "",
                    "Late Night Vibes",
                );
            }
        });
    });
    ui.add_space(10.0);

    // Quick Favorites shortcut card
    let fav_count = app.tracks.iter().filter(|t| t.favorite && pulse_core::is_eligible_mp3(t, &app.state.settings)).count();
    let fav_resp = Frame::NONE
        .fill(p.surface)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(14, 12))
        .stroke(Stroke::new(1.0, p.divider))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("♥ Favorites").size(15.0).strong().color(p.accent));
                    ui.label(RichText::new(format!("{fav_count} liked MP3s")).size(12.0).color(p.text_secondary));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new("Play ›").size(12.5).color(p.text).strong());
                });
            });
        })
        .response;
    if fav_resp.interact(egui::Sense::click()).clicked() {
        let fav_ids: Vec<String> = app
            .tracks
            .iter()
            .filter(|t| t.favorite && pulse_core::is_eligible_mp3(t, &app.state.settings))
            .map(|t| t.id.clone())
            .collect();
        if let Some(first) = fav_ids.first().cloned() {
            app.play_track_from_list(&first, fav_ids);
        } else {
            app.set_toast("No favorite songs yet — tap ♥ on any track");
        }
    }

    ui.add_space(10.0);

    if app.state.playlists.is_empty() {
        Frame::NONE
            .fill(p.surface)
            .corner_radius(CornerRadius::same(14))
            .inner_margin(Margin::same(20))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("No custom playlists yet").size(14.5).strong().color(p.text));
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("Create playlists for workouts, commutes, or top Xiaomi imports.")
                            .size(12.5)
                            .color(p.text_secondary),
                    );
                });
            });
        return;
    }

    let pls = app.state.playlists.clone();
    for pl in pls {
        let resp = Frame::NONE
            .fill(p.surface)
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::symmetric(14, 12))
            .stroke(Stroke::new(1.0, p.divider))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&pl.name).size(15.0).strong().color(p.text));
                        ui.label(
                            RichText::new(format!("{} songs", pl.track_ids.len()))
                                .size(12.0)
                                .color(p.text_secondary),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new("Open ›").size(12.5).color(p.accent).strong());
                    });
                });
            })
            .response;
        if resp.interact(egui::Sense::click()).clicked() {
            app.active_playlist_id = Some(pl.id);
        }
        ui.add_space(6.0);
    }
}
