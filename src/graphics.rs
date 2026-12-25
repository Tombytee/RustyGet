use crate::models::RendererMode;

/// Detected OpenGL / GPU compatibility report used to pick the safest renderer
/// on older hardware such as Intel HD Graphics 2000 (Sandy Bridge) on Windows 10.
#[derive(Debug, Clone)]
pub struct GraphicsProbe {
    pub display_adapters: Vec<String>,
    pub gl_vendor: String,
    pub gl_renderer: String,
    pub gl_version: String,
    pub gl_major: u32,
    pub gl_minor: u32,
    pub is_gdi_generic: bool,
    pub is_legacy_intel_hd: bool,
    pub active_backend: String,
    pub fallback_reason: Option<String>,
}

impl Default for GraphicsProbe {
    fn default() -> Self {
        Self {
            display_adapters: Vec::new(),
            gl_vendor: "Unknown".into(),
            gl_renderer: "Unknown".into(),
            gl_version: "Unknown".into(),
            gl_major: 0,
            gl_minor: 0,
            is_gdi_generic: false,
            is_legacy_intel_hd: false,
            active_backend: "Auto".into(),
            fallback_reason: None,
        }
    }
}

/// Parse an OpenGL version string such as `"3.1.0 - Build 9.17.10.4459"` or `"1.1.0"`.
pub fn parse_gl_version(version: &str) -> (u32, u32) {
    let token = version
        .split_whitespace()
        .find(|t| t.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false))
        .unwrap_or("0.0");
    let mut parts = token.split('.');
    let major = parts.next().and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
    let minor_str = parts.next().unwrap_or("0");
    let minor_digits: String = minor_str.chars().take_while(|c| c.is_ascii_digit()).collect();
    let minor = minor_digits.parse::<u32>().ok().unwrap_or(0);
    (major, minor)
}

/// Returns true if a display adapter string refers to a software/basic Windows driver
/// without hardware 3D acceleration.
pub fn is_basic_or_software_adapter(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("microsoft basic display")
        || lower.contains("microsoft basic render")
        || lower.contains("gdi generic")
        || lower.contains("standard vga")
        || lower.contains("remote display")
}

/// Returns true if the GPU renderer/adapter string indicates Sandy Bridge / Ivy Bridge era
/// Intel HD (HD Graphics 2000 / 3000) or older Intel GMA where OpenGL 3.3 Core Profile is
/// unsupported and legacy Windows 10 drivers (`ig4icd64.dll`) are known to fail or crash.
pub fn is_legacy_intel_renderer(renderer: &str) -> bool {
    let lower = renderer.to_ascii_lowercase();
    if lower.contains("intel(r) gma")
        || lower.contains("intel(r) graphics media accelerator")
        || lower.contains("intel(r) q45")
        || lower.contains("intel(r) g41")
        || lower.contains("intel(r) g45")
        || lower.contains("intel(r) 4 series")
        || lower.contains("intel(r) 965")
    {
        return true;
    }
    lower.contains("intel(r) hd graphics")
        && (lower.contains("2000")
            || lower.contains("3000")
            || lower.contains("family")
            || !lower.chars().any(|c| c.is_ascii_digit()))
}

/// Decide *before loading OpenGL (`opengl32.dll` / `ig4icd64.dll`)* whether all active
/// display adapters are legacy Intel HD / GMA or Microsoft Basic Display adapters.
/// If so, RustyGet skips WGL probing completely and starts directly on DX12 WARP.
pub fn should_skip_opengl_for_adapters(adapters: &[String]) -> Option<String> {
    if adapters.is_empty() {
        return None;
    }
    let all_legacy_or_basic = adapters
        .iter()
        .all(|a| is_legacy_intel_renderer(a) || is_basic_or_software_adapter(a));
    if all_legacy_or_basic {
        let joined = adapters.join(", ");
        if adapters.iter().any(|a| is_legacy_intel_renderer(a)) {
            return Some(format!(
                "Detected legacy Intel graphics adapter ({joined}); OpenGL 3.3 Core is not supported on Windows 10. Using Windows DX12 WARP software fallback."
            ));
        }
        return Some(format!(
            "Detected basic/software display adapter ({joined}); using Windows DX12 WARP software fallback."
        ));
    }
    None
}

/// Decide whether Glow (OpenGL) should be used directly or if WGPU/WARP software
/// fallback is safer for the probed graphics driver.
///
/// NOTE: `eframe 0.31` / `glutin 0.32` requests **OpenGL 3.3 Core Profile** by default
/// (`pick_profile(None, None) -> (Core, 3.3)`). GPUs limited to OpenGL 3.1 (such as
/// Intel HD Graphics 2000/3000 on Windows 10) cannot satisfy that context request.
pub fn should_use_software_fallback(probe: &GraphicsProbe) -> Option<String> {
    if let Some(reason) = &probe.fallback_reason {
        return Some(reason.clone());
    }
    if probe.is_gdi_generic {
        return Some(
            "Detected Windows GDI Generic OpenGL 1.1 (no hardware OpenGL driver); using Windows WARP software fallback."
                .into(),
        );
    }
    if probe.is_legacy_intel_hd {
        return Some(format!(
            "Detected legacy Intel graphics ({}, OpenGL {}); using Windows DX12 WARP compatibility renderer.",
            probe.gl_renderer, probe.gl_version
        ));
    }
    if probe.gl_major == 0 {
        return Some("Unable to probe OpenGL context; using software compatibility renderer.".into());
    }
    if probe.gl_major < 3 || (probe.gl_major == 3 && probe.gl_minor < 3) {
        return Some(format!(
            "OpenGL {}.{} is below eframe/glutin's default Core Profile requirement (3.3); using Windows DX12 WARP compatibility fallback.",
            probe.gl_major, probe.gl_minor
        ));
    }
    None
}

/// Resolve CLI / env override for renderer mode.
pub fn resolve_renderer_override(args: &[String], env_val: Option<&str>) -> Option<RendererMode> {
    for arg in args {
        let lower = arg.to_ascii_lowercase();
        if lower == "--software-render" || lower == "--renderer=software" || lower == "--renderer=wgpu" {
            return Some(RendererMode::Software);
        }
        if lower == "--renderer=opengl" || lower == "--renderer=glow" {
            return Some(RendererMode::OpenGl);
        }
        if lower == "--renderer=auto" {
            return Some(RendererMode::Auto);
        }
    }
    if let Some(val) = env_val {
        match val.trim().to_ascii_lowercase().as_str() {
            "software" | "wgpu" | "warp" => return Some(RendererMode::Software),
            "opengl" | "glow" | "gl" => return Some(RendererMode::OpenGl),
            "auto" => return Some(RendererMode::Auto),
            _ => {}
        }
    }
    None
}

/// Probe host graphics safely without showing a window.
pub fn probe_graphics() -> GraphicsProbe {
    probe_graphics_with_options(false)
}

/// Probe host graphics, optionally skipping OpenGL (`opengl32.dll` / `ig4icd64.dll`) entirely
/// when software mode or a previous crash sentinel requires avoiding the GL driver.
pub fn probe_graphics_with_options(force_skip_opengl: bool) -> GraphicsProbe {
    #[cfg(windows)]
    {
        let adapters = probe_windows_display_adapters();
        if force_skip_opengl {
            let legacy = adapters.iter().any(|a| is_legacy_intel_renderer(a));
            let renderer = adapters
                .first()
                .cloned()
                .unwrap_or_else(|| "Windows Display Adapter".into());
            return GraphicsProbe {
                display_adapters: adapters,
                gl_renderer: renderer,
                gl_version: "Skipped (safe mode)".into(),
                is_legacy_intel_hd: legacy,
                fallback_reason: Some(
                    "Skipped OpenGL driver probe (software/safe mode requested).".into(),
                ),
                ..Default::default()
            };
        }

        if let Some(skip_reason) = should_skip_opengl_for_adapters(&adapters) {
            let legacy = adapters.iter().any(|a| is_legacy_intel_renderer(a));
            let gdi = adapters.iter().any(|a| is_basic_or_software_adapter(a));
            let renderer = adapters
                .first()
                .cloned()
                .unwrap_or_else(|| "Legacy Display Adapter".into());
            return GraphicsProbe {
                display_adapters: adapters,
                gl_vendor: if legacy { "Intel" } else { "Microsoft" }.into(),
                gl_renderer: renderer,
                gl_version: "Skipped (OpenGL < 3.3 / legacy adapter)".into(),
                is_gdi_generic: gdi,
                is_legacy_intel_hd: legacy,
                fallback_reason: Some(skip_reason),
                ..Default::default()
            };
        }

        let mut probe = probe_windows_opengl();
        probe.display_adapters = adapters;
        probe
    }
    #[cfg(not(windows))]
    {
        let _ = force_skip_opengl;
        GraphicsProbe {
            display_adapters: vec![format!("{} display", std::env::consts::OS)],
            gl_vendor: "Host".into(),
            gl_renderer: format!("{} display", std::env::consts::OS),
            gl_version: "3.3 (dev)".into(),
            gl_major: 3,
            gl_minor: 3,
            is_gdi_generic: false,
            is_legacy_intel_hd: false,
            active_backend: "Glow (OpenGL)".into(),
            fallback_reason: None,
        }
    }
}

/// Enumerate attached Windows display adapters via `EnumDisplayDevicesW` without loading
/// any OpenGL/Direct3D user-mode driver DLLs.
#[cfg(windows)]
pub fn probe_windows_display_adapters() -> Vec<String> {
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplayDevicesW, DISPLAY_DEVICEW, DISPLAY_DEVICE_ATTACHED_TO_DESKTOP,
        DISPLAY_DEVICE_MIRRORING_DRIVER,
    };

    let mut attached = Vec::new();
    let mut all_non_mirror = Vec::new();
    let mut dev_num = 0u32;

    loop {
        let mut dd: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
        dd.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
        let ok = unsafe { EnumDisplayDevicesW(std::ptr::null(), dev_num, &mut dd, 0) };
        if ok == 0 {
            break;
        }
        dev_num += 1;

        if dd.StateFlags & DISPLAY_DEVICE_MIRRORING_DRIVER != 0 {
            continue;
        }

        let end = dd
            .DeviceString
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(dd.DeviceString.len());
        let name = String::from_utf16_lossy(&dd.DeviceString[..end])
            .trim()
            .to_string();
        if name.is_empty() {
            continue;
        }

        if dd.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP != 0 && !attached.contains(&name) {
            attached.push(name.clone());
        }
        if !all_non_mirror.contains(&name) {
            all_non_mirror.push(name);
        }
    }

    if !attached.is_empty() {
        attached
    } else {
        all_non_mirror
    }
}

#[cfg(windows)]
fn probe_windows_opengl() -> GraphicsProbe {
    use std::ffi::{CStr, OsStr};
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Graphics::Gdi::{GetDC, ReleaseDC};
    use windows_sys::Win32::Graphics::OpenGL::{
        glGetString, wglCreateContext, wglDeleteContext, wglMakeCurrent, ChoosePixelFormat,
        SetPixelFormat, GL_RENDERER, GL_VENDOR, GL_VERSION, PFD_DOUBLEBUFFER, PFD_DRAW_TO_WINDOW,
        PFD_MAIN_PLANE, PFD_SUPPORT_OPENGL, PFD_TYPE_RGBA, PIXELFORMATDESCRIPTOR,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, UnregisterClassW,
        CS_OWNDC, WNDCLASSW, WS_OVERLAPPEDWINDOW,
    };

    let class_name: Vec<u16> = OsStr::new("RustyGetGlProbe")
        .encode_wide()
        .chain(Some(0))
        .collect();
    let hinstance = unsafe { GetModuleHandleW(std::ptr::null()) };

    let wc = WNDCLASSW {
        style: CS_OWNDC,
        lpfnWndProc: Some(DefWindowProcW),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: hinstance,
        hIcon: std::ptr::null_mut(),
        hCursor: std::ptr::null_mut(),
        hbrBackground: std::ptr::null_mut(),
        lpszMenuName: std::ptr::null(),
        lpszClassName: class_name.as_ptr(),
    };

    unsafe {
        let atom = RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            class_name.as_ptr(),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            16,
            16,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinstance,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            if atom != 0 {
                UnregisterClassW(class_name.as_ptr(), hinstance);
            }
            return GraphicsProbe::default();
        }

        let hdc = GetDC(hwnd);
        if hdc.is_null() {
            DestroyWindow(hwnd);
            if atom != 0 {
                UnregisterClassW(class_name.as_ptr(), hinstance);
            }
            return GraphicsProbe::default();
        }

        let pfd = PIXELFORMATDESCRIPTOR {
            nSize: std::mem::size_of::<PIXELFORMATDESCRIPTOR>() as u16,
            nVersion: 1,
            dwFlags: PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER,
            iPixelType: PFD_TYPE_RGBA,
            cColorBits: 32,
            cRedBits: 0,
            cRedShift: 0,
            cGreenBits: 0,
            cGreenShift: 0,
            cBlueBits: 0,
            cBlueShift: 0,
            cAlphaBits: 0,
            cAlphaShift: 0,
            cAccumBits: 0,
            cAccumRedBits: 0,
            cAccumGreenBits: 0,
            cAccumBlueBits: 0,
            cAccumAlphaBits: 0,
            cDepthBits: 0,
            cStencilBits: 0,
            cAuxBuffers: 0,
            iLayerType: PFD_MAIN_PLANE as u8,
            bReserved: 0,
            dwLayerMask: 0,
            dwVisibleMask: 0,
            dwDamageMask: 0,
        };

        let pf = ChoosePixelFormat(hdc, &pfd);
        let mut probe = GraphicsProbe::default();

        if pf != 0 && SetPixelFormat(hdc, pf, &pfd) != 0 {
            let hglrc = wglCreateContext(hdc);
            if !hglrc.is_null() {
                if wglMakeCurrent(hdc, hglrc) != 0 {
                    let read_str = |name: u32| -> String {
                        let ptr = glGetString(name);
                        if ptr.is_null() {
                            "Unknown".to_string()
                        } else {
                            CStr::from_ptr(ptr as *const i8)
                                .to_string_lossy()
                                .trim()
                                .to_string()
                        }
                    };
                    probe.gl_vendor = read_str(GL_VENDOR);
                    probe.gl_renderer = read_str(GL_RENDERER);
                    probe.gl_version = read_str(GL_VERSION);
                    let (maj, min) = parse_gl_version(&probe.gl_version);
                    probe.gl_major = maj;
                    probe.gl_minor = min;
                    probe.is_gdi_generic = probe
                        .gl_renderer
                        .to_ascii_lowercase()
                        .contains("gdi generic");
                    probe.is_legacy_intel_hd = is_legacy_intel_renderer(&probe.gl_renderer);
                    wglMakeCurrent(std::ptr::null_mut(), std::ptr::null_mut());
                }
                wglDeleteContext(hglrc);
            }
        }

        ReleaseDC(hwnd, hdc);
        DestroyWindow(hwnd);
        if atom != 0 {
            UnregisterClassW(class_name.as_ptr(), hinstance);
        }
        probe
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_intel_hd_2000_and_gdi_generic_versions() {
        assert_eq!(parse_gl_version("3.1.0 - Build 9.17.10.4459"), (3, 1));
        assert_eq!(parse_gl_version("1.1.0"), (1, 1));
        assert_eq!(parse_gl_version("4.6.0 NVIDIA 560.94"), (4, 6));
        assert_eq!(parse_gl_version("invalid"), (0, 0));
    }

    #[test]
    fn detects_legacy_intel_hd_graphics() {
        assert!(is_legacy_intel_renderer("Intel(R) HD Graphics 2000"));
        assert!(is_legacy_intel_renderer("Intel(R) HD Graphics 3000"));
        assert!(is_legacy_intel_renderer("Intel(R) HD Graphics"));
        assert!(is_legacy_intel_renderer("Intel(R) HD Graphics Family"));
        assert!(is_legacy_intel_renderer("Intel(R) GMA 4500MHD"));
        assert!(!is_legacy_intel_renderer("Intel(R) UHD Graphics 770"));
        assert!(!is_legacy_intel_renderer("NVIDIA GeForce RTX 4070"));
    }

    #[test]
    fn skips_opengl_probe_for_legacy_or_basic_only_adapters() {
        assert!(should_skip_opengl_for_adapters(&["Intel(R) HD Graphics 2000".into()]).is_some());
        assert!(should_skip_opengl_for_adapters(&["Intel(R) HD Graphics 3000".into()]).is_some());
        assert!(should_skip_opengl_for_adapters(&["Microsoft Basic Display Adapter".into()]).is_some());
        assert!(
            should_skip_opengl_for_adapters(&[
                "Intel(R) HD Graphics 2000".into(),
                "Microsoft Basic Render Driver".into(),
            ])
            .is_some()
        );
        // Hybrid system with a modern discrete GPU should still probe OpenGL.
        assert!(
            should_skip_opengl_for_adapters(&[
                "Intel(R) HD Graphics 2000".into(),
                "NVIDIA GeForce GTX 1060".into(),
            ])
            .is_none()
        );
        assert!(should_skip_opengl_for_adapters(&[]).is_none());
    }

    #[test]
    fn decides_software_fallback_accurately() {
        let gdi = GraphicsProbe {
            gl_renderer: "GDI Generic".into(),
            gl_version: "1.1.0".into(),
            gl_major: 1,
            gl_minor: 1,
            is_gdi_generic: true,
            ..Default::default()
        };
        assert!(should_use_software_fallback(&gdi).is_some());

        // Intel HD Graphics 2000 caps at OpenGL 3.1 on Windows -> MUST use DX12 WARP fallback!
        let hd2000 = GraphicsProbe {
            gl_vendor: "Intel".into(),
            gl_renderer: "Intel(R) HD Graphics 2000".into(),
            gl_version: "3.1.0 - Build 9.17.10.4459".into(),
            gl_major: 3,
            gl_minor: 1,
            is_gdi_generic: false,
            is_legacy_intel_hd: true,
            ..Default::default()
        };
        assert!(should_use_software_fallback(&hd2000).is_some());

        // Generic OpenGL 3.1 driver is also below glutin 0.32's default 3.3 Core requirement.
        let gl31 = GraphicsProbe {
            gl_vendor: "Vendor".into(),
            gl_renderer: "Old GPU".into(),
            gl_version: "3.1.0".into(),
            gl_major: 3,
            gl_minor: 1,
            ..Default::default()
        };
        assert!(should_use_software_fallback(&gl31).is_some());

        // Modern OpenGL 4.6 GPU can use Glow directly.
        let modern = GraphicsProbe {
            gl_vendor: "NVIDIA Corporation".into(),
            gl_renderer: "NVIDIA GeForce RTX 4070".into(),
            gl_version: "4.6.0 NVIDIA 560.94".into(),
            gl_major: 4,
            gl_minor: 6,
            ..Default::default()
        };
        assert!(should_use_software_fallback(&modern).is_none());
    }

    #[test]
    fn resolves_cli_and_env_renderer_overrides() {
        assert_eq!(
            resolve_renderer_override(&["--software-render".into()], None),
            Some(RendererMode::Software)
        );
        assert_eq!(
            resolve_renderer_override(&["--renderer=glow".into()], None),
            Some(RendererMode::OpenGl)
        );
        assert_eq!(
            resolve_renderer_override(&[], Some("warp")),
            Some(RendererMode::Software)
        );
        assert_eq!(resolve_renderer_override(&[], None), None);
    }
}
