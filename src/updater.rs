use crate::checksum::{compute_file_sha256, normalize_sha256};
use crate::downloader::{run_streaming_download, DownloadEvent, DownloadRequest};
use crate::format::normalize_version;
use crate::models::{InstallMode, UpdateAssetInfo, UpdateCheckResult, UpdateManifest};
use crate::sysinfo::update_temp_dir;
use reqwest::Client;
use semver::Version;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;
use thiserror::Error;

pub const UPDATE_REPO: &str = "Tombytee/RustyGet";
pub const MANIFEST_URL: &str =
    "https://github.com/Tombytee/RustyGet/releases/latest/download/latest.json";

#[derive(Debug, Error)]
pub enum UpdaterError {
    #[error("Failed to fetch update manifest: {0}")]
    Network(#[from] reqwest::Error),
    #[error("Invalid update manifest: {0}")]
    InvalidManifest(String),
    #[error("Invalid version `{0}`")]
    InvalidVersion(String),
    #[error("Update package download failed: {0}")]
    DownloadFailed(String),
    #[error("SHA-256 verification failed! Expected {expected}, got {actual}. Update aborted.")]
    ChecksumMismatch { expected: String, actual: String },
    #[error("Failed to launch updater: {0}")]
    InstallFailed(String),
}

/// Compare two version strings (ignoring leading `v`). Returns true if `latest > current`.
pub fn is_newer_version(current: &str, latest: &str) -> Result<bool, UpdaterError> {
    let cur_str = normalize_version(current);
    let lat_str = normalize_version(latest);
    let cur = Version::parse(&cur_str).map_err(|_| UpdaterError::InvalidVersion(current.into()))?;
    let lat = Version::parse(&lat_str).map_err(|_| UpdaterError::InvalidVersion(latest.into()))?;
    Ok(lat > cur)
}

/// Select the correct update asset for the current installation mode.
pub fn select_update_asset(manifest: &UpdateManifest, mode: InstallMode) -> UpdateAssetInfo {
    match mode {
        InstallMode::Setup => manifest.assets.setup.clone(),
        InstallMode::Portable => manifest.assets.portable.clone(),
    }
}

/// Parse and validate a `latest.json` manifest string.
pub fn parse_manifest(json_str: &str) -> Result<UpdateManifest, UpdaterError> {
    let manifest: UpdateManifest =
        serde_json::from_str(json_str).map_err(|e| UpdaterError::InvalidManifest(e.to_string()))?;
    let norm = normalize_version(&manifest.version);
    if Version::parse(&norm).is_err() {
        return Err(UpdaterError::InvalidManifest(format!(
            "Invalid manifest version: {}",
            manifest.version
        )));
    }
    if manifest.assets.setup.url.is_empty() || manifest.assets.portable.url.is_empty() {
        return Err(UpdaterError::InvalidManifest(
            "Manifest is missing Setup or Portable download URL.".into(),
        ));
    }
    Ok(manifest)
}

/// Check `Tombytee/RustyGet` for a newer release using `latest.json`.
pub async fn check_for_updates(
    current_version: &str,
    install_mode: InstallMode,
) -> Result<UpdateCheckResult, UpdaterError> {
    check_for_updates_from_url(MANIFEST_URL, current_version, install_mode).await
}

/// Check a specific manifest URL (used by integration tests and main updater).
pub async fn check_for_updates_from_url(
    manifest_url: &str,
    current_version: &str,
    install_mode: InstallMode,
) -> Result<UpdateCheckResult, UpdaterError> {
    let client = Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(15))
        .user_agent(format!("RustyGet/{current_version} (+https://github.com/{UPDATE_REPO})"))
        .build()?;

    let resp = client.get(manifest_url).send().await?;
    if !resp.status().is_success() {
        return Err(UpdaterError::InvalidManifest(format!(
            "Manifest endpoint returned HTTP {}",
            resp.status()
        )));
    }
    let body = resp.text().await?;
    let manifest = parse_manifest(&body)?;

    if is_newer_version(current_version, &manifest.version)? {
        let selected_asset = select_update_asset(&manifest, install_mode);
        Ok(UpdateCheckResult::UpdateAvailable {
            current_version: normalize_version(current_version),
            manifest,
            selected_asset,
            install_mode,
        })
    } else {
        Ok(UpdateCheckResult::UpToDate {
            current_version: normalize_version(current_version),
            latest_version: normalize_version(&manifest.version),
        })
    }
}

/// Download and SHA-256 verify the update package into the temp staging directory.
pub async fn download_and_verify_update<F>(
    client: &Client,
    asset: &UpdateAssetInfo,
    cancel_flag: Arc<AtomicBool>,
    mut on_progress: F,
) -> Result<PathBuf, UpdaterError>
where
    F: FnMut(u64, u64, f64),
{
    let dest_path = update_temp_dir().join(&asset.name);
    let req = DownloadRequest {
        id: 0,
        url: asset.url.clone(),
        dest_path: dest_path.clone(),
        expected_sha256: normalize_sha256(&asset.sha256),
        known_size: asset.size,
        cancel_flag,
    };

    let outcome = run_streaming_download(client, req, |ev| {
        if let DownloadEvent::Progress {
            downloaded,
            total,
            speed_bps,
            ..
        } = ev
        {
            on_progress(downloaded, total, speed_bps);
        }
    })
    .await;

    match outcome {
        DownloadEvent::Completed { dest_path, .. } => {
            // Double-check file digest independently from disk before allowing install.
            let actual = compute_file_sha256(&dest_path)
                .map_err(|e| UpdaterError::DownloadFailed(format!("Hash read error: {e}")))?;
            if let Some(expected) = normalize_sha256(&asset.sha256) {
                if actual != expected {
                    let _ = std::fs::remove_file(&dest_path);
                    return Err(UpdaterError::ChecksumMismatch { expected, actual });
                }
            }
            Ok(dest_path)
        }
        DownloadEvent::Cancelled { .. } => {
            Err(UpdaterError::DownloadFailed("Update download cancelled.".into()))
        }
        DownloadEvent::Failed { error, .. } => Err(UpdaterError::DownloadFailed(error)),
        DownloadEvent::Progress { .. } => unreachable!(),
    }
}

/// Build the safe PowerShell replacement script used for Portable self-updates.
/// Waits for current PID exit, backs up existing exe, swaps in verified new exe,
/// rolls back automatically if copy fails, and relaunches with `--post-update`.
pub fn generate_portable_updater_script(
    pid: u32,
    current_exe: &Path,
    new_exe: &Path,
    expected_version: &str,
) -> String {
    let cur = escape_ps(&current_exe.to_string_lossy());
    let new = escape_ps(&new_exe.to_string_lossy());
    let bak = escape_ps(&format!("{}.bak", current_exe.to_string_lossy()));
    let ver = escape_ps(&normalize_version(expected_version));
    format!(
        r#"$ErrorActionPreference = 'Stop'
$pidToWait = {pid}
$target = '{cur}'
$source = '{new}'
$backup = '{bak}'
$expectedVer = '{ver}'

# Wait up to 30 seconds for RustyGet to exit cleanly
for ($i = 0; $i -lt 60; $i++) {{
    $proc = Get-Process -Id $pidToWait -ErrorAction SilentlyContinue
    if (-not $proc) {{ break }}
    Start-Sleep -Milliseconds 500
}}
Start-Sleep -Milliseconds 300

try {{
    if (Test-Path -LiteralPath $backup) {{
        Remove-Item -LiteralPath $backup -Force -ErrorAction SilentlyContinue
    }}
    if (Test-Path -LiteralPath $target) {{
        Move-Item -LiteralPath $target -Destination $backup -Force
    }}
    Copy-Item -LiteralPath $source -Destination $target -Force
    $size = (Get-Item -LiteralPath $target).Length
    if ($size -le 0) {{
        throw "Copied binary is empty"
    }}
    Start-Process -FilePath $target -ArgumentList "--post-update", $expectedVer
    Remove-Item -LiteralPath $source -Force -ErrorAction SilentlyContinue
}} catch {{
    if (Test-Path -LiteralPath $backup) {{
        Copy-Item -LiteralPath $backup -Destination $target -Force -ErrorAction SilentlyContinue
        Start-Process -FilePath $target -ArgumentList "--update-failed"
    }}
}}
"#
    )
}

/// Launch the verified update installer (Setup) or safe replacement script (Portable).
/// Caller should exit the running application immediately after this returns `Ok(())`.
pub fn apply_update_and_restart(
    package_path: &Path,
    install_mode: InstallMode,
    expected_version: &str,
) -> Result<(), UpdaterError> {
    if !package_path.exists() {
        return Err(UpdaterError::InstallFailed(
            "Downloaded update package no longer exists.".into(),
        ));
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const DETACHED_PROCESS: u32 = 0x0000_0008;

        let norm_ver = normalize_version(expected_version);
        match install_mode {
            InstallMode::Setup => {
                Command::new(package_path)
                    .args([
                        "/VERYSILENT",
                        "/SUPPRESSMSGBOXES",
                        "/NORESTART",
                        "/CLOSEAPPLICATIONS",
                        &format!("/POSTUPDATE={norm_ver}"),
                    ])
                    .creation_flags(DETACHED_PROCESS)
                    .spawn()
                    .map_err(|e| UpdaterError::InstallFailed(format!("Failed to launch installer: {e}")))?;
                Ok(())
            }
            InstallMode::Portable => {
                let current_exe = std::env::current_exe()
                    .map_err(|e| UpdaterError::InstallFailed(format!("Cannot locate running exe: {e}")))?;
                let script = generate_portable_updater_script(
                    std::process::id(),
                    &current_exe,
                    package_path,
                    &norm_ver,
                );
                let script_path = update_temp_dir().join("apply_update.ps1");
                std::fs::write(&script_path, script)
                    .map_err(|e| UpdaterError::InstallFailed(format!("Cannot write updater script: {e}")))?;
                Command::new("powershell.exe")
                    .args([
                        "-NoProfile",
                        "-ExecutionPolicy",
                        "Bypass",
                        "-File",
                        &script_path.to_string_lossy(),
                    ])
                    .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
                    .spawn()
                    .map_err(|e| UpdaterError::InstallFailed(format!("Failed to launch PowerShell updater: {e}")))?;
                Ok(())
            }
        }
    }

    #[cfg(not(windows))]
    {
        let _ = (package_path, install_mode, expected_version);
        Err(UpdaterError::InstallFailed(
            "Self-update replacement is supported on Windows builds only.".into(),
        ))
    }
}

/// Result of checking startup `--post-update <expected>` / `--update-failed` flags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PostUpdateStatus {
    None,
    Verified { version: String },
    VersionMismatch { expected: String, actual: String },
    Failed,
}

/// Parse post-update CLI verification flags and clean up stale backup/temp files.
pub fn handle_post_update_args(args: &[String], running_version: &str) -> PostUpdateStatus {
    // Clean up any leftover `.bak` file next to our exe from a previous portable update.
    if let Ok(exe) = std::env::current_exe() {
        let bak = PathBuf::from(format!("{}.bak", exe.to_string_lossy()));
        if bak.exists() {
            let _ = std::fs::remove_file(&bak);
        }
    }

    for (i, arg) in args.iter().enumerate() {
        if arg == "--update-failed" {
            return PostUpdateStatus::Failed;
        }
        if arg == "--post-update" {
            if let Some(expected) = args.get(i + 1) {
                let exp = normalize_version(expected);
                let act = normalize_version(running_version);
                if exp == act {
                    return PostUpdateStatus::Verified { version: act };
                }
                return PostUpdateStatus::VersionMismatch {
                    expected: exp,
                    actual: act,
                };
            }
        }
        if let Some(expected) = arg.strip_prefix("--post-update=") {
            let exp = normalize_version(expected);
            let act = normalize_version(running_version);
            if exp == act {
                return PostUpdateStatus::Verified { version: act };
            }
            return PostUpdateStatus::VersionMismatch {
                expected: exp,
                actual: act,
            };
        }
    }
    PostUpdateStatus::None
}

fn escape_ps(s: &str) -> String {
    s.replace('\'', "''")
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_MANIFEST: &str = r#"{
        "version": "1.0.1",
        "tag": "v1.0.1",
        "published_at": "2026-12-26T00:00:00Z",
        "release_url": "https://github.com/Tombytee/RustyGet/releases/tag/v1.0.1",
        "notes": "Bug fixes and improvements.",
        "assets": {
            "setup": {
                "name": "RustyGet-Setup.exe",
                "url": "https://github.com/Tombytee/RustyGet/releases/download/v1.0.1/RustyGet-Setup.exe",
                "sha256": "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824",
                "size": 1234567
            },
            "portable": {
                "name": "RustyGet-Portable.exe",
                "url": "https://github.com/Tombytee/RustyGet/releases/download/v1.0.1/RustyGet-Portable.exe",
                "sha256": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
                "size": 987654
            }
        }
    }"#;

    #[test]
    fn parses_manifest_and_selects_correct_package() {
        let m = parse_manifest(SAMPLE_MANIFEST).unwrap();
        assert_eq!(m.version, "1.0.1");
        assert_eq!(
            select_update_asset(&m, InstallMode::Setup).name,
            "RustyGet-Setup.exe"
        );
        assert_eq!(
            select_update_asset(&m, InstallMode::Portable).name,
            "RustyGet-Portable.exe"
        );
    }

    #[test]
    fn compares_semver_versions() {
        assert!(is_newer_version("1.0.0", "1.0.1").unwrap());
        assert!(is_newer_version("v1.0.0", "v1.1.0").unwrap());
        assert!(!is_newer_version("1.0.1", "1.0.1").unwrap());
        assert!(!is_newer_version("1.1.0", "1.0.9").unwrap());
        assert!(is_newer_version("1.0.0-beta.1", "1.0.0").unwrap());
    }

    #[test]
    fn verifies_post_update_args() {
        assert_eq!(
            handle_post_update_args(&["RustyGet.exe".into(), "--post-update".into(), "v1.0.1".into()], "1.0.1"),
            PostUpdateStatus::Verified {
                version: "1.0.1".into()
            }
        );
        assert_eq!(
            handle_post_update_args(&["--post-update=1.0.2".into()], "1.0.1"),
            PostUpdateStatus::VersionMismatch {
                expected: "1.0.2".into(),
                actual: "1.0.1".into()
            }
        );
        assert_eq!(
            handle_post_update_args(&["--update-failed".into()], "1.0.0"),
            PostUpdateStatus::Failed
        );
    }

    #[test]
    fn generates_safe_portable_script_with_rollback() {
        let s = generate_portable_updater_script(
            4242,
            Path::new(r"C:\My Apps\O'Brien\RustyGet-Portable.exe"),
            Path::new(r"C:\Temp\RustyGet-Portable.exe"),
            "v1.0.1",
        );
        assert!(s.contains("$pidToWait = 4242"));
        assert!(s.contains("O''Brien"));
        assert!(s.contains("catch"));
        assert!(s.contains("--post-update"));
        assert!(s.contains("1.0.1"));
    }
}
