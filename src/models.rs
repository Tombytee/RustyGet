use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Exact three application themes supported by RustyGet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    Dark,
    Light,
    #[default]
    System,
}

impl ThemeMode {
    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::Dark => "Dark",
            ThemeMode::Light => "Light",
            ThemeMode::System => "System",
        }
    }

    pub const ALL: [ThemeMode; 3] = [ThemeMode::Dark, ThemeMode::Light, ThemeMode::System];
}

/// Graphics renderer selection for legacy GPU compatibility (e.g. Intel HD Graphics 2000).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum RendererMode {
    /// Automatically probes OpenGL capabilities; uses Glow (OpenGL 2.1-3.1) when supported,
    /// otherwise falls back to WGPU/WARP software rendering.
    #[default]
    Auto,
    /// OpenGL compatibility renderer (eframe Glow).
    OpenGl,
    /// Software / WARP compatibility fallback (WGPU DX12/DX11 WARP on Windows 10).
    Software,
}

impl RendererMode {
    pub fn label(self) -> &'static str {
        match self {
            RendererMode::Auto => "Auto (Recommended)",
            RendererMode::OpenGl => "OpenGL (Glow)",
            RendererMode::Software => "Software (WARP / Compat)",
        }
    }

    pub const ALL: [RendererMode; 3] = [
        RendererMode::Auto,
        RendererMode::OpenGl,
        RendererMode::Software,
    ];
}

/// CPU architecture supported for Windows detection and asset matching.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Arch {
    X86,
    X64,
    Arm64,
    Universal,
    Unknown,
}

impl Arch {
    pub fn label(self) -> &'static str {
        match self {
            Arch::X86 => "x86",
            Arch::X64 => "x64",
            Arch::Arm64 => "ARM64",
            Arch::Universal => "Universal",
            Arch::Unknown => "Any",
        }
    }
}

/// Target operating system inferred from a release asset filename.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TargetOs {
    Windows,
    MacOs,
    Linux,
    Android,
    Metadata,
    Source,
    Unknown,
}

impl TargetOs {
    pub fn label(self) -> &'static str {
        match self {
            TargetOs::Windows => "Windows",
            TargetOs::MacOs => "macOS",
            TargetOs::Linux => "Linux",
            TargetOs::Android => "Android",
            TargetOs::Metadata => "Checksum / Meta",
            TargetOs::Source => "Source",
            TargetOs::Unknown => "Other",
        }
    }
}

/// Package format classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PackageKind {
    Installer,
    Portable,
    Metadata,
    Other,
}

impl PackageKind {
    pub fn label(self) -> &'static str {
        match self {
            PackageKind::Installer => "Installer",
            PackageKind::Portable => "Portable",
            PackageKind::Metadata => "Meta",
            PackageKind::Other => "Other",
        }
    }
}

/// Compatibility rating of an asset relative to the host Windows system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Compatibility {
    Metadata,
    NonWindows,
    Incompatible,
    Possible,
    Compatible,
    Recommended,
}

impl Compatibility {
    pub fn label(self) -> &'static str {
        match self {
            Compatibility::Recommended => "Recommended",
            Compatibility::Compatible => "Compatible",
            Compatibility::Possible => "Possible",
            Compatibility::Incompatible => "Wrong Arch",
            Compatibility::NonWindows => "Non-Windows",
            Compatibility::Metadata => "Checksum / Meta",
        }
    }
}

/// Detected Windows system information.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemInfo {
    pub os_name: String,
    pub os_version: String,
    pub build_number: u32,
    pub is_windows: bool,
    pub is_windows_11: bool,
    pub arch: Arch,
    pub install_mode: InstallMode,
    pub current_exe: PathBuf,
}

/// How RustyGet itself is installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InstallMode {
    Setup,
    Portable,
}

impl InstallMode {
    pub fn label(self) -> &'static str {
        match self {
            InstallMode::Setup => "Setup (Installed)",
            InstallMode::Portable => "Portable",
        }
    }
}

/// Parsed GitHub repository identifier.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RepoId {
    pub owner: String,
    pub repo: String,
}

impl RepoId {
    pub fn full_name(&self) -> String {
        format!("{}/{}", self.owner, self.repo)
    }

    pub fn html_url(&self) -> String {
        format!("https://github.com/{}/{}", self.owner, self.repo)
    }
}

/// GitHub repository metadata returned by the REST API.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepoInfo {
    pub full_name: String,
    pub owner: String,
    pub name: String,
    pub description: String,
    pub html_url: String,
    pub stargazers_count: u64,
    pub language: Option<String>,
    pub license: Option<String>,
    pub archived: bool,
}

/// A GitHub Release asset.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReleaseAsset {
    pub id: u64,
    pub name: String,
    pub size: u64,
    pub download_count: u64,
    pub browser_download_url: String,
    pub content_type: String,
    /// Optional SHA-256 digest (normalized lowercase hex, 64 chars) from GitHub API or companion checksum files.
    pub sha256: Option<String>,
}

/// A GitHub Release entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Release {
    pub id: u64,
    pub tag_name: String,
    pub name: String,
    pub body: String,
    pub html_url: String,
    pub prerelease: bool,
    pub draft: bool,
    pub published_at: Option<DateTime<Utc>>,
    pub assets: Vec<ReleaseAsset>,
}

impl Release {
    pub fn display_title(&self) -> &str {
        if self.name.trim().is_empty() {
            &self.tag_name
        } else {
            &self.name
        }
    }
}

/// An asset enriched with compatibility analysis and ranking score.
#[derive(Debug, Clone)]
pub struct ClassifiedAsset {
    pub asset: ReleaseAsset,
    pub os: TargetOs,
    pub arch: Arch,
    pub kind: PackageKind,
    pub compatibility: Compatibility,
    pub score: i32,
    pub is_recommended: bool,
    pub is_portable_fallback: bool,
    pub reasons: Vec<String>,
}

/// GitHub API rate-limit status parsed from response headers.
#[derive(Debug, Clone, Copy, Default)]
pub struct RateLimitInfo {
    pub limit: Option<u32>,
    pub remaining: Option<u32>,
    pub reset_timestamp: Option<i64>,
}

/// Complete analysis result for a repository lookup.
#[derive(Debug, Clone)]
pub struct RepoAnalysis {
    pub repo: RepoInfo,
    pub releases: Vec<Release>,
    pub rate_limit: RateLimitInfo,
    pub fetched_at: DateTime<Utc>,
}

/// Download status lifecycle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadStatus {
    Downloading,
    Completed,
    Failed(String),
    Cancelled,
}

/// Verification result of SHA-256 checksum comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChecksumState {
    NotChecked,
    /// Calculated hash available, no expected hash to compare against.
    CalculatedOnly,
    Verified,
    Mismatch { expected: String, actual: String },
}

/// Tracked in-app download item.
#[derive(Debug, Clone)]
pub struct DownloadItem {
    pub id: u64,
    pub repo_full_name: String,
    pub tag_name: String,
    pub file_name: String,
    pub url: String,
    pub dest_path: PathBuf,
    pub total_bytes: u64,
    pub downloaded_bytes: u64,
    pub speed_bps: f64,
    pub eta_seconds: Option<f64>,
    pub status: DownloadStatus,
    pub expected_sha256: Option<String>,
    pub actual_sha256: Option<String>,
    pub checksum_state: ChecksumState,
    pub manual_expected_input: String,
    pub started_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
}

impl DownloadItem {
    pub fn progress(&self) -> f32 {
        if self.total_bytes == 0 {
            if self.status == DownloadStatus::Completed {
                1.0
            } else {
                0.0
            }
        } else {
            (self.downloaded_bytes as f32 / self.total_bytes as f32).clamp(0.0, 1.0)
        }
    }
}

/// SQLite-backed download/analysis history entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: i64,
    pub repo_full_name: String,
    pub tag_name: String,
    pub asset_name: String,
    pub file_path: String,
    pub download_url: String,
    pub sha256: Option<String>,
    pub size_bytes: u64,
    pub action: String, // "downloaded" | "analyzed"
    pub created_at: DateTime<Utc>,
}

/// SQLite-backed favorite repository.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FavoriteRepo {
    pub id: i64,
    pub repo_full_name: String,
    pub description: String,
    pub last_tag: Option<String>,
    pub added_at: DateTime<Utc>,
}

/// Persistent application settings stored in SQLite.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub theme: ThemeMode,
    pub renderer_mode: RendererMode,
    pub download_dir: PathBuf,
    pub auto_check_updates: bool,
    pub include_prereleases: bool,
    pub github_token: String,
    pub verify_checksums_auto: bool,
}

/// Manifest published as `latest.json` on GitHub Releases for RustyGet self-updater.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateManifest {
    pub version: String,
    pub tag: String,
    pub published_at: String,
    pub release_url: String,
    pub notes: String,
    pub assets: UpdateAssets,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateAssets {
    pub setup: UpdateAssetInfo,
    pub portable: UpdateAssetInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateAssetInfo {
    pub name: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

/// Outcome of checking for updates.
#[derive(Debug, Clone)]
pub enum UpdateCheckResult {
    UpToDate {
        current_version: String,
        latest_version: String,
    },
    UpdateAvailable {
        current_version: String,
        manifest: UpdateManifest,
        selected_asset: UpdateAssetInfo,
        install_mode: InstallMode,
    },
}

/// Progress state for self-update download/install.
#[derive(Debug, Clone)]
pub enum UpdateInstallState {
    Idle,
    Checking,
    Downloading {
        downloaded: u64,
        total: u64,
        speed_bps: f64,
    },
    Verifying,
    ReadyToInstall {
        package_path: PathBuf,
        asset: UpdateAssetInfo,
        install_mode: InstallMode,
    },
    Installing,
    Error(String),
}
