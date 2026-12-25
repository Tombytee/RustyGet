use chrono::{DateTime, Utc};

/// Format a byte count into human-readable units (e.g. `14.2 MB`).
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit_idx = 0;
    while value >= 1024.0 && unit_idx < UNITS.len() - 1 {
        value /= 1024.0;
        unit_idx += 1;
    }
    if value >= 100.0 {
        format!("{value:.0} {}", UNITS[unit_idx])
    } else if value >= 10.0 {
        format!("{value:.1} {}", UNITS[unit_idx])
    } else {
        format!("{value:.2} {}", UNITS[unit_idx])
    }
}

/// Format a transfer speed in bytes/sec (e.g. `8.4 MB/s`).
pub fn format_speed(bps: f64) -> String {
    if !bps.is_finite() || bps <= 0.0 {
        return "—".to_string();
    }
    format!("{}/s", format_bytes(bps as u64))
}

/// Format remaining seconds into a concise ETA string (e.g. `1m 12s`).
pub fn format_eta(seconds: Option<f64>) -> String {
    let Some(secs) = seconds else {
        return "—".to_string();
    };
    if !secs.is_finite() || secs < 0.0 {
        return "—".to_string();
    }
    let s = secs.round() as u64;
    if s < 60 {
        format!("{s}s")
    } else if s < 3600 {
        format!("{}m {:02}s", s / 60, s % 60)
    } else {
        format!("{}h {:02}m", s / 3600, (s % 3600) / 60)
    }
}

/// Format a UTC timestamp as a concise relative string (e.g. `3d ago`).
pub fn format_relative_time(dt: DateTime<Utc>) -> String {
    let now = Utc::now();
    let diff = now.signed_duration_since(dt);
    if diff.num_seconds() < 60 {
        "just now".to_string()
    } else if diff.num_minutes() < 60 {
        format!("{}m ago", diff.num_minutes())
    } else if diff.num_hours() < 24 {
        format!("{}h ago", diff.num_hours())
    } else if diff.num_days() < 30 {
        format!("{}d ago", diff.num_days())
    } else if diff.num_days() < 365 {
        format!("{}mo ago", diff.num_days() / 30)
    } else {
        format!("{}y ago", diff.num_days() / 365)
    }
}

/// Format large counts compactly (e.g. `12.4k`).
pub fn format_count(n: u64) -> String {
    if n < 1_000 {
        n.to_string()
    } else if n < 1_000_000 {
        let v = n as f64 / 1_000.0;
        if v >= 100.0 {
            format!("{v:.0}k")
        } else {
            format!("{v:.1}k")
        }
    } else {
        let v = n as f64 / 1_000_000.0;
        format!("{v:.1}M")
    }
}

/// Shorten a SHA-256 hex digest for compact UI display.
pub fn short_hash(hash: &str) -> String {
    let h = hash.trim();
    if h.len() <= 16 {
        h.to_string()
    } else {
        format!("{}…{}", &h[..8], &h[h.len() - 8..])
    }
}

/// Normalize version strings by stripping leading `v` or `V` and surrounding whitespace.
pub fn normalize_version(version: &str) -> String {
    let trimmed = version.trim();
    trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed)
        .to_string()
}

/// Sanitize a filename so it is safe on Windows filesystems.
pub fn sanitize_filename(name: &str) -> String {
    let sanitized: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            other => other,
        })
        .collect();
    let trimmed = sanitized.trim_matches(|c| c == ' ' || c == '.');
    if trimmed.is_empty() {
        "download.bin".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_bytes_cleanly() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.00 KB");
        assert_eq!(format_bytes(15 * 1024 * 1024), "15.0 MB");
        assert_eq!(format_bytes(250 * 1024 * 1024), "250 MB");
    }

    #[test]
    fn formats_eta_and_speed() {
        assert_eq!(format_eta(None), "—");
        assert_eq!(format_eta(Some(42.0)), "42s");
        assert_eq!(format_eta(Some(75.0)), "1m 15s");
        assert_eq!(format_eta(Some(3665.0)), "1h 01m");
        assert_eq!(format_speed(0.0), "—");
        assert_eq!(format_speed(2.0 * 1024.0 * 1024.0), "2.00 MB/s");
    }

    #[test]
    fn normalizes_versions() {
        assert_eq!(normalize_version("v1.0.0"), "1.0.0");
        assert_eq!(normalize_version(" V2.3.4 "), "2.3.4");
        assert_eq!(normalize_version("1.2.3-beta.1"), "1.2.3-beta.1");
    }

    #[test]
    fn sanitizes_windows_filenames() {
        assert_eq!(sanitize_filename("app:v1?.exe"), "app_v1_.exe");
        assert_eq!(sanitize_filename("   ...  "), "download.bin");
    }
}
