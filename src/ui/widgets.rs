use crate::icons::{paint_icon, Icon};
use crate::theme::{Palette, RUST_ORANGE_ACTIVE};
use egui::{Align, Color32, CornerRadius, Frame, Layout, Margin, Response, RichText, Sense, Stroke, Ui, Vec2};

/// Render a rounded modern card container.
pub fn card<R>(ui: &mut Ui, palette: &Palette, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(palette.card)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(16))
        .show(ui, add_contents)
        .inner
}

/// Render a card with a prominent Rust orange accent border (used for Smart Recommendation).
pub fn accent_card<R>(ui: &mut Ui, palette: &Palette, add_contents: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(palette.card)
        .stroke(Stroke::new(1.5_f32, palette.accent))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(18))
        .show(ui, add_contents)
        .inner
}

/// Render a compact colored pill badge.
pub fn pill(ui: &mut Ui, text: &str, bg: Color32, fg: Color32) {
    Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(255))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).strong().color(fg));
        });
}

/// Primary Rust-orange rounded action button with optional crisp vector icon.
pub fn primary_button(
    ui: &mut Ui,
    palette: &Palette,
    icon: Option<Icon>,
    label: &str,
    enabled: bool,
) -> Response {
    let icon_w = if icon.is_some() { 20.0 } else { 0.0 };
    let text_w = ui.fonts(|f| {
        f.layout_no_wrap(
            label.to_string(),
            egui::FontId::proportional(13.0),
            Color32::WHITE,
        )
        .size()
        .x
    });
    let desired = Vec2::new(text_w + icon_w + 26.0, 34.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(desired, sense);

    let t_hover = ui.ctx().animate_bool_responsive(resp.id, resp.hovered() && enabled);
    let bg = if !enabled {
        palette.elevated
    } else if resp.is_pointer_button_down_on() {
        RUST_ORANGE_ACTIVE
    } else {
        lerp_color(palette.accent, palette.accent_hover, t_hover)
    };
    let fg = if enabled {
        Color32::WHITE
    } else {
        palette.text_subtle
    };

    ui.painter().rect_filled(rect, CornerRadius::same(8), bg);

    let content_w = text_w + icon_w;
    let start_x = rect.center().x - content_w * 0.5;
    if let Some(ic) = icon {
        let ir = egui::Rect::from_center_size(egui::pos2(start_x + 7.5, rect.center().y), Vec2::splat(15.0));
        paint_icon(ui.painter(), ir, ic, fg);
    }
    let tx = start_x + icon_w;
    ui.painter().text(
        egui::pos2(tx, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.0),
        fg,
    );

    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// Secondary subtle bordered button with optional crisp vector icon.
pub fn secondary_button(
    ui: &mut Ui,
    palette: &Palette,
    icon: Option<Icon>,
    label: &str,
) -> Response {
    let icon_w = if icon.is_some() { 19.0 } else { 0.0 };
    let text_w = ui.fonts(|f| {
        f.layout_no_wrap(
            label.to_string(),
            egui::FontId::proportional(12.5),
            palette.text,
        )
        .size()
        .x
    });
    let desired = Vec2::new(text_w + icon_w + 22.0, 32.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());

    let hover = ui.ctx().animate_bool_responsive(resp.id, resp.hovered());
    let bg = lerp_color(
        palette.elevated,
        if palette.is_dark {
            Color32::from_rgb(48, 53, 66)
        } else {
            Color32::from_rgb(226, 230, 238)
        },
        hover,
    );
    let border = lerp_color(palette.border, palette.border_strong, hover);
    ui.painter().rect_filled(rect, CornerRadius::same(8), bg);
    ui.painter().rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0_f32, border), egui::StrokeKind::Inside);

    let start_x = rect.center().x - (text_w + icon_w) * 0.5;
    if let Some(ic) = icon {
        let ir = egui::Rect::from_center_size(egui::pos2(start_x + 7.0, rect.center().y), Vec2::splat(14.0));
        paint_icon(ui.painter(), ir, ic, palette.text_muted);
    }
    ui.painter().text(
        egui::pos2(start_x + icon_w, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(12.5),
        palette.text,
    );

    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Compact square icon-only button with hover highlight and tooltip.
pub fn icon_button(ui: &mut Ui, palette: &Palette, icon: Icon, tint: Color32, tooltip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
    let hover = ui.ctx().animate_bool_responsive(resp.id, resp.hovered());
    if hover > 0.01 {
        let bg = Color32::from_rgba_unmultiplied(
            palette.text.r(),
            palette.text.g(),
            palette.text.b(),
            (hover * 20.0) as u8,
        );
        ui.painter().rect_filled(rect, CornerRadius::same(7), bg);
    }
    paint_icon(ui.painter(), rect.shrink(7.0), icon, tint);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tooltip)
}

/// Smooth rounded horizontal progress bar.
pub fn progress_bar(ui: &mut Ui, palette: &Palette, fraction: f32, height: f32, color: Color32) {
    let width = ui.available_width().max(40.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let rad = CornerRadius::same((height * 0.5) as u8);
    ui.painter().rect_filled(rect, rad, palette.elevated);
    let clamped = fraction.clamp(0.0, 1.0);
    if clamped > 0.005 {
        let fill_w = (rect.width() * clamped).max(height);
        let fill_rect = egui::Rect::from_min_size(rect.min, Vec2::new(fill_w.min(rect.width()), rect.height()));
        ui.painter().rect_filled(fill_rect, rad, color);
    }
}

/// Section header with subtle trailing line.
pub fn section_title(ui: &mut Ui, palette: &Palette, title: &str, subtitle: Option<&str>) {
    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
        ui.label(RichText::new(title).size(19.0).strong().color(palette.text));
        if let Some(sub) = subtitle {
            ui.add_space(6.0);
            ui.label(RichText::new(sub).size(12.5).color(palette.text_muted));
        }
    });
}

/// Linear color interpolation for smooth hover/focus animations.
pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(ch(a.r(), b.r()), ch(a.g(), b.g()), ch(a.b(), b.b()), ch(a.a(), b.a()))
}
