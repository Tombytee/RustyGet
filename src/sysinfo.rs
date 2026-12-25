use crate::models::{Arch, InstallMode, SystemInfo};
use directories::{ProjectDirs, UserDirs};
use std::path::{Path, PathBuf};

/// Detect host OS version, CPU architecture, and RustyGet install mode.
pub fn detect_system() -> SystemInfo {
    let current_exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("RustyGet.exe"));
    let install_mode = detect_install_mode(&current_exe);

    #[cfg(windows)]
    {
        let (os_name, os_version, build_number, is_windows_11) = detect_windows_version();
        let arch = detect_windows_arch();
        SystemInfo {
            os_name,
            os_version,
            build_number,
            is_windows: true,
            is_windows_11,
            arch,
            install_mode,
            current_exe,
        }
    }

    #[cfg(not(windows))]
    {
        let arch = match std::env::consts::ARCH {
            "x86_64" => Arch::X64,
            "x86" => Arch::X86,
            "aarch64" => Arch::Arm64,
            _ => Arch::Unknown,
        };
        SystemInfo {
            os_name: format!("{} (dev host)", std::env::consts::OS),
            os_version: "Windows target mode".to_string(),
            build_number: 22631,
            is_windows: false,
            is_windows_11: true,
            arch,
            install_mode,
            current_exe,
        }
    }
}

/// Pure helper to detect Setup vs Portable mode using exe path, marker files, and optional registry value.
pub fn detect_install_mode_from_signals(
    exe_path: &Path,
    marker_content: Option<&str>,
    has_portable_marker: bool,
    registry_mode: Option<&str>,
) -> InstallMode {
    if has_portable_marker {
        return InstallMode::Portable;
    }

    if let Some(content) = marker_content {
        let lower = content.trim().to_ascii_lowercase();
        if lower == "portable" {
            return InstallMode::Portable;
        }
        if lower == "setup" || lower == "installed" {
            return InstallMode::Setup;
        }
    }

    if let Some(name) = exe_path.file_name().and_then(|n| n.to_str()) {
        if name.to_ascii_lowercase().contains("portable") {
            return InstallMode::Portable;
        }
    }

    if let Some(reg) = registry_mode {
        let lower = reg.trim().to_ascii_lowercase();
        if lower == "setup" {
            return InstallMode::Setup;
        }
        if lower == "portable" {
            return InstallMode::Portable;
        }
    }

    // Heuristic: installed under Program Files or LocalAppData\Programs\RustyGet
    let lower_path = exe_path.to_string_lossy().to_ascii_lowercase();
    if lower_path.contains("\\program files\\rustyget")
        || lower_path.contains("\\program files (x86)\\rustyget")
        || lower_path.contains("\\programs\\rustyget")
    {
        return InstallMode::Setup;
    }

    InstallMode::Portable
}

pub fn detect_install_mode(exe_path: &Path) -> InstallMode {
    let dir = exe_path.parent();
    let has_portable_marker = dir
        .map(|d| d.join("portable.marker").exists() || d.join(".portable").exists())
        .unwrap_or(false);
    let marker_content = dir
        .and_then(|d| std::fs::read_to_string(d.join("install_mode.txt")).ok());
    let registry_mode = read_windows_install_mode_registry();

    detect_install_mode_from_signals(
        exe_path,
        marker_content.as_deref(),
        has_portable_marker,
        registry_mode.as_deref(),
    )
}

/// Detect whether the operating system prefers dark mode (used for `ThemeMode::System`).
pub fn system_prefers_dark() -> bool {
    #[cfg(windows)]
    {
        if let Some(apps_use_light) =
            read_hkcu_dword(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme")
        {
            return apps_use_light == 0;
        }
        true
    }
    #[cfg(not(windows))]
    {
        // Respect GTK_THEME hint if present, otherwise default to sleek dark theme.
        if let Ok(theme) = std::env::var("GTK_THEME") {
            let lower = theme.to_ascii_lowercase();
            if lower.contains("light") && !lower.contains("dark") {
                return false;
            }
        }
        true
    }
}

/// Resolve the data directory for RustyGet (SQLite DB, logs).
/// In Portable mode, stores data right next to the executable if writable.
pub fn data_dir(install_mode: InstallMode) -> PathBuf {
    if install_mode == InstallMode::Portable {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(parent) = exe.parent() {
                let candidate = parent.join("RustyGet-Data");
                if std::fs::create_dir_all(&candidate).is_ok() {
                    return candidate;
                }
            }
        }
    }

    if let Some(proj) = ProjectDirs::from("com", "Tombytee", "RustyGet") {
        let dir = proj.data_local_dir().to_path_buf();
        let _ = std::fs::create_dir_all(&dir);
        return dir;
    }

    PathBuf::from(".")
}

/// Resolve the default Downloads folder on Windows/Linux.
pub fn default_download_dir() -> PathBuf {
    if let Some(user_dirs) = UserDirs::new() {
        if let Some(dl) = user_dirs.download_dir() {
            return dl.to_path_buf();
        }
        return user_dirs.home_dir().join("Downloads");
    }
    PathBuf::from("Downloads")
}

/// Resolve a writable temporary staging directory for self-updates.
pub fn update_temp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join("RustyGet-Update");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[cfg(windows)]
fn detect_windows_version() -> (String, String, u32, bool) {
    #[repr(C)]
    #[allow(non_snake_case)]
    struct OSVERSIONINFOEXW {
        dwOSVersionInfoSize: u32,
        dwMajorVersion: u32,
        dwMinorVersion: u32,
        dwBuildNumber: u32,
        dwPlatformId: u32,
        szCSDVersion: [u16; 128],
        wServicePackMajor: u16,
        wServicePackMinor: u16,
        wSuiteMask: u16,
        wProductType: u8,
        wReserved: u8,
    }

    #[link(name = "ntdll")]
    extern "system" {
        fn RtlGetVersion(version_info: *mut OSVERSIONINFOEXW) -> i32;
    }

    let mut info: OSVERSIONINFOEXW = unsafe { std::mem::zeroed() };
    info.dwOSVersionInfoSize = std::mem::size_of::<OSVERSIONINFOEXW>() as u32;
    let status = unsafe { RtlGetVersion(&mut info) };

    if status == 0 {
        let is_win11 = info.dwMajorVersion >= 10 && info.dwBuildNumber >= 22000;
        let name = if is_win11 {
            "Windows 11".to_string()
        } else if info.dwMajorVersion == 10 {
            "Windows 10".to_string()
        } else {
            format!("Windows {}.{}", info.dwMajorVersion, info.dwMinorVersion)
        };
        let ver = format!("{}.{}.{}", info.dwMajorVersion, info.dwMinorVersion, info.dwBuildNumber);
        (name, ver, info.dwBuildNumber, is_win11)
    } else {
        ("Windows".to_string(), "Unknown".to_string(), 0, false)
    }
}

#[cfg(windows)]
fn detect_windows_arch() -> Arch {
    use windows_sys::Win32::System::SystemInformation::{
        GetNativeSystemInfo, PROCESSOR_ARCHITECTURE_AMD64, PROCESSOR_ARCHITECTURE_ARM64,
        PROCESSOR_ARCHITECTURE_INTEL, SYSTEM_INFO,
    };

    // Prefer IsWow64Process2 on Windows 10 1511+ to get real native machine even under ARM64 emulation.
    #[link(name = "kernel32")]
    extern "system" {
        fn IsWow64Process2(
            hprocess: isize,
            pprocessmachine: *mut u16,
            pnativemachine: *mut u16,
        ) -> i32;
        fn GetCurrentProcess() -> isize;
    }

    const IMAGE_FILE_MACHINE_I386: u16 = 0x014C;
    const IMAGE_FILE_MACHINE_AMD64: u16 = 0x8664;
    const IMAGE_FILE_MACHINE_ARM64: u16 = 0xAA64;

    let mut process_machine: u16 = 0;
    let mut native_machine: u16 = 0;
    let ok = unsafe {
        IsWow64Process2(
            GetCurrentProcess(),
            &mut process_machine,
            &mut native_machine,
        )
    };
    if ok != 0 {
        match native_machine {
            IMAGE_FILE_MACHINE_ARM64 => return Arch::Arm64,
            IMAGE_FILE_MACHINE_AMD64 => return Arch::X64,
            IMAGE_FILE_MACHINE_I386 => return Arch::X86,
            _ => {}
        }
    }

    let mut sys: SYSTEM_INFO = unsafe { std::mem::zeroed() };
    unsafe { GetNativeSystemInfo(&mut sys) };
    let proc_arch = unsafe { sys.Anonymous.Anonymous.wProcessorArchitecture };
    match proc_arch {
        PROCESSOR_ARCHITECTURE_AMD64 => Arch::X64,
        PROCESSOR_ARCHITECTURE_ARM64 => Arch::Arm64,
        PROCESSOR_ARCHITECTURE_INTEL => Arch::X86,
        _ => Arch::Unknown,
    }
}

#[cfg(windows)]
fn read_hkcu_dword(subkey: &str, value_name: &str) -> Option<u32> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD,
    };

    let subkey_w: Vec<u16> = OsStr::new(subkey).encode_wide().chain(Some(0)).collect();
    let val_w: Vec<u16> = OsStr::new(value_name).encode_wide().chain(Some(0)).collect();
    let mut hkey: HKEY = std::ptr::null_mut();

    let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey_w.as_ptr(), 0, KEY_READ, &mut hkey) };
    if status != 0 {
        return None;
    }

    let mut data: u32 = 0;
    let mut data_size: u32 = std::mem::size_of::<u32>() as u32;
    let mut reg_type: u32 = 0;
    let query = unsafe {
        RegQueryValueExW(
            hkey,
            val_w.as_ptr(),
            std::ptr::null_mut(),
            &mut reg_type,
            &mut data as *mut u32 as *mut u8,
            &mut data_size,
        )
    };
    unsafe { RegCloseKey(hkey) };

    if query == 0 && reg_type == REG_DWORD {
        Some(data)
    } else {
        None
    }
}

#[cfg(windows)]
fn read_hkcu_string(subkey: &str, value_name: &str) -> Option<String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_SZ,
    };

    let subkey_w: Vec<u16> = OsStr::new(subkey).encode_wide().chain(Some(0)).collect();
    let val_w: Vec<u16> = OsStr::new(value_name).encode_wide().chain(Some(0)).collect();
    let mut hkey: HKEY = std::ptr::null_mut();

    let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey_w.as_ptr(), 0, KEY_READ, &mut hkey) };
    if status != 0 {
        return None;
    }

    let mut buf: [u16; 128] = [0; 128];
    let mut data_size: u32 = (buf.len() * 2) as u32;
    let mut reg_type: u32 = 0;
    let query = unsafe {
        RegQueryValueExW(
            hkey,
            val_w.as_ptr(),
            std::ptr::null_mut(),
            &mut reg_type,
            buf.as_mut_ptr() as *mut u8,
            &mut data_size,
        )
    };
    unsafe { RegCloseKey(hkey) };

    if query == 0 && reg_type == REG_SZ {
        let len = (data_size as usize / 2).min(buf.len());
        let slice = &buf[..len];
        let trimmed = slice.iter().position(|&c| c == 0).unwrap_or(slice.len());
        Some(String::from_utf16_lossy(&slice[..trimmed]))
    } else {
        None
    }
}

fn read_windows_install_mode_registry() -> Option<String> {
    #[cfg(windows)]
    {
        read_hkcu_string(r"Software\RustyGet", "InstallMode")
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_setup_and_portable_modes() {
        assert_eq!(
            detect_install_mode_from_signals(
                Path::new(r"C:\Tools\RustyGet.exe"),
                Some("setup"),
                false,
                None
            ),
            InstallMode::Setup
        );
        assert_eq!(
            detect_install_mode_from_signals(
                Path::new(r"C:\Program Files\RustyGet\RustyGet.exe"),
                None,
                true,
                Some("Setup")
            ),
            InstallMode::Portable
        );
        assert_eq!(
            detect_install_mode_from_signals(
                Path::new(r"D:\Apps\RustyGet-Portable.exe"),
                None,
                false,
                None
            ),
            InstallMode::Portable
        );
        assert_eq!(
            detect_install_mode_from_signals(
                Path::new(r"C:\Program Files\RustyGet\RustyGet.exe"),
                None,
                false,
                None
            ),
            InstallMode::Setup
        );
        assert_eq!(
            detect_install_mode_from_signals(
                Path::new(r"D:\CustomDir\RustyGet.exe"),
                None,
                false,
                Some("Setup")
            ),
            InstallMode::Setup
        );
    }
}
