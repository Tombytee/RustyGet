#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use rustyget::app::RustyGetApp;
use rustyget::db::Database;
use rustyget::graphics::{
    probe_graphics_with_options, resolve_renderer_override, should_use_software_fallback,
    GraphicsProbe,
};
use rustyget::logging::{
    has_rendered_first_frame, init_logging, install_panic_hook, log_error, log_info, log_warn,
    mark_startup_pending, report_fatal_error, safe_stdout_println, set_recoverable_attempt,
    take_last_panic, take_previous_crash_sentinel,
};
use rustyget::logo::window_icon_data;
use rustyget::models::{RendererMode, SystemInfo};
use rustyget::sysinfo::{data_dir, detect_system};
use rustyget::updater::{handle_post_update_args, PostUpdateStatus};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::process::ExitCode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RenderAttempt {
    GlowHardware,
    GlowSoftware,
    #[cfg(windows)]
    WgpuDx12Warp,
    #[cfg(windows)]
    WgpuDx12Any,
    #[cfg(windows)]
    WgpuDx12OrGl,
    #[cfg(not(windows))]
    WgpuAuto,
}

impl RenderAttempt {
    fn label(self) -> &'static str {
        match self {
            RenderAttempt::GlowHardware => "Glow (OpenGL)",
            RenderAttempt::GlowSoftware => "Glow (OpenGL Compatibility / No-HW)",
            #[cfg(windows)]
            RenderAttempt::WgpuDx12Warp => "WGPU (DirectX 12 WARP Software Fallback)",
            #[cfg(windows)]
            RenderAttempt::WgpuDx12Any => "WGPU (DirectX 12)",
            #[cfg(windows)]
            RenderAttempt::WgpuDx12OrGl => "WGPU (DirectX 12 / OpenGL Fallback)",
            #[cfg(not(windows))]
            RenderAttempt::WgpuAuto => "WGPU (Compatibility Fallback)",
        }
    }

    fn eframe_renderer(self) -> eframe::Renderer {
        match self {
            RenderAttempt::GlowHardware | RenderAttempt::GlowSoftware => eframe::Renderer::Glow,
            #[cfg(windows)]
            RenderAttempt::WgpuDx12Warp
            | RenderAttempt::WgpuDx12Any
            | RenderAttempt::WgpuDx12OrGl => eframe::Renderer::Wgpu,
            #[cfg(not(windows))]
            RenderAttempt::WgpuAuto => eframe::Renderer::Wgpu,
        }
    }
}

fn build_attempt_plan(
    renderer_mode: RendererMode,
    graphics: &GraphicsProbe,
    prior_crash_safe_mode: bool,
) -> (Vec<RenderAttempt>, Option<String>) {
    let force_software_reason = if prior_crash_safe_mode && renderer_mode == RendererMode::Auto {
        Some("Previous launch did not reach its first frame; starting in DX12 WARP safe mode.".into())
    } else {
        match renderer_mode {
            RendererMode::OpenGl => None,
            RendererMode::Software => {
                Some("Software compatibility renderer selected by user/flag.".into())
            }
            RendererMode::Auto => should_use_software_fallback(graphics),
        }
    };

    #[cfg(windows)]
    let plan = match (renderer_mode, force_software_reason.is_some()) {
        (RendererMode::OpenGl, _) => vec![
            RenderAttempt::GlowHardware,
            RenderAttempt::WgpuDx12Warp,
            RenderAttempt::WgpuDx12Any,
        ],
        (RendererMode::Software, _) | (RendererMode::Auto, true) => vec![
            RenderAttempt::WgpuDx12Warp,
            RenderAttempt::WgpuDx12Any,
            RenderAttempt::WgpuDx12OrGl,
            RenderAttempt::GlowSoftware,
        ],
        (RendererMode::Auto, false) => vec![
            RenderAttempt::GlowHardware,
            RenderAttempt::WgpuDx12Warp,
            RenderAttempt::WgpuDx12Any,
        ],
    };

    #[cfg(not(windows))]
    let plan = match (renderer_mode, force_software_reason.is_some()) {
        (RendererMode::OpenGl, _) => vec![RenderAttempt::GlowHardware, RenderAttempt::WgpuAuto],
        (RendererMode::Software, _) | (RendererMode::Auto, true) => {
            vec![RenderAttempt::WgpuAuto, RenderAttempt::GlowSoftware]
        }
        (RendererMode::Auto, false) => vec![RenderAttempt::GlowHardware, RenderAttempt::WgpuAuto],
    };

    (plan, force_software_reason)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();

    if args.iter().any(|a| a == "--version" || a == "-V") {
        safe_stdout_println(&format!("RustyGet {}", env!("CARGO_PKG_VERSION")));
        return ExitCode::SUCCESS;
    }

    let smoke_test = args.iter().any(|a| a == "--smoke-test");

    let system = detect_system();
    let app_data_dir = data_dir(system.install_mode);
    let log_path = init_logging(&app_data_dir);
    install_panic_hook();

    log_info("================================================================");
    log_info(format!(
        "RustyGet v{} starting (smoke_test={smoke_test})",
        env!("CARGO_PKG_VERSION")
    ));
    log_info(format!("Executable: {}", system.current_exe.display()));
    log_info(format!("Arguments: {:?}", args));
    log_info(format!(
        "OS: {} ({}, build {}) | Arch: {:?} | Install mode: {:?}",
        system.os_name, system.os_version, system.build_number, system.arch, system.install_mode
    ));
    log_info(format!(
        "Data dir: {} | Log file: {}",
        app_data_dir.display(),
        log_path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "unavailable".into())
    ));

    let prior_crash = take_previous_crash_sentinel();
    let prior_crash_safe_mode = if let Some(prev) = prior_crash {
        log_warn(format!(
            "Detected incomplete previous startup ({prev}); enabling safe software renderer mode."
        ));
        true
    } else {
        false
    };

    let post_update = handle_post_update_args(&args, env!("CARGO_PKG_VERSION"));
    if post_update != PostUpdateStatus::None {
        log_info(format!("Post-update status: {post_update:?}"));
    }

    // Determine preferred renderer mode (CLI/env override -> saved SQLite setting -> Auto).
    let db_path = app_data_dir.join("rustyget.db");
    let saved_mode = match Database::open(&db_path) {
        Ok(db) => db.load_settings().renderer_mode,
        Err(e) => {
            log_warn(format!(
                "Could not read saved renderer setting from {}: {e}; defaulting to Auto.",
                db_path.display()
            ));
            RendererMode::Auto
        }
    };
    let env_override = std::env::var("RUSTYGET_RENDERER").ok();
    let renderer_mode =
        resolve_renderer_override(&args, env_override.as_deref()).unwrap_or(saved_mode);
    log_info(format!(
        "Renderer mode: {renderer_mode:?} (saved={saved_mode:?}, env={env_override:?})"
    ));

    let skip_gl_probe = renderer_mode == RendererMode::Software
        || (renderer_mode == RendererMode::Auto && prior_crash_safe_mode);
    let mut graphics = probe_graphics_with_options(skip_gl_probe);
    log_info(format!(
        "Graphics probe: adapters={:?} | vendor='{}' | renderer='{}' | version='{}' | gdi_generic={} | legacy_intel_hd={} | skip_reason={:?}",
        graphics.display_adapters,
        graphics.gl_vendor,
        graphics.gl_renderer,
        graphics.gl_version,
        graphics.is_gdi_generic,
        graphics.is_legacy_intel_hd,
        graphics.fallback_reason
    ));

    let (plan, initial_reason) =
        build_attempt_plan(renderer_mode, &graphics, prior_crash_safe_mode);
    graphics.fallback_reason = initial_reason;
    log_info(format!(
        "Renderer attempt plan: {:?}",
        plan.iter().map(|a| a.label()).collect::<Vec<_>>()
    ));

    let mut failures: Vec<String> = Vec::new();
    for (idx, attempt) in plan.iter().copied().enumerate() {
        let mut attempt_graphics = graphics.clone();
        attempt_graphics.active_backend = attempt.label().to_string();
        if idx > 0 {
            attempt_graphics.fallback_reason = Some(format!(
                "Previous renderer failed; switched automatically to {}.",
                attempt.label()
            ));
        }

        log_info(format!(
            "Attempting renderer [{}/{}]: {}",
            idx + 1,
            plan.len(),
            attempt.label()
        ));
        mark_startup_pending(attempt.label());
        set_recoverable_attempt(true);

        let sys_clone = system.clone();
        let pu_clone = post_update.clone();
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            run_with_attempt(attempt, sys_clone, attempt_graphics, pu_clone, smoke_test)
        }));
        set_recoverable_attempt(false);

        match outcome {
            Ok(Ok(())) => {
                if smoke_test && !has_rendered_first_frame() {
                    let msg = format!(
                        "{}: exited without rendering its first frame.",
                        attempt.label()
                    );
                    log_error(&msg);
                    failures.push(msg);
                    continue;
                }
                log_info(format!("Exited cleanly with renderer: {}", attempt.label()));
                return ExitCode::SUCCESS;
            }
            Ok(Err(err)) => {
                let msg = format!("{}: {err}", attempt.label());
                log_warn(format!("Renderer attempt failed: {msg}"));
                failures.push(msg);
            }
            Err(_) => {
                let panic_msg =
                    take_last_panic().unwrap_or_else(|| "unknown panic payload".to_string());
                let msg = format!("{}: panicked ({panic_msg})", attempt.label());
                log_error(format!("Renderer attempt panicked: {msg}"));
                failures.push(msg);
            }
        }
    }

    let summary = format!(
        "RustyGet could not initialize any compatible graphics renderer on this system.\n\nAttempts:\n- {}",
        failures.join("\n- ")
    );
    report_fatal_error("RustyGet — Startup Failed", &summary, !smoke_test);
    ExitCode::FAILURE
}

fn run_with_attempt(
    attempt: RenderAttempt,
    system: SystemInfo,
    graphics: GraphicsProbe,
    post_update: PostUpdateStatus,
    smoke_test: bool,
) -> eframe::Result<()> {
    // Sized cleanly for 1440×900 displays while remaining spacious on larger monitors.
    let viewport = egui::ViewportBuilder::default()
        .with_title(format!("RustyGet — v{}", env!("CARGO_PKG_VERSION")))
        .with_inner_size([1180.0, 740.0])
        .with_min_inner_size([900.0, 580.0])
        .with_icon(window_icon_data());

    let renderer = attempt.eframe_renderer();
    let hardware_acceleration = match attempt {
        RenderAttempt::GlowHardware => eframe::HardwareAcceleration::Preferred,
        RenderAttempt::GlowSoftware => eframe::HardwareAcceleration::Off,
        #[cfg(windows)]
        RenderAttempt::WgpuDx12Warp => eframe::HardwareAcceleration::Off,
        #[cfg(windows)]
        RenderAttempt::WgpuDx12Any | RenderAttempt::WgpuDx12OrGl => {
            eframe::HardwareAcceleration::Preferred
        }
        #[cfg(not(windows))]
        RenderAttempt::WgpuAuto => eframe::HardwareAcceleration::Off,
    };

    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions {
        viewport,
        renderer,
        hardware_acceleration,
        // Keep run_and_return enabled so errors return to main() for logging & fallback
        // instead of eframe calling std::process::exit(0).
        run_and_return: true,
        // Disable MSAA, depth, and stencil buffers — avoids driver crashes on Intel HD Graphics 2000
        // and keeps memory footprint minimal on 8 GB RAM Windows 10 systems.
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        ..Default::default()
    };

    #[cfg(windows)]
    if renderer == eframe::Renderer::Wgpu && std::env::var("WGPU_BACKEND").is_err() {
        let (backends, prefer_cpu) = match attempt {
            // DX12 ONLY: avoids loading Intel HD 2000's broken OpenGL 3.1 driver via wgpu GL backend.
            // Windows 10 Pro 22H2 includes Microsoft Basic Render Driver (WARP) with DX12 built in.
            RenderAttempt::WgpuDx12Warp => (eframe::wgpu::Backends::DX12, true),
            RenderAttempt::WgpuDx12Any => (eframe::wgpu::Backends::DX12, false),
            RenderAttempt::WgpuDx12OrGl => {
                (eframe::wgpu::Backends::DX12 | eframe::wgpu::Backends::GL, true)
            }
            _ => (eframe::wgpu::Backends::DX12, true),
        };

        options.wgpu_options.wgpu_setup = eframe::egui_wgpu::WgpuSetup::CreateNew(
            eframe::egui_wgpu::WgpuSetupCreateNew {
                instance_descriptor: eframe::wgpu::InstanceDescriptor {
                    backends,
                    flags: eframe::wgpu::InstanceFlags::empty().with_env(),
                    backend_options: eframe::wgpu::BackendOptions {
                        dx12: eframe::wgpu::Dx12BackendOptions {
                            shader_compiler: eframe::wgpu::Dx12Compiler::Fxc,
                        },
                        ..Default::default()
                    },
                },
                power_preference: eframe::wgpu::PowerPreference::LowPower,
                native_adapter_selector: Some(std::sync::Arc::new(move |adapters, surface| {
                    log_info(format!(
                        "WGPU enumerated {} adapter(s) for backends {:?}:",
                        adapters.len(),
                        backends
                    ));
                    for a in adapters {
                        let info = a.get_info();
                        let surf_ok = surface.map_or(true, |s| a.is_surface_supported(s));
                        log_info(format!(
                            "  - '{}' | backend={:?} | type={:?} | vendor=0x{:04x} | device=0x{:04x} | driver='{}' | surface_supported={surf_ok}",
                            info.name, info.backend, info.device_type, info.vendor, info.device, info.driver
                        ));
                    }

                    let compatible = |a: &eframe::wgpu::Adapter| {
                        surface.map_or(true, |s| a.is_surface_supported(s))
                    };
                    let chosen = if prefer_cpu {
                        adapters
                            .iter()
                            .find(|a| {
                                a.get_info().device_type == eframe::wgpu::DeviceType::Cpu
                                    && compatible(a)
                            })
                            .or_else(|| adapters.iter().find(|a| compatible(a)))
                    } else {
                        adapters
                            .iter()
                            .find(|a| {
                                a.get_info().device_type != eframe::wgpu::DeviceType::Cpu
                                    && compatible(a)
                            })
                            .or_else(|| adapters.iter().find(|a| compatible(a)))
                    };

                    if let Some(adapter) = chosen {
                        let info = adapter.get_info();
                        log_info(format!(
                            "Selected WGPU adapter: '{}' ({:?}, {:?})",
                            info.name, info.backend, info.device_type
                        ));
                        Ok(adapter.clone())
                    } else {
                        Err(format!(
                            "No compatible WGPU adapter found (backends={backends:?}, candidates={}).",
                            adapters.len()
                        ))
                    }
                })),
                device_descriptor: std::sync::Arc::new(|adapter| {
                    let info = adapter.get_info();
                    let adapter_limits = adapter.limits();
                    let base_limits = if info.backend == eframe::wgpu::Backend::Gl {
                        eframe::wgpu::Limits::downlevel_webgl2_defaults()
                    } else {
                        eframe::wgpu::Limits::default()
                    };
                    let safe_max_tex = base_limits
                        .max_texture_dimension_2d
                        .min(adapter_limits.max_texture_dimension_2d);
                    eframe::wgpu::DeviceDescriptor {
                        label: Some("rustyget wgpu device"),
                        required_features: eframe::wgpu::Features::default(),
                        required_limits: eframe::wgpu::Limits {
                            max_texture_dimension_2d: safe_max_tex,
                            ..base_limits
                        },
                        memory_hints: eframe::wgpu::MemoryHints::default(),
                    }
                }),
                ..Default::default()
            },
        );
    }

    eframe::run_native(
        "RustyGet",
        options,
        Box::new(move |cc| {
            Ok(Box::new(RustyGetApp::new_with_options(
                cc,
                system,
                graphics,
                post_update,
                smoke_test,
            )))
        }),
    )
}
