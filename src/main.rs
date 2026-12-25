#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use rustyget::app::RustyGetApp;
use rustyget::db::Database;
use rustyget::graphics::{
    probe_graphics, resolve_renderer_override, should_use_software_fallback, GraphicsProbe,
};
use rustyget::logo::window_icon_data;
use rustyget::models::RendererMode;
use rustyget::sysinfo::{data_dir, detect_system};
use rustyget::updater::handle_post_update_args;

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();

    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("RustyGet {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let system = detect_system();
    let post_update = handle_post_update_args(&args, env!("CARGO_PKG_VERSION"));

    // Determine preferred renderer mode (CLI/env override -> saved SQLite setting -> Auto).
    let saved_mode = Database::open(&data_dir(system.install_mode).join("rustyget.db"))
        .map(|db| db.load_settings().renderer_mode)
        .unwrap_or(RendererMode::Auto);
    let env_override = std::env::var("RUSTYGET_RENDERER").ok();
    let renderer_mode = resolve_renderer_override(&args, env_override.as_deref()).unwrap_or(saved_mode);

    let mut graphics = probe_graphics();

    // Decide initial backend carefully for older GPUs such as Intel HD Graphics 2000 on Windows 10.
    let (try_glow_first, reason) = match renderer_mode {
        RendererMode::OpenGl => (true, None),
        RendererMode::Software => (
            false,
            Some("Software compatibility renderer selected by user/flag.".to_string()),
        ),
        RendererMode::Auto => match should_use_software_fallback(&graphics) {
            Some(why) => (false, Some(why)),
            None => (true, None),
        },
    };
    graphics.fallback_reason = reason;

    if try_glow_first {
        let mut glow_graphics = graphics.clone();
        glow_graphics.active_backend = if glow_graphics.is_legacy_intel_hd {
            "Glow / OpenGL (Legacy Intel HD safe mode)".to_string()
        } else {
            "Glow (OpenGL)".to_string()
        };

        let result = run_with_renderer(
            eframe::Renderer::Glow,
            system.clone(),
            glow_graphics,
            post_update.clone(),
        );
        if result.is_ok() {
            return Ok(());
        }

        tracing::warn!("Glow (OpenGL) failed to initialize ({result:?}); falling back to WGPU/WARP software renderer.");
        graphics.fallback_reason = Some(
            "OpenGL (Glow) failed to initialize on this driver; switched automatically to WGPU/WARP compatibility renderer."
                .to_string(),
        );
    }

    graphics.active_backend = "WGPU (WARP / Compatibility Fallback)".to_string();
    run_with_renderer(eframe::Renderer::Wgpu, system, graphics, post_update)
}

fn run_with_renderer(
    renderer: eframe::Renderer,
    system: rustyget::models::SystemInfo,
    graphics: GraphicsProbe,
    post_update: rustyget::updater::PostUpdateStatus,
) -> eframe::Result<()> {
    // Sized cleanly for 1440×900 displays while remaining spacious on larger monitors.
    let viewport = egui::ViewportBuilder::default()
        .with_title(format!("RustyGet — v{}", env!("CARGO_PKG_VERSION")))
        .with_inner_size([1180.0, 740.0])
        .with_min_inner_size([900.0, 580.0])
        .with_icon(window_icon_data());

    let hardware_acceleration = match renderer {
        eframe::Renderer::Glow => eframe::HardwareAcceleration::Preferred,
        eframe::Renderer::Wgpu => eframe::HardwareAcceleration::Off,
    };

    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions {
        viewport,
        renderer,
        hardware_acceleration,
        // Disable MSAA, depth, and stencil buffers — avoids driver crashes on Intel HD Graphics 2000
        // and keeps memory footprint minimal on 8 GB RAM Windows 10 systems.
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        ..Default::default()
    };

    // On Windows 10 Pro 22H2 fallback mode, prefer DirectX 12 WARP (built into Windows 10)
    // and avoid assuming Vulkan hardware support.
    if renderer == eframe::Renderer::Wgpu && std::env::var("WGPU_BACKEND").is_err() {
        #[cfg(windows)]
        {
            options.wgpu_options.wgpu_setup = eframe::egui_wgpu::WgpuSetup::CreateNew(
                eframe::egui_wgpu::WgpuSetupCreateNew {
                    instance_descriptor: eframe::wgpu::InstanceDescriptor {
                        backends: eframe::wgpu::Backends::DX12 | eframe::wgpu::Backends::GL,
                        ..Default::default()
                    },
                    power_preference: eframe::wgpu::PowerPreference::LowPower,
                    native_adapter_selector: Some(std::sync::Arc::new(|adapters, surface| {
                        let compatible = |a: &eframe::wgpu::Adapter| {
                            surface.map_or(true, |s| a.is_surface_supported(s))
                        };
                        adapters
                            .iter()
                            .find(|a| {
                                a.get_info().device_type == eframe::wgpu::DeviceType::Cpu
                                    && compatible(a)
                            })
                            .or_else(|| adapters.iter().find(|a| compatible(a)))
                            .cloned()
                            .ok_or_else(|| {
                                "No compatible WGPU/WARP adapter found on this system.".to_string()
                            })
                    })),
                    ..Default::default()
                },
            );
        }
    }

    eframe::run_native(
        "RustyGet",
        options,
        Box::new(move |cc| Ok(Box::new(RustyGetApp::new(cc, system, graphics, post_update)))),
    )
}
