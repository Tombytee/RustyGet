use crate::theme::RUST_ORANGE;
use egui::{Color32, IconData, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};
use std::f32::consts::TAU;

/// Draw RustyGet's original Rust-inspired 8-tooth precision gear + download arrow logo
/// using pure vector primitives so it stays razor-sharp at any DPI.
pub fn paint_logo(painter: &Painter, rect: Rect) {
    let center = rect.center();
    let s = rect.width().min(rect.height()) * 0.5;

    // 1. Rounded charcoal squircle badge
    let badge_rounding = (s * 0.40) as u8;
    painter.rect_filled(rect, egui::CornerRadius::same(badge_rounding), Color32::from_rgb(27, 30, 38));
    painter.rect_stroke(
        rect,
        egui::CornerRadius::same(badge_rounding),
        Stroke::new((s * 0.045).max(1.0), Color32::from_rgba_unmultiplied(244, 102, 35, 95)),
        StrokeKind::Inside,
    );

    // 2. 8-tooth chamfered orange gear polygon
    let teeth = 8;
    let steps = teeth * 8;
    let mut outer_pts = Vec::with_capacity(steps);
    for i in 0..steps {
        let ang = (i as f32 / steps as f32) * TAU - std::f32::consts::FRAC_PI_2;
        let wave = (ang * teeth as f32).cos();
        let tooth = ((wave + 0.22) / 0.56).clamp(0.0, 1.0);
        let smooth = tooth * tooth * (3.0 - 2.0 * tooth);
        let r = s * (0.58 + 0.145 * smooth);
        outer_pts.push(Pos2::new(center.x + ang.cos() * r, center.y + ang.sin() * r));
    }
    painter.add(egui::Shape::convex_polygon(
        outer_pts,
        RUST_ORANGE,
        Stroke::NONE,
    ));

    // Subtle upper highlight ring for machined metal feel
    painter.circle_stroke(
        center,
        s * 0.50,
        Stroke::new((s * 0.07).max(1.0), Color32::from_rgba_unmultiplied(255, 165, 110, 80)),
    );

    // 3. Dark inner core recess
    painter.circle_filled(center, s * 0.39, Color32::from_rgb(23, 25, 32));
    painter.circle_stroke(
        center,
        s * 0.39,
        Stroke::new((s * 0.03).max(0.8), Color32::from_rgba_unmultiplied(255, 158, 96, 115)),
    );

    // 4. Crisp white geometric download arrow
    let stroke_w = (s * 0.105).max(1.4);
    let arrow_col = Color32::from_rgb(250, 251, 253);
    let top = Pos2::new(center.x, center.y - s * 0.21);
    let tip = Pos2::new(center.x, center.y + s * 0.14);
    let left = Pos2::new(center.x - s * 0.16, center.y + s * 0.0);
    let right = Pos2::new(center.x + s * 0.16, center.y + s * 0.0);

    painter.line_segment([top, tip], Stroke::new(stroke_w, arrow_col));
    painter.line_segment([left, tip], Stroke::new(stroke_w, arrow_col));
    painter.line_segment([right, tip], Stroke::new(stroke_w, arrow_col));
    painter.circle_filled(top, stroke_w * 0.48, arrow_col);
    painter.circle_filled(left, stroke_w * 0.48, arrow_col);
    painter.circle_filled(right, stroke_w * 0.48, arrow_col);
    painter.circle_filled(tip, stroke_w * 0.48, arrow_col);

    // 5. Sleek Rust-orange dock bar under arrow
    let dock_rect = Rect::from_center_size(
        Pos2::new(center.x, center.y + s * 0.255),
        Vec2::new(s * 0.38, (s * 0.072).max(1.6)),
    );
    painter.rect_filled(dock_rect, egui::CornerRadius::same(2), Color32::from_rgb(255, 138, 72));
}

/// Generate a crisp 48x48 RGBA window icon procedurally (zero image crate bloat).
pub fn window_icon_data() -> IconData {
    let size = 48usize;
    let mut rgba = vec![0u8; size * size * 4];

    let clamp = |x: f32, a: f32, b: f32| x.max(a).min(b);
    let smoothstep = |e0: f32, e1: f32, x: f32| {
        let t = clamp((x - e0) / (e1 - e0), 0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let mix = |dst: [f32; 4], src: [f32; 4]| -> [f32; 4] {
        let sa = src[3];
        let da = dst[3];
        let oa = sa + da * (1.0 - sa);
        if oa <= 1e-6 {
            return [0.0; 4];
        }
        [
            (src[0] * sa + dst[0] * da * (1.0 - sa)) / oa,
            (src[1] * sa + dst[1] * da * (1.0 - sa)) / oa,
            (src[2] * sa + dst[2] * da * (1.0 - sa)) / oa,
            oa,
        ]
    };
    let sdf_rbox = |px: f32, py: f32, bx: f32, by: f32, r: f32| -> f32 {
        let dx = px.abs() - bx + r;
        let dy = py.abs() - by + r;
        dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r
    };
    let sdf_seg = |px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32| -> f32 {
        let pax = px - ax;
        let pay = py - ay;
        let bax = bx - ax;
        let bay = by - ay;
        let h = clamp((pax * bax + pay * bay) / (bax * bax + bay * bay), 0.0, 1.0);
        (pax - bax * h).hypot(pay - bay * h)
    };

    for y in 0..size {
        for x in 0..size {
            let mut acc = [0.0f32; 4];
            let ss = 2;
            for sy in 0..ss {
                let py = ((y as f32 + (sy as f32 + 0.5) / ss as f32) / size as f32) * 2.0 - 1.0;
                for sx in 0..ss {
                    let px = ((x as f32 + (sx as f32 + 0.5) / ss as f32) / size as f32) * 2.0 - 1.0;
                    let mut col = [0.0f32; 4];
                    let aa = 0.03;

                    let d_bg = sdf_rbox(px, py, 0.94, 0.94, 0.38);
                    let a_bg = 1.0 - smoothstep(-aa, aa, d_bg);
                    if a_bg > 0.0 {
                        let g = clamp((py + 1.0) * 0.5, 0.0, 1.0);
                        col = mix(
                            col,
                            [0.145 * (1.0 - g) + 0.085 * g, 0.158 * (1.0 - g) + 0.092 * g, 0.198 * (1.0 - g) + 0.115 * g, a_bg],
                        );
                    }

                    let r = px.hypot(py);
                    let ang = py.atan2(px);
                    let tooth = smoothstep(-0.22, 0.34, (ang * 8.0).cos());
                    let d_gear = (r - (0.60 + 0.135 * tooth)).max(0.39 - r);
                    let a_gear = 1.0 - smoothstep(-aa, aa, d_gear);
                    if a_gear > 0.0 {
                        let gt = clamp((py + 0.72) / 1.44, 0.0, 1.0);
                        col = mix(col, [1.0 - 0.20 * gt, 0.52 - 0.24 * gt, 0.24 - 0.18 * gt, a_gear]);
                    }

                    let d_shaft = sdf_rbox(px, py + 0.055, 0.056, 0.168, 0.032);
                    let d_c1 = sdf_seg(px, py, -0.17, 0.015, 0.0, 0.165) - 0.052;
                    let d_c2 = sdf_seg(px, py, 0.17, 0.015, 0.0, 0.165) - 0.052;
                    let a_arr = 1.0 - smoothstep(-aa, aa, d_shaft.min(d_c1).min(d_c2));
                    if a_arr > 0.0 {
                        col = mix(col, [0.985, 0.988, 0.995, a_arr]);
                    }

                    let d_dock = sdf_rbox(px, py - 0.258, 0.195, 0.034, 0.026);
                    let a_dock = 1.0 - smoothstep(-aa, aa, d_dock);
                    if a_dock > 0.0 {
                        col = mix(col, [1.0, 0.54, 0.28, a_dock]);
                    }

                    for i in 0..4 {
                        acc[i] += col[i];
                    }
                }
            }
            let n = (ss * ss) as f32;
            let idx = (y * size + x) * 4;
            for i in 0..4 {
                rgba[idx + i] = (clamp(acc[i] / n, 0.0, 1.0) * 255.0 + 0.5) as u8;
            }
        }
    }

    IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}
