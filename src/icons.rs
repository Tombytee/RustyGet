use egui::{Color32, Painter, Pos2, Rect, Stroke, Vec2};

/// Crisp custom vector icons drawn directly via `egui::Painter`.
/// Zero dependency on Unicode emoji fonts that break on minimal Windows 10 systems.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Search,
    Download,
    History,
    Star,
    StarFilled,
    Settings,
    Copy,
    Check,
    Close,
    Trash,
    Refresh,
    Folder,
    ExternalLink,
    ShieldCheck,
    Warning,
    Cpu,
    Windows,
    Package,
    Clipboard,
    Sun,
    Moon,
    Monitor,
    Sparkle,
    Info,
    Globe,
}

/// Paint an icon centered inside `rect` with stroke/fill color `color`.
pub fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.42;
    let sw = (s * 0.22).max(1.3);
    let st = Stroke::new(sw, color);

    match icon {
        Icon::Search => {
            let center = Pos2::new(c.x - s * 0.16, c.y - s * 0.16);
            painter.circle_stroke(center, s * 0.58, st);
            painter.line_segment(
                [
                    Pos2::new(center.x + s * 0.42, center.y + s * 0.42),
                    Pos2::new(c.x + s * 0.85, c.y + s * 0.85),
                ],
                st,
            );
        }
        Icon::Download => {
            let top = Pos2::new(c.x, c.y - s * 0.78);
            let tip = Pos2::new(c.x, c.y + s * 0.34);
            painter.line_segment([top, tip], st);
            painter.line_segment([Pos2::new(c.x - s * 0.46, c.y - s * 0.08), tip], st);
            painter.line_segment([Pos2::new(c.x + s * 0.46, c.y - s * 0.08), tip], st);
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.75, c.y + s * 0.78),
                    Pos2::new(c.x + s * 0.75, c.y + s * 0.78),
                ],
                st,
            );
        }
        Icon::History => {
            painter.circle_stroke(c, s * 0.82, st);
            painter.line_segment([c, Pos2::new(c.x, c.y - s * 0.46)], st);
            painter.line_segment([c, Pos2::new(c.x + s * 0.36, c.y + s * 0.18)], st);
        }
        Icon::Star | Icon::StarFilled => {
            let mut pts = Vec::with_capacity(10);
            for i in 0..10 {
                let ang = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 10.0;
                let r = if i % 2 == 0 { s * 0.94 } else { s * 0.42 };
                pts.push(Pos2::new(c.x + ang.cos() * r, c.y + ang.sin() * r));
            }
            if icon == Icon::StarFilled {
                painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
            } else {
                pts.push(pts[0]);
                painter.add(egui::Shape::line(pts, st));
            }
        }
        Icon::Settings => {
            painter.circle_stroke(c, s * 0.38, st);
            painter.circle_stroke(c, s * 0.72, Stroke::new(sw * 0.85, color));
            for i in 0..6 {
                let ang = i as f32 * std::f32::consts::TAU / 6.0;
                let p0 = Pos2::new(c.x + ang.cos() * s * 0.68, c.y + ang.sin() * s * 0.68);
                let p1 = Pos2::new(c.x + ang.cos() * s * 0.98, c.y + ang.sin() * s * 0.98);
                painter.line_segment([p0, p1], st);
            }
        }
        Icon::Copy => {
            let back = Rect::from_min_max(
                Pos2::new(c.x - s * 0.75, c.y - s * 0.78),
                Pos2::new(c.x + s * 0.25, c.y + s * 0.28),
            );
            let front = Rect::from_min_max(
                Pos2::new(c.x - s * 0.25, c.y - s * 0.28),
                Pos2::new(c.x + s * 0.75, c.y + s * 0.78),
            );
            painter.rect_stroke(back, egui::CornerRadius::same(2), st, egui::StrokeKind::Middle);
            painter.rect_stroke(front, egui::CornerRadius::same(2), st, egui::StrokeKind::Middle);
        }
        Icon::Check => {
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.72, c.y + s * 0.05),
                    Pos2::new(c.x - s * 0.16, c.y + s * 0.56),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.16, c.y + s * 0.56),
                    Pos2::new(c.x + s * 0.78, c.y - s * 0.52),
                ],
                st,
            );
        }
        Icon::Close => {
            let d = s * 0.64;
            painter.line_segment([Pos2::new(c.x - d, c.y - d), Pos2::new(c.x + d, c.y + d)], st);
            painter.line_segment([Pos2::new(c.x + d, c.y - d), Pos2::new(c.x - d, c.y + d)], st);
        }
        Icon::Trash => {
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.78, c.y - s * 0.52),
                    Pos2::new(c.x + s * 0.78, c.y - s * 0.52),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.28, c.y - s * 0.80),
                    Pos2::new(c.x + s * 0.28, c.y - s * 0.80),
                ],
                st,
            );
            let body = Rect::from_min_max(
                Pos2::new(c.x - s * 0.56, c.y - s * 0.42),
                Pos2::new(c.x + s * 0.56, c.y + s * 0.82),
            );
            painter.rect_stroke(body, egui::CornerRadius::same(2), st, egui::StrokeKind::Middle);
        }
        Icon::Refresh => {
            let r = s * 0.72;
            let pts: Vec<Pos2> = (0..18)
                .map(|i| {
                    let ang = 0.45 + (i as f32 / 17.0) * (std::f32::consts::TAU - 1.1);
                    Pos2::new(c.x + ang.cos() * r, c.y + ang.sin() * r)
                })
                .collect();
            let end = *pts.last().unwrap();
            painter.add(egui::Shape::line(pts, st));
            painter.line_segment([end, Pos2::new(end.x - s * 0.34, end.y - s * 0.08)], st);
            painter.line_segment([end, Pos2::new(end.x + s * 0.05, end.y - s * 0.36)], st);
        }
        Icon::Folder => {
            let body = Rect::from_min_max(
                Pos2::new(c.x - s * 0.84, c.y - s * 0.38),
                Pos2::new(c.x + s * 0.84, c.y + s * 0.72),
            );
            painter.rect_stroke(body, egui::CornerRadius::same(2), st, egui::StrokeKind::Middle);
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.84, c.y - s * 0.38),
                    Pos2::new(c.x - s * 0.62, c.y - s * 0.68),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.62, c.y - s * 0.68),
                    Pos2::new(c.x - s * 0.12, c.y - s * 0.68),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.12, c.y - s * 0.68),
                    Pos2::new(c.x + s * 0.08, c.y - s * 0.38),
                ],
                st,
            );
        }
        Icon::ExternalLink => {
            let box_r = Rect::from_min_max(
                Pos2::new(c.x - s * 0.76, c.y - s * 0.36),
                Pos2::new(c.x + s * 0.36, c.y + s * 0.76),
            );
            painter.rect_stroke(box_r, egui::CornerRadius::same(2), st, egui::StrokeKind::Middle);
            let tip = Pos2::new(c.x + s * 0.78, c.y - s * 0.78);
            painter.line_segment([Pos2::new(c.x - s * 0.08, c.y + s * 0.08), tip], st);
            painter.line_segment([Pos2::new(c.x + s * 0.24, c.y - s * 0.78), tip], st);
            painter.line_segment([Pos2::new(c.x + s * 0.78, c.y - s * 0.24), tip], st);
        }
        Icon::ShieldCheck => {
            let pts = vec![
                Pos2::new(c.x, c.y - s * 0.88),
                Pos2::new(c.x + s * 0.72, c.y - s * 0.56),
                Pos2::new(c.x + s * 0.62, c.y + s * 0.16),
                Pos2::new(c.x, c.y + s * 0.88),
                Pos2::new(c.x - s * 0.62, c.y + s * 0.16),
                Pos2::new(c.x - s * 0.72, c.y - s * 0.56),
                Pos2::new(c.x, c.y - s * 0.88),
            ];
            painter.add(egui::Shape::line(pts, st));
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.28, c.y + s * 0.02),
                    Pos2::new(c.x - s * 0.04, c.y + s * 0.28),
                ],
                st,
            );
            painter.line_segment(
                [
                    Pos2::new(c.x - s * 0.04, c.y + s * 0.28),
                    Pos2::new(c.x + s * 0.34, c.y - s * 0.22),
                ],
                st,
            );
        }
        Icon::Warning => {
            let pts = vec![
                Pos2::new(c.x, c.y - s * 0.82),
                Pos2::new(c.x + s * 0.86, c.y + s * 0.74),
                Pos2::new(c.x - s * 0.86, c.y + s * 0.74),
                Pos2::new(c.x, c.y - s * 0.82),
            ];
            painter.add(egui::Shape::line(pts, st));
            painter.line_segment(
                [Pos2::new(c.x, c.y - s * 0.26), Pos2::new(c.x, c.y + s * 0.28)],
                st,
            );
            painter.circle_filled(Pos2::new(c.x, c.y + s * 0.52), sw * 0.62, color);
        }
        Icon::Cpu => {
            let chip = Rect::from_center_size(c, Vec2::splat(s * 1.1));
            painter.rect_stroke(chip, egui::CornerRadius::same(2), st, egui::StrokeKind::Middle);
            for off in [-0.30f32, 0.30] {
                painter.line_segment(
                    [Pos2::new(c.x + off * s, chip.top()), Pos2::new(c.x + off * s, chip.top() - s * 0.34)],
                    st,
                );
                painter.line_segment(
                    [Pos2::new(c.x + off * s, chip.bottom()), Pos2::new(c.x + off * s, chip.bottom() + s * 0.34)],
                    st,
                );
                painter.line_segment(
                    [Pos2::new(chip.left(), c.y + off * s), Pos2::new(chip.left() - s * 0.34, c.y + off * s)],
                    st,
                );
                painter.line_segment(
                    [Pos2::new(chip.right(), c.y + off * s), Pos2::new(chip.right() + s * 0.34, c.y + off * s)],
                    st,
                );
            }
        }
        Icon::Windows => {
            let gap = s * 0.14;
            let q = s * 0.64;
            for (dx, dy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let min_x = if dx < 0.0 { c.x - gap * 0.5 - q } else { c.x + gap * 0.5 };
                let min_y = if dy < 0.0 { c.y - gap * 0.5 - q } else { c.y + gap * 0.5 };
                let r = Rect::from_min_size(Pos2::new(min_x, min_y), Vec2::splat(q));
                painter.rect_filled(r, egui::CornerRadius::same(1), color);
            }
        }
        Icon::Package => {
            let box_r = Rect::from_center_size(c, Vec2::new(s * 1.5, s * 1.4));
            painter.rect_stroke(box_r, egui::CornerRadius::same(2), st, egui::StrokeKind::Middle);
            painter.line_segment(
                [Pos2::new(box_r.left(), c.y - s * 0.2), Pos2::new(box_r.right(), c.y - s * 0.2)],
                st,
            );
            painter.line_segment(
                [Pos2::new(c.x, box_r.top()), Pos2::new(c.x, c.y - s * 0.2)],
                st,
            );
        }
        Icon::Clipboard => {
            let body = Rect::from_min_max(
                Pos2::new(c.x - s * 0.64, c.y - s * 0.56),
                Pos2::new(c.x + s * 0.64, c.y + s * 0.84),
            );
            painter.rect_stroke(body, egui::CornerRadius::same(2), st, egui::StrokeKind::Middle);
            let clip = Rect::from_center_size(Pos2::new(c.x, c.y - s * 0.62), Vec2::new(s * 0.56, s * 0.28));
            painter.rect_filled(clip, egui::CornerRadius::same(1), color);
        }
        Icon::Sun => {
            painter.circle_stroke(c, s * 0.42, st);
            for i in 0..8 {
                let ang = i as f32 * std::f32::consts::TAU / 8.0;
                painter.line_segment(
                    [
                        Pos2::new(c.x + ang.cos() * s * 0.66, c.y + ang.sin() * s * 0.66),
                        Pos2::new(c.x + ang.cos() * s * 0.94, c.y + ang.sin() * s * 0.94),
                    ],
                    st,
                );
            }
        }
        Icon::Moon => {
            painter.circle_stroke(c, s * 0.72, st);
            painter.circle_filled(
                Pos2::new(c.x + s * 0.36, c.y - s * 0.22),
                s * 0.52,
                Color32::TRANSPARENT,
            );
            // Crisp crescent drawn as an arc
            let pts: Vec<Pos2> = (0..18)
                .map(|i| {
                    let ang = 0.8 + (i as f32 / 17.0) * 4.4;
                    Pos2::new(c.x + ang.cos() * s * 0.72, c.y + ang.sin() * s * 0.72)
                })
                .collect();
            painter.add(egui::Shape::line(pts, st));
        }
        Icon::Monitor => {
            let screen = Rect::from_min_max(
                Pos2::new(c.x - s * 0.84, c.y - s * 0.64),
                Pos2::new(c.x + s * 0.84, c.y + s * 0.44),
            );
            painter.rect_stroke(screen, egui::CornerRadius::same(2), st, egui::StrokeKind::Middle);
            painter.line_segment([Pos2::new(c.x, c.y + s * 0.44), Pos2::new(c.x, c.y + s * 0.78)], st);
            painter.line_segment(
                [Pos2::new(c.x - s * 0.42, c.y + s * 0.78), Pos2::new(c.x + s * 0.42, c.y + s * 0.78)],
                st,
            );
        }
        Icon::Sparkle => {
            let pts = vec![
                Pos2::new(c.x, c.y - s * 0.92),
                Pos2::new(c.x + s * 0.26, c.y - s * 0.26),
                Pos2::new(c.x + s * 0.92, c.y),
                Pos2::new(c.x + s * 0.26, c.y + s * 0.26),
                Pos2::new(c.x, c.y + s * 0.92),
                Pos2::new(c.x - s * 0.26, c.y + s * 0.26),
                Pos2::new(c.x - s * 0.92, c.y),
                Pos2::new(c.x - s * 0.26, c.y - s * 0.26),
            ];
            painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Info => {
            painter.circle_stroke(c, s * 0.82, st);
            painter.circle_filled(Pos2::new(c.x, c.y - s * 0.36), sw * 0.6, color);
            painter.line_segment(
                [Pos2::new(c.x, c.y - s * 0.04), Pos2::new(c.x, c.y + s * 0.46)],
                st,
            );
        }
        Icon::Globe => {
            painter.circle_stroke(c, s * 0.80, st);
            painter.line_segment([Pos2::new(c.x - s * 0.80, c.y), Pos2::new(c.x + s * 0.80, c.y)], st);
            painter.line_segment([Pos2::new(c.x, c.y - s * 0.80), Pos2::new(c.x, c.y + s * 0.80)], st);
        }
    }
}

/// Allocate an icon widget of `size` logical pixels and paint it.
pub fn ui_icon(ui: &mut egui::Ui, icon: Icon, size: f32, color: Color32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
    paint_icon(ui.painter(), rect, icon, color);
    resp
}
