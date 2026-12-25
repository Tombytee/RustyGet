# RustyGet

**Built with Rust. Designed for Windows.**

RustyGet is a modern, lightweight, native Windows desktop application built with Rust and `egui`/`eframe` for discovering, checking compatibility, downloading, and verifying GitHub releases.

---

## Features

- **Smart Release Finder** — Paste any public GitHub URL or `owner/repo` (no login or token required). Includes **Paste**, **Clear**, **Enter-to-analyze**, and recent repositories.
- **Automatic Windows & CPU Detection** — Detects Windows 10 vs Windows 11 (`RtlGetVersion`) and native CPU architecture (`x86`, `x64`, `ARM64` via `IsWow64Process2` / `GetNativeSystemInfo`).
- **Smart Compatibility Engine** — Classifies every asset by OS, architecture, and package type. Recommends the best compatible **Installer** first, with **Portable** as the second preference.
- **All Assets & Pre-releases** — Inspect every release asset, toggle pre-releases, switch release tags, and view release notes.
- **Streaming In-App Downloads** — Real-time progress bar, transfer speed, ETA, cancel, retry, and atomic `.part` finalization.
- **Browser Fallback on Failure** — Shows an *Open in Browser* fallback button **only** when an in-app download fails.
- **SHA-256 Verification** — Computes SHA-256 during download, auto-verifies against GitHub asset `digest` or companion `SHA256SUMS` files, and lets you paste/verify expected checksums manually.
- **Copy Helpers** — One-click copy for download links and SHA-256 checksums.
- **SQLite Persistence** — History, favorites, recent repositories, and settings stored locally in SQLite (bundled, zero external DLLs).
- **Exact Three Themes** — **Dark** (deep charcoal), **Light** (clean white), and **System**, accented with Rust orange (`#F46623`).
- **Original Gear Logo & Vector Icons** — Custom procedural gear-and-download-arrow emblem and crisp `egui::Painter` icons (no emoji font breakage on Windows 10).
- **Complete Self-Updater** — Checks `Tombytee/RustyGet`'s `latest.json` manifest, compares semver, detects Setup vs Portable mode, downloads & SHA-256 verifies the matching package, performs safe replacement with rollback, restarts, and verifies the post-update version.
- **Public-First API Handling** — Works out of the box without tokens; handles GitHub API rate limits gracefully with reset hints. An optional token can be added in Settings to raise rate limits.

---

## Hardware & Windows Compatibility

RustyGet is built specifically to run cleanly on both modern and older Windows 10/11 PCs, including:

- **CPU baseline:** Explicit `x86-64` (SSE2) target in `.cargo/config.toml` and CI (`-C target-cpu=x86-64`). **No AVX2, FMA, BMI1/BMI2, or F16C instructions required** — compatible with Sandy Bridge CPUs such as **Intel Core i5-2400S**.
- **Graphics compatibility:**
  - Does **not** assume Vulkan, DirectX 11/12 hardware, or OpenGL 3.2+ core features.
  - Probes the system's OpenGL capabilities at startup (`src/graphics.rs`).
  - Defaults to **`eframe::Renderer::Glow`** (OpenGL 2.1–3.1 compatible) with `multisampling: 0`, `depth_buffer: 0`, and `stencil_buffer: 0` for maximum stability on **Intel HD Graphics 2000**.
  - Automatically falls back to **`eframe::Renderer::Wgpu`** (Windows 10 **DX12/WARP software rasterizer** — no Vulkan required) if OpenGL is `< 2.1`, reports Microsoft `GDI Generic`, or fails to initialize.
  - Manual override available via Settings → **Renderer Mode** (`Auto`, `OpenGL (Glow)`, `Software (WARP / Compat)`), `--software-render`, or `RUSTYGET_RENDERER=software`.
- **Display sizing:** Default window `1180×740` (minimum `900×580`), tailored to fit comfortably on **1440×900** displays.

---

## Architecture

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for module responsibilities, compatibility scoring rules, and the `latest.json` self-updater manifest format.

## Building Locally

```bash
cargo test --all-targets
cargo build --release
```

On Windows, Inno Setup 6 compiles `installer/RustyGet.iss` into `dist/RustyGet-Setup.exe`.

## Automated Releases

Pushing to `main` triggers [`.github/workflows/release.yml`](.github/workflows/release.yml), which:
1. Determines version (`v1.0.0` initially, then auto-increments patch version from existing tags).
2. Runs unit and integration tests.
3. Builds `x86_64-pc-windows-msvc` with `-C target-cpu=x86-64`.
4. Packages `RustyGet-Setup.exe` and `RustyGet-Portable.exe`.
5. Generates `SHA256SUMS.txt` and `latest.json`.
6. Creates the version tag and publishes the GitHub Release.

## License

MIT License — see [LICENSE](LICENSE).
