use crate::models::RendererMode;

/// Detected OpenGL / GPU compatibility report used to pick the safest renderer
/// on older hardware such as Intel HD Graphics 2000 (Sandy Bridge) on Windows 10.
#[derive(Debug, Clone)]
pub struct GraphicsProbe {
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

/// Decide whether Glow (OpenGL) should be used directly or if WGPU/WARP software
/// fallback is safer for the probed graphics driver.
pub fn should_use_software_fallback(probe: &GraphicsProbe) -> Option<String> {
    if probe.gl_major == 0 {
        return Some("Unable to probe OpenGL context; using software compatibility renderer.".into());
    }
    if probe.is_gdi_generic {
        return Some(
            "Detected Windows GDI Generic OpenGL 1.1 (no hardware OpenGL driver); using Windows WARP software fallback."
                .into(),
        );
    }
    if probe.gl_major < 2 || (probe.gl_major == 2 && probe.gl_minor < 1) {
        return Some(format!(
            "OpenGL {}.{} is below Glow's minimum (2.1); using software compatibility fallback.",
            probe.gl_major, probe.gl_minor
        ));
    }
    None
}

/// Returns true if the GPU renderer string indicates Sandy Bridge / Ivy Bridge era Intel HD
/// (HD Graphics 2000 / 3000) where multisampling and strict modern core profiles must be avoided.
pub fn is_legacy_intel_renderer(renderer: &str) -> bool {
    let lower = renderer.to_ascii_lowercase();
    lower.contains("intel(r) hd graphics")
        && (lower.contains("2000")
            || lower.contains("3000")
            || lower.contains("family")
            || !lower.chars().any(|c| c.is_ascii_digit()))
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

/// Probe host OpenGL capabilities without showing a window.
pub fn probe_graphics() -> GraphicsProbe {
    #[cfg(windows)]
    {
        probe_windows_opengl()
    }
    #[cfg(not(windows))]
    {
        GraphicsProbe {
            gl_vendor: "Host".into(),
            gl_renderer: format!("{} display", std::env::consts::OS),
            gl_version: "3.0 (dev)".into(),
            gl_major: 3,
            gl_minor: 0,
            is_gdi_generic: false,
            is_legacy_intel_hd: false,
            active_backend: "Glow (OpenGL)".into(),
            fallback_reason: None,
        }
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
        assert!(!is_legacy_intel_renderer("Intel(R) UHD Graphics 770"));
        assert!(!is_legacy_intel_renderer("NVIDIA GeForce RTX 4070"));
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
        assert!(should_use_software_fallback(&hd2000).is_none());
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
