use egui::{vec2, Align2, Color32, CornerRadius, Frame, Margin, RichText, Sense, Stroke};
use pulse_core::{format_ms, SortDirection, SortMode, Track, UiDensity};

use crate::icons::{paint_artwork_tile, paint_dots_vertical, paint_heart, paint_play};
use crate::theme::Palette;
use crate::PulseApp;

pub mod equalizer;
pub mod explore;
pub mod home;
pub mod player;
pub mod playlists;
pub mod queue;
pub mod settings;
pub mod sync;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Home,
    Explore,
    Library,
    Sync,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SheetOverlay {
    None,
    NowPlaying,
    Queue,
    Equalizer,
    TrackMenu,
    AddToPlaylist,
    TrackInfo,
    SleepTimer,
}

/// Shared clean pill chip used across Home, Sort Bar, Player, and Settings.
pub fn pill_chip(
    ui: &mut egui::Ui,
    label: &str,
    selected: bool,
    p: &Palette,
) -> egui::Response {
    let fill = if selected { p.text } else { p.surface_elevated };
    let fg = if selected { p.bg } else { p.text };
    let stroke = if selected {
        Stroke::NONE
    } else {
        Stroke::new(1.0, p.divider)
    };
    ui.add(
        egui::Button::new(RichText::new(label).size(12.5).color(fg).strong())
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(18))
            .min_size(vec2(0.0, 32.0)),
    )
}

/// Shared prominent track row with optional play-count badge, favorite heart, and overflow menu.
pub fn track_row(
    ui: &mut egui::Ui,
    track: &Track,
    rank: Option<usize>,
    is_current: bool,
    is_playing: bool,
    show_play_badge: bool,
    density: UiDensity,
    p: &Palette,
) -> (bool, bool, bool) {
    let row_h = if density == UiDensity::Compact { 54.0 } else { 66.0 };
    let art_sz = if density == UiDensity::Compact { 40.0 } else { 48.0 };

    let mut play_clicked = false;
    let mut fav_clicked = false;
    let mut menu_clicked = false;

    let bg = if is_current { p.accent_soft } else { Color32::TRANSPARENT };
    Frame::NONE
        .fill(bg)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(8, 5))
        .show(ui, |ui| {
            let (rect, resp) = ui.allocate_exact_size(
                vec2(ui.available_width(), row_h - 10.0),
                Sense::click(),
            );

            let painter = ui.painter();
            let mut x = rect.left();

            if let Some(r) = rank {
                let rank_color = if r <= 3 { p.accent } else { p.text_muted };
                painter.text(
                    egui::pos2(x + 9.0, rect.center().y),
                    Align2::CENTER_CENTER,
                    format!("{r}"),
                    egui::FontId::proportional(12.5),
                    rank_color,
                );
                x += 22.0;
            }

            let art_rect = egui::Rect::from_center_size(
                egui::pos2(x + art_sz * 0.5, rect.center().y),
                vec2(art_sz, art_sz),
            );
            paint_artwork_tile(
                painter,
                art_rect,
                track.accent_hue,
                track.display_title(),
                if density == UiDensity::Compact { 6 } else { 8 },
                is_current && is_playing,
                p.accent,
            );
            x += art_sz + 12.0;

            // Reserve space on the right for menu + heart + play count badge
            let menu_rect = egui::Rect::from_center_size(
                egui::pos2(rect.right() - 14.0, rect.center().y),
                vec2(28.0, 36.0),
            );
            let fav_rect = egui::Rect::from_center_size(
                egui::pos2(menu_rect.left() - 18.0, rect.center().y),
                vec2(28.0, 36.0),
            );

            let mut text_right = fav_rect.left() - 6.0;

            if show_play_badge {
                let badge_txt = format!("{}", track.play_count);
                let badge_w = (badge_txt.len() as f32 * 7.5 + 24.0).max(40.0);
                let badge_rect = egui::Rect::from_center_size(
                    egui::pos2(fav_rect.left() - 6.0 - badge_w * 0.5, rect.center().y),
                    vec2(badge_w, 22.0),
                );
                painter.rect_filled(badge_rect, CornerRadius::same(11), p.badge_bg);
                paint_play(
                    painter,
                    egui::pos2(badge_rect.left() + 9.0, badge_rect.center().y),
                    8.0,
                    p.badge_fg,
                );
                painter.text(
                    egui::pos2(badge_rect.left() + 17.0, badge_rect.center().y),
                    Align2::LEFT_CENTER,
                    &badge_txt,
                    egui::FontId::proportional(11.5),
                    p.badge_fg,
                );
                text_right = badge_rect.left() - 8.0;
            }

            let text_w = (text_right - x).max(40.0);
            let title_col = if is_current { p.accent } else { p.text };
            let title = truncate_text(track.display_title(), (text_w / 7.2) as usize);
            painter.text(
                egui::pos2(x, rect.center().y - 9.0),
                Align2::LEFT_CENTER,
                title,
                egui::FontId::proportional(if density == UiDensity::Compact { 13.5 } else { 14.5 }),
                title_col,
            );

            let meta = format!(
                "{} · {}",
                track.display_artist(),
                format_ms(track.duration_ms)
            );
            let meta_clipped = truncate_text(&meta, (text_w / 6.3) as usize);
            painter.text(
                egui::pos2(x, rect.center().y + 10.0),
                Align2::LEFT_CENTER,
                meta_clipped,
                egui::FontId::proportional(12.0),
                p.text_secondary,
            );

            // Right icons
            paint_heart(
                painter,
                fav_rect.center(),
                15.0,
                if track.favorite { p.accent } else { p.text_muted },
                track.favorite,
            );
            paint_dots_vertical(painter, menu_rect.center(), 15.0, p.text_muted);

            // Hit-testing sub-buttons cleanly
            let fav_resp = ui.interact(fav_rect, ui.id().with(("fav", &track.id)), Sense::click());
            let menu_resp = ui.interact(menu_rect, ui.id().with(("menu", &track.id)), Sense::click());

            if fav_resp.clicked() {
                fav_clicked = true;
            } else if menu_resp.clicked() {
                menu_clicked = true;
            } else if resp.clicked() {
                play_clicked = true;
            }
        });

    (play_clicked, fav_clicked, menu_clicked)
}

pub fn truncate_text(s: &str, max_chars: usize) -> String {
    let max_c = max_chars.max(8);
    let mut chars = s.chars();
    let taken: String = chars.by_ref().take(max_c).collect();
    if chars.next().is_some() {
        format!("{}…", taken.trim_end())
    } else {
        taken
    }
}

/// Primary sort selector bar exposing the user's two requested sorts front-and-center.
pub fn render_sort_bar(app: &mut PulseApp, ui: &mut egui::Ui, p: &Palette) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for mode in SortMode::PRIMARY {
            let active = app.state.settings.sort_mode == mode;
            let label = if active {
                format!("{} {}", mode.label(), app.state.settings.sort_direction.arrow())
            } else {
                mode.label().to_string()
            };
            if pill_chip(ui, &label, active, p).clicked() {
                if active {
                    app.state.settings.sort_direction = app.state.settings.sort_direction.toggle();
                } else {
                    app.state.settings.sort_mode = mode;
                    app.state.settings.sort_direction = SortDirection::Desc;
                }
                app.mark_dirty();
            }
        }
        // Compact cycle button for secondary sorts (Title / Artist / Duration)
        let secondary_active = !matches!(
            app.state.settings.sort_mode,
            SortMode::PlayCount | SortMode::DateAdded
        );
        let more_label = if secondary_active {
            format!(
                "{} {}",
                app.state.settings.sort_mode.short_label(),
                app.state.settings.sort_direction.arrow()
            )
        } else {
            "More ▾".to_string()
        };
        if pill_chip(ui, &more_label, secondary_active, p).clicked() {
            let next = match app.state.settings.sort_mode {
                SortMode::Title => SortMode::Artist,
                SortMode::Artist => SortMode::Duration,
                _ => SortMode::Title,
            };
            app.state.settings.sort_mode = next;
            app.state.settings.sort_direction = if next == SortMode::Duration {
                SortDirection::Desc
            } else {
                SortDirection::Asc
            };
            app.mark_dirty();
        }
    });
}
