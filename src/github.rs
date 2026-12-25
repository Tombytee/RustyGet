use crate::checksum::{normalize_sha256, parse_checksums_file, parse_checksums_from_release_body};
use crate::models::{RateLimitInfo, Release, ReleaseAsset, RepoAnalysis, RepoId, RepoInfo};
use chrono::{DateTime, Utc};
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, AUTHORIZATION, USER_AGENT};
use reqwest::{Client, StatusCode};
use serde::Deserialize;
use std::collections::HashMap;
use std::time::Duration;
use thiserror::Error;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Error)]
pub enum GitHubError {
    #[error("Repository `{0}` was not found or is private.")]
    NotFound(String),
    #[error("GitHub API rate limit reached.{0}")]
    RateLimited(String),
    #[error("GitHub rejected the optional token (HTTP 401). Clear or update it in Settings.")]
    Unauthorized,
    #[error("GitHub API returned HTTP {status}: {message}")]
    ApiStatus { status: u16, message: String },
    #[error("Network error: {0}")]
    Network(#[from] reqwest::Error),
    #[error("Failed to parse GitHub API response: {0}")]
    InvalidResponse(String),
}

#[derive(Clone)]
pub struct GitHubClient {
    http: Client,
    api_base: String,
    token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ApiRepo {
    full_name: String,
    owner: ApiOwner,
    name: String,
    description: Option<String>,
    html_url: String,
    stargazers_count: u64,
    language: Option<String>,
    license: Option<ApiLicense>,
    #[serde(default)]
    archived: bool,
}

#[derive(Debug, Deserialize)]
struct ApiOwner {
    login: String,
}

#[derive(Debug, Deserialize)]
struct ApiLicense {
    spdx_id: Option<String>,
    name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ApiRelease {
    id: u64,
    tag_name: String,
    name: Option<String>,
    body: Option<String>,
    html_url: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
    published_at: Option<DateTime<Utc>>,
    #[serde(default)]
    assets: Vec<ApiAsset>,
}

#[derive(Debug, Deserialize)]
struct ApiAsset {
    id: u64,
    name: String,
    size: u64,
    #[serde(default)]
    download_count: u64,
    browser_download_url: String,
    content_type: Option<String>,
    /// GitHub API includes `"digest": "sha256:..."` on newer releases.
    digest: Option<String>,
}

impl GitHubClient {
    /// Build a public GitHub API client. Works without login or tokens.
    pub fn new(token: Option<String>) -> Result<Self, GitHubError> {
        Self::with_api_base("https://api.github.com", token)
    }

    /// Build a GitHub API client against a custom base URL (useful for integration tests).
    pub fn with_api_base(api_base: impl Into<String>, token: Option<String>) -> Result<Self, GitHubError> {
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(12))
            .timeout(Duration::from_secs(30))
            .user_agent(format!("RustyGet/{APP_VERSION} (+https://github.com/Tombytee/RustyGet)"))
            .build()?;
        let clean_token = token.map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
        Ok(Self {
            http,
            api_base: api_base.into().trim_end_matches('/').to_string(),
            token: clean_token,
        })
    }

    pub fn http(&self) -> &Client {
        &self.http
    }

    fn build_headers(&self) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(
            ACCEPT,
            HeaderValue::from_static("application/vnd.github+json"),
        );
        if let Ok(ua) = HeaderValue::from_str(&format!("RustyGet/{APP_VERSION}")) {
            headers.insert(USER_AGENT, ua);
        }
        headers.insert(
            "X-GitHub-Api-Version",
            HeaderValue::from_static("2022-11-28"),
        );
        if let Some(tok) = &self.token {
            if let Ok(val) = HeaderValue::from_str(&format!("Bearer {tok}")) {
                headers.insert(AUTHORIZATION, val);
            }
        }
        headers
    }

    fn parse_rate_limit(headers: &HeaderMap) -> RateLimitInfo {
        let parse_u32 = |name: &str| {
            headers
                .get(name)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse::<u32>().ok())
        };
        let reset_timestamp = headers
            .get("x-ratelimit-reset")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<i64>().ok());
        RateLimitInfo {
            limit: parse_u32("x-ratelimit-limit"),
            remaining: parse_u32("x-ratelimit-remaining"),
            reset_timestamp,
        }
    }

    fn map_error(status: StatusCode, headers: &HeaderMap, target: &str) -> GitHubError {
        let rl = Self::parse_rate_limit(headers);
        match status {
            StatusCode::NOT_FOUND => GitHubError::NotFound(target.to_string()),
            StatusCode::UNAUTHORIZED => GitHubError::Unauthorized,
            StatusCode::TOO_MANY_REQUESTS => {
                GitHubError::RateLimited(format_reset_hint(rl.reset_timestamp))
            }
            StatusCode::FORBIDDEN if rl.remaining == Some(0) => {
                GitHubError::RateLimited(format_reset_hint(rl.reset_timestamp))
            }
            other => GitHubError::ApiStatus {
                status: other.as_u16(),
                message: other.canonical_reason().unwrap_or("Unexpected error").to_string(),
            },
        }
    }

    /// Analyze a GitHub repository and fetch up to 25 recent releases (including pre-releases).
    pub async fn analyze_repo(&self, repo_id: &RepoId) -> Result<RepoAnalysis, GitHubError> {
        let full = repo_id.full_name();
        let headers = self.build_headers();

        let repo_url = format!("{}/repos/{}/{}", self.api_base, repo_id.owner, repo_id.repo);
        let repo_resp = self.http.get(&repo_url).headers(headers.clone()).send().await?;
        let rl = Self::parse_rate_limit(repo_resp.headers());
        if !repo_resp.status().is_success() {
            return Err(Self::map_error(repo_resp.status(), repo_resp.headers(), &full));
        }
        let api_repo: ApiRepo = repo_resp
            .json()
            .await
            .map_err(|e| GitHubError::InvalidResponse(e.to_string()))?;

        let rel_url = format!(
            "{}/repos/{}/{}/releases?per_page=25",
            self.api_base, repo_id.owner, repo_id.repo
        );
        let rel_resp = self.http.get(&rel_url).headers(headers).send().await?;
        let rl_after = Self::parse_rate_limit(rel_resp.headers());
        if !rel_resp.status().is_success() {
            return Err(Self::map_error(rel_resp.status(), rel_resp.headers(), &full));
        }
        let api_releases: Vec<ApiRelease> = rel_resp
            .json()
            .await
            .map_err(|e| GitHubError::InvalidResponse(e.to_string()))?;

        let mut releases: Vec<Release> = api_releases
            .into_iter()
            .filter(|r| !r.draft)
            .map(|r| {
                let asset_names: Vec<String> = r.assets.iter().map(|a| a.name.clone()).collect();
                let body_hashes =
                    parse_checksums_from_release_body(r.body.as_deref().unwrap_or(""), &asset_names);
                let assets = r
                    .assets
                    .into_iter()
                    .map(|a| {
                        let sha = a
                            .digest
                            .as_deref()
                            .and_then(normalize_sha256)
                            .or_else(|| body_hashes.get(&a.name).cloned());
                        ReleaseAsset {
                            id: a.id,
                            name: a.name,
                            size: a.size,
                            download_count: a.download_count,
                            browser_download_url: a.browser_download_url,
                            content_type: a
                                .content_type
                                .unwrap_or_else(|| "application/octet-stream".to_string()),
                            sha256: sha,
                        }
                    })
                    .collect();
                Release {
                    id: r.id,
                    tag_name: r.tag_name,
                    name: r.name.unwrap_or_default(),
                    body: r.body.unwrap_or_default(),
                    html_url: r.html_url,
                    prerelease: r.prerelease,
                    draft: r.draft,
                    published_at: r.published_at,
                    assets,
                }
            })
            .collect();

        // Enrich the first (latest) release with companion SHA256SUMS files when available
        if let Some(first) = releases.first_mut() {
            if first.assets.iter().any(|a| a.sha256.is_none()) {
                let extra = self.fetch_companion_checksums(first).await;
                for asset in &mut first.assets {
                    if asset.sha256.is_none() {
                        if let Some(h) = extra.get(&asset.name) {
                            asset.sha256 = Some(h.clone());
                        }
                    }
                }
            }
        }

        let license = api_repo
            .license
            .and_then(|l| l.spdx_id.or(l.name))
            .filter(|s| s != "NOASSERTION");

        let rate_limit = if rl_after.remaining.is_some() {
            rl_after
        } else {
            rl
        };

        Ok(RepoAnalysis {
            repo: RepoInfo {
                full_name: api_repo.full_name,
                owner: api_repo.owner.login,
                name: api_repo.name,
                description: api_repo.description.unwrap_or_default(),
                html_url: api_repo.html_url,
                stargazers_count: api_repo.stargazers_count,
                language: api_repo.language,
                license,
                archived: api_repo.archived,
            },
            releases,
            rate_limit,
            fetched_at: Utc::now(),
        })
    }

    /// Fetch companion `SHA256SUMS*` / `*.sha256` files (capped at 256 KB) for a release.
    pub async fn fetch_companion_checksums(&self, release: &Release) -> HashMap<String, String> {
        let mut out = HashMap::new();
        for asset in &release.assets {
            let lower = asset.name.to_ascii_lowercase();
            let is_sums = lower.contains("sha256sums")
                || lower.contains("checksums")
                || lower.ends_with(".sha256")
                || lower.ends_with(".sha256sum");
            if !is_sums || asset.size == 0 || asset.size > 256 * 1024 {
                continue;
            }
            let companion_target = lower
                .strip_suffix(".sha256")
                .or_else(|| lower.strip_suffix(".sha256sum"))
                .map(|_| {
                    let n = &asset.name;
                    n.strip_suffix(".sha256")
                        .or_else(|| n.strip_suffix(".sha256sum"))
                        .or_else(|| n.strip_suffix(".SHA256"))
                        .unwrap_or(n)
                });
            if let Ok(resp) = self
                .http
                .get(&asset.browser_download_url)
                .timeout(Duration::from_secs(8))
                .send()
                .await
            {
                if resp.status().is_success() {
                    if let Ok(text) = resp.text().await {
                        let parsed = parse_checksums_file(&text, companion_target);
                        out.extend(parsed);
                    }
                }
            }
        }
        out
    }
}

fn format_reset_hint(reset_ts: Option<i64>) -> String {
    let Some(ts) = reset_ts else {
        return " Wait a few minutes or add an optional GitHub token in Settings.".to_string();
    };
    let now = Utc::now().timestamp();
    let wait_secs = (ts - now).max(0);
    let mins = (wait_secs + 59) / 60;
    format!(" Resets in ~{mins} min. Optionally add a GitHub token in Settings for higher limits.")
}
