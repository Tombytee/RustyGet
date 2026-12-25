use crate::compat::classify_and_rank_assets;
use crate::format::{format_bytes, format_count, format_relative_time, short_hash};
use crate::icons::{ui_icon, Icon};
use crate::models::{
    Arch, ClassifiedAsset, Compatibility, PackageKind, RateLimitInfo, ReleaseAsset, RepoAnalysis,
    SystemInfo,
};
use crate::theme::Palette;
use crate::ui::widgets::{accent_card, card, icon_button, pill, primary_button, secondary_button};
use egui::{Align, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Stroke, TextEdit, Ui};

/// User actions emitted from the Discover view.
#[derive(Debug, Clone)]
pub enum DiscoverAction {
    Analyze(String),
    PasteClipboard,
    ClearInput,
    ToggleFavorite { full_name: String, description: String, last_tag: Option<String> },
    StartDownload {
        repo_full_name: String,
        tag_name: String,
        asset: ReleaseAsset,
    },
    CopyText { text: String, label: String },
    OpenUrl(String),
    SelectRelease(usize),
    TogglePrereleases(bool),
}

pub struct DiscoverState<'a> {
    pub repo_input: &'a mut String,
    pub input_error: Option<&'a str>,
    pub api_error: Option<&'a str>,
    pub is_loading: bool,
    pub analysis: Option<&'a RepoAnalysis>,
    pub selected_release_idx: usize,
    pub include_prereleases: bool,
    pub show_all_assets: &'a mut bool,
    pub show_release_notes: &'a mut bool,
    pub show_metadata_assets: &'a mut bool,
    pub recent_repos: &'a [String],
    pub is_favorite: bool,
    pub rate_limit: RateLimitInfo,
    pub system: &'a SystemInfo,
}

pub fn render_discover(ui: &mut Ui, palette: &Palette, state: DiscoverState<'_>) -> Vec<DiscoverAction> {
    let mut actions = Vec::new();

    // Header
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.label(RichText::new("Release Finder").size(22.0).strong().color(palette.text));
            ui.label(
                RichText::new("Paste any public GitHub repository URL or owner/repo — no login or token needed.")
                    .size(12.5)
                    .color(palette.text_muted),
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let (Some(rem), Some(lim)) = (state.rate_limit.remaining, state.rate_limit.limit) {
                let (bg, fg) = if rem <= 5 {
                    (palette.error_soft, palette.error)
                } else if rem <= 15 {
                    (palette.warning_soft, palette.warning)
                } else {
                    (palette.elevated, palette.text_muted)
                };
                pill(ui, &format!("API {rem}/{lim}"), bg, fg);
            }
        });
    });

    ui.add_space(12.0);

    // Search Card
    card(ui, palette, |ui| {
        ui.horizontal(|ui| {
            let text_w = (ui.available_width() - 255.0).max(200.0);
            let input_frame = Frame::new()
                .fill(palette.input_bg)
                .stroke(Stroke::new(
                    1.0_f32,
                    if state.input_error.is_some() {
                        palette.error
                    } else {
                        palette.border
                    },
                ))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(10, 7));

            let mut enter_pressed = false;
            input_frame.show(ui, |ui| {
                ui.set_width(text_w);
                ui.horizontal(|ui| {
                    ui_icon(ui, Icon::Search, 15.0, palette.text_subtle);
                    let resp = ui.add(
                        TextEdit::singleline(state.repo_input)
                            .frame(false)
                            .desired_width(ui.available_width() - 4.0)
                            .hint_text("e.g. microsoft/terminal  or  https://github.com/BurntSushi/ripgrep"),
                    );
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        enter_pressed = true;
                    }
                });
            });

            if secondary_button(ui, palette, Some(Icon::Clipboard), "Paste").clicked() {
                actions.push(DiscoverAction::PasteClipboard);
            }
            if secondary_button(ui, palette, Some(Icon::Close), "Clear").clicked() {
                actions.push(DiscoverAction::ClearInput);
            }
            let analyze_label = if state.is_loading { "Analyzing…" } else { "Analyze" };
            let btn = primary_button(ui, palette, Some(Icon::Sparkle), analyze_label, !state.is_loading);
            if btn.clicked() || (enter_pressed && !state.is_loading) {
                actions.push(DiscoverAction::Analyze(state.repo_input.clone()));
            }
        });

        if let Some(err) = state.input_error {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui_icon(ui, Icon::Warning, 13.0, palette.error);
                ui.label(RichText::new(err).size(12.0).color(palette.error));
            });
        }

        // Recent repositories chips
        if !state.recent_repos.is_empty() {
            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Recent:").size(11.5).color(palette.text_subtle));
                for repo in state.recent_repos.iter().take(6) {
                    let chip = Frame::new()
                        .fill(palette.elevated)
                        .stroke(Stroke::new(1.0_f32, palette.border))
                        .corner_radius(CornerRadius::same(255))
                        .inner_margin(Margin::symmetric(9, 3))
                        .show(ui, |ui| {
                            ui.label(RichText::new(repo).size(11.5).color(palette.text_muted));
                        })
                        .response
                        .interact(egui::Sense::click());
                    if chip.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        actions.push(DiscoverAction::Analyze(repo.clone()));
                    }
                }
            });
        }
    });

    if let Some(err) = state.api_error {
        ui.add_space(10.0);
        Frame::new()
            .fill(palette.error_soft)
            .stroke(Stroke::new(1.0_f32, palette.error))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui_icon(ui, Icon::Warning, 16.0, palette.error);
                    ui.label(RichText::new(err).size(12.5).color(palette.error));
                });
            });
    }

    ui.add_space(12.0);

    // Main scrollable results area
    ScrollArea::vertical()
        .id_salt("discover_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if state.is_loading {
                ui.add_space(36.0);
                ui.vertical_centered(|ui| {
                    ui.spinner();
                    ui.add_space(10.0);
                    ui.label(RichText::new("Fetching repository metadata and releases…").color(palette.text_muted));
                });
                return;
            }

            let Some(analysis) = state.analysis else {
                render_empty_state(ui, palette, &mut actions);
                return;
            };

            // Repo header card
            card(ui, palette, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&analysis.repo.full_name)
                                    .size(17.5)
                                    .strong()
                                    .color(palette.text),
                            );
                            if analysis.repo.archived {
                                pill(ui, "Archived", palette.warning_soft, palette.warning);
                            }
                            if let Some(lang) = &analysis.repo.language {
                                pill(ui, lang, palette.info_soft, palette.info);
                            }
                            if let Some(lic) = &analysis.repo.license {
                                pill(ui, lic, palette.elevated, palette.text_muted);
                            }
                        });
                        if !analysis.repo.description.is_empty() {
                            ui.add_space(3.0);
                            ui.label(
                                RichText::new(&analysis.repo.description)
                                    .size(12.5)
                                    .color(palette.text_muted),
                            );
                        }
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, palette, Icon::ExternalLink, palette.text_muted, "Open repository on GitHub").clicked() {
                            actions.push(DiscoverAction::OpenUrl(analysis.repo.html_url.clone()));
                        }
                        let star_icon = if state.is_favorite { Icon::StarFilled } else { Icon::Star };
                        let star_col = if state.is_favorite { palette.accent } else { palette.text_muted };
                        let tip = if state.is_favorite { "Remove from Favorites" } else { "Add to Favorites" };
                        if icon_button(ui, palette, star_icon, star_col, tip).clicked() {
                            actions.push(DiscoverAction::ToggleFavorite {
                                full_name: analysis.repo.full_name.clone(),
                                description: analysis.repo.description.clone(),
                                last_tag: analysis.releases.first().map(|r| r.tag_name.clone()),
                            });
                        }
                        pill(
                            ui,
                            &format!("{} stars", format_count(analysis.repo.stargazers_count)),
                            palette.elevated,
                            palette.text_muted,
                        );
                    });
                });

                // Release selector & pre-release filter
                ui.add_space(12.0);
                let visible_releases: Vec<(usize, &crate::models::Release)> = analysis
                    .releases
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| state.include_prereleases || !r.prerelease)
                    .collect();

                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Release:").size(12.5).color(palette.text_muted));
                    let selected_label = analysis
                        .releases
                        .get(state.selected_release_idx)
                        .map(|r| {
                            if r.prerelease {
                                format!("{}  (pre-release)", r.tag_name)
                            } else {
                                format!("{}  (latest)", r.tag_name)
                            }
                        })
                        .unwrap_or_else(|| "None".to_string());

                    egui::ComboBox::from_id_salt("release_picker")
                        .selected_text(selected_label)
                        .width(230.0)
                        .show_ui(ui, |ui| {
                            for (idx, rel) in &visible_releases {
                                let label = if rel.prerelease {
                                    format!("{} (pre-release)", rel.tag_name)
                                } else {
                                    rel.tag_name.clone()
                                };
                                if ui.selectable_label(*idx == state.selected_release_idx, label).clicked() {
                                    actions.push(DiscoverAction::SelectRelease(*idx));
                                }
                            }
                        });

                    let mut pre = state.include_prereleases;
                    if ui.checkbox(&mut pre, "Include pre-releases").changed() {
                        actions.push(DiscoverAction::TogglePrereleases(pre));
                    }

                    if let Some(rel) = analysis.releases.get(state.selected_release_idx) {
                        if let Some(dt) = rel.published_at {
                            ui.label(
                                RichText::new(format!("Published {}", format_relative_time(dt)))
                                    .size(12.0)
                                    .color(palette.text_subtle),
                            );
                        }
                        if ui.link("View release notes").clicked() {
                            *state.show_release_notes = !*state.show_release_notes;
                        }
                    }
                });

                if *state.show_release_notes {
                    if let Some(rel) = analysis.releases.get(state.selected_release_idx) {
                        if !rel.body.trim().is_empty() {
                            ui.add_space(8.0);
                            Frame::new()
                                .fill(palette.input_bg)
                                .stroke(Stroke::new(1.0_f32, palette.border))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::same(10))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                                        ui.label(RichText::new(rel.body.trim()).size(12.0).color(palette.text_muted));
                                    });
                                });
                        }
                    }
                }
            });

            let Some(release) = analysis.releases.get(state.selected_release_idx) else {
                ui.add_space(16.0);
                card(ui, palette, |ui| {
                    ui.label(
                        RichText::new("No published releases match the current filter. Try enabling pre-releases.")
                            .color(palette.text_muted),
                    );
                });
                return;
            };

            if release.assets.is_empty() {
                ui.add_space(16.0);
                card(ui, palette, |ui| {
                    ui.label(
                        RichText::new("This release has no downloadable binary assets.")
                            .color(palette.text_muted),
                    );
                });
                return;
            }

            let ranked = classify_and_rank_assets(&release.assets, state.system.arch);
            let recommended = ranked.iter().find(|c| c.is_recommended);
            let portable_alt = ranked.iter().find(|c| c.is_portable_fallback);

            // Smart Recommendation Hero Card
            if let Some(rec) = recommended {
                ui.add_space(12.0);
                accent_card(ui, palette, |ui| {
                    ui.horizontal(|ui| {
                        pill(ui, "SMART PICK", palette.accent, egui::Color32::WHITE);
                        pill(
                            ui,
                            rec.kind.label(),
                            palette.accent_soft,
                            palette.accent_text,
                        );
                        if rec.arch != Arch::Unknown {
                            pill(ui, rec.arch.label(), palette.info_soft, palette.info);
                        }
                        if rec.asset.sha256.is_some() {
                            pill(ui, "SHA-256", palette.success_soft, palette.success);
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("For {} • {}", state.system.os_name, state.system.arch.label()))
                                    .size(11.5)
                                    .color(palette.text_subtle),
                            );
                        });
                    });

                    ui.add_space(10.0);

                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(
                                RichText::new(&rec.asset.name)
                                    .size(15.5)
                                    .strong()
                                    .color(palette.text),
                            );
                            ui.add_space(3.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(
                                    RichText::new(format_bytes(rec.asset.size))
                                        .size(12.0)
                                        .color(palette.text_muted),
                                );
                                ui.label(RichText::new("•").color(palette.text_subtle));
                                ui.label(
                                    RichText::new(format!("{} downloads", format_count(rec.asset.download_count)))
                                        .size(12.0)
                                        .color(palette.text_muted),
                                );
                                if !rec.reasons.is_empty() {
                                    ui.label(RichText::new("•").color(palette.text_subtle));
                                    ui.label(
                                        RichText::new(rec.reasons.join("  ·  "))
                                            .size(12.0)
                                            .color(palette.accent_text),
                                    );
                                }
                            });
                        });

                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if primary_button(ui, palette, Some(Icon::Download), "Download", true).clicked() {
                                actions.push(DiscoverAction::StartDownload {
                                    repo_full_name: analysis.repo.full_name.clone(),
                                    tag_name: release.tag_name.clone(),
                                    asset: rec.asset.clone(),
                                });
                            }
                            if icon_button(ui, palette, Icon::Copy, palette.text_muted, "Copy download link").clicked() {
                                actions.push(DiscoverAction::CopyText {
                                    text: rec.asset.browser_download_url.clone(),
                                    label: "Download URL copied".into(),
                                });
                            }
                            if let Some(sha) = &rec.asset.sha256 {
                                if icon_button(ui, palette, Icon::ShieldCheck, palette.success, "Copy expected SHA-256").clicked() {
                                    actions.push(DiscoverAction::CopyText {
                                        text: sha.clone(),
                                        label: "SHA-256 copied".into(),
                                    });
                                }
                            }
                        });
                    });

                    // Secondary Portable fallback option right inside the recommendation card
                    if let Some(alt) = portable_alt {
                        ui.add_space(10.0);
                        Frame::new()
                            .fill(palette.elevated)
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::symmetric(10, 7))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    pill(ui, "PORTABLE ALT", palette.info_soft, palette.info);
                                    ui.label(
                                        RichText::new(&alt.asset.name)
                                            .size(12.5)
                                            .color(palette.text),
                                    );
                                    ui.label(
                                        RichText::new(format_bytes(alt.asset.size))
                                            .size(11.5)
                                            .color(palette.text_subtle),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if secondary_button(ui, palette, Some(Icon::Download), "Download Portable").clicked() {
                                            actions.push(DiscoverAction::StartDownload {
                                                repo_full_name: analysis.repo.full_name.clone(),
                                                tag_name: release.tag_name.clone(),
                                                asset: alt.asset.clone(),
                                            });
                                        }
                                    });
                                });
                            });
                    }
                });
            }

            // All available assets section
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("All Release Assets ({})", ranked.len()))
                        .size(15.0)
                        .strong()
                        .color(palette.text),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.checkbox(state.show_metadata_assets, "Show checksums / meta");
                    ui.checkbox(state.show_all_assets, "Show non-Windows");
                });
            });
            ui.add_space(6.0);

            for item in &ranked {
                if item.compatibility == Compatibility::Metadata && !*state.show_metadata_assets {
                    continue;
                }
                if item.compatibility == Compatibility::NonWindows && !*state.show_all_assets {
                    continue;
                }
                render_asset_row(
                    ui,
                    palette,
                    item,
                    &analysis.repo.full_name,
                    &release.tag_name,
                    &mut actions,
                );
                ui.add_space(6.0);
            }
        });

    actions
}

fn render_asset_row(
    ui: &mut Ui,
    palette: &Palette,
    item: &ClassifiedAsset,
    repo_full_name: &str,
    tag_name: &str,
    actions: &mut Vec<DiscoverAction>,
) {
    let (badge_bg, badge_fg) = match item.compatibility {
        Compatibility::Recommended => (palette.accent_soft, palette.accent_text),
        Compatibility::Compatible => (palette.success_soft, palette.success),
        Compatibility::Possible => (palette.warning_soft, palette.warning),
        Compatibility::Incompatible => (palette.error_soft, palette.error),
        Compatibility::NonWindows | Compatibility::Metadata => (palette.elevated, palette.text_subtle),
    };

    Frame::new()
        .fill(palette.card)
        .stroke(Stroke::new(
            1.0_f32,
            if item.is_recommended {
                palette.accent
            } else {
                palette.border
            },
        ))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(14, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let ic = match item.kind {
                    PackageKind::Installer | PackageKind::Portable => Icon::Package,
                    PackageKind::Metadata => Icon::ShieldCheck,
                    PackageKind::Other => Icon::Globe,
                };
                ui_icon(ui, ic, 15.0, badge_fg);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&item.asset.name).size(13.0).strong().color(palette.text));
                        pill(ui, item.compatibility.label(), badge_bg, badge_fg);
                        if item.kind != PackageKind::Metadata && item.kind != PackageKind::Other {
                            pill(ui, item.kind.label(), palette.elevated, palette.text_muted);
                        }
                        if item.arch != Arch::Unknown {
                            pill(ui, item.arch.label(), palette.elevated, palette.text_muted);
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format_bytes(item.asset.size)).size(11.5).color(palette.text_subtle));
                        ui.label(RichText::new("•").size(11.0).color(palette.text_subtle));
                        ui.label(
                            RichText::new(format!("{} dl", format_count(item.asset.download_count)))
                                .size(11.5)
                                .color(palette.text_subtle),
                        );
                        if let Some(sha) = &item.asset.sha256 {
                            ui.label(RichText::new("•").size(11.0).color(palette.text_subtle));
                            ui.label(
                                RichText::new(format!("SHA-256: {}", short_hash(sha)))
                                    .size(11.0)
                                    .monospace()
                                    .color(palette.success),
                            );
                        }
                    });
                });

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if secondary_button(ui, palette, Some(Icon::Download), "Download").clicked() {
                        actions.push(DiscoverAction::StartDownload {
                            repo_full_name: repo_full_name.to_string(),
                            tag_name: tag_name.to_string(),
                            asset: item.asset.clone(),
                        });
                    }
                    if icon_button(ui, palette, Icon::Copy, palette.text_muted, "Copy download URL").clicked() {
                        actions.push(DiscoverAction::CopyText {
                            text: item.asset.browser_download_url.clone(),
                            label: "Download URL copied".into(),
                        });
                    }
                    if let Some(sha) = &item.asset.sha256 {
                        if icon_button(ui, palette, Icon::ShieldCheck, palette.success, "Copy SHA-256 checksum").clicked() {
                            actions.push(DiscoverAction::CopyText {
                                text: sha.clone(),
                                label: "SHA-256 copied".into(),
                            });
                        }
                    }
                });
            });
        });
}

fn render_empty_state(ui: &mut Ui, palette: &Palette, actions: &mut Vec<DiscoverAction>) {
    ui.add_space(24.0);
    card(ui, palette, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical_centered(|ui| {
            ui.add_space(12.0);
            ui_icon(ui, Icon::Package, 38.0, palette.accent);
            ui.add_space(8.0);
            ui.label(
                RichText::new("Find the right Windows release in seconds")
                    .size(17.0)
                    .strong()
                    .color(palette.text),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new("RustyGet detects your Windows version and CPU architecture, picks the best Installer (or Portable), and verifies SHA-256 checksums.")
                    .size(12.5)
                    .color(palette.text_muted),
            );
            ui.add_space(16.0);
            ui.label(RichText::new("Try a popular repository:").size(12.0).color(palette.text_subtle));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_space((ui.available_width() - 420.0).max(0.0) * 0.5);
                for sample in ["microsoft/terminal", "BurntSushi/ripgrep", "cli/cli", "Tombytee/RustyGet"] {
                    if secondary_button(ui, palette, Some(Icon::Search), sample).clicked() {
                        actions.push(DiscoverAction::Analyze(sample.to_string()));
                    }
                }
            });
            ui.add_space(12.0);
        });
    });
}
