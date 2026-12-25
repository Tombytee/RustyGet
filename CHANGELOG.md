# Changelog

All notable changes to RustyGet are documented in this file.

## [1.0.1] - 2026-12-25

### Fixed
- **Critical startup failure on Windows 10 with Intel HD Graphics 2000 (and other OpenGL < 3.3 GPUs):**
  - Detected legacy Intel HD / GMA and Microsoft Basic Display adapters safely via Win32 `EnumDisplayDevicesW` *before* loading `opengl32.dll` / `ig4icd64.dll`.
  - Updated automatic fallback policy to require OpenGL 3.3+ (matching `eframe 0.31` / `glutin 0.32`'s default OpenGL 3.3 Core Profile request).
  - Switched Windows DX12 WARP fallback to use `Backends::DX12` only with `Dx12Compiler::Fxc` (no `Backends::GL` probing that could crash legacy Intel OpenGL drivers).
  - Added multi-stage renderer fallback (`DX12 WARP` → `DX12` → `DX12/GL` → `Glow`) wrapped in panic recovery (`panic = "unwind"`).
- **Silent `--version` panic under `windows_subsystem = "windows"`:** replaced `println!` with broken-pipe-safe stdout writing.
- **Zero-dependency Windows CRT:** enabled static CRT linking (`+crt-static`) on `x86_64-pc-windows-msvc` so `VCRUNTIME140.dll` is not required at runtime.

### Added
- Persistent, flushed startup diagnostic logging to `<data_dir>\logs\rustyget-startup.log` (with `%TEMP%\RustyGet\logs` fallback and 2 MB rotation), capturing tracing/log output, adapter probes, renderer attempts, panics, and backtraces.
- Incomplete-startup crash sentinel (`startup.pending`) so even a hard native GPU driver crash triggers automatic DX12 WARP safe mode on the next launch.
- Native Windows error dialog (`MessageBoxW`) when all renderer attempts fail, displaying diagnostic details and the log file path.
- `--smoke-test` flag used by CI to verify real window creation, DX12 WARP rendering, first-frame logging, and clean exit for both Portable and Setup installs.

## [1.0.0] - 2026-12-25

### Added
- Initial release of **RustyGet** — *Built with Rust. Designed for Windows.*
- Modern `egui`/`eframe` native Windows UI with Dark, Light, and System themes and Rust orange (`#F46623`) accent.
- Original procedural 8-tooth gear & download arrow logo (`assets/icon.ico` + vector UI renderer).
- Custom `egui::Painter` vector icon set (zero emoji font dependency).
- GitHub repository URL and `owner/repo` parser with Paste, Clear, Enter-to-analyze, and recent repositories.
- Public GitHub REST API client with zero-auth support, optional token, and rate-limit tracking.
- Accurate Windows 10/11 version detection (`RtlGetVersion`) and CPU architecture detection (`x86`, `x64`, `ARM64`).
- Smart compatibility & recommendation engine (Installer preferred first, Portable second).
- Full release asset list with pre-release support and release notes preview.
- Async streaming downloads with live progress, speed, ETA, cancel, retry, and atomic `.part` finalization.
- Browser fallback shown only when an in-app download fails.
- Streaming SHA-256 calculation, GitHub digest / `SHA256SUMS` auto-verification, manual verification, and copy helpers.
- SQLite persistence (bundled `rusqlite`) for history, favorites, recent repositories, and settings.
- Complete self-updater for `Tombytee/RustyGet` using `latest.json`, Setup/Portable detection, SHA-256 verification, safe replacement with rollback, and `--post-update` verification.
- Intel HD Graphics 2000 / Sandy Bridge compatibility: explicit `x86-64` SSE2 baseline (no AVX2), OpenGL capability probe, zero-MSAA/depth/stencil Glow setup, and automatic WGPU/WARP software fallback.
- Automated Inno Setup 6 packaging and GitHub Actions release workflow.
