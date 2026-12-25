use crate::icons::{paint_icon, ui_icon, Icon};
use crate::logo::paint_logo;
use crate::models::{SystemInfo, UpdateCheckResult};
use crate::theme::Palette;
use crate::ui::widgets::lerp_color;
use crate::ui::NavPage;
use egui::{Align, CornerRadius, Frame, Layout, Margin, Rect, RichText, Sense, Stroke, Ui, Vec2};

pub fn render_sidebar(
    ui: &mut Ui,
    palette: &Palette,
    active: &mut NavPage,
    active_downloads: usize,
    favorites_count: usize,
    system: &SystemInfo,
    update_status: Option<&UpdateCheckResult>,
) {
    let update_available = matches!(update_status, Some(UpdateCheckResult::UpdateAvailable { .. }));

    Frame::new()
        .fill(palette.sidebar_bg)
        .stroke(Stroke::new(0.0_f32, egui::Color32::TRANSPARENT))
        .inner_margin(Margin::symmetric(14, 18))
        .show(ui, |ui| {
            ui.set_min_width(192.0);
            ui.set_max_width(192.0);

            // Brand header with original procedural Rust-inspired gear logo
            ui.horizontal(|ui| {
                let (logo_rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), Sense::hover());
                paint_logo(ui.painter(), logo_rect);
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(RichText::new("RustyGet").size(17.5).strong().color(palette.text));
                    ui.label(
                        RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                            .size(11.0)
                            .color(palette.accent_text),
                    );
                });
            });
            ui.add_space(4.0);
            ui.label(
                RichText::new("Built with Rust. Designed for Windows.")
                    .size(10.5)
                    .color(palette.text_subtle),
            );

            ui.add_space(18.0);
            divider(ui, palette);
            ui.add_space(10.0);

            // Navigation items
            let nav_items: &[(NavPage, Icon, &str, Option<usize>, bool)] = &[
                (NavPage::Discover, Icon::Search, "Discover", None, false),
                (
                    NavPage::Downloads,
                    Icon::Download,
                    "Downloads",
                    (active_downloads > 0).then_some(active_downloads),
                    false,
                ),
                (NavPage::History, Icon::History, "History", None, false),
                (
                    NavPage::Favorites,
                    Icon::Star,
                    "Favorites",
                    (favorites_count > 0).then_some(favorites_count),
                    false,
                ),
                (NavPage::Settings, Icon::Settings, "Settings", None, update_available),
            ];

            for &(page, icon, label, count_badge, dot_badge) in nav_items {
                let is_active = *active == page;
                let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 38.0), Sense::click());
                let hover = ui.ctx().animate_bool_responsive(resp.id, resp.hovered() && !is_active);
                let bg = if is_active {
                    palette.accent_soft
                } else {
                    lerp_color(egui::Color32::TRANSPARENT, palette.elevated, hover)
                };
                ui.painter().rect_filled(rect, CornerRadius::same(9), bg);

                if is_active {
                    let bar = Rect::from_min_size(
                        egui::pos2(rect.left() + 3.0, rect.center().y - 9.0),
                        Vec2::new(3.0, 18.0),
                    );
                    ui.painter().rect_filled(bar, CornerRadius::same(2), palette.accent);
                }

                let fg = if is_active {
                    palette.accent_text
                } else if resp.hovered() {
                    palette.text
                } else {
                    palette.text_muted
                };
                let icon_rect = Rect::from_center_size(egui::pos2(rect.left() + 24.0, rect.center().y), Vec2::splat(16.0));
                paint_icon(ui.painter(), icon_rect, icon, fg);
                ui.painter().text(
                    egui::pos2(rect.left() + 42.0, rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    label,
                    egui::FontId::proportional(13.5),
                    fg,
                );

                if let Some(n) = count_badge {
                    let badge_text = n.to_string();
                    let badge_rect = Rect::from_center_size(
                        egui::pos2(rect.right() - 18.0, rect.center().y),
                        Vec2::new(22.0, 18.0),
                    );
                    ui.painter().rect_filled(
                        badge_rect,
                        CornerRadius::same(255),
                        if is_active || page == NavPage::Downloads {
                            palette.accent
                        } else {
                            palette.elevated
                        },
                    );
                    ui.painter().text(
                        badge_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        badge_text,
                        egui::FontId::proportional(10.5),
                        if is_active || page == NavPage::Downloads {
                            egui::Color32::WHITE
                        } else {
                            palette.text_muted
                        },
                    );
                } else if dot_badge {
                    ui.painter().circle_filled(
                        egui::pos2(rect.right() - 15.0, rect.center().y),
                        4.5,
                        palette.accent,
                    );
                }

                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    *active = page;
                }
                ui.add_space(3.0);
            }

            // Push system status card to bottom
            ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                Frame::new()
                    .fill(palette.card)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui_icon(ui, Icon::Windows, 13.0, palette.accent);
                            ui.label(
                                RichText::new(format!("{} • {}", system.os_name, system.arch.label()))
                                    .size(11.5)
                                    .strong()
                                    .color(palette.text),
                            );
                        });
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(system.install_mode.label())
                                .size(11.0)
                                .color(palette.text_subtle),
                        );
                    });

                if update_available {
                    ui.add_space(6.0);
                    let resp = Frame::new()
                        .fill(palette.accent_soft)
                        .stroke(Stroke::new(1.0_f32, palette.accent))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(9))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui_icon(ui, Icon::Sparkle, 13.0, palette.accent);
                                ui.label(
                                    RichText::new("Update available")
                                        .size(11.5)
                                        .strong()
                                        .color(palette.accent_text),
                                );
                            });
                        })
                        .response
                        .interact(Sense::click());
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        *active = NavPage::Settings;
                    }
                }
            });
        });

    // Subtle vertical divider line along sidebar right edge
    let max_x = ui.max_rect().right();
    let p = ui.painter();
    p.line_segment(
        [egui::pos2(max_x, ui.max_rect().top()), egui::pos2(max_x, ui.max_rect().bottom())],
        Stroke::new(1.0_f32, palette.border),
    );
}

fn divider(ui: &mut Ui, palette: &Palette) {
    let rect = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover()).0;
    ui.painter().rect_filled(rect, CornerRadius::ZERO, palette.border);
}
