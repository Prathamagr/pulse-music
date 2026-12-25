use egui::{vec2, CornerRadius, Frame, Margin, RichText, Stroke};
use pulse_core::{
    build_stats, compute_smart_playlist, format_listening_duration, group_by_album,
    group_by_artist, group_by_folder, SmartPlaylistKind,
};

use crate::theme::Palette;
use crate::ui::{pill_chip, track_row, SheetOverlay};
use crate::PulseApp;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExploreSubTab {
    #[default]
    Smart,
    Artists,
    Albums,
    Folders,
    Stats,
}

pub fn render(app: &mut PulseApp, ui: &mut egui::Ui, p: &Palette) {
    // Back button when viewing inside a specific artist/album/folder/smart playlist
    if let Some((title, ids)) = app.explore_detail.clone() {
        ui.horizontal(|ui| {
            if pill_chip(ui, "‹ Back", false, p).clicked() {
                app.explore_detail = None;
            }
            ui.label(RichText::new(&title).size(17.0).strong().color(p.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("Play All").size(12.0).color(p.on_accent).strong())
                            .fill(p.accent)
                            .corner_radius(CornerRadius::same(16)),
                    )
                    .clicked()
                {
                    if let Some(first) = ids.first() {
                        app.play_track_from_list(first, ids.clone());
                    }
                }
            });
        });
        ui.add_space(8.0);
        let cur_id = app.current_track_id();
        let show_badge = app.state.settings.show_play_count_badge;
        let density = app.state.settings.density;
        for id in &ids {
            if let Some(track) = app.tracks.iter().find(|t| &t.id == id).cloned() {
                let is_cur = cur_id.as_deref() == Some(track.id.as_str());
                let (play, fav, menu) = track_row(ui, &track, None, is_cur, app.is_playing, show_badge, density, p);
                if play {
                    app.play_track_from_list(&track.id, ids.clone());
                }
                if fav {
                    app.toggle_favorite(&track.id);
                }
                if menu {
                    app.selected_track_id = Some(track.id.clone());
                    app.sheet = SheetOverlay::TrackMenu;
                }
            }
        }
        return;
    }

    // Sub-tab selector chips
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for (tab, label) in [
            (ExploreSubTab::Smart, "Smart Lists"),
            (ExploreSubTab::Artists, "Artists"),
            (ExploreSubTab::Albums, "Albums"),
            (ExploreSubTab::Folders, "Folders"),
            (ExploreSubTab::Stats, "Stats"),
        ] {
            if pill_chip(ui, label, app.explore_tab == tab, p).clicked() {
                app.explore_tab = tab;
            }
        }
    });
    ui.add_space(10.0);

    let settings = app.state.settings.clone();

    match app.explore_tab {
        ExploreSubTab::Smart => {
            for kind in SmartPlaylistKind::ALL {
                let list = compute_smart_playlist(kind, &app.tracks, &app.state.recent_track_ids, &settings);
                let count = list.len();
                let ids: Vec<String> = list.into_iter().map(|t| t.id.clone()).collect();
                group_card(ui, kind.label(), kind.subtitle(), &format!("{count} tracks"), p, || {
                    app.explore_detail = Some((kind.label().to_string(), ids));
                });
                ui.add_space(6.0);
            }
        }
        ExploreSubTab::Artists => {
            let groups = group_by_artist(&app.tracks, &settings);
            for g in groups {
                let name = g.name.clone();
                let sub = format!("{} tracks · {} plays", g.track_count, g.total_plays);
                group_card(ui, &name, &sub, "Open", p, || {
                    app.explore_detail = Some((g.name, g.track_ids));
                });
                ui.add_space(6.0);
            }
        }
        ExploreSubTab::Albums => {
            let groups = group_by_album(&app.tracks, &settings);
            for g in groups {
                let name = g.name.clone();
                let sub = format!("{} tracks · {} plays", g.track_count, g.total_plays);
                group_card(ui, &name, &sub, "Open", p, || {
                    app.explore_detail = Some((g.name, g.track_ids));
                });
                ui.add_space(6.0);
            }
        }
        ExploreSubTab::Folders => {
            let groups = group_by_folder(&app.tracks, &settings);
            for g in groups {
                let name = g.name.clone();
                let sub = format!("{} MP3s · {}", g.track_count, format_listening_duration(g.total_duration_ms));
                group_card(ui, &name, &sub, "Open", p, || {
                    app.explore_detail = Some((g.name, g.track_ids));
                });
                ui.add_space(6.0);
            }
        }
        ExploreSubTab::Stats => {
            let st = build_stats(&app.tracks, &settings);
            // KPI grid
            ui.columns(2, |cols| {
                stat_box(&mut cols[0], "Total Plays", &st.total_plays.to_string(), p);
                stat_box(&mut cols[1], "From Xiaomi", &st.xiaomi_imported_plays.to_string(), p);
            });
            ui.add_space(6.0);
            ui.columns(2, |cols| {
                stat_box(&mut cols[0], "MP3 Library (>1m)", &st.eligible_tracks.to_string(), p);
                stat_box(
                    &mut cols[1],
                    "Total Runtime",
                    &format_listening_duration(st.total_duration_ms),
                    p,
                );
            });
            ui.add_space(12.0);
            ui.label(RichText::new("Top Played Tracks").size(15.0).strong().color(p.text));
            ui.add_space(6.0);
            let max_plays = st.top_tracks.first().map(|x| x.2).unwrap_or(1).max(1) as f32;
            for (rank, (id, title, plays)) in st.top_tracks.iter().enumerate() {
                Frame::NONE
                    .fill(p.surface)
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(12, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("#{}", rank + 1)).size(12.5).color(p.accent).strong());
                            ui.label(RichText::new(title).size(13.0).color(p.text));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(RichText::new(format!("{plays} plays")).size(12.0).color(p.badge_fg).strong());
                            });
                        });
                        ui.add_space(4.0);
                        let (bar_rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 5.0), egui::Sense::hover());
                        ui.painter().rect_filled(bar_rect, CornerRadius::same(3), p.surface_elevated);
                        let fill_w = (bar_rect.width() * (*plays as f32 / max_plays)).max(3.0);
                        let fill_rect = egui::Rect::from_min_size(bar_rect.min, vec2(fill_w, 5.0));
                        ui.painter().rect_filled(fill_rect, CornerRadius::same(3), p.accent);
                    });
                ui.add_space(4.0);
                let _ = id;
            }
        }
    }
}

fn group_card(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: &str,
    right_label: &str,
    p: &Palette,
    on_click: impl FnOnce(),
) {
    let resp = Frame::NONE
        .fill(p.surface)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(14, 12))
        .stroke(Stroke::new(1.0, p.divider))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(title).size(14.5).strong().color(p.text));
                    ui.label(RichText::new(subtitle).size(12.0).color(p.text_secondary));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(right_label).size(12.0).color(p.accent).strong());
                });
            });
        })
        .response;
    if resp.interact(egui::Sense::click()).clicked() {
        on_click();
    }
}

fn stat_box(ui: &mut egui::Ui, label: &str, value: &str, p: &Palette) {
    Frame::NONE
        .fill(p.surface)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(12))
        .stroke(Stroke::new(1.0, p.divider))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(label).size(11.5).color(p.text_secondary));
                ui.add_space(2.0);
                ui.label(RichText::new(value).size(20.0).strong().color(p.text));
            });
        });
}
