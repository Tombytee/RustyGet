use crate::format::{format_bytes, format_eta, format_speed, short_hash};
use crate::icons::{ui_icon, Icon};
use crate::models::{ChecksumState, DownloadItem, DownloadStatus};
use crate::theme::Palette;
use crate::ui::widgets::{card, icon_button, pill, progress_bar, secondary_button};
use egui::{Align, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Stroke, TextEdit, Ui};

pub enum DownloadAction {
    Cancel(u64),
    Retry(u64),
    Remove(u64),
    ClearFinished,
    VerifyManual { id: u64, expected: String },
    OpenFile(std::path::PathBuf),
    OpenFolder(std::path::PathBuf),
    OpenBrowserFallback(String),
    CopyText { text: String, label: String },
}

pub fn render_downloads(
    ui: &mut Ui,
    palette: &Palette,
    downloads: &mut [DownloadItem],
) -> Vec<DownloadAction> {
    let mut actions = Vec::new();

    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new("Downloads").size(22.0).strong().color(palette.text));
            ui.label(
                RichText::new("Streaming in-app downloads with live speed, cancel/retry, and SHA-256 verification.")
                    .size(12.5)
                    .color(palette.text_muted),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if downloads.iter().any(|d| d.status != DownloadStatus::Downloading) {
                if secondary_button(ui, palette, Some(Icon::Trash), "Clear finished").clicked() {
                    actions.push(DownloadAction::ClearFinished);
                }
            }
        });
    });

    ui.add_space(12.0);

    if downloads.is_empty() {
        card(ui, palette, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.add_space(28.0);
                ui_icon(ui, Icon::Download, 36.0, palette.text_subtle);
                ui.add_space(8.0);
                ui.label(RichText::new("No downloads yet").size(16.0).strong().color(palette.text));
                ui.label(
                    RichText::new("Analyze a repository in Discover and click Download to begin.")
                        .size(12.5)
                        .color(palette.text_muted),
                );
                ui.add_space(28.0);
            });
        });
        return actions;
    }

    ScrollArea::vertical()
        .id_salt("downloads_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for item in downloads.iter_mut().rev() {
                card(ui, palette, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(&item.file_name).size(14.5).strong().color(palette.text));
                                match &item.status {
                                    DownloadStatus::Downloading => pill(ui, "Downloading", palette.accent_soft, palette.accent_text),
                                    DownloadStatus::Completed => pill(ui, "Completed", palette.success_soft, palette.success),
                                    DownloadStatus::Failed(_) => pill(ui, "Failed", palette.error_soft, palette.error),
                                    DownloadStatus::Cancelled => pill(ui, "Cancelled", palette.warning_soft, palette.warning),
                                }
                            });
                            ui.label(
                                RichText::new(format!("{}  •  {}", item.repo_full_name, item.tag_name))
                                    .size(12.0)
                                    .color(palette.text_subtle),
                            );
                        });

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            match &item.status {
                                DownloadStatus::Downloading => {
                                    if secondary_button(ui, palette, Some(Icon::Close), "Cancel").clicked() {
                                        actions.push(DownloadAction::Cancel(item.id));
                                    }
                                }
                                DownloadStatus::Completed => {
                                    if secondary_button(ui, palette, Some(Icon::Folder), "Folder").clicked() {
                                        actions.push(DownloadAction::OpenFolder(item.dest_path.clone()));
                                    }
                                    if secondary_button(ui, palette, Some(Icon::ExternalLink), "Open").clicked() {
                                        actions.push(DownloadAction::OpenFile(item.dest_path.clone()));
                                    }
                                }
                                DownloadStatus::Failed(_) => {
                                    // Browser fallback ONLY when in-app download fails!
                                    if secondary_button(ui, palette, Some(Icon::Globe), "Open in Browser").clicked() {
                                        actions.push(DownloadAction::OpenBrowserFallback(item.url.clone()));
                                    }
                                    if secondary_button(ui, palette, Some(Icon::Refresh), "Retry").clicked() {
                                        actions.push(DownloadAction::Retry(item.id));
                                    }
                                }
                                DownloadStatus::Cancelled => {
                                    if secondary_button(ui, palette, Some(Icon::Refresh), "Retry").clicked() {
                                        actions.push(DownloadAction::Retry(item.id));
                                    }
                                }
                            }
                            if item.status != DownloadStatus::Downloading {
                                if icon_button(ui, palette, Icon::Trash, palette.text_subtle, "Remove").clicked() {
                                    actions.push(DownloadAction::Remove(item.id));
                                }
                            }
                            if icon_button(ui, palette, Icon::Copy, palette.text_muted, "Copy download link").clicked() {
                                actions.push(DownloadAction::CopyText {
                                    text: item.url.clone(),
                                    label: "Download URL copied".into(),
                                });
                            }
                        });
                    });

                    ui.add_space(10.0);

                    let bar_color = match &item.status {
                        DownloadStatus::Downloading => palette.accent,
                        DownloadStatus::Completed => palette.success,
                        DownloadStatus::Failed(_) => palette.error,
                        DownloadStatus::Cancelled => palette.warning,
                    };
                    progress_bar(ui, palette, item.progress(), 8.0, bar_color);

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let size_text = if item.total_bytes > 0 {
                            format!(
                                "{} / {}  ({:.0}%)",
                                format_bytes(item.downloaded_bytes),
                                format_bytes(item.total_bytes),
                                item.progress() * 100.0
                            )
                        } else {
                            format_bytes(item.downloaded_bytes)
                        };
                        ui.label(RichText::new(size_text).size(12.0).color(palette.text_muted));

                        if item.status == DownloadStatus::Downloading {
                            ui.label(RichText::new("•").color(palette.text_subtle));
                            ui.label(RichText::new(format_speed(item.speed_bps)).size(12.0).color(palette.accent_text));
                            ui.label(RichText::new("•").color(palette.text_subtle));
                            ui.label(
                                RichText::new(format!("ETA {}", format_eta(item.eta_seconds)))
                                    .size(12.0)
                                    .color(palette.text_subtle),
                            );
                        }
                    });

                    if let DownloadStatus::Failed(err) = &item.status {
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui_icon(ui, Icon::Warning, 14.0, palette.error);
                            ui.label(
                                RichText::new(format!("{err} — You can retry or use Browser fallback."))
                                    .size(12.0)
                                    .color(palette.error),
                            );
                        });
                    }

                    // SHA-256 Checksum Display & Verification
                    if item.status == DownloadStatus::Completed {
                        if let Some(actual) = &item.actual_sha256 {
                            ui.add_space(8.0);
                            Frame::new()
                                .fill(palette.elevated)
                                .stroke(Stroke::new(
                                    1.0_f32,
                                    match item.checksum_state {
                                        ChecksumState::Verified => palette.success,
                                        ChecksumState::Mismatch { .. } => palette.error,
                                        _ => palette.border,
                                    },
                                ))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(10, 7))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal_wrapped(|ui| {
                                        match &item.checksum_state {
                                            ChecksumState::Verified => {
                                                pill(ui, "SHA-256 VERIFIED", palette.success_soft, palette.success);
                                            }
                                            ChecksumState::Mismatch { .. } => {
                                                pill(ui, "CHECKSUM MISMATCH", palette.error_soft, palette.error);
                                            }
                                            _ => {
                                                pill(ui, "SHA-256", palette.info_soft, palette.info);
                                            }
                                        }
                                        ui.label(
                                            RichText::new(short_hash(actual))
                                                .size(12.0)
                                                .monospace()
                                                .color(palette.text),
                                        );
                                        if icon_button(ui, palette, Icon::Copy, palette.text_muted, "Copy full SHA-256").clicked() {
                                            actions.push(DownloadAction::CopyText {
                                                text: actual.clone(),
                                                label: "SHA-256 copied".into(),
                                            });
                                        }
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if secondary_button(ui, palette, Some(Icon::ShieldCheck), "Verify").clicked() {
                                                actions.push(DownloadAction::VerifyManual {
                                                    id: item.id,
                                                    expected: item.manual_expected_input.clone(),
                                                });
                                            }
                                            ui.add(
                                                TextEdit::singleline(&mut item.manual_expected_input)
                                                    .desired_width(190.0)
                                                    .hint_text("Paste expected SHA-256…"),
                                            );
                                        });
                                    });
                                });
                        }
                    }
                });
                ui.add_space(10.0);
            }
        });

    actions
}
