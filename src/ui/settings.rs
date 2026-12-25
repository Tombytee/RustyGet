use crate::format::{format_bytes, format_speed};
use crate::graphics::GraphicsProbe;
use crate::icons::{ui_icon, Icon};
use crate::models::{
    AppSettings, RendererMode, SystemInfo, ThemeMode, UpdateCheckResult, UpdateInstallState,
};
use crate::theme::Palette;
use crate::ui::widgets::{accent_card, card, pill, primary_button, progress_bar, secondary_button};
use egui::{Align, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Stroke, TextEdit, Ui};

pub enum SettingsAction {
    SaveSettings,
    BrowseDownloadDir,
    OpenDownloadDir,
    ResetDownloadDir,
    CheckForUpdates,
    DownloadUpdate,
    InstallUpdateNow,
    OpenReleaseUrl(String),
}

pub fn render_settings(
    ui: &mut Ui,
    palette: &Palette,
    settings: &mut AppSettings,
    system: &SystemInfo,
    graphics: &GraphicsProbe,
    update_result: Option<&UpdateCheckResult>,
    update_state: &UpdateInstallState,
    last_update_error: Option<&str>,
) -> Vec<SettingsAction> {
    let mut actions = Vec::new();
    let mut dirty = false;

    ui.label(RichText::new("Settings").size(22.0).strong().color(palette.text));
    ui.label(
        RichText::new("Appearance, downloads, compatibility renderer, and RustyGet self-updater.")
            .size(12.5)
            .color(palette.text_muted),
    );
    ui.add_space(12.0);

    ScrollArea::vertical()
        .id_salt("settings_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            // Self-Updater Card (prominently placed)
            let has_update = matches!(update_result, Some(UpdateCheckResult::UpdateAvailable { .. }));
            let updater_ui = |ui: &mut Ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui_icon(ui, Icon::Refresh, 17.0, palette.accent);
                    ui.label(RichText::new("Self-Updater").size(15.5).strong().color(palette.text));
                    pill(
                        ui,
                        &format!("v{}", env!("CARGO_PKG_VERSION")),
                        palette.elevated,
                        palette.text_muted,
                    );
                    pill(ui, system.install_mode.label(), palette.info_soft, palette.info);
                });
                ui.add_space(6.0);
                ui.label(
                    RichText::new("Checks Tombytee/RustyGet releases using latest.json with SHA-256 verification and safe replacement.")
                        .size(12.0)
                        .color(palette.text_muted),
                );
                ui.add_space(10.0);

                match update_state {
                    UpdateInstallState::Checking => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(RichText::new("Checking for updates…").color(palette.text_muted));
                        });
                    }
                    UpdateInstallState::Downloading {
                        downloaded,
                        total,
                        speed_bps,
                    } => {
                        let frac = if *total > 0 {
                            (*downloaded as f32 / *total as f32).clamp(0.0, 1.0)
                        } else {
                            0.0
                        };
                        progress_bar(ui, palette, frac, 8.0, palette.accent);
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!(
                                "Downloading update: {} / {}  ({})",
                                format_bytes(*downloaded),
                                format_bytes(*total),
                                format_speed(*speed_bps)
                            ))
                            .size(12.0)
                            .color(palette.text_muted),
                        );
                    }
                    UpdateInstallState::Verifying => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(RichText::new("Verifying SHA-256 signature…").color(palette.accent_text));
                        });
                    }
                    UpdateInstallState::ReadyToInstall { asset, .. } => {
                        ui.horizontal(|ui| {
                            pill(ui, "VERIFIED & READY", palette.success_soft, palette.success);
                            ui.label(RichText::new(&asset.name).size(12.5).color(palette.text));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if primary_button(ui, palette, Some(Icon::Refresh), "Install Update & Restart", true).clicked() {
                                    actions.push(SettingsAction::InstallUpdateNow);
                                }
                            });
                        });
                    }
                    UpdateInstallState::Installing => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(RichText::new("Launching updater and restarting…").color(palette.accent_text));
                        });
                    }
                    UpdateInstallState::Idle | UpdateInstallState::Error(_) => {
                        if let Some(UpdateCheckResult::UpdateAvailable {
                            manifest,
                            selected_asset,
                            ..
                        }) = update_result
                        {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(format!("RustyGet v{} is available!", manifest.version))
                                            .size(14.0)
                                            .strong()
                                            .color(palette.accent_text),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "Package: {} ({})",
                                            selected_asset.name,
                                            format_bytes(selected_asset.size)
                                        ))
                                        .size(12.0)
                                        .color(palette.text_muted),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if primary_button(ui, palette, Some(Icon::Download), "Download Update", true).clicked() {
                                        actions.push(SettingsAction::DownloadUpdate);
                                    }
                                    if secondary_button(ui, palette, Some(Icon::ExternalLink), "Release Notes").clicked() {
                                        actions.push(SettingsAction::OpenReleaseUrl(manifest.release_url.clone()));
                                    }
                                });
                            });
                        } else if let Some(UpdateCheckResult::UpToDate { latest_version, .. }) = update_result {
                            ui.horizontal(|ui| {
                                pill(ui, "UP TO DATE", palette.success_soft, palette.success);
                                ui.label(
                                    RichText::new(format!("You are running the latest version (v{latest_version})."))
                                        .size(12.5)
                                        .color(palette.text_muted),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if secondary_button(ui, palette, Some(Icon::Refresh), "Check again").clicked() {
                                        actions.push(SettingsAction::CheckForUpdates);
                                    }
                                });
                            });
                        } else {
                            if secondary_button(ui, palette, Some(Icon::Refresh), "Check for Updates").clicked() {
                                actions.push(SettingsAction::CheckForUpdates);
                            }
                        }
                    }
                }

                if let Some(err) = last_update_error {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui_icon(ui, Icon::Warning, 13.0, palette.error);
                        ui.label(RichText::new(err).size(12.0).color(palette.error));
                    });
                }

                ui.add_space(8.0);
                if ui.checkbox(&mut settings.auto_check_updates, "Check for updates automatically on startup").changed() {
                    dirty = true;
                }
            };

            if has_update {
                accent_card(ui, palette, updater_ui);
            } else {
                card(ui, palette, updater_ui);
            }

            ui.add_space(12.0);

            // Theme Card (EXACTLY three themes: Dark, Light, System)
            card(ui, palette, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Appearance").size(15.5).strong().color(palette.text));
                ui.label(
                    RichText::new("Choose between Dark, Light, or System theme.")
                        .size(12.0)
                        .color(palette.text_muted),
                );
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    for mode in ThemeMode::ALL {
                        let selected = settings.theme == mode;
                        let icon = match mode {
                            ThemeMode::Dark => Icon::Moon,
                            ThemeMode::Light => Icon::Sun,
                            ThemeMode::System => Icon::Monitor,
                        };
                        let resp = Frame::new()
                            .fill(if selected { palette.accent_soft } else { palette.elevated })
                            .stroke(Stroke::new(
                                if selected { 1.5_f32 } else { 1.0_f32 },
                                if selected { palette.accent } else { palette.border },
                            ))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(16, 10))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui_icon(
                                        ui,
                                        icon,
                                        15.0,
                                        if selected { palette.accent_text } else { palette.text_muted },
                                    );
                                    ui.label(
                                        RichText::new(mode.label())
                                            .size(13.0)
                                            .strong()
                                            .color(if selected { palette.accent_text } else { palette.text }),
                                    );
                                });
                            })
                            .response
                            .interact(egui::Sense::click());
                        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !selected {
                            settings.theme = mode;
                            dirty = true;
                        }
                    }
                });
            });

            ui.add_space(12.0);

            // Download Folder & Behavior Card
            card(ui, palette, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Downloads").size(15.5).strong().color(palette.text));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    let mut path_str = settings.download_dir.to_string_lossy().to_string();
                    let w = (ui.available_width() - 255.0).max(180.0);
                    ui.add_enabled(false, TextEdit::singleline(&mut path_str).desired_width(w));
                    if secondary_button(ui, palette, Some(Icon::Folder), "Browse").clicked() {
                        actions.push(SettingsAction::BrowseDownloadDir);
                    }
                    if secondary_button(ui, palette, Some(Icon::ExternalLink), "Open").clicked() {
                        actions.push(SettingsAction::OpenDownloadDir);
                    }
                    if secondary_button(ui, palette, Some(Icon::Refresh), "Reset").clicked() {
                        actions.push(SettingsAction::ResetDownloadDir);
                    }
                });
                ui.add_space(8.0);
                if ui.checkbox(&mut settings.verify_checksums_auto, "Automatically calculate & verify SHA-256 on downloads").changed() {
                    dirty = true;
                }
                if ui.checkbox(&mut settings.include_prereleases, "Include pre-releases by default in Discover").changed() {
                    dirty = true;
                }
            });

            ui.add_space(12.0);

            // Graphics Compatibility & System Info Card (important for Intel HD Graphics 2000)
            card(ui, palette, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui_icon(ui, Icon::Cpu, 16.0, palette.accent);
                    ui.label(RichText::new("System & Graphics Compatibility").size(15.5).strong().color(palette.text));
                });
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    ui.label(RichText::new("Renderer Mode:").size(12.5).color(palette.text_muted));
                    egui::ComboBox::from_id_salt("renderer_mode_combo")
                        .selected_text(settings.renderer_mode.label())
                        .width(220.0)
                        .show_ui(ui, |ui| {
                            for mode in RendererMode::ALL {
                                if ui.selectable_label(settings.renderer_mode == mode, mode.label()).clicked() {
                                    settings.renderer_mode = mode;
                                    dirty = true;
                                }
                            }
                        });
                    ui.label(
                        RichText::new("(Restart to apply)")
                            .size(11.5)
                            .color(palette.text_subtle),
                    );
                });

                ui.add_space(8.0);
                Frame::new()
                    .fill(palette.elevated)
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::Grid::new("sysinfo_grid")
                            .num_columns(2)
                            .spacing([18.0, 4.0])
                            .show(ui, |ui| {
                                kv(ui, palette, "Operating System", &format!("{} ({})", system.os_name, system.os_version));
                                kv(ui, palette, "CPU Architecture", system.arch.label());
                                kv(ui, palette, "CPU Baseline", "x86-64 (SSE2, no AVX2 required)");
                                kv(ui, palette, "Active Renderer", &graphics.active_backend);
                                kv(ui, palette, "Detected GPU", &graphics.gl_renderer);
                                kv(ui, palette, "OpenGL Version", &graphics.gl_version);
                                kv(ui, palette, "Install Mode", system.install_mode.label());
                            });
                    });

                if let Some(reason) = &graphics.fallback_reason {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui_icon(ui, Icon::Info, 13.0, palette.info);
                        ui.label(RichText::new(reason).size(11.5).color(palette.info));
                    });
                }
            });

            ui.add_space(12.0);

            // Optional GitHub Token Card
            card(ui, palette, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("GitHub API (Optional)").size(15.5).strong().color(palette.text));
                ui.label(
                    RichText::new("Public repositories work without any login or token. Adding a personal token only raises the hourly rate limit (60 → 5,000 req/hr).")
                        .size(12.0)
                        .color(palette.text_muted),
                );
                ui.add_space(8.0);
                let resp = ui.add(
                    TextEdit::singleline(&mut settings.github_token)
                        .password(true)
                        .desired_width(360.0)
                        .hint_text("Optional fine-grained read-only token"),
                );
                if resp.changed() {
                    dirty = true;
                }
            });

            ui.add_space(16.0);
        });

    if dirty {
        actions.push(SettingsAction::SaveSettings);
    }

    actions
}

fn kv(ui: &mut Ui, palette: &Palette, key: &str, value: &str) {
    ui.label(RichText::new(key).size(12.0).color(palette.text_subtle));
    ui.label(RichText::new(value).size(12.0).color(palette.text));
    ui.end_row();
}
