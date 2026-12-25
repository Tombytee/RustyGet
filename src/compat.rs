use crate::models::{Arch, ClassifiedAsset, Compatibility, PackageKind, ReleaseAsset, TargetOs};

/// Classify and rank all assets in a release for the target Windows architecture.
/// Smart priority:
/// 1. Windows-compatible assets only (never recommends Linux/macOS/source/metadata).
/// 2. Exact CPU architecture match (then Universal/Unknown, then compatible fallback e.g. x86 on x64).
/// 3. **Installer preferred first**, **Portable as second preference**.
pub fn classify_and_rank_assets(assets: &[ReleaseAsset], target_arch: Arch) -> Vec<ClassifiedAsset> {
    let mut classified: Vec<ClassifiedAsset> = assets
        .iter()
        .map(|a| classify_single(a, target_arch))
        .collect();

    // Sort highest score first, then shorter/cleaner filename for ties.
    classified.sort_by(|a, b| {
        b.score
            .cmp(&a.score)
            .then_with(|| a.asset.name.len().cmp(&b.asset.name.len()))
            .then_with(|| a.asset.name.cmp(&b.asset.name))
    });

    // Mark the single best Installer (or best compatible Windows asset if no Installer) as recommended,
    // and mark the best Portable asset as the second preference fallback.
    let best_installer_idx = classified
        .iter()
        .position(|c| {
            c.os == TargetOs::Windows
                && c.kind == PackageKind::Installer
                && matches!(
                    c.compatibility,
                    Compatibility::Recommended | Compatibility::Compatible
                )
        });

    let best_portable_idx = classified
        .iter()
        .position(|c| {
            c.os == TargetOs::Windows
                && c.kind == PackageKind::Portable
                && matches!(
                    c.compatibility,
                    Compatibility::Recommended | Compatibility::Compatible
                )
        });

    // Clear provisional Recommended labels; assign precisely.
    for c in &mut classified {
        c.is_recommended = false;
        c.is_portable_fallback = false;
        if c.compatibility == Compatibility::Recommended {
            c.compatibility = Compatibility::Compatible;
        }
    }

    if let Some(inst_idx) = best_installer_idx {
        classified[inst_idx].is_recommended = true;
        classified[inst_idx].compatibility = Compatibility::Recommended;
        if let Some(port_idx) = best_portable_idx {
            if port_idx != inst_idx {
                classified[port_idx].is_portable_fallback = true;
                classified[port_idx]
                    .reasons
                    .push("Portable alternative".to_string());
            }
        }
    } else if let Some(port_idx) = best_portable_idx {
        // No installer present — Portable becomes the primary recommendation!
        classified[port_idx].is_recommended = true;
        classified[port_idx].compatibility = Compatibility::Recommended;
        classified[port_idx]
            .reasons
            .push("Best available (no installer)".to_string());
    }

    classified
}

fn classify_single(asset: &ReleaseAsset, target_arch: Arch) -> ClassifiedAsset {
    let lower = asset.name.to_ascii_lowercase();
    let mut reasons = Vec::new();

    if is_metadata_file(&lower) {
        return ClassifiedAsset {
            asset: asset.clone(),
            os: TargetOs::Metadata,
            arch: Arch::Unknown,
            kind: PackageKind::Metadata,
            compatibility: Compatibility::Metadata,
            score: -500,
            is_recommended: false,
            is_portable_fallback: false,
            reasons: vec!["Checksum or signature metadata".to_string()],
        };
    }

    let os = detect_os(&lower);
    let arch = detect_arch(&lower);
    let kind = detect_kind(&lower, os);

    if os == TargetOs::MacOs || os == TargetOs::Linux || os == TargetOs::Android {
        return ClassifiedAsset {
            asset: asset.clone(),
            os,
            arch,
            kind,
            compatibility: Compatibility::NonWindows,
            score: -200,
            is_recommended: false,
            is_portable_fallback: false,
            reasons: vec![format!("Built for {}", os.label())],
        };
    }

    if os == TargetOs::Source {
        return ClassifiedAsset {
            asset: asset.clone(),
            os,
            arch,
            kind: PackageKind::Other,
            compatibility: Compatibility::NonWindows,
            score: -250,
            is_recommended: false,
            is_portable_fallback: false,
            reasons: vec!["Source code archive".to_string()],
        };
    }

    // Ignore debug symbols / pdb / unstripped helpers
    let is_debug_or_dev = lower.contains("debug")
        || lower.contains("symbols")
        || lower.ends_with(".pdb")
        || lower.ends_with(".lib")
        || lower.ends_with(".dll");

    let mut score: i32 = 0;

    if os == TargetOs::Windows {
        score += 100;
        reasons.push("Windows package".to_string());
    } else {
        // Unknown OS with .zip/.7z might still be portable Windows
        score += 10;
    }

    let arch_compat = match (target_arch, arch) {
        (t, a) if t == a && t != Arch::Unknown => {
            score += 80;
            reasons.push(format!("Matches {} CPU", t.label()));
            Compatibility::Compatible
        }
        (_, Arch::Universal) => {
            score += 55;
            reasons.push("Universal Windows build".to_string());
            Compatibility::Compatible
        }
        // x64 Windows runs x86 seamlessly via WOW64
        (Arch::X64, Arch::X86) => {
            score += 30;
            reasons.push("32-bit (runs on x64)".to_string());
            Compatibility::Possible
        }
        // ARM64 Windows 11 emulates x64 and x86
        (Arch::Arm64, Arch::X64) => {
            score += 35;
            reasons.push("x64 (emulated on ARM64)".to_string());
            Compatibility::Possible
        }
        (Arch::Arm64, Arch::X86) => {
            score += 20;
            reasons.push("x86 (emulated on ARM64)".to_string());
            Compatibility::Possible
        }
        // x86 Windows CANNOT run x64 or ARM64
        (Arch::X86, Arch::X64 | Arch::Arm64) => {
            score -= 120;
            reasons.push(format!("Requires {} CPU", arch.label()));
            Compatibility::Incompatible
        }
        // x64 Windows CANNOT run ARM64
        (Arch::X64, Arch::Arm64) => {
            score -= 120;
            reasons.push("Requires ARM64 CPU".to_string());
            Compatibility::Incompatible
        }
        (_, Arch::Unknown) => {
            if os == TargetOs::Windows {
                score += 40;
                reasons.push("Architecture unspecified".to_string());
                Compatibility::Compatible
            } else {
                Compatibility::Possible
            }
        }
        _ => Compatibility::Possible,
    };

    // Package type ranking: Installer first, Portable second!
    match kind {
        PackageKind::Installer => {
            score += 60;
            if lower.contains("setup") || lower.contains("installer") || lower.ends_with(".msi") {
                score += 12;
            }
            if lower.ends_with(".exe") {
                score += 4;
            }
            reasons.push("Installer (preferred)".to_string());
        }
        PackageKind::Portable => {
            score += 35;
            if lower.contains("portable") {
                score += 10;
            }
            if lower.ends_with(".exe") {
                score += 6;
            } else if lower.ends_with(".zip") {
                score += 3;
            }
            reasons.push("Portable edition".to_string());
        }
        PackageKind::Other => {
            score -= 20;
        }
        PackageKind::Metadata => {
            score -= 500;
        }
    }

    if is_debug_or_dev {
        score -= 90;
        reasons.push("Debug / symbol file".to_string());
    }

    if asset.sha256.is_some() {
        score += 3;
        reasons.push("SHA-256 available".to_string());
    }

    let compatibility = if os == TargetOs::Unknown && arch_compat == Compatibility::Possible {
        Compatibility::Possible
    } else if is_debug_or_dev && arch_compat != Compatibility::Incompatible {
        Compatibility::Possible
    } else {
        arch_compat
    };

    ClassifiedAsset {
        asset: asset.clone(),
        os,
        arch,
        kind,
        compatibility,
        score,
        is_recommended: false,
        is_portable_fallback: false,
        reasons,
    }
}

fn is_metadata_file(lower: &str) -> bool {
    const META_EXTS: &[&str] = &[
        ".sha256",
        ".sha256sum",
        ".sha512",
        ".sha1",
        ".md5",
        ".sig",
        ".asc",
        ".minisig",
        ".blockmap",
        ".sbom",
        ".spdx",
        ".cdx.json",
        ".txt",
        ".yml",
        ".yaml",
        ".json",
        ".pem",
        ".crt",
        ".zsync",
        ".torrent",
    ];
    if META_EXTS.iter().any(|ext| lower.ends_with(ext)) {
        return true;
    }
    lower.contains("sha256sums") || lower.contains("checksums") || lower.contains("sha512sums")
}

fn detect_os(lower: &str) -> TargetOs {
    // Explicit Windows installer extensions first
    if lower.ends_with(".msi")
        || lower.ends_with(".msix")
        || lower.ends_with(".msixbundle")
        || lower.ends_with(".appx")
        || lower.ends_with(".appxbundle")
        || lower.ends_with(".exe")
    {
        return TargetOs::Windows;
    }

    if lower.ends_with(".dmg")
        || lower.ends_with(".pkg")
        || lower.contains("darwin")
        || lower.contains("macos")
        || lower.contains("osx")
        || lower.contains("-mac-")
        || lower.contains("_mac_")
        || lower.contains(".mac.")
        || lower.contains("apple-")
        || lower.contains("-mac.")
        || lower.contains("-macos")
        || lower.contains("mac-arm64")
        || lower.contains("mac-x64")
    {
        return TargetOs::MacOs;
    }

    if lower.ends_with(".appimage")
        || lower.ends_with(".deb")
        || lower.ends_with(".rpm")
        || lower.ends_with(".flatpak")
        || lower.ends_with(".snap")
        || lower.ends_with(".pkg.tar.zst")
        || lower.contains("linux")
        || lower.contains("gnu")
        || lower.contains("musl")
        || lower.contains("freebsd")
        || lower.contains("openbsd")
        || lower.contains("netbsd")
    {
        return TargetOs::Linux;
    }

    if lower.ends_with(".apk") || lower.ends_with(".aab") || lower.contains("android") {
        return TargetOs::Android;
    }

    if lower.contains("windows")
        || lower.contains("msvc")
        || lower.contains("win32")
        || lower.contains("win64")
        || lower.contains("-win-")
        || lower.contains("_win_")
        || lower.contains(".win.")
        || lower.contains("-win.")
        || lower.contains("win-x64")
        || lower.contains("win-x86")
        || lower.contains("win-arm64")
        || lower.contains("mingw")
    {
        return TargetOs::Windows;
    }

    if lower.contains("source") && (lower.ends_with(".zip") || lower.ends_with(".tar.gz")) {
        return TargetOs::Source;
    }

    TargetOs::Unknown
}

fn detect_arch(lower: &str) -> Arch {
    if lower.contains("universal") || lower.contains("all-arch") || lower.contains("multiarch") {
        return Arch::Universal;
    }
    if lower.contains("arm64") || lower.contains("aarch64") || lower.contains("woa") {
        return Arch::Arm64;
    }
    if lower.contains("x86_64")
        || lower.contains("amd64")
        || lower.contains("win64")
        || lower.contains("x64")
        || lower.contains("_64bit")
        || lower.contains("-64bit")
        || lower.contains("64-bit")
        || lower.contains("win-64")
        || lower.contains("windows-64")
    {
        return Arch::X64;
    }
    if lower.contains("i686")
        || lower.contains("i386")
        || lower.contains("i586")
        || lower.contains("ia32")
        || lower.contains("win32")
        || lower.contains("x86")
        || lower.contains("_32bit")
        || lower.contains("-32bit")
        || lower.contains("32-bit")
        || lower.contains("win-32")
        || lower.contains("windows-32")
    {
        return Arch::X86;
    }
    Arch::Unknown
}

fn detect_kind(lower: &str, os: TargetOs) -> PackageKind {
    if lower.ends_with(".msi")
        || lower.ends_with(".msix")
        || lower.ends_with(".msixbundle")
        || lower.ends_with(".appx")
        || lower.ends_with(".appxbundle")
    {
        return PackageKind::Installer;
    }

    if lower.contains("portable") || lower.contains("noinstall") || lower.contains("standalone") {
        return PackageKind::Portable;
    }

    if lower.ends_with(".exe") {
        if lower.contains("setup")
            || lower.contains("install")
            || lower.contains("installer")
            || lower.contains("inno")
            || lower.contains("nsis")
        {
            return PackageKind::Installer;
        }
        return PackageKind::Portable;
    }

    if os == TargetOs::Windows
        && (lower.ends_with(".zip") || lower.ends_with(".7z") || lower.ends_with(".tar.gz"))
    {
        return PackageKind::Portable;
    }

    PackageKind::Other
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk(name: &str) -> ReleaseAsset {
        ReleaseAsset {
            id: 1,
            name: name.to_string(),
            size: 1024,
            download_count: 10,
            browser_download_url: format!("https://example.com/{name}"),
            content_type: "application/octet-stream".to_string(),
            sha256: None,
        }
    }

    #[test]
    fn prefers_installer_then_portable_for_windows_x64() {
        let assets = vec![
            mk("App-1.0.0-linux-x86_64.AppImage"),
            mk("App-1.0.0-macos-arm64.dmg"),
            mk("App-1.0.0-win-arm64-setup.exe"),
            mk("App-1.0.0-win-x86-setup.exe"),
            mk("App-1.0.0-win-x64-portable.zip"),
            mk("App-1.0.0-win-x64-setup.exe"),
            mk("SHA256SUMS.txt"),
        ];

        let ranked = classify_and_rank_assets(&assets, Arch::X64);
        assert_eq!(ranked[0].asset.name, "App-1.0.0-win-x64-setup.exe");
        assert!(ranked[0].is_recommended);
        assert_eq!(ranked[0].compatibility, Compatibility::Recommended);

        let portable = ranked
            .iter()
            .find(|c| c.asset.name == "App-1.0.0-win-x64-portable.zip")
            .unwrap();
        assert!(portable.is_portable_fallback);
        assert_eq!(portable.kind, PackageKind::Portable);

        let arm64 = ranked
            .iter()
            .find(|c| c.asset.name == "App-1.0.0-win-arm64-setup.exe")
            .unwrap();
        assert_eq!(arm64.compatibility, Compatibility::Incompatible);

        let linux = ranked
            .iter()
            .find(|c| c.asset.name == "App-1.0.0-linux-x86_64.AppImage")
            .unwrap();
        assert_eq!(linux.compatibility, Compatibility::NonWindows);

        let meta = ranked
            .iter()
            .find(|c| c.asset.name == "SHA256SUMS.txt")
            .unwrap();
        assert_eq!(meta.compatibility, Compatibility::Metadata);
    }

    #[test]
    fn falls_back_to_portable_when_no_installer_exists() {
        let assets = vec![
            mk("tool-1.0-x86_64-unknown-linux-musl.tar.gz"),
            mk("tool-1.0-x86_64-pc-windows-msvc.zip"),
        ];
        let ranked = classify_and_rank_assets(&assets, Arch::X64);
        assert_eq!(ranked[0].asset.name, "tool-1.0-x86_64-pc-windows-msvc.zip");
        assert!(ranked[0].is_recommended);
        assert_eq!(ranked[0].kind, PackageKind::Portable);
    }

    #[test]
    fn selects_arm64_and_x86_correctly() {
        let assets = vec![
            mk("App-win-x64.msi"),
            mk("App-win-x86.msi"),
            mk("App-win-arm64.msi"),
        ];
        let for_arm = classify_and_rank_assets(&assets, Arch::Arm64);
        assert_eq!(for_arm[0].asset.name, "App-win-arm64.msi");
        assert!(for_arm[0].is_recommended);

        let for_x86 = classify_and_rank_assets(&assets, Arch::X86);
        assert_eq!(for_x86[0].asset.name, "App-win-x86.msi");
        assert!(for_x86[0].is_recommended);
        assert_eq!(
            for_x86
                .iter()
                .find(|a| a.asset.name == "App-win-x64.msi")
                .unwrap()
                .compatibility,
            Compatibility::Incompatible
        );
    }
}
