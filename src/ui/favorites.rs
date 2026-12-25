use crate::format::format_relative_time;
use crate::icons::{ui_icon, Icon};
use crate::models::FavoriteRepo;
use crate::theme::Palette;
use crate::ui::widgets::{card, icon_button, pill, secondary_button};
use egui::{Align, Layout, RichText, ScrollArea, Ui};

pub enum FavoriteAction {
    Analyze(String),
    OpenUrl(String),
    Remove(String),
}

pub fn render_favorites(
    ui: &mut Ui,
    palette: &Palette,
    favorites: &[FavoriteRepo],
) -> Vec<FavoriteAction> {
    let mut actions = Vec::new();

    ui.label(RichText::new("Favorites").size(22.0).strong().color(palette.text));
    ui.label(
        RichText::new("Quickly jump back to your favorite Windows apps and tools.")
            .size(12.5)
            .color(palette.text_muted),
    );
    ui.add_space(12.0);

    if favorites.is_empty() {
        card(ui, palette, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.add_space(28.0);
                ui_icon(ui, Icon::Star, 36.0, palette.text_subtle);
                ui.add_space(8.0);
                ui.label(RichText::new("No favorites saved yet").size(16.0).strong().color(palette.text));
                ui.label(
                    RichText::new("Star any repository from the Discover view to keep it pinned here.")
                        .size(12.5)
                        .color(palette.text_muted),
                );
                ui.add_space(28.0);
            });
        });
        return actions;
    }

    ScrollArea::vertical()
        .id_salt("favorites_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for fav in favorites {
                card(ui, palette, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui_icon(ui, Icon::StarFilled, 17.0, palette.accent);
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&fav.repo_full_name).size(14.5).strong().color(palette.text));
                                if let Some(tag) = &fav.last_tag {
                                    pill(ui, tag, palette.accent_soft, palette.accent_text);
                                }
                            });
                            if !fav.description.is_empty() {
                                ui.label(RichText::new(&fav.description).size(12.0).color(palette.text_muted));
                            }
                            ui.label(
                                RichText::new(format!("Added {}", format_relative_time(fav.added_at)))
                                    .size(11.0)
                                    .color(palette.text_subtle),
                            );
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icon_button(ui, palette, Icon::Trash, palette.text_subtle, "Remove favorite").clicked() {
                                actions.push(FavoriteAction::Remove(fav.repo_full_name.clone()));
                            }
                            if icon_button(ui, palette, Icon::ExternalLink, palette.text_muted, "Open on GitHub").clicked() {
                                actions.push(FavoriteAction::OpenUrl(format!(
                                    "https://github.com/{}",
                                    fav.repo_full_name
                                )));
                            }
                            if secondary_button(ui, palette, Some(Icon::Search), "Analyze").clicked() {
                                actions.push(FavoriteAction::Analyze(fav.repo_full_name.clone()));
                            }
                        });
                    });
                });
                ui.add_space(8.0);
            }
        });

    actions
}
