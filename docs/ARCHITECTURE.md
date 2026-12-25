# RustyGet Architecture

## Overview

RustyGet is structured as a modular Rust crate (`rustyget` library + `RustyGet` binary) so core logic is thoroughly unit- and integration-tested independently of the GUI loop.

## Modules

| Module | Responsibility |
| --- | --- |
| `src/main.rs` | Entry point, CLI flags (`--version`, `--post-update`, `--software-render`), OpenGL probe, and automatic Glow → WGPU/WARP renderer fallback. |
| `src/app.rs` | `eframe::App` controller, navigation, Tokio runtime task dispatch, MPSC event drain, and toast notifications. |
| `src/models.rs` | Shared domain structs (`RepoInfo`, `Release`, `ReleaseAsset`, `ClassifiedAsset`, `DownloadItem`, `UpdateManifest`, etc.). |
| `src/parser.rs` | Parses and validates `owner/repo` and GitHub URLs (with trailing slashes, `.git`, `/releases/...`, query/fragment). |
| `src/sysinfo.rs` | Windows 10/11 detection (`RtlGetVersion`), native CPU arch (`IsWow64Process2` / `GetNativeSystemInfo`), System theme (`AppsUseLightTheme`), and Setup/Portable install mode detection. |
| `src/graphics.rs` | Win32 OpenGL capability probe (`GDI Generic` / version check / legacy Intel HD detection) and software fallback policy. |
| `src/compat.rs` | Classifies assets (OS, arch, Installer/Portable/Metadata) and scores them with **Installer first, Portable second**. |
| `src/github.rs` | Async GitHub REST API client (`reqwest` + `native-tls`), public zero-auth default, rate-limit header parser, companion `SHA256SUMS` fetcher. |
| `src/downloader.rs` | Streaming HTTP(S) download into `.part` file with smoothed speed, ETA, cancel flag, atomic rename, and on-the-fly SHA-256. |
| `src/checksum.rs` | SHA-256 normalization, file hashing, `SHA256SUMS` / single-hash parser, release body hash extractor, comparison. |
| `src/db.rs` | Bundled SQLite (`rusqlite`) schema for settings, recent repos, favorites, and history. |
| `src/updater.rs` | Self-updater: `latest.json` parsing, `semver` comparison, Setup/Portable selection, SHA-256 verification, safe replacement + rollback PowerShell helper, and post-update verification. |
| `src/theme.rs` | Exact three themes (`Dark`, `Light`, `System`), Rust orange (`#F46623`) palette, rounded styling, and native font loader. |
| `src/logo.rs` | Original procedural 8-tooth gear & download arrow logo (vector UI + RGBA window icon). |
| `src/icons.rs` | Crisp vector icons drawn with `egui::Painter`. |
| `src/ui/*` | Sidebar, Discover, Downloads, History, Favorites, Settings, and reusable widgets. |

## Self-Updater Manifest (`latest.json`)

Published as a release asset on `Tombytee/RustyGet`:

```json
{
  "version": "1.0.0",
  "tag": "v1.0.0",
  "published_at": "2026-12-25T06:00:00Z",
  "release_url": "https://github.com/Tombytee/RustyGet/releases/tag/v1.0.0",
  "notes": "RustyGet v1.0.0 — Built with Rust. Designed for Windows.",
  "assets": {
    "setup": {
      "name": "RustyGet-Setup.exe",
      "url": "https://github.com/Tombytee/RustyGet/releases/download/v1.0.0/RustyGet-Setup.exe",
      "sha256": "<64-char lowercase hex>",
      "size": 12345678
    },
    "portable": {
      "name": "RustyGet-Portable.exe",
      "url": "https://github.com/Tombytee/RustyGet/releases/download/v1.0.0/RustyGet-Portable.exe",
      "sha256": "<64-char lowercase hex>",
      "size": 12345678
    }
  }
}
```

## Renderer Strategy (Legacy GPU Safety)

1. `Auto` (default) probes OpenGL via a hidden Win32 dummy window before initializing `eframe`.
2. OpenGL >= 2.1 hardware drivers (including Intel HD Graphics 2000's OpenGL 3.1 driver) launch with `eframe::Renderer::Glow` (`multisampling: 0`, `depth_buffer: 0`, `stencil_buffer: 0`).
3. If OpenGL `< 2.1`, `GDI Generic`, or `Glow` fails during init, RustyGet falls back to `eframe::Renderer::Wgpu` using Windows 10's built-in **DX12/WARP** software rasterizer (avoiding Vulkan assumptions).
4. Users can force a renderer anytime via Settings → **Renderer Mode** or `--software-render`.
