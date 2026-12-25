# Changelog

All notable changes to RustyGet are documented in this file.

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
