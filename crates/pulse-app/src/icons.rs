use egui::{pos2, vec2, Color32, CornerRadius, Painter, Pos2, Rect, Shape, Stroke};
use crate::theme::artwork_colors;

/// Draws crisp minimal vector icons using egui's Painter (0 KB icon-font overhead!).
pub fn paint_play(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let r = size * 0.45;
    let pts = vec![
        pos2(center.x - r * 0.65, center.y - r),
        pos2(center.x + r, center.y),
        pos2(center.x - r * 0.65, center.y + r),
    ];
    painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
}

pub fn paint_pause(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let w = size * 0.22;
    let h = size * 0.78;
    let gap = size * 0.16;
    let left = Rect::from_center_size(pos2(center.x - gap - w * 0.5, center.y), vec2(w, h));
    let right = Rect::from_center_size(pos2(center.x + gap + w * 0.5, center.y), vec2(w, h));
    painter.rect_filled(left, CornerRadius::same(2), color);
    painter.rect_filled(right, CornerRadius::same(2), color);
}

pub fn paint_next(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let r = size * 0.36;
    let pts = vec![
        pos2(center.x - r * 0.9, center.y - r),
        pos2(center.x + r * 0.55, center.y),
        pos2(center.x - r * 0.9, center.y + r),
    ];
    painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
    let bar = Rect::from_center_size(pos2(center.x + r * 0.85, center.y), vec2(size * 0.13, r * 2.0));
    painter.rect_filled(bar, CornerRadius::same(1), color);
}

pub fn paint_prev(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let r = size * 0.36;
    let pts = vec![
        pos2(center.x + r * 0.9, center.y - r),
        pos2(center.x - r * 0.55, center.y),
        pos2(center.x + r * 0.9, center.y + r),
    ];
    painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
    let bar = Rect::from_center_size(pos2(center.x - r * 0.85, center.y), vec2(size * 0.13, r * 2.0));
    painter.rect_filled(bar, CornerRadius::same(1), color);
}

pub fn paint_heart(painter: &Painter, center: Pos2, size: f32, color: Color32, filled: bool) {
    let s = size * 0.42;
    let mut pts = Vec::with_capacity(20);
    for i in 0..20 {
        let t = (i as f32 / 20.0) * std::f32::consts::TAU;
        let x = 16.0 * t.sin().powi(3);
        let y = -(13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos());
        pts.push(pos2(center.x + x * s / 16.0, center.y + y * s / 16.0 + s * 0.05));
    }
    if filled {
        painter.add(Shape::convex_polygon(pts, color, Stroke::NONE));
    } else {
        painter.add(Shape::closed_line(pts, Stroke::new(1.7, color)));
    }
}

pub fn paint_shuffle(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let s = size * 0.42;
    let st = Stroke::new(1.7, color);
    painter.line_segment([pos2(center.x - s, center.y - s * 0.55), pos2(center.x - s * 0.25, center.y - s * 0.55)], st);
    painter.line_segment([pos2(center.x - s * 0.25, center.y - s * 0.55), pos2(center.x + s * 0.35, center.y + s * 0.55)], st);
    painter.line_segment([pos2(center.x + s * 0.35, center.y + s * 0.55), pos2(center.x + s, center.y + s * 0.55)], st);
    painter.line_segment([pos2(center.x - s, center.y + s * 0.55), pos2(center.x - s * 0.25, center.y + s * 0.55)], st);
    painter.line_segment([pos2(center.x - s * 0.25, center.y + s * 0.55), pos2(center.x + s * 0.35, center.y - s * 0.55)], st);
    painter.line_segment([pos2(center.x + s * 0.35, center.y - s * 0.55), pos2(center.x + s, center.y - s * 0.55)], st);
    // Arrowheads
    painter.line_segment([pos2(center.x + s * 0.65, center.y - s * 0.9), pos2(center.x + s, center.y - s * 0.55)], st);
    painter.line_segment([pos2(center.x + s * 0.65, center.y - s * 0.2), pos2(center.x + s, center.y - s * 0.55)], st);
    painter.line_segment([pos2(center.x + s * 0.65, center.y + s * 0.2), pos2(center.x + s, center.y + s * 0.55)], st);
    painter.line_segment([pos2(center.x + s * 0.65, center.y + s * 0.9), pos2(center.x + s, center.y + s * 0.55)], st);
}

pub fn paint_repeat(painter: &Painter, center: Pos2, size: f32, color: Color32, is_one: bool) {
    let r = Rect::from_center_size(center, vec2(size * 0.82, size * 0.58));
    painter.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.7, color), egui::StrokeKind::Middle);
    // Tiny directional arrow tick top-right
    painter.line_segment(
        [pos2(r.right() - size * 0.16, r.top() - size * 0.14), pos2(r.right(), r.top())],
        Stroke::new(1.7, color),
    );
    if is_one {
        painter.text(
            center,
            egui::Align2::CENTER_CENTER,
            "1",
            egui::FontId::proportional(size * 0.42),
            color,
        );
    }
}

pub fn paint_search(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let r = size * 0.28;
    let c = pos2(center.x - size * 0.08, center.y - size * 0.08);
    painter.circle_stroke(c, r, Stroke::new(1.8, color));
    let handle_start = pos2(c.x + r * 0.72, c.y + r * 0.72);
    let handle_end = pos2(center.x + size * 0.38, center.y + size * 0.38);
    painter.line_segment([handle_start, handle_end], Stroke::new(2.0, color));
}

pub fn paint_home(painter: &Painter, center: Pos2, size: f32, color: Color32, active: bool) {
    let s = size * 0.44;
    let roof = vec![
        pos2(center.x - s, center.y - s * 0.05),
        pos2(center.x, center.y - s * 0.92),
        pos2(center.x + s, center.y - s * 0.05),
    ];
    let body = Rect::from_min_max(
        pos2(center.x - s * 0.72, center.y - s * 0.08),
        pos2(center.x + s * 0.72, center.y + s * 0.85),
    );
    if active {
        painter.add(Shape::convex_polygon(roof, color, Stroke::NONE));
        painter.rect_filled(body, CornerRadius::same(2), color);
    } else {
        painter.add(Shape::line(roof, Stroke::new(1.7, color)));
        painter.rect_stroke(body, CornerRadius::same(2), Stroke::new(1.7, color), egui::StrokeKind::Middle);
    }
}

pub fn paint_explore(painter: &Painter, center: Pos2, size: f32, color: Color32, active: bool) {
    let r = size * 0.42;
    if active {
        painter.circle_filled(center, r, color);
        let d = vec![
            pos2(center.x, center.y - r * 0.55),
            pos2(center.x + r * 0.35, center.y),
            pos2(center.x, center.y + r * 0.55),
            pos2(center.x - r * 0.35, center.y),
        ];
        painter.add(Shape::convex_polygon(d, Color32::from_rgb(10, 10, 10), Stroke::NONE));
    } else {
        painter.circle_stroke(center, r, Stroke::new(1.7, color));
        let d = vec![
            pos2(center.x, center.y - r * 0.55),
            pos2(center.x + r * 0.3, center.y),
            pos2(center.x, center.y + r * 0.55),
            pos2(center.x - r * 0.3, center.y),
        ];
        painter.add(Shape::closed_line(d, Stroke::new(1.5, color)));
    }
}

pub fn paint_library(painter: &Painter, center: Pos2, size: f32, color: Color32, active: bool) {
    let s = size * 0.42;
    let st = Stroke::new(if active { 2.4 } else { 1.7 }, color);
    painter.line_segment([pos2(center.x - s * 0.85, center.y - s * 0.65), pos2(center.x + s * 0.85, center.y - s * 0.65)], st);
    painter.line_segment([pos2(center.x - s * 0.85, center.y), pos2(center.x + s * 0.85, center.y)], st);
    painter.line_segment([pos2(center.x - s * 0.85, center.y + s * 0.65), pos2(center.x + s * 0.25, center.y + s * 0.65)], st);
    painter.circle_filled(pos2(center.x + s * 0.62, center.y + s * 0.62), s * 0.22, color);
}

pub fn paint_sync(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let r = size * 0.36;
    let st = Stroke::new(1.8, color);
    let mut arc1 = Vec::new();
    let mut arc2 = Vec::new();
    for i in 0..10 {
        let a1 = -0.3 + (i as f32 / 9.0) * 2.2;
        let a2 = std::f32::consts::PI - 0.3 + (i as f32 / 9.0) * 2.2;
        arc1.push(pos2(center.x + r * a1.cos(), center.y + r * a1.sin()));
        arc2.push(pos2(center.x + r * a2.cos(), center.y + r * a2.sin()));
    }
    painter.add(Shape::line(arc1, st));
    painter.add(Shape::line(arc2, st));
    painter.circle_filled(pos2(center.x + r * 0.95, center.y - r * 0.28), 2.1, color);
    painter.circle_filled(pos2(center.x - r * 0.95, center.y + r * 0.28), 2.1, color);
}

pub fn paint_settings(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let r_out = size * 0.4;
    let r_in = size * 0.16;
    painter.circle_stroke(center, r_out * 0.72, Stroke::new(1.8, color));
    painter.circle_stroke(center, r_in, Stroke::new(1.6, color));
    for i in 0..6 {
        let a = (i as f32 / 6.0) * std::f32::consts::TAU;
        let p0 = pos2(center.x + a.cos() * r_out * 0.78, center.y + a.sin() * r_out * 0.78);
        let p1 = pos2(center.x + a.cos() * r_out * 1.05, center.y + a.sin() * r_out * 1.05);
        painter.line_segment([p0, p1], Stroke::new(2.2, color));
    }
}

pub fn paint_chevron_down(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let s = size * 0.36;
    painter.add(Shape::line(
        vec![
            pos2(center.x - s, center.y - s * 0.4),
            pos2(center.x, center.y + s * 0.45),
            pos2(center.x + s, center.y - s * 0.4),
        ],
        Stroke::new(2.0, color),
    ));
}

pub fn paint_dots_vertical(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let d = size * 0.28;
    let r = (size * 0.085).max(1.6);
    painter.circle_filled(pos2(center.x, center.y - d), r, color);
    painter.circle_filled(center, r, color);
    painter.circle_filled(pos2(center.x, center.y + d), r, color);
}

/// Crisp music artwork tile with smooth diagonal shading & waveform/disc motif.
pub fn paint_artwork_tile(
    painter: &Painter,
    rect: Rect,
    hue: f32,
    title: &str,
    radius: u8,
    is_playing: bool,
    accent: Color32,
) {
    let (c1, c2) = artwork_colors(hue);
    let cr = CornerRadius::same(radius);
    painter.rect_filled(rect, cr, c2);
    // Upper diagonal highlight panel for depth
    let inner = rect.shrink(1.0);
    let top_rect = Rect::from_min_max(inner.min, pos2(inner.right(), inner.top() + inner.height() * 0.62));
    painter.rect_filled(top_rect, cr, c1);
    let sheen = Color32::from_rgba_unmultiplied(255, 255, 255, 22);
    painter.circle_filled(
        pos2(rect.left() + rect.width() * 0.78, rect.top() + rect.height() * 0.22),
        rect.width() * 0.42,
        sheen,
    );

    if is_playing {
        // Live mini equalizer bars
        let bar_w = (rect.width() * 0.1).max(2.5);
        let gap = bar_w * 0.7;
        let base_y = rect.center().y + rect.height() * 0.22;
        let heights = [0.28, 0.48, 0.34];
        for (idx, h_frac) in heights.iter().enumerate() {
            let x = rect.center().x + (idx as f32 - 1.0) * (bar_w + gap);
            let h = rect.height() * h_frac;
            let bar = Rect::from_center_size(pos2(x, base_y - h * 0.5), vec2(bar_w, h));
            painter.rect_filled(bar, CornerRadius::same(2), Color32::WHITE);
        }
        painter.rect_stroke(rect, cr, Stroke::new(1.5, accent), egui::StrokeKind::Inside);
    } else {
        // Minimal clean monogram from track title
        let ch = title
            .chars()
            .find(|c| c.is_alphanumeric())
            .unwrap_or('♪')
            .to_ascii_uppercase()
            .to_string();
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            ch,
            egui::FontId::proportional((rect.height() * 0.42).clamp(13.0, 56.0)),
            Color32::from_rgba_unmultiplied(255, 255, 255, 215),
        );
    }
}

/// Brand Pulse Music emblem (YT Music inspired rounded badge with soundwave).
pub fn paint_brand_logo(painter: &Painter, center: Pos2, size: f32, accent: Color32) {
    painter.circle_filled(center, size * 0.5, accent);
    let r = size * 0.28;
    painter.circle_stroke(center, r, Stroke::new(1.6, Color32::WHITE));
    paint_play(painter, pos2(center.x + 1.0, center.y), size * 0.36, Color32::WHITE);
}
