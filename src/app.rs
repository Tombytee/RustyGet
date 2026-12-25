use crate::checksum::compare_checksum;
use crate::db::Database;
use crate::downloader::{build_download_client, run_streaming_download, DownloadEvent, DownloadRequest};
use crate::format::sanitize_filename;
use crate::github::GitHubClient;
use crate::graphics::GraphicsProbe;
use crate::icons::{ui_icon, Icon};
use crate::models::{
    AppSettings, ChecksumState, DownloadItem, DownloadStatus, FavoriteRepo, HistoryEntry,
    ReleaseAsset, RepoAnalysis, RepoId, SystemInfo, ThemeMode, UpdateCheckResult,
    UpdateInstallState,
};
use crate::parser::parse_repo_input;
use crate::sysinfo::{data_dir, default_download_dir};
use crate::theme::{apply_theme, configure_fonts, Palette};
use crate::ui::discover::{render_discover, DiscoverAction, DiscoverState};
use crate::ui::downloads::{render_downloads, DownloadAction};
use crate::ui::favorites::{render_favorites, FavoriteAction};
use crate::ui::history::{render_history, HistoryAction};
use crate::ui::settings::{render_settings, SettingsAction};
use crate::ui::sidebar::render_sidebar;
use crate::ui::widgets::secondary_button;
use crate::ui::NavPage;
use crate::updater::{
    apply_update_and_restart, check_for_updates, download_and_verify_update, PostUpdateStatus,
};
use chrono::Utc;
use egui::{Align, CornerRadius, Frame, Layout, Margin, RichText, Stroke};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

enum AppEvent {
    AnalysisDone(Result<RepoAnalysis, String>),
    Download(DownloadEvent),
    UpdateCheckDone(Result<UpdateCheckResult, String>),
    UpdateDownloadProgress {
        downloaded: u64,
        total: u64,
        speed_bps: f64,
    },
    UpdateDownloadDone(Result<(PathBuf, crate::models::UpdateAssetInfo, crate::models::InstallMode), String>),
}

struct Toast {
    message: String,
    is_error: bool,
    is_success: bool,
    expires_at: Instant,
}

pub struct RustyGetApp {
    rt: tokio::runtime::Runtime,
    tx: Sender<AppEvent>,
    rx: Receiver<AppEvent>,
    db: Option<Database>,
    system: SystemInfo,
    graphics: GraphicsProbe,
    settings: AppSettings,
    last_applied_theme: Option<(ThemeMode, bool)>,

    active_page: NavPage,

    // Discover state
    repo_input: String,
    input_error: Option<String>,
    api_error: Option<String>,
    is_loading: bool,
    analysis: Option<RepoAnalysis>,
    selected_release_idx: usize,
    show_all_assets: bool,
    show_release_notes: bool,
    show_metadata_assets: bool,
    recent_repos: Vec<String>,
    rate_limit: crate::models::RateLimitInfo,

    // Downloads state
    next_download_id: u64,
    downloads: Vec<DownloadItem>,
    cancel_flags: HashMap<u64, Arc<AtomicBool>>,

    // History & favorites cache
    history: Vec<HistoryEntry>,
    history_search: String,
    favorites: Vec<FavoriteRepo>,

    // Self-updater state
    update_result: Option<UpdateCheckResult>,
    update_state: UpdateInstallState,
    last_update_error: Option<String>,
    update_cancel_flag: Option<Arc<AtomicBool>>,
    show_update_banner: bool,

    // Toast notification
    toast: Option<Toast>,

    // Startup diagnostics & automated smoke-test mode
    smoke_test: bool,
    frames_rendered: u32,
}

impl RustyGetApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        system: SystemInfo,
        graphics: GraphicsProbe,
        post_update: PostUpdateStatus,
    ) -> Self {
        Self::new_with_options(cc, system, graphics, post_update, false)
    }

    pub fn new_with_options(
        cc: &eframe::CreationContext<'_>,
        system: SystemInfo,
        graphics: GraphicsProbe,
        post_update: PostUpdateStatus,
        smoke_test: bool,
    ) -> Self {
        configure_fonts(&cc.egui_ctx);

        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .or_else(|e| {
                crate::logging::log_warn(format!(
                    "Multi-threaded Tokio runtime init failed ({e}); retrying current-thread runtime."
                ));
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
            })
            .expect("Failed to create tokio runtime");

        let (tx, rx) = mpsc::channel();

        let db_path = data_dir(system.install_mode).join("rustyget.db");
        let db = match Database::open(&db_path) {
            Ok(d) => {
                crate::logging::log_info(format!("Opened SQLite database at {}", db_path.display()));
                Some(d)
            }
            Err(e) => {
                crate::logging::log_warn(format!(
                    "Failed to open SQLite DB at {}: {e}; using in-memory fallback",
                    db_path.display()
                ));
                tracing::warn!("Failed to open SQLite DB at {}: {e}; using in-memory fallback", db_path.display());
                Database::open_in_memory().ok()
            }
        };

        let settings = db
            .as_ref()
            .map(Database::load_settings)
            .unwrap_or_else(|| AppSettings {
                theme: ThemeMode::System,
                renderer_mode: crate::models::RendererMode::Auto,
                download_dir: default_download_dir(),
                auto_check_updates: true,
                include_prereleases: false,
                github_token: String::new(),
                verify_checksums_auto: true,
            });

        let recent_repos = db.as_ref().map(|d| d.list_recent_repos(8)).unwrap_or_default();
        let history = db.as_ref().map(|d| d.list_history(200)).unwrap_or_default();
        let favorites = db.as_ref().map(Database::list_favorites).unwrap_or_default();

        let palette = Palette::resolve(settings.theme);
        apply_theme(&cc.egui_ctx, &palette);
        let last_applied_theme = Some((settings.theme, palette.is_dark));

        let mut app = Self {
            rt,
            tx,
            rx,
            db,
            system,
            graphics,
            settings,
            last_applied_theme,
            active_page: NavPage::Discover,
            repo_input: String::new(),
            input_error: None,
            api_error: None,
            is_loading: false,
            analysis: None,
            selected_release_idx: 0,
            show_all_assets: false,
            show_release_notes: false,
            show_metadata_assets: false,
            recent_repos,
            rate_limit: Default::default(),
            next_download_id: 1,
            downloads: Vec::new(),
            cancel_flags: HashMap::new(),
            history,
            history_search: String::new(),
            favorites,
            update_result: None,
            update_state: UpdateInstallState::Idle,
            last_update_error: None,
            update_cancel_flag: None,
            show_update_banner: false,
            toast: None,
            smoke_test,
            frames_rendered: 0,
        };

        match post_update {
            PostUpdateStatus::Verified { version } => {
                app.push_toast(format!("Successfully updated to RustyGet v{version}!"), true, false);
            }
            PostUpdateStatus::VersionMismatch { expected, actual } => {
                app.push_toast(
                    format!("Update verification warning: expected v{expected}, running v{actual}."),
                    false,
                    true,
                );
            }
            PostUpdateStatus::Failed => {
                app.push_toast("Update failed and rolled back to previous version.", false, true);
            }
            PostUpdateStatus::None => {}
        }

        if app.settings.auto_check_updates && !app.smoke_test {
            app.trigger_update_check(cc.egui_ctx.clone());
        }

        crate::logging::log_info(format!(
            "RustyGetApp initialized (renderer={}, smoke_test={smoke_test}).",
            app.graphics.active_backend
        ));

        app
    }

    fn push_toast(&mut self, msg: impl Into<String>, is_success: bool, is_error: bool) {
        self.toast = Some(Toast {
            message: msg.into(),
            is_error,
            is_success,
            expires_at: Instant::now() + Duration::from_secs(4),
        });
    }

    fn copy_to_clipboard(&mut self, ctx: &egui::Context, text: String, label: String) {
        ctx.copy_text(text.clone());
        if let Ok(mut cb) = arboard::Clipboard::new() {
            let _ = cb.set_text(text);
        }
        self.push_toast(label, true, false);
    }

    fn reload_db_lists(&mut self) {
        if let Some(db) = &self.db {
            self.recent_repos = db.list_recent_repos(8);
            self.history = db.list_history(200);
            self.favorites = db.list_favorites();
        }
    }

    fn trigger_analyze(&mut self, raw_input: String, ctx: egui::Context) {
        let parsed: RepoId = match parse_repo_input(&raw_input) {
            Ok(id) => id,
            Err(e) => {
                self.input_error = Some(e.to_string());
                return;
            }
        };

        self.input_error = None;
        self.api_error = None;
        self.repo_input = parsed.full_name();
        self.is_loading = true;
        self.active_page = NavPage::Discover;

        let token = {
            let t = self.settings.github_token.trim();
            (!t.is_empty()).then(|| t.to_string())
        };
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = match GitHubClient::new(token) {
                Ok(client) => client.analyze_repo(&parsed).await.map_err(|e| e.to_string()),
                Err(e) => Err(e.to_string()),
            };
            let _ = tx.send(AppEvent::AnalysisDone(res));
            ctx.request_repaint();
        });
    }

    fn start_download(
        &mut self,
        repo_full_name: String,
        tag_name: String,
        asset: ReleaseAsset,
        ctx: egui::Context,
    ) {
        let id = self.next_download_id;
        self.next_download_id += 1;

        let safe_name = sanitize_filename(&asset.name);
        let dest_path = self.settings.download_dir.join(&safe_name);
        let cancel_flag = Arc::new(AtomicBool::new(false));
        self.cancel_flags.insert(id, cancel_flag.clone());

        let item = DownloadItem {
            id,
            repo_full_name,
            tag_name,
            file_name: safe_name,
            url: asset.browser_download_url.clone(),
            dest_path: dest_path.clone(),
            total_bytes: asset.size,
            downloaded_bytes: 0,
            speed_bps: 0.0,
            eta_seconds: None,
            status: DownloadStatus::Downloading,
            expected_sha256: asset.sha256.clone(),
            actual_sha256: None,
            checksum_state: ChecksumState::NotChecked,
            manual_expected_input: String::new(),
            started_at: Utc::now(),
            finished_at: None,
        };
        self.downloads.push(item);
        self.active_page = NavPage::Downloads;
        self.push_toast(format!("Downloading {}…", asset.name), false, false);

        let req = DownloadRequest {
            id,
            url: asset.browser_download_url,
            dest_path,
            expected_sha256: if self.settings.verify_checksums_auto {
                asset.sha256
            } else {
                None
            },
            known_size: asset.size,
            cancel_flag,
        };
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let client = match build_download_client() {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.send(AppEvent::Download(DownloadEvent::Failed {
                        id,
                        error: e.to_string(),
                    }));
                    ctx.request_repaint();
                    return;
                }
            };
            run_streaming_download(&client, req, |ev| {
                let _ = tx.send(AppEvent::Download(ev));
                ctx.request_repaint();
            })
            .await;
        });
    }

    fn retry_download(&mut self, id: u64, ctx: egui::Context) {
        let Some(item) = self.downloads.iter_mut().find(|d| d.id == id) else {
            return;
        };
        let cancel_flag = Arc::new(AtomicBool::new(false));
        self.cancel_flags.insert(id, cancel_flag.clone());
        item.downloaded_bytes = 0;
        item.speed_bps = 0.0;
        item.eta_seconds = None;
        item.status = DownloadStatus::Downloading;
        item.actual_sha256 = None;
        item.checksum_state = ChecksumState::NotChecked;
        item.finished_at = None;

        let req = DownloadRequest {
            id,
            url: item.url.clone(),
            dest_path: item.dest_path.clone(),
            expected_sha256: item.expected_sha256.clone(),
            known_size: item.total_bytes,
            cancel_flag,
        };
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let client = match build_download_client() {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.send(AppEvent::Download(DownloadEvent::Failed {
                        id,
                        error: e.to_string(),
                    }));
                    ctx.request_repaint();
                    return;
                }
            };
            run_streaming_download(&client, req, |ev| {
                let _ = tx.send(AppEvent::Download(ev));
                ctx.request_repaint();
            })
            .await;
        });
    }

    fn trigger_update_check(&mut self, ctx: egui::Context) {
        if matches!(self.update_state, UpdateInstallState::Checking) {
            return;
        }
        self.update_state = UpdateInstallState::Checking;
        self.last_update_error = None;
        let current = env!("CARGO_PKG_VERSION").to_string();
        let mode = self.system.install_mode;
        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let res = check_for_updates(&current, mode)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::UpdateCheckDone(res));
            ctx.request_repaint();
        });
    }

    fn trigger_update_download(&mut self, ctx: egui::Context) {
        let Some(UpdateCheckResult::UpdateAvailable {
            selected_asset,
            install_mode,
            ..
        }) = self.update_result.clone()
        else {
            return;
        };

        let cancel_flag = Arc::new(AtomicBool::new(false));
        self.update_cancel_flag = Some(cancel_flag.clone());
        self.last_update_error = None;
        self.update_state = UpdateInstallState::Downloading {
            downloaded: 0,
            total: selected_asset.size,
            speed_bps: 0.0,
        };

        let tx = self.tx.clone();
        self.rt.spawn(async move {
            let client = match build_download_client() {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.send(AppEvent::UpdateDownloadDone(Err(e.to_string())));
                    ctx.request_repaint();
                    return;
                }
            };
            let asset_clone = selected_asset.clone();
            let tx_prog = tx.clone();
            let ctx_prog = ctx.clone();
            let res = download_and_verify_update(&client, &asset_clone, cancel_flag, move |dl, total, spd| {
                let _ = tx_prog.send(AppEvent::UpdateDownloadProgress {
                    downloaded: dl,
                    total,
                    speed_bps: spd,
                });
                ctx_prog.request_repaint();
            })
            .await
            .map(|path| (path, selected_asset, install_mode))
            .map_err(|e| e.to_string());
            let _ = tx.send(AppEvent::UpdateDownloadDone(res));
            ctx.request_repaint();
        });
    }

    fn drain_events(&mut self) {
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                AppEvent::AnalysisDone(Ok(analysis)) => {
                    self.is_loading = false;
                    self.api_error = None;
                    self.rate_limit = analysis.rate_limit;
                    // Select first non-prerelease release when pre-releases are hidden.
                    self.selected_release_idx = analysis
                        .releases
                        .iter()
                        .position(|r| self.settings.include_prereleases || !r.prerelease)
                        .unwrap_or(0);
                    let full = analysis.repo.full_name.clone();
                    let tag = analysis
                        .releases
                        .get(self.selected_release_idx)
                        .map(|r| r.tag_name.clone())
                        .unwrap_or_default();
                    if let Some(db) = &self.db {
                        let _ = db.add_recent_repo(&full);
                        let _ = db.add_history(&full, &tag, "", "", &analysis.repo.html_url, None, 0, "analyzed");
                    }
                    self.analysis = Some(analysis);
                    self.reload_db_lists();
                }
                AppEvent::AnalysisDone(Err(err)) => {
                    self.is_loading = false;
                    self.api_error = Some(err);
                }
                AppEvent::Download(dl_ev) => match dl_ev {
                    DownloadEvent::Progress {
                        id,
                        downloaded,
                        total,
                        speed_bps,
                        eta_seconds,
                    } => {
                        if let Some(item) = self.downloads.iter_mut().find(|d| d.id == id) {
                            item.downloaded_bytes = downloaded;
                            if total > 0 {
                                item.total_bytes = total;
                            }
                            item.speed_bps = speed_bps;
                            item.eta_seconds = eta_seconds;
                        }
                    }
                    DownloadEvent::Completed {
                        id,
                        dest_path,
                        total_bytes,
                        sha256,
                        checksum_state,
                    } => {
                        self.cancel_flags.remove(&id);
                        let mut toast_msg = None;
                        if let Some(item) = self.downloads.iter_mut().find(|d| d.id == id) {
                            item.downloaded_bytes = total_bytes;
                            item.total_bytes = total_bytes.max(item.total_bytes);
                            item.dest_path = dest_path.clone();
                            item.actual_sha256 = Some(sha256.clone());
                            item.checksum_state = checksum_state.clone();
                            item.status = DownloadStatus::Completed;
                            item.finished_at = Some(Utc::now());
                            if let Some(db) = &self.db {
                                let _ = db.add_history(
                                    &item.repo_full_name,
                                    &item.tag_name,
                                    &item.file_name,
                                    &dest_path.to_string_lossy(),
                                    &item.url,
                                    Some(&sha256),
                                    total_bytes,
                                    "downloaded",
                                );
                            }
                            toast_msg = Some(match checksum_state {
                                ChecksumState::Verified => (format!("Downloaded & verified {}", item.file_name), true, false),
                                ChecksumState::Mismatch { .. } => (format!("SHA-256 MISMATCH for {}!", item.file_name), false, true),
                                _ => (format!("Downloaded {}", item.file_name), true, false),
                            });
                        }
                        self.reload_db_lists();
                        if let Some((msg, ok, err)) = toast_msg {
                            self.push_toast(msg, ok, err);
                        }
                    }
                    DownloadEvent::Cancelled { id } => {
                        self.cancel_flags.remove(&id);
                        if let Some(item) = self.downloads.iter_mut().find(|d| d.id == id) {
                            item.status = DownloadStatus::Cancelled;
                            item.speed_bps = 0.0;
                            item.eta_seconds = None;
                        }
                        self.push_toast("Download cancelled", false, false);
                    }
                    DownloadEvent::Failed { id, error } => {
                        self.cancel_flags.remove(&id);
                        if let Some(item) = self.downloads.iter_mut().find(|d| d.id == id) {
                            item.status = DownloadStatus::Failed(error.clone());
                            item.speed_bps = 0.0;
                            item.eta_seconds = None;
                        }
                        self.push_toast(format!("Download failed: {error}"), false, true);
                    }
                },
                AppEvent::UpdateCheckDone(Ok(res)) => {
                    self.update_state = UpdateInstallState::Idle;
                    self.last_update_error = None;
                    if matches!(res, UpdateCheckResult::UpdateAvailable { .. }) {
                        self.show_update_banner = true;
                    }
                    self.update_result = Some(res);
                }
                AppEvent::UpdateCheckDone(Err(err)) => {
                    self.update_state = UpdateInstallState::Error(err.clone());
                    self.last_update_error = Some(err);
                }
                AppEvent::UpdateDownloadProgress {
                    downloaded,
                    total,
                    speed_bps,
                } => {
                    self.update_state = UpdateInstallState::Downloading {
                        downloaded,
                        total,
                        speed_bps,
                    };
                }
                AppEvent::UpdateDownloadDone(Ok((package_path, asset, install_mode))) => {
                    self.update_cancel_flag = None;
                    self.update_state = UpdateInstallState::ReadyToInstall {
                        package_path,
                        asset,
                        install_mode,
                    };
                    self.push_toast("Update downloaded and SHA-256 verified! Ready to install.", true, false);
                }
                AppEvent::UpdateDownloadDone(Err(err)) => {
                    self.update_cancel_flag = None;
                    self.update_state = UpdateInstallState::Error(err.clone());
                    self.last_update_error = Some(err.clone());
                    self.push_toast(format!("Update failed: {err}"), false, true);
                }
            }
        }
    }
}

impl eframe::App for RustyGetApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.frames_rendered == 0 {
            crate::logging::mark_first_frame_rendered();
        }
        self.frames_rendered = self.frames_rendered.saturating_add(1);
        if self.smoke_test {
            if self.frames_rendered >= 3 {
                crate::logging::log_info(format!(
                    "Smoke test succeeded after {} rendered frames (renderer={}).",
                    self.frames_rendered, self.graphics.active_backend
                ));
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                ctx.request_repaint();
            }
        }

        self.drain_events();

        // Dynamically re-apply theme when changed (or when System theme flips).
        let palette = Palette::resolve(self.settings.theme);
        if self.last_applied_theme != Some((self.settings.theme, palette.is_dark)) {
            apply_theme(ctx, &palette);
            self.last_applied_theme = Some((self.settings.theme, palette.is_dark));
        }

        // Request repaint smoothly while any download/loading is active.
        let has_active_dl = self
            .downloads
            .iter()
            .any(|d| d.status == DownloadStatus::Downloading);
        if has_active_dl
            || self.is_loading
            || matches!(
                self.update_state,
                UpdateInstallState::Checking
                    | UpdateInstallState::Downloading { .. }
                    | UpdateInstallState::Verifying
            )
        {
            ctx.request_repaint_after(Duration::from_millis(80));
        }

        // Left sidebar
        let active_dl_count = self
            .downloads
            .iter()
            .filter(|d| d.status == DownloadStatus::Downloading)
            .count();
        let fav_count = self.favorites.len();
        egui::SidePanel::left("rustyget_sidebar")
            .resizable(false)
            .exact_width(220.0)
            .frame(Frame::NONE.fill(palette.sidebar_bg))
            .show(ctx, |ui| {
                render_sidebar(
                    ui,
                    &palette,
                    &mut self.active_page,
                    active_dl_count,
                    fav_count,
                    &self.system,
                    self.update_result.as_ref(),
                );
            });

        // Main content area
        egui::CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(palette.bg)
                    .inner_margin(Margin::symmetric(24, 20)),
            )
            .show(ctx, |ui| {
                // Global update banner when a newer version is available
                if self.show_update_banner {
                    if let Some(UpdateCheckResult::UpdateAvailable { manifest, .. }) =
                        self.update_result.clone()
                    {
                        Frame::new()
                            .fill(palette.accent_soft)
                            .stroke(Stroke::new(1.0_f32, palette.accent))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(14, 9))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    ui_icon(ui, Icon::Sparkle, 15.0, palette.accent);
                                    ui.label(
                                        RichText::new(format!(
                                            "RustyGet v{} is available (you have v{}).",
                                            manifest.version,
                                            env!("CARGO_PKG_VERSION")
                                        ))
                                        .size(12.5)
                                        .strong()
                                        .color(palette.accent_text),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if secondary_button(ui, &palette, Some(Icon::Close), "Dismiss").clicked() {
                                            self.show_update_banner = false;
                                        }
                                        if secondary_button(ui, &palette, Some(Icon::Download), "View Update").clicked() {
                                            self.active_page = NavPage::Settings;
                                        }
                                    });
                                });
                            });
                        ui.add_space(12.0);
                    }
                }

                match self.active_page {
                    NavPage::Discover => {
                        let is_fav = self
                            .analysis
                            .as_ref()
                            .and_then(|a| self.db.as_ref().map(|d| d.is_favorite(&a.repo.full_name)))
                            .unwrap_or(false);
                        let actions = render_discover(
                            ui,
                            &palette,
                            DiscoverState {
                                repo_input: &mut self.repo_input,
                                input_error: self.input_error.as_deref(),
                                api_error: self.api_error.as_deref(),
                                is_loading: self.is_loading,
                                analysis: self.analysis.as_ref(),
                                selected_release_idx: self.selected_release_idx,
                                include_prereleases: self.settings.include_prereleases,
                                show_all_assets: &mut self.show_all_assets,
                                show_release_notes: &mut self.show_release_notes,
                                show_metadata_assets: &mut self.show_metadata_assets,
                                recent_repos: &self.recent_repos,
                                is_favorite: is_fav,
                                rate_limit: self.rate_limit,
                                system: &self.system,
                            },
                        );
                        for act in actions {
                            match act {
                                DiscoverAction::Analyze(raw) => self.trigger_analyze(raw, ctx.clone()),
                                DiscoverAction::PasteClipboard => {
                                    if let Ok(mut cb) = arboard::Clipboard::new() {
                                        if let Ok(text) = cb.get_text() {
                                            self.repo_input = text.trim().to_string();
                                            self.input_error = None;
                                        }
                                    }
                                }
                                DiscoverAction::ClearInput => {
                                    self.repo_input.clear();
                                    self.input_error = None;
                                    self.api_error = None;
                                }
                                DiscoverAction::ToggleFavorite {
                                    full_name,
                                    description,
                                    last_tag,
                                } => {
                                    if let Some(db) = &self.db {
                                        if db.is_favorite(&full_name) {
                                            let _ = db.remove_favorite(&full_name);
                                            self.push_toast("Removed from Favorites", false, false);
                                        } else {
                                            let _ = db.add_favorite(&full_name, &description, last_tag.as_deref());
                                            self.push_toast("Added to Favorites", true, false);
                                        }
                                    }
                                    self.reload_db_lists();
                                }
                                DiscoverAction::StartDownload {
                                    repo_full_name,
                                    tag_name,
                                    asset,
                                } => self.start_download(repo_full_name, tag_name, asset, ctx.clone()),
                                DiscoverAction::CopyText { text, label } => {
                                    self.copy_to_clipboard(ctx, text, label);
                                }
                                DiscoverAction::OpenUrl(url) => {
                                    let _ = open::that(&url);
                                }
                                DiscoverAction::SelectRelease(idx) => {
                                    self.selected_release_idx = idx;
                                }
                                DiscoverAction::TogglePrereleases(val) => {
                                    self.settings.include_prereleases = val;
                                    if let Some(db) = &self.db {
                                        let _ = db.save_settings(&self.settings);
                                    }
                                    if let Some(a) = &self.analysis {
                                        if !val
                                            && a.releases
                                                .get(self.selected_release_idx)
                                                .map(|r| r.prerelease)
                                                .unwrap_or(false)
                                        {
                                            self.selected_release_idx = a
                                                .releases
                                                .iter()
                                                .position(|r| !r.prerelease)
                                                .unwrap_or(0);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    NavPage::Downloads => {
                        let actions = render_downloads(ui, &palette, &mut self.downloads);
                        for act in actions {
                            match act {
                                DownloadAction::Cancel(id) => {
                                    if let Some(flag) = self.cancel_flags.get(&id) {
                                        flag.store(true, Ordering::Relaxed);
                                    }
                                }
                                DownloadAction::Retry(id) => self.retry_download(id, ctx.clone()),
                                DownloadAction::Remove(id) => {
                                    self.downloads.retain(|d| d.id != id);
                                }
                                DownloadAction::ClearFinished => {
                                    self.downloads.retain(|d| d.status == DownloadStatus::Downloading);
                                }
                                DownloadAction::VerifyManual { id, expected } => {
                                    let mut msg: Option<(&'static str, bool, bool)> = None;
                                    if let Some(item) = self.downloads.iter_mut().find(|d| d.id == id) {
                                        if let Some(actual) = &item.actual_sha256 {
                                            let st = compare_checksum(Some(&expected), actual);
                                            msg = Some(match &st {
                                                ChecksumState::Verified => ("SHA-256 matches!", true, false),
                                                ChecksumState::Mismatch { .. } => ("SHA-256 does NOT match!", false, true),
                                                _ => ("Enter a valid 64-character hex SHA-256.", false, true),
                                            });
                                            item.checksum_state = st;
                                        }
                                    }
                                    if let Some((m, ok, err)) = msg {
                                        self.push_toast(m, ok, err);
                                    }
                                }
                                DownloadAction::OpenFile(p) => {
                                    let _ = open::that(p);
                                }
                                DownloadAction::OpenFolder(p) => {
                                    let dir = p.parent().map(PathBuf::from).unwrap_or(p);
                                    let _ = open::that(dir);
                                }
                                DownloadAction::OpenBrowserFallback(url) => {
                                    let _ = open::that(url);
                                }
                                DownloadAction::CopyText { text, label } => {
                                    self.copy_to_clipboard(ctx, text, label);
                                }
                            }
                        }
                    }
                    NavPage::History => {
                        let actions =
                            render_history(ui, &palette, &self.history, &mut self.history_search);
                        for act in actions {
                            match act {
                                HistoryAction::Analyze(repo) => self.trigger_analyze(repo, ctx.clone()),
                                HistoryAction::OpenFolder(dir) => {
                                    let _ = open::that(dir);
                                }
                                HistoryAction::CopyText { text, label } => {
                                    self.copy_to_clipboard(ctx, text, label);
                                }
                                HistoryAction::Delete(id) => {
                                    if let Some(db) = &self.db {
                                        let _ = db.delete_history(id);
                                    }
                                    self.reload_db_lists();
                                }
                                HistoryAction::ClearAll => {
                                    if let Some(db) = &self.db {
                                        let _ = db.clear_history();
                                    }
                                    self.reload_db_lists();
                                    self.push_toast("History cleared", false, false);
                                }
                            }
                        }
                    }
                    NavPage::Favorites => {
                        let actions = render_favorites(ui, &palette, &self.favorites);
                        for act in actions {
                            match act {
                                FavoriteAction::Analyze(repo) => self.trigger_analyze(repo, ctx.clone()),
                                FavoriteAction::OpenUrl(url) => {
                                    let _ = open::that(url);
                                }
                                FavoriteAction::Remove(repo) => {
                                    if let Some(db) = &self.db {
                                        let _ = db.remove_favorite(&repo);
                                    }
                                    self.reload_db_lists();
                                    self.push_toast("Removed from Favorites", false, false);
                                }
                            }
                        }
                    }
                    NavPage::Settings => {
                        let actions = render_settings(
                            ui,
                            &palette,
                            &mut self.settings,
                            &self.system,
                            &self.graphics,
                            self.update_result.as_ref(),
                            &self.update_state,
                            self.last_update_error.as_deref(),
                        );
                        for act in actions {
                            match act {
                                SettingsAction::SaveSettings => {
                                    if let Some(db) = &self.db {
                                        let _ = db.save_settings(&self.settings);
                                    }
                                }
                                SettingsAction::BrowseDownloadDir => {
                                    if let Some(folder) = rfd::FileDialog::new()
                                        .set_directory(&self.settings.download_dir)
                                        .pick_folder()
                                    {
                                        self.settings.download_dir = folder;
                                        if let Some(db) = &self.db {
                                            let _ = db.save_settings(&self.settings);
                                        }
                                        self.push_toast("Download folder updated", true, false);
                                    }
                                }
                                SettingsAction::OpenDownloadDir => {
                                    let _ = std::fs::create_dir_all(&self.settings.download_dir);
                                    let _ = open::that(&self.settings.download_dir);
                                }
                                SettingsAction::ResetDownloadDir => {
                                    self.settings.download_dir = default_download_dir();
                                    if let Some(db) = &self.db {
                                        let _ = db.save_settings(&self.settings);
                                    }
                                    self.push_toast("Download folder reset to default", false, false);
                                }
                                SettingsAction::CheckForUpdates => self.trigger_update_check(ctx.clone()),
                                SettingsAction::DownloadUpdate => self.trigger_update_download(ctx.clone()),
                                SettingsAction::InstallUpdateNow => {
                                    if let UpdateInstallState::ReadyToInstall {
                                        package_path,
                                        install_mode,
                                        ..
                                    } = self.update_state.clone()
                                    {
                                        let expected_ver = match &self.update_result {
                                            Some(UpdateCheckResult::UpdateAvailable { manifest, .. }) => {
                                                manifest.version.clone()
                                            }
                                            _ => env!("CARGO_PKG_VERSION").to_string(),
                                        };
                                        self.update_state = UpdateInstallState::Installing;
                                        match apply_update_and_restart(&package_path, install_mode, &expected_ver) {
                                            Ok(()) => {
                                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                            }
                                            Err(e) => {
                                                let msg = e.to_string();
                                                self.update_state = UpdateInstallState::Error(msg.clone());
                                                self.last_update_error = Some(msg.clone());
                                                self.push_toast(msg, false, true);
                                            }
                                        }
                                    }
                                }
                                SettingsAction::OpenReleaseUrl(url) => {
                                    let _ = open::that(url);
                                }
                            }
                        }
                    }
                }
            });

        // Floating toast notification at bottom-right
        if let Some(toast) = &self.toast {
            if Instant::now() < toast.expires_at {
                ctx.request_repaint_after(Duration::from_millis(120));
                let (bg, border, fg) = if toast.is_error {
                    (palette.error_soft, palette.error, palette.error)
                } else if toast.is_success {
                    (palette.success_soft, palette.success, palette.success)
                } else {
                    (palette.card, palette.border_strong, palette.text)
                };
                egui::Area::new(egui::Id::new("rustyget_toast"))
                    .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-24.0, -20.0))
                    .show(ctx, |ui| {
                        Frame::new()
                            .fill(if palette.is_dark {
                                egui::Color32::from_rgb(28, 31, 38)
                            } else {
                                egui::Color32::WHITE
                            })
                            .stroke(Stroke::new(1.2_f32, border))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(Margin::symmetric(14, 9))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let ic = if toast.is_error {
                                        Icon::Warning
                                    } else if toast.is_success {
                                        Icon::Check
                                    } else {
                                        Icon::Info
                                    };
                                    ui_icon(ui, ic, 14.0, fg);
                                    let _ = bg;
                                    ui.label(RichText::new(&toast.message).size(12.5).color(fg));
                                });
                            });
                    });
            } else {
                self.toast = None;
            }
        }
    }
}
