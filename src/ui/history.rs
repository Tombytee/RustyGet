use crate::format::{format_bytes, format_relative_time, short_hash};
use crate::icons::{ui_icon, Icon};
use crate::models::HistoryEntry;
use crate::theme::Palette;
use crate::ui::widgets::{card, icon_button, pill, secondary_button};
use egui::{Align, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Stroke, TextEdit, Ui};
use std::path::PathBuf;

pub enum HistoryAction {
    Analyze(String),
    OpenFolder(PathBuf),
    CopyText { text: String, label: String },
    Delete(i64),
    ClearAll,
}

pub fn render_history(
    ui: &mut Ui,
    palette: &Palette,
    history: &[HistoryEntry],
    search_query: &mut String,
) -> Vec<HistoryAction> {
    let mut actions = Vec::new();

    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new("History").size(22.0).strong().color(palette.text));
            ui.label(
                RichText::new("SQLite-backed log of analyzed repositories and completed downloads.")
                    .size(12.5)
                    .color(palette.text_muted),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if !history.is_empty() && secondary_button(ui, palette, Some(Icon::Trash), "Clear history").clicked() {
                actions.push(HistoryAction::ClearAll);
            }
        });
    });

    ui.add_space(12.0);

    // Search bar
    Frame::new()
        .fill(palette.card)
        .stroke(Stroke::new(1.0_f32, palette.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui_icon(ui, Icon::Search, 15.0, palette.text_subtle);
                ui.add(
                    TextEdit::singleline(search_query)
                        .frame(false)
                        .desired_width(ui.available_width())
                        .hint_text("Filter history by repository, tag, or filename…"),
                );
            });
        });

    ui.add_space(10.0);

    let q = search_query.trim().to_ascii_lowercase();
    let filtered: Vec<&HistoryEntry> = history
        .iter()
        .filter(|h| {
            q.is_empty()
                || h.repo_full_name.to_ascii_lowercase().contains(&q)
                || h.asset_name.to_ascii_lowercase().contains(&q)
                || h.tag_name.to_ascii_lowercase().contains(&q)
        })
        .collect();

    if filtered.is_empty() {
        card(ui, palette, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.add_space(28.0);
                ui_icon(ui, Icon::History, 34.0, palette.text_subtle);
                ui.add_space(8.0);
                ui.label(RichText::new("No history entries found").size(15.5).strong().color(palette.text));
                ui.add_space(28.0);
            });
        });
        return actions;
    }

    ScrollArea::vertical()
        .id_salt("history_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for entry in filtered {
                Frame::new()
                    .fill(palette.card)
                    .stroke(Stroke::new(1.0_f32, palette.border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let is_dl = entry.action == "downloaded";
                            ui_icon(
                                ui,
                                if is_dl { Icon::Download } else { Icon::Search },
                                15.0,
                                if is_dl { palette.success } else { palette.info },
                            );
                            ui.vertical(|ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(if is_dl { &entry.asset_name } else { &entry.repo_full_name })
                                            .size(13.5)
                                            .strong()
                                            .color(palette.text),
                                    );
                                    pill(
                                        ui,
                                        if is_dl { "Downloaded" } else { "Analyzed" },
                                        if is_dl { palette.success_soft } else { palette.info_soft },
                                        if is_dl { palette.success } else { palette.info },
                                    );
                                    if !entry.tag_name.is_empty() {
                                        pill(ui, &entry.tag_name, palette.elevated, palette.text_muted);
                                    }
                                });
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(&entry.repo_full_name).size(11.5).color(palette.text_subtle));
                                    if entry.size_bytes > 0 {
                                        ui.label(RichText::new("•").size(11.0).color(palette.text_subtle));
                                        ui.label(RichText::new(format_bytes(entry.size_bytes)).size(11.5).color(palette.text_subtle));
                                    }
                                    ui.label(RichText::new("•").size(11.0).color(palette.text_subtle));
                                    ui.label(
                                        RichText::new(format_relative_time(entry.created_at))
                                            .size(11.5)
                                            .color(palette.text_subtle),
                                    );
                                    if let Some(sha) = &entry.sha256 {
                                        ui.label(RichText::new("•").size(11.0).color(palette.text_subtle));
                                        ui.label(
                                            RichText::new(short_hash(sha))
                                                .size(11.0)
                                                .monospace()
                                                .color(palette.text_muted),
                                        );
                                    }
                                });
                            });

                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if icon_button(ui, palette, Icon::Trash, palette.text_subtle, "Delete entry").clicked() {
                                    actions.push(HistoryAction::Delete(entry.id));
                                }
                                if !entry.file_path.is_empty() {
                                    if icon_button(ui, palette, Icon::Folder, palette.text_muted, "Open folder").clicked() {
                                        let p = PathBuf::from(&entry.file_path);
                                        let dir = p.parent().map(PathBuf::from).unwrap_or(p);
                                        actions.push(HistoryAction::OpenFolder(dir));
                                    }
                                }
                                if let Some(sha) = &entry.sha256 {
                                    if icon_button(ui, palette, Icon::Copy, palette.text_muted, "Copy SHA-256").clicked() {
                                        actions.push(HistoryAction::CopyText {
                                            text: sha.clone(),
                                            label: "SHA-256 copied".into(),
                                        });
                                    }
                                }
                                if secondary_button(ui, palette, Some(Icon::Search), "Open").clicked() {
                                    actions.push(HistoryAction::Analyze(entry.repo_full_name.clone()));
                                }
                            });
                        });
                    });
                ui.add_space(6.0);
            }
        });

    actions
}
