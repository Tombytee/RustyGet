use rustyget::compat::classify_and_rank_assets;
use rustyget::downloader::{
    build_download_client, run_streaming_download, DownloadEvent, DownloadRequest,
};
use rustyget::github::{GitHubClient, GitHubError};
use rustyget::models::{Arch, ChecksumState, Compatibility, InstallMode, RepoId, UpdateCheckResult};
use rustyget::updater::{check_for_updates_from_url, download_and_verify_update, UpdaterError};
use sha2::{Digest, Sha256};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tempfile::tempdir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

async fn spawn_http_server<F>(handler: F) -> String
where
    F: Fn(String) -> (u16, String, Vec<u8>) + Send + Sync + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let handler = Arc::new(handler);

    tokio::spawn(async move {
        loop {
            let Ok((mut sock, _)) = listener.accept().await else {
                break;
            };
            let h = handler.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 4096];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                if n == 0 {
                    return;
                }
                let req = String::from_utf8_lossy(&buf[..n]);
                let path = req
                    .lines()
                    .next()
                    .and_then(|l| l.split_whitespace().nth(1))
                    .unwrap_or("/")
                    .to_string();
                let (status, content_type, body) = h(path);
                let reason = match status {
                    200 => "OK",
                    403 => "Forbidden",
                    404 => "Not Found",
                    _ => "Status",
                };
                let resp = format!(
                    "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nX-RateLimit-Limit: 60\r\nX-RateLimit-Remaining: {}\r\nConnection: close\r\n\r\n",
                    body.len(),
                    if status == 403 { 0 } else { 58 }
                );
                let _ = sock.write_all(resp.as_bytes()).await;
                let _ = sock.write_all(&body).await;
            });
        }
    });

    format!("http://{addr}")
}

#[tokio::test]
async fn github_client_analyzes_repo_releases_and_companion_checksums() {
    let payload = b"rustyget-binary-payload".to_vec();
    let expected_hash = hex::encode(Sha256::digest(&payload));

    let base = Arc::new(std::sync::Mutex::new(String::new()));
    let base_cb = base.clone();
    let hash_cb = expected_hash.clone();

    let url = spawn_http_server(move |path| {
        let base_url = base_cb.lock().unwrap().clone();
        match path.as_str() {
            "/repos/Tombytee/Demo" => (
                200,
                "application/json".into(),
                serde_json::json!({
                    "full_name": "Tombytee/Demo",
                    "owner": { "login": "Tombytee" },
                    "name": "Demo",
                    "description": "Test repo",
                    "html_url": "https://github.com/Tombytee/Demo",
                    "stargazers_count": 42,
                    "language": "Rust",
                    "license": { "spdx_id": "MIT" },
                    "archived": false
                })
                .to_string()
                .into_bytes(),
            ),
            "/repos/Tombytee/Demo/releases?per_page=25" => (
                200,
                "application/json".into(),
                serde_json::json!([
                    {
                        "id": 100,
                        "tag_name": "v2.0.0",
                        "name": "Demo v2.0.0",
                        "body": "Release notes",
                        "html_url": "https://github.com/Tombytee/Demo/releases/tag/v2.0.0",
                        "prerelease": false,
                        "draft": false,
                        "published_at": "2026-12-25T00:00:00Z",
                        "assets": [
                            {
                                "id": 1,
                                "name": "Demo-win-x64-setup.exe",
                                "size": 5000,
                                "download_count": 100,
                                "browser_download_url": format!("{base_url}/dl/setup.exe"),
                                "content_type": "application/octet-stream",
                                "digest": null
                            },
                            {
                                "id": 2,
                                "name": "Demo-win-x64-portable.zip",
                                "size": 4000,
                                "download_count": 20,
                                "browser_download_url": format!("{base_url}/dl/portable.zip"),
                                "content_type": "application/zip",
                                "digest": format!("sha256:{hash_cb}")
                            },
                            {
                                "id": 3,
                                "name": "SHA256SUMS.txt",
                                "size": 120,
                                "download_count": 5,
                                "browser_download_url": format!("{base_url}/dl/SHA256SUMS.txt"),
                                "content_type": "text/plain"
                            }
                        ]
                    },
                    {
                        "id": 101,
                        "tag_name": "v2.1.0-beta.1",
                        "name": "Demo Beta",
                        "body": "",
                        "html_url": "https://github.com/Tombytee/Demo/releases/tag/v2.1.0-beta.1",
                        "prerelease": true,
                        "draft": false,
                        "assets": []
                    }
                ])
                .to_string()
                .into_bytes(),
            ),
            "/dl/SHA256SUMS.txt" => (
                200,
                "text/plain".into(),
                format!("{hash_cb}  Demo-win-x64-setup.exe\n").into_bytes(),
            ),
            "/repos/Tombytee/Missing" => (404, "application/json".into(), b"{}".to_vec()),
            "/repos/Tombytee/Limited" => (403, "application/json".into(), b"{}".to_vec()),
            _ => (404, "text/plain".into(), b"not found".to_vec()),
        }
    })
    .await;
    *base.lock().unwrap() = url.clone();

    let client = GitHubClient::with_api_base(&url, None).unwrap();
    let analysis = client
        .analyze_repo(&RepoId {
            owner: "Tombytee".into(),
            repo: "Demo".into(),
        })
        .await
        .unwrap();

    assert_eq!(analysis.repo.full_name, "Tombytee/Demo");
    assert_eq!(analysis.releases.len(), 2);
    assert_eq!(analysis.rate_limit.remaining, Some(58));

    let latest = &analysis.releases[0];
    assert_eq!(latest.assets[0].sha256.as_deref(), Some(expected_hash.as_str()));
    assert_eq!(latest.assets[1].sha256.as_deref(), Some(expected_hash.as_str()));

    let ranked = classify_and_rank_assets(&latest.assets, Arch::X64);
    assert_eq!(ranked[0].asset.name, "Demo-win-x64-setup.exe");
    assert!(ranked[0].is_recommended);
    assert_eq!(ranked[0].compatibility, Compatibility::Recommended);

    let err_404 = client
        .analyze_repo(&RepoId {
            owner: "Tombytee".into(),
            repo: "Missing".into(),
        })
        .await
        .unwrap_err();
    assert!(matches!(err_404, GitHubError::NotFound(_)));

    let err_403 = client
        .analyze_repo(&RepoId {
            owner: "Tombytee".into(),
            repo: "Limited".into(),
        })
        .await
        .unwrap_err();
    assert!(matches!(err_403, GitHubError::RateLimited(_)));
}

#[tokio::test]
async fn streaming_download_verifies_sha256_and_detects_mismatch() {
    let data = vec![b'R'; 128 * 1024];
    let good_hash = hex::encode(Sha256::digest(&data));
    let data_cb = data.clone();

    let url = spawn_http_server(move |path| {
        if path == "/file.exe" {
            (200, "application/octet-stream".into(), data_cb.clone())
        } else {
            (404, "text/plain".into(), b"nope".to_vec())
        }
    })
    .await;

    let tmp = tempdir().unwrap();
    let client = build_download_client().unwrap();

    // 1. Valid checksum match
    let dest = tmp.path().join("good.exe");
    let ev = run_streaming_download(
        &client,
        DownloadRequest {
            id: 1,
            url: format!("{url}/file.exe"),
            dest_path: dest.clone(),
            expected_sha256: Some(good_hash.clone()),
            known_size: data.len() as u64,
            cancel_flag: Arc::new(AtomicBool::new(false)),
        },
        |_| {},
    )
    .await;
    assert!(matches!(
        ev,
        DownloadEvent::Completed {
            checksum_state: ChecksumState::Verified,
            ..
        }
    ));
    assert!(dest.exists());

    // 2. Checksum mismatch detection
    let bad_dest = tmp.path().join("bad.exe");
    let ev_bad = run_streaming_download(
        &client,
        DownloadRequest {
            id: 2,
            url: format!("{url}/file.exe"),
            dest_path: bad_dest,
            expected_sha256: Some("0".repeat(64)),
            known_size: data.len() as u64,
            cancel_flag: Arc::new(AtomicBool::new(false)),
        },
        |_| {},
    )
    .await;
    assert!(matches!(
        ev_bad,
        DownloadEvent::Completed {
            checksum_state: ChecksumState::Mismatch { .. },
            ..
        }
    ));
}

#[tokio::test]
async fn self_updater_verifies_manifest_and_aborts_on_tampered_binary() {
    let payload = b"genuine-rustyget-update".to_vec();
    let good_hash = hex::encode(Sha256::digest(&payload));

    let base_holder = Arc::new(std::sync::Mutex::new(String::new()));
    let base_cb = base_holder.clone();
    let payload_cb = payload.clone();
    let good_hash_cb = good_hash.clone();

    let url = spawn_http_server(move |path| {
        let base_url = base_cb.lock().unwrap().clone();
        match path.as_str() {
            "/latest.json" => (
                200,
                "application/json".into(),
                serde_json::json!({
                    "version": "1.0.2",
                    "tag": "v1.0.2",
                    "published_at": "2026-12-26T00:00:00Z",
                    "release_url": format!("{base_url}/release"),
                    "notes": "Patch update",
                    "assets": {
                        "setup": {
                            "name": "RustyGet-Setup.exe",
                            "url": format!("{base_url}/setup.exe"),
                            "sha256": good_hash_cb,
                            "size": payload_cb.len()
                        },
                        "portable": {
                            "name": "RustyGet-Portable.exe",
                            "url": format!("{base_url}/portable.exe"),
                            "sha256": "f".repeat(64),
                            "size": payload_cb.len()
                        }
                    }
                })
                .to_string()
                .into_bytes(),
            ),
            "/setup.exe" | "/portable.exe" => (200, "application/octet-stream".into(), payload_cb.clone()),
            _ => (404, "text/plain".into(), b"404".to_vec()),
        }
    })
    .await;
    *base_holder.lock().unwrap() = url.clone();

    let res = check_for_updates_from_url(&format!("{url}/latest.json"), "1.0.0", InstallMode::Setup)
        .await
        .unwrap();
    let setup_asset = match res {
        UpdateCheckResult::UpdateAvailable {
            selected_asset,
            install_mode,
            ..
        } => {
            assert_eq!(install_mode, InstallMode::Setup);
            assert_eq!(selected_asset.name, "RustyGet-Setup.exe");
            selected_asset
        }
        _ => panic!("expected update available"),
    };

    let client = build_download_client().unwrap();
    let verified_path = download_and_verify_update(
        &client,
        &setup_asset,
        Arc::new(AtomicBool::new(false)),
        |_, _, _| {},
    )
    .await
    .unwrap();
    assert!(verified_path.exists());
    let _ = std::fs::remove_file(verified_path);

    // Portable has intentionally bad hash in manifest -> updater must reject!
    let res_port =
        check_for_updates_from_url(&format!("{url}/latest.json"), "1.0.0", InstallMode::Portable)
            .await
            .unwrap();
    let portable_asset = match res_port {
        UpdateCheckResult::UpdateAvailable { selected_asset, .. } => selected_asset,
        _ => panic!("expected update available"),
    };
    let err = download_and_verify_update(
        &client,
        &portable_asset,
        Arc::new(AtomicBool::new(false)),
        |_, _, _| {},
    )
    .await
    .unwrap_err();
    assert!(matches!(err, UpdaterError::ChecksumMismatch { .. }));
}
