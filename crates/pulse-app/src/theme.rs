use egui::{Color32, Context, CornerRadius, Stroke, Style, Visuals};
use pulse_core::{UiDensity, UiTheme};

/// Authentic dark-mode-only design tokens inspired by YouTube Music.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    /// Main screen canvas (always very dark).
    pub bg: Color32,
    /// Slightly lifted surface (mini-player, bottom sheet, cards).
    pub surface: Color32,
    /// Elevated chip / input / active card surface.
    pub surface_elevated: Color32,
    /// Subtle hairline border / divider.
    pub divider: Color32,
    /// Primary brand accent.
    pub accent: Color32,
    /// Muted accent fill for selected chips & badges.
    pub accent_soft: Color32,
    /// Text sitting directly on top of `accent`.
    pub on_accent: Color32,
    /// High-contrast primary text.
    pub text: Color32,
    /// Secondary metadata text (artist, album, duration).
    pub text_secondary: Color32,
    /// Tertiary muted text (captions, subtle counters).
    pub text_muted: Color32,
    /// Play-count badge background.
    pub badge_bg: Color32,
    /// Play-count badge text.
    pub badge_fg: Color32,
    /// Success tint (Xiaomi sync matched / active state).
    pub success: Color32,
    /// Warning tint (A-B loop / sleep timer active).
    pub warning: Color32,
    /// Scrim overlay behind sheets/modals.
    pub scrim: Color32,
}

pub fn palette_for(theme: UiTheme) -> Palette {
    match theme {
        UiTheme::YtMusic => Palette {
            bg: Color32::from_rgb(3, 3, 3),
            surface: Color32::from_rgb(18, 18, 18),
            surface_elevated: Color32::from_rgb(33, 33, 33),
            divider: Color32::from_rgb(40, 40, 40),
            accent: Color32::from_rgb(255, 0, 51),
            accent_soft: Color32::from_rgba_unmultiplied(255, 0, 51, 38),
            on_accent: Color32::WHITE,
            text: Color32::from_rgb(255, 255, 255),
            text_secondary: Color32::from_rgb(170, 170, 170),
            text_muted: Color32::from_rgb(115, 115, 115),
            badge_bg: Color32::from_rgb(38, 22, 26),
            badge_fg: Color32::from_rgb(255, 92, 119),
            success: Color32::from_rgb(46, 204, 113),
            warning: Color32::from_rgb(255, 193, 7),
            scrim: Color32::from_rgba_unmultiplied(0, 0, 0, 195),
        },
        UiTheme::OledPitch => Palette {
            bg: Color32::from_rgb(0, 0, 0),
            surface: Color32::from_rgb(10, 10, 10),
            surface_elevated: Color32::from_rgb(24, 24, 24),
            divider: Color32::from_rgb(32, 32, 32),
            accent: Color32::from_rgb(244, 244, 245),
            accent_soft: Color32::from_rgba_unmultiplied(244, 244, 245, 32),
            on_accent: Color32::from_rgb(0, 0, 0),
            text: Color32::from_rgb(255, 255, 255),
            text_secondary: Color32::from_rgb(161, 161, 170),
            text_muted: Color32::from_rgb(105, 105, 112),
            badge_bg: Color32::from_rgb(26, 26, 28),
            badge_fg: Color32::from_rgb(244, 244, 245),
            success: Color32::from_rgb(52, 211, 153),
            warning: Color32::from_rgb(251, 191, 36),
            scrim: Color32::from_rgba_unmultiplied(0, 0, 0, 215),
        },
        UiTheme::MidnightSlate => Palette {
            bg: Color32::from_rgb(10, 14, 26),
            surface: Color32::from_rgb(18, 24, 42),
            surface_elevated: Color32::from_rgb(29, 39, 64),
            divider: Color32::from_rgb(40, 52, 82),
            accent: Color32::from_rgb(91, 157, 255),
            accent_soft: Color32::from_rgba_unmultiplied(91, 157, 255, 42),
            on_accent: Color32::from_rgb(8, 12, 24),
            text: Color32::from_rgb(241, 245, 255),
            text_secondary: Color32::from_rgb(154, 168, 199),
            text_muted: Color32::from_rgb(102, 117, 150),
            badge_bg: Color32::from_rgb(24, 42, 74),
            badge_fg: Color32::from_rgb(125, 180, 255),
            success: Color32::from_rgb(52, 211, 153),
            warning: Color32::from_rgb(251, 191, 36),
            scrim: Color32::from_rgba_unmultiplied(4, 8, 18, 200),
        },
        UiTheme::CompactStudio => Palette {
            bg: Color32::from_rgb(16, 16, 18),
            surface: Color32::from_rgb(25, 25, 28),
            surface_elevated: Color32::from_rgb(38, 38, 43),
            divider: Color32::from_rgb(50, 50, 56),
            accent: Color32::from_rgb(245, 166, 35),
            accent_soft: Color32::from_rgba_unmultiplied(245, 166, 35, 38),
            on_accent: Color32::from_rgb(18, 14, 8),
            text: Color32::from_rgb(247, 244, 238),
            text_secondary: Color32::from_rgb(176, 171, 162),
            text_muted: Color32::from_rgb(120, 116, 110),
            badge_bg: Color32::from_rgb(44, 34, 18),
            badge_fg: Color32::from_rgb(255, 188, 76),
            success: Color32::from_rgb(74, 222, 128),
            warning: Color32::from_rgb(250, 204, 21),
            scrim: Color32::from_rgba_unmultiplied(8, 8, 10, 200),
        },
    }
}

pub fn apply_theme(ctx: &Context, theme: UiTheme, density: UiDensity) {
    let p = palette_for(theme);
    let mut visuals = Visuals::dark();
    visuals.panel_fill = p.bg;
    visuals.window_fill = p.surface;
    visuals.faint_bg_color = p.surface;
    visuals.extreme_bg_color = p.bg;
    visuals.override_text_color = Some(p.text);
    visuals.hyperlink_color = p.accent;
    visuals.selection.bg_fill = p.accent_soft;
    visuals.selection.stroke = Stroke::new(1.0, p.accent);

    let r = if density == UiDensity::Compact { 6 } else { 10 };
    visuals.widgets.noninteractive.bg_fill = p.surface;
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.divider);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(r);

    visuals.widgets.inactive.bg_fill = p.surface_elevated;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.inactive.bg_stroke = Stroke::NONE;
    visuals.widgets.inactive.corner_radius = CornerRadius::same(r);

    visuals.widgets.hovered.bg_fill = p.surface_elevated;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.divider);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(r);

    visuals.widgets.active.bg_fill = p.accent;
    visuals.widgets.active.fg_stroke = Stroke::new(1.5, p.on_accent);
    visuals.widgets.active.bg_stroke = Stroke::NONE;
    visuals.widgets.active.corner_radius = CornerRadius::same(r);

    let mut style = Style {
        visuals,
        ..Default::default()
    };
    style.spacing.item_spacing = if density == UiDensity::Compact {
        egui::vec2(6.0, 4.0)
    } else {
        egui::vec2(8.0, 8.0)
    };
    style.spacing.button_padding = if density == UiDensity::Compact {
        egui::vec2(10.0, 6.0)
    } else {
        egui::vec2(12.0, 8.0)
    };
    style.spacing.scroll.floating = true;
    style.spacing.scroll.bar_width = 3.0;
    ctx.set_style(style);
}

/// Deterministic rich dark artwork gradient color pair from track hue (0..360).
pub fn artwork_colors(hue: f32) -> (Color32, Color32) {
    let c1 = hsl_to_rgb(hue, 0.62, 0.34);
    let c2 = hsl_to_rgb((hue + 48.0) % 360.0, 0.55, 0.16);
    (c1, c2)
}

pub fn hsl_to_rgb(h: f32, s: f32, l: f32) -> Color32 {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = (h % 360.0) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r1, g1, b1) = if hp < 1.0 {
        (c, x, 0.0)
    } else if hp < 2.0 {
        (x, c, 0.0)
    } else if hp < 3.0 {
        (0.0, c, x)
    } else if hp < 4.0 {
        (0.0, x, c)
    } else if hp < 5.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    let m = l - c / 2.0;
    Color32::from_rgb(
        ((r1 + m).clamp(0.0, 1.0) * 255.0) as u8,
        ((g1 + m).clamp(0.0, 1.0) * 255.0) as u8,
        ((b1 + m).clamp(0.0, 1.0) * 255.0) as u8,
    )
}
