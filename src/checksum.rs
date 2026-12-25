use crate::models::ChecksumState;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

/// Normalize a SHA-256 string (strips optional `sha256:` prefix and whitespace).
pub fn normalize_sha256(input: &str) -> Option<String> {
    let s = input.trim();
    let s = s
        .strip_prefix("sha256:")
        .or_else(|| s.strip_prefix("SHA256:"))
        .unwrap_or(s)
        .trim();
    if s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()) {
        Some(s.to_ascii_lowercase())
    } else {
        None
    }
}

/// Compute SHA-256 digest of a file using buffered streaming I/O.
pub fn compute_file_sha256(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Compare an actual hash against an optional expected hash.
pub fn compare_checksum(expected: Option<&str>, actual: &str) -> ChecksumState {
    let actual_norm = match normalize_sha256(actual) {
        Some(a) => a,
        None => return ChecksumState::NotChecked,
    };
    match expected.and_then(normalize_sha256) {
        Some(exp) if exp == actual_norm => ChecksumState::Verified,
        Some(exp) => ChecksumState::Mismatch {
            expected: exp,
            actual: actual_norm,
        },
        None => ChecksumState::CalculatedOnly,
    }
}

/// Parse common `SHA256SUMS` / `*.sha256` file formats into a filename -> lowercase-hex map.
pub fn parse_checksums_file(content: &str, companion_asset_name: Option<&str>) -> HashMap<String, String> {
    let mut map = HashMap::new();

    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        // Format: "SHA256 (filename) = <hex>"
        if let Some(rest) = line.strip_prefix("SHA256 (").or_else(|| line.strip_prefix("sha256 (")) {
            if let Some((name, rhs)) = rest.split_once(") =") {
                if let Some(hash) = normalize_sha256(rhs) {
                    map.insert(clean_checksum_filename(name), hash);
                }
            }
            continue;
        }

        // Format: "<hex>  filename" or "<hex> *filename"
        let mut parts = line.split_whitespace();
        if let Some(first) = parts.next() {
            if let Some(hash) = normalize_sha256(first) {
                if let Some(second) = parts.next() {
                    map.insert(clean_checksum_filename(second), hash);
                } else if let Some(companion) = companion_asset_name {
                    // Single-hash file like "app.exe.sha256" containing just the digest
                    map.insert(clean_checksum_filename(companion), hash);
                }
            }
        }
    }

    map
}

/// Best-effort extraction of SHA-256 hashes from GitHub release markdown notes.
pub fn parse_checksums_from_release_body(body: &str, known_asset_names: &[String]) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in body.lines() {
        let lower = line.to_ascii_lowercase();
        for asset in known_asset_names {
            let asset_lower = asset.to_ascii_lowercase();
            if lower.contains(&asset_lower) {
                // Find any 64-char hex token on the same line.
                for token in line.split(|c: char| !c.is_ascii_hexdigit()) {
                    if token.len() == 64 {
                        map.entry(asset.clone()).or_insert_with(|| token.to_ascii_lowercase());
                        break;
                    }
                }
            }
        }
    }
    map
}

fn clean_checksum_filename(raw: &str) -> String {
    let s = raw.trim().trim_start_matches('*').trim_start_matches("./");
    Path::new(s)
        .file_name()
        .and_then(|f| f.to_str())
        .unwrap_or(s)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn normalizes_and_compares_sha256() {
        let raw = "sha256:2CF24DBA5FB0A30E26E83B2AC5B9E29E1B161E5C1FA7425E73043362938B9824";
        let norm = normalize_sha256(raw).unwrap();
        assert_eq!(norm.len(), 64);
        assert_eq!(
            compare_checksum(Some(raw), &norm),
            ChecksumState::Verified
        );
        assert_eq!(
            compare_checksum(None, &norm),
            ChecksumState::CalculatedOnly
        );
        let wrong = "0".repeat(64);
        assert!(matches!(
            compare_checksum(Some(&wrong), &norm),
            ChecksumState::Mismatch { .. }
        ));
    }

    #[test]
    fn computes_file_sha256_for_hello() {
        let mut f = NamedTempFile::new().unwrap();
        f.write_all(b"hello").unwrap();
        let digest = compute_file_sha256(f.path()).unwrap();
        assert_eq!(
            digest,
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
    }

    #[test]
    fn parses_multiple_checksum_formats() {
        let txt = "\
2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824  RustyGet-Setup.exe
e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 *./RustyGet-Portable.exe
SHA256 (Other.msi) = 9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08
";
        let map = parse_checksums_file(txt, None);
        assert_eq!(map.len(), 3);
        assert!(map.contains_key("RustyGet-Setup.exe"));
        assert!(map.contains_key("RustyGet-Portable.exe"));
        assert!(map.contains_key("Other.msi"));

        let single = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824\n";
        let single_map = parse_checksums_file(single, Some("app.exe"));
        assert_eq!(
            single_map.get("app.exe").map(String::as_str),
            Some("2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824")
        );
    }
}
