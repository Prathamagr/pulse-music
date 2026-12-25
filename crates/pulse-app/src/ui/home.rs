use egui::{vec2, Align2, CornerRadius, Frame, Margin, RichText, ScrollArea, Sense, Stroke};
use pulse_core::{filter_and_sort_tracks, SortMode};

use crate::icons::paint_artwork_tile;
use crate::theme::Palette;
use crate::ui::{render_sort_bar, track_row, truncate_text, SheetOverlay};
use crate::PulseApp;

pub fn render(app: &mut PulseApp, ui: &mut egui::Ui, p: &Palette) {
    let settings = app.state.settings.clone();
    let query = app.search_query.clone();

    let filtered_ids_and_info: Vec<pulse_core::Track> = filter_and_sort_tracks(
        &app.tracks,
        &settings,
        &query,
        settings.sort_mode,
        settings.sort_direction,
    )
    .into_iter()
    .cloned()
    .collect();

    // Quick summary banner (>1 min MP3 rule + hidden short clips counter)
    Frame::NONE
        .fill(p.surface)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(12, 8))
        .stroke(Stroke::new(1.0, p.divider))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{} MP3s", filtered_ids_and_info.len()))
                        .size(13.0)
                        .strong()
                        .color(p.text),
                );
                ui.label(
                    RichText::new("· > 1:00 only")
                        .size(12.0)
                        .color(p.accent),
                );
                if app.state.filtered_short_count > 0 {
                    ui.label(
                        RichText::new(format!("· {} short hidden", app.state.filtered_short_count))
                            .size(11.5)
                            .color(p.text_muted),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Shuffle").size(11.5).color(p.on_accent).strong())
                                .fill(p.accent)
                                .corner_radius(CornerRadius::same(14))
                                .min_size(vec2(62.0, 26.0)),
                        )
                        .clicked()
                    {
                        let ids: Vec<String> = filtered_ids_and_info.iter().map(|t| t.id.clone()).collect();
                        app.play_shuffled(ids);
                    }
                });
            });
        });

    ui.add_space(8.0);

    // Search indicator pill if searching
    if !app.search_query.is_empty() {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("Search: \"{}\"", app.search_query))
                    .size(12.5)
                    .color(p.accent),
            );
            if ui.small_button("Clear ×").clicked() {
                app.search_query.clear();
            }
        });
        ui.add_space(4.0);
    }

    // Two primary sorts front-and-center: Most Played & Date Added
    render_sort_bar(app, ui, p);
    ui.add_space(8.0);

    if filtered_ids_and_info.is_empty() {
        Frame::NONE
            .fill(p.surface)
            .corner_radius(CornerRadius::same(16))
            .inner_margin(Margin::same(22))
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("No MP3 files > 1 min found").size(16.0).strong().color(p.text));
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("Tap Scan to allow audio permission and index your device MP3s. Files 60 seconds or shorter are automatically excluded.")
                            .size(12.5)
                            .color(p.text_secondary),
                    );
                    ui.add_space(14.0);
                    if ui
                        .add(
                            egui::Button::new(RichText::new("Scan Device Music").size(13.5).color(p.on_accent).strong())
                                .fill(p.accent)
                                .corner_radius(CornerRadius::same(20))
                                .min_size(vec2(170.0, 38.0)),
                        )
                        .clicked()
                    {
                        app.request_scan();
                    }
                });
            });
        return;
    }

    // YT Music-style horizontal "Top Played" shelf (when browsing normally with >= 3 played songs)
    if app.search_query.is_empty() && settings.density == pulse_core::UiDensity::Comfortable {
        let mut top_shelf = filtered_ids_and_info.clone();
        top_shelf.sort_by(|a, b| b.play_count.cmp(&a.play_count));
        top_shelf.truncate(8);

        if top_shelf.first().map(|t| t.play_count).unwrap_or(0) > 0 {
            ui.label(RichText::new("Heavy Rotation").size(16.0).strong().color(p.text));
            ui.add_space(6.0);
            ScrollArea::horizontal()
                .id_salt("heavy_rotation_shelf")
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing = vec2(10.0, 0.0);
                        for t in &top_shelf {
                            let card_w = 112.0;
                            let (rect, resp) = ui.allocate_exact_size(vec2(card_w, 148.0), Sense::click());
                            let is_cur = app.current_track_id().as_deref() == Some(t.id.as_str());
                            let art_rect = egui::Rect::from_min_size(rect.min, vec2(card_w, card_w));
                            paint_artwork_tile(
                                ui.painter(),
                                art_rect,
                                t.accent_hue,
                                t.display_title(),
                                10,
                                is_cur && app.is_playing,
                                p.accent,
                            );
                            // Play count pill overlay
                            let pill_txt = format!("{}×", t.play_count);
                            let pill_rect = egui::Rect::from_min_size(
                                egui::pos2(art_rect.left() + 6.0, art_rect.bottom() - 24.0),
                                vec2((pill_txt.len() as f32 * 7.2 + 12.0).max(32.0), 18.0),
                            );
                            ui.painter().rect_filled(
                                pill_rect,
                                CornerRadius::same(9),
                                egui::Color32::from_rgba_unmultiplied(0, 0, 0, 190),
                            );
                            ui.painter().text(
                                pill_rect.center(),
                                Align2::CENTER_CENTER,
                                &pill_txt,
                                egui::FontId::proportional(10.5),
                                egui::Color32::WHITE,
                            );

                            ui.painter().text(
                                egui::pos2(rect.left(), art_rect.bottom() + 10.0),
                                Align2::LEFT_CENTER,
                                truncate_text(t.display_title(), 15),
                                egui::FontId::proportional(12.5),
                                if is_cur { p.accent } else { p.text },
                            );
                            ui.painter().text(
                                egui::pos2(rect.left(), art_rect.bottom() + 26.0),
                                Align2::LEFT_CENTER,
                                truncate_text(t.display_artist(), 16),
                                egui::FontId::proportional(11.0),
                                p.text_secondary,
                            );

                            if resp.clicked() {
                                let queue: Vec<String> = top_shelf.iter().map(|x| x.id.clone()).collect();
                                app.play_track_from_list(&t.id, queue);
                            }
                        }
                    });
                });
            ui.add_space(14.0);
        }
    }

    // Section heading showing active sort
    let heading = match settings.sort_mode {
        SortMode::PlayCount => "All Tracks · Ranked by Plays",
        SortMode::DateAdded => "All Tracks · By Date Added",
        _ => "All Tracks",
    };
    ui.label(RichText::new(heading).size(15.5).strong().color(p.text));
    ui.add_space(4.0);

    let queue_ids: Vec<String> = filtered_ids_and_info.iter().map(|t| t.id.clone()).collect();
    let show_rank = settings.sort_mode == SortMode::PlayCount;
    let cur_id = app.current_track_id();

    for (idx, track) in filtered_ids_and_info.iter().enumerate() {
        let is_cur = cur_id.as_deref() == Some(track.id.as_str());
        let (play_clicked, fav_clicked, menu_clicked) = track_row(
            ui,
            track,
            if show_rank { Some(idx + 1) } else { None },
            is_cur,
            app.is_playing,
            settings.show_play_count_badge,
            settings.density,
            p,
        );
        if play_clicked {
            app.play_track_from_list(&track.id, queue_ids.clone());
        }
        if fav_clicked {
            app.toggle_favorite(&track.id);
        }
        if menu_clicked {
            app.selected_track_id = Some(track.id.clone());
            app.sheet = SheetOverlay::TrackMenu;
        }
    }
}
