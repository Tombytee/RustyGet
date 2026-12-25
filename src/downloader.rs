use crate::checksum::compare_checksum;
use crate::models::ChecksumState;
use futures_util::StreamExt;
use reqwest::Client;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::fs::File;
use tokio::io::AsyncWriteExt;

/// Events emitted by an active streaming download task.
#[derive(Debug, Clone)]
pub enum DownloadEvent {
    Progress {
        id: u64,
        downloaded: u64,
        total: u64,
        speed_bps: f64,
        eta_seconds: Option<f64>,
    },
    Completed {
        id: u64,
        dest_path: PathBuf,
        total_bytes: u64,
        sha256: String,
        checksum_state: ChecksumState,
    },
    Cancelled {
        id: u64,
    },
    Failed {
        id: u64,
        error: String,
    },
}

/// Request payload for starting a streaming download.
#[derive(Debug, Clone)]
pub struct DownloadRequest {
    pub id: u64,
    pub url: String,
    pub dest_path: PathBuf,
    pub expected_sha256: Option<String>,
    pub known_size: u64,
    pub cancel_flag: Arc<AtomicBool>,
}

/// Build an HTTP client tuned for large streaming downloads.
pub fn build_download_client() -> Result<Client, reqwest::Error> {
    Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .user_agent(format!("RustyGet/{} (+https://github.com/Tombytee/RustyGet)", env!("CARGO_PKG_VERSION")))
        .build()
}

/// Stream a file over HTTP(S) to a `.part` temp file, compute SHA-256 on the fly,
/// report throttled progress/speed/ETA, support cancellation, and atomically rename on completion.
pub async fn run_streaming_download<F>(
    client: &Client,
    req: DownloadRequest,
    mut on_event: F,
) -> DownloadEvent
where
    F: FnMut(DownloadEvent),
{
    let result = download_inner(client, &req, &mut on_event).await;
    match result {
        Ok(ev) => {
            on_event(ev.clone());
            ev
        }
        Err(err) => {
            let ev = DownloadEvent::Failed {
                id: req.id,
                error: err,
            };
            on_event(ev.clone());
            ev
        }
    }
}

async fn download_inner<F>(
    client: &Client,
    req: &DownloadRequest,
    on_event: &mut F,
) -> Result<DownloadEvent, String>
where
    F: FnMut(DownloadEvent),
{
    if let Some(parent) = req.dest_path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("Failed to create destination folder: {e}"))?;
    }

    let part_path = part_file_path(&req.dest_path);

    let resp = client
        .get(&req.url)
        .send()
        .await
        .map_err(|e| format!("Connection error: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Server returned HTTP {}", resp.status()));
    }

    let total = resp.content_length().unwrap_or(req.known_size);
    let mut file = File::create(&part_path)
        .await
        .map_err(|e| format!("Failed to create temp file: {e}"))?;

    let mut hasher = Sha256::new();
    let mut stream = resp.bytes_stream();
    let mut downloaded: u64 = 0;

    let started = Instant::now();
    let mut last_emit = Instant::now();
    let mut last_bytes: u64 = 0;
    let mut smoothed_speed: f64 = 0.0;

    while let Some(chunk_res) = stream.next().await {
        if req.cancel_flag.load(Ordering::Relaxed) {
            drop(file);
            let _ = tokio::fs::remove_file(&part_path).await;
            return Ok(DownloadEvent::Cancelled { id: req.id });
        }

        let chunk = match chunk_res {
            Ok(c) => c,
            Err(e) => {
                drop(file);
                let _ = tokio::fs::remove_file(&part_path).await;
                return Err(format!("Stream interrupted: {e}"));
            }
        };

        hasher.update(&chunk);
        if let Err(e) = file.write_all(&chunk).await {
            drop(file);
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(format!("Disk write failed: {e}"));
        }
        downloaded += chunk.len() as u64;

        let now = Instant::now();
        let elapsed_since_emit = now.duration_since(last_emit).as_secs_f64();
        if elapsed_since_emit >= 0.08 {
            let instant_bps = (downloaded - last_bytes) as f64 / elapsed_since_emit;
            smoothed_speed = if smoothed_speed <= 0.0 {
                instant_bps
            } else {
                smoothed_speed * 0.65 + instant_bps * 0.35
            };
            let eta = if total > downloaded && smoothed_speed > 1.0 {
                Some((total - downloaded) as f64 / smoothed_speed)
            } else {
                None
            };
            on_event(DownloadEvent::Progress {
                id: req.id,
                downloaded,
                total,
                speed_bps: smoothed_speed,
                eta_seconds: eta,
            });
            last_emit = now;
            last_bytes = downloaded;
        }
    }

    file.flush()
        .await
        .map_err(|e| format!("Failed to flush file: {e}"))?;
    drop(file);

    // Replace any existing destination cleanly on Windows.
    if req.dest_path.exists() {
        let _ = tokio::fs::remove_file(&req.dest_path).await;
    }
    tokio::fs::rename(&part_path, &req.dest_path)
        .await
        .map_err(|e| format!("Failed to finalize download: {e}"))?;

    let sha256 = hex::encode(hasher.finalize());
    let checksum_state = compare_checksum(req.expected_sha256.as_deref(), &sha256);

    // Emit final 100% speed update so UI settles cleanly.
    let total_elapsed = started.elapsed().as_secs_f64().max(0.001);
    let _avg_bps = downloaded as f64 / total_elapsed;

    Ok(DownloadEvent::Completed {
        id: req.id,
        dest_path: req.dest_path.clone(),
        total_bytes: downloaded,
        sha256,
        checksum_state,
    })
}

fn part_file_path(dest: &Path) -> PathBuf {
    let mut name = dest
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    name.push(".part");
    dest.with_file_name(name)
}
