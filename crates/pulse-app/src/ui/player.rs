use egui::{pos2, vec2, Color32, CornerRadius, Frame, Margin, RichText, ScrollArea, Sense};
use pulse_core::{format_ms, RepeatMode};

use crate::icons::{
    paint_artwork_tile, paint_chevron_down, paint_dots_vertical, paint_heart, paint_next,
    paint_pause, paint_play, paint_prev, paint_repeat, paint_shuffle,
};
use crate::theme::{artwork_colors, Palette};
use crate::ui::{pill_chip, SheetOverlay};
use crate::PulseApp;

pub fn render(app: &mut PulseApp, ui: &mut egui::Ui, p: &Palette) {
    let Some(track) = app.current_track().cloned() else {
        app.sheet = SheetOverlay::None;
        return;
    };

    let (art_c1, _art_c2) = artwork_colors(track.accent_hue);
    let ambient = Color32::from_rgba_unmultiplied(art_c1.r(), art_c1.g(), art_c1.b(), 36);

    // Full-screen ambient dark gradient backdrop
    let full_rect = ui.max_rect();
    ui.painter().rect_filled(full_rect, CornerRadius::ZERO, p.bg);
    let top_glow = egui::Rect::from_min_size(full_rect.min, vec2(full_rect.width(), full_rect.height() * 0.56));
    ui.painter().rect_filled(top_glow, CornerRadius::ZERO, ambient);

    ui.vertical(|ui| {
        // Header: collapse chevron, "NOW PLAYING" + play count pill, overflow menu
        ui.horizontal(|ui| {
            let (chev_rect, chev_resp) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::click());
            paint_chevron_down(ui.painter(), chev_rect.center(), 20.0, p.text);
            if chev_resp.clicked() {
                app.sheet = SheetOverlay::None;
            }

            ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(if app.state.settings.background_play {
                        "PLAYING · BG ON"
                    } else {
                        "PLAYING · BG OFF"
                    })
                    .size(10.5)
                    .color(p.text_secondary),
                );
                ui.label(
                    RichText::new(format!("{} plays", track.play_count))
                        .size(12.0)
                        .color(p.badge_fg)
                        .strong(),
                );
            });

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (m_rect, m_resp) = ui.allocate_exact_size(vec2(38.0, 38.0), Sense::click());
                paint_dots_vertical(ui.painter(), m_rect.center(), 18.0, p.text);
                if m_resp.clicked() {
                    app.selected_track_id = Some(track.id.clone());
                    app.sheet = SheetOverlay::TrackMenu;
                }
            });
        });

        ui.add_space(6.0);

        // Mode toggle: Album Art / Synced Lyrics (just like YouTube Music!)
        ui.horizontal(|ui| {
            let w = ui.available_width();
            ui.add_space((w - 196.0).max(0.0) * 0.5);
            if pill_chip(ui, "Song", !app.show_lyrics, p).clicked() {
                app.show_lyrics = false;
            }
            if pill_chip(ui, "Lyrics", app.show_lyrics, p).clicked() {
                app.show_lyrics = true;
                app.ensure_lyrics_loaded(&track.path);
            }
        });

        ui.add_space(12.0);

        if app.show_lyrics {
            let avail_h = (ui.available_height() - 250.0).max(160.0);
            Frame::NONE
                .fill(Color32::from_rgba_unmultiplied(0, 0, 0, 80))
                .corner_radius(CornerRadius::same(16))
                .inner_margin(Margin::same(16))
                .show(ui, |ui| {
                    ScrollArea::vertical()
                        .id_salt("lyrics_scroll")
                        .max_height(avail_h)
                        .show(ui, |ui| {
                            let mut seek_target: Option<u64> = None;
                            if let Some(lrc) = app.active_lyrics.as_ref() {
                                if lrc.is_empty() {
                                    ui.label(
                                        RichText::new("No lyrics found for this track.\nPlace a matching .lrc file beside the .mp3 for synced lyrics.")
                                            .size(14.0)
                                            .color(p.text_secondary),
                                    );
                                } else {
                                    let active_idx = lrc.active_index(app.position_ms);
                                    for (i, line) in lrc.lines.iter().enumerate() {
                                        let active = active_idx == Some(i);
                                        let txt = if line.text.is_empty() { "♪" } else { &line.text };
                                        let r = ui.add(
                                            egui::Label::new(
                                                RichText::new(txt)
                                                    .size(if active { 19.0 } else { 15.0 })
                                                    .color(if active { p.text } else { p.text_muted })
                                                    .strong(),
                                            )
                                            .sense(Sense::click()),
                                        );
                                        if r.clicked() && lrc.is_synced {
                                            seek_target = Some(line.time_ms);
                                        }
                                        ui.add_space(6.0);
                                    }
                                }
                            } else {
                                ui.label(
                                    RichText::new("Looking for matching .lrc lyrics…\nYou can also embed USLT lyrics in MP3 ID3 tags.")
                                        .size(13.5)
                                        .color(p.text_secondary),
                                );
                            }
                            if let Some(ms) = seek_target {
                                app.seek_to(ms);
                            }
                        });
                });
        } else {
            // Large centered album artwork square
            let avail_w = ui.available_width();
            let art_sz = (avail_w - 48.0).clamp(160.0, 290.0);
            ui.horizontal(|ui| {
                ui.add_space((avail_w - art_sz) * 0.5);
                let (art_rect, _) = ui.allocate_exact_size(vec2(art_sz, art_sz), Sense::hover());
                paint_artwork_tile(
                    ui.painter(),
                    art_rect,
                    track.accent_hue,
                    track.display_title(),
                    18,
                    app.is_playing,
                    p.accent,
                );
            });
        }

        ui.add_space(16.0);

        // Title + Artist + Favorite Heart
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(track.display_title())
                        .size(21.0)
                        .strong()
                        .color(p.text),
                );
                ui.label(
                    RichText::new(format!("{} · {}", track.display_artist(), track.display_album()))
                        .size(13.5)
                        .color(p.text_secondary),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (hr, hresp) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::click());
                paint_heart(
                    ui.painter(),
                    hr.center(),
                    22.0,
                    if track.favorite { p.accent } else { p.text_secondary },
                    track.favorite,
                );
                if hresp.clicked() {
                    app.toggle_favorite(&track.id);
                }
            });
        });

        ui.add_space(12.0);

        // Interactive Seek Bar with A-B loop markers
        let dur = track.duration_ms.max(1);
        let mut pos = app.position_ms.min(dur) as f32;
        let slider = egui::Slider::new(&mut pos, 0.0..=dur as f32)
            .show_value(false)
            .trailing_fill(true);
        let resp = ui.add_sized(vec2(ui.available_width(), 22.0), slider);
        if resp.changed() || resp.drag_stopped() {
            app.seek_to(pos as u64);
        }

        ui.horizontal(|ui| {
            ui.label(RichText::new(format_ms(app.position_ms)).size(11.5).color(p.text_secondary));
            if app.loop_ab.is_active() {
                ui.label(
                    RichText::new(format!(
                        "A-B: {}–{}",
                        format_ms(app.loop_ab.a_ms.unwrap_or(0)),
                        format_ms(app.loop_ab.b_ms.unwrap_or(0))
                    ))
                    .size(11.0)
                    .color(p.warning),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(format_ms(dur)).size(11.5).color(p.text_secondary));
            });
        });

        ui.add_space(12.0);

        // Transport controls row: Shuffle / Prev / Big Play-Pause / Next / Repeat
        let total_w = ui.available_width();
        let (bar_rect, _) = ui.allocate_exact_size(vec2(total_w, 72.0), Sense::hover());
        let cy = bar_rect.center().y;
        let step = total_w / 5.0;

        let shuf_r = egui::Rect::from_center_size(pos2(bar_rect.left() + step * 0.5, cy), vec2(44.0, 44.0));
        let prev_r = egui::Rect::from_center_size(pos2(bar_rect.left() + step * 1.5, cy), vec2(48.0, 48.0));
        let play_r = egui::Rect::from_center_size(pos2(bar_rect.left() + step * 2.5, cy), vec2(66.0, 66.0));
        let next_r = egui::Rect::from_center_size(pos2(bar_rect.left() + step * 3.5, cy), vec2(48.0, 48.0));
        let rep_r = egui::Rect::from_center_size(pos2(bar_rect.left() + step * 4.5, cy), vec2(44.0, 44.0));

        let painter = ui.painter();
        paint_shuffle(
            painter,
            shuf_r.center(),
            22.0,
            if app.state.playback.shuffle { p.accent } else { p.text_secondary },
        );
        paint_prev(painter, prev_r.center(), 28.0, p.text);
        painter.circle_filled(play_r.center(), 32.0, p.text);
        if app.is_playing {
            paint_pause(painter, play_r.center(), 26.0, p.bg);
        } else {
            paint_play(painter, pos2(play_r.center().x + 2.0, play_r.center().y), 26.0, p.bg);
        }
        paint_next(painter, next_r.center(), 28.0, p.text);
        paint_repeat(
            painter,
            rep_r.center(),
            22.0,
            if app.state.playback.repeat != RepeatMode::Off { p.accent } else { p.text_secondary },
            app.state.playback.repeat == RepeatMode::One,
        );

        if ui.interact(shuf_r, ui.id().with("np_shuf"), Sense::click()).clicked() {
            app.toggle_shuffle();
        }
        if ui.interact(prev_r, ui.id().with("np_prev"), Sense::click()).clicked() {
            app.play_prev();
        }
        if ui.interact(play_r, ui.id().with("np_play"), Sense::click()).clicked() {
            app.toggle_play_pause();
        }
        if ui.interact(next_r, ui.id().with("np_next"), Sense::click()).clicked() {
            app.play_next();
        }
        if ui.interact(rep_r, ui.id().with("np_rep"), Sense::click()).clicked() {
            app.state.playback.repeat = app.state.playback.repeat.next();
            app.mark_dirty();
        }

        ui.add_space(12.0);

        // Utility quick-action bar: Queue, EQ, Speed, Sleep Timer, A-B Loop
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            if pill_chip(ui, &format!("Queue ({})", app.state.playback.queue_ids.len()), false, p).clicked() {
                app.sheet = SheetOverlay::Queue;
            }
            if pill_chip(ui, if app.state.settings.eq_enabled { "EQ ON" } else { "EQ" }, app.state.settings.eq_enabled, p).clicked() {
                app.sheet = SheetOverlay::Equalizer;
            }
            let spd_lbl = format!("{:.2}x", app.state.settings.playback_speed);
            if pill_chip(ui, &spd_lbl, (app.state.settings.playback_speed - 1.0).abs() > 0.01, p).clicked() {
                let speeds = [0.75_f32, 1.0, 1.25, 1.5, 2.0, 0.5];
                let idx = speeds
                    .iter()
                    .position(|s| (*s - app.state.settings.playback_speed).abs() < 0.05)
                    .unwrap_or(1);
                let next_spd = speeds[(idx + 1) % speeds.len()];
                app.set_speed(next_spd);
            }
            let sleep_lbl = app
                .sleep_timer_label()
                .unwrap_or_else(|| "Sleep".to_string());
            if pill_chip(ui, &sleep_lbl, app.sleep_timer_remaining_sec.is_some() || app.sleep_end_of_track, p).clicked() {
                app.sheet = SheetOverlay::SleepTimer;
            }
            let ab_lbl = match (app.loop_ab.a_ms, app.loop_ab.b_ms) {
                (None, _) => "A-B",
                (Some(_), None) => "Set B",
                (Some(_), Some(_)) => "Clear A-B",
            };
            if pill_chip(ui, ab_lbl, app.loop_ab.is_active() || app.loop_ab.a_ms.is_some(), p).clicked() {
                app.cycle_ab_loop();
            }
        });
    });
}
