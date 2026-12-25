use crate::models::RepoId;
use thiserror::Error;
use url::Url;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ParseRepoError {
    #[error("Enter a GitHub repository URL or owner/repo.")]
    Empty,
    #[error("Only GitHub repositories (github.com) are supported.")]
    NotGitHub,
    #[error("Invalid repository format. Use `owner/repo` or `https://github.com/owner/repo`.")]
    InvalidFormat,
    #[error("Invalid owner or repository name.")]
    InvalidName,
}

/// Parse a GitHub repository URL or `owner/repo` shorthand into a validated [`RepoId`].
pub fn parse_repo_input(input: &str) -> Result<RepoId, ParseRepoError> {
    let raw = input.trim();
    if raw.is_empty() {
        return Err(ParseRepoError::Empty);
    }

    // Handle full URLs or scheme-less github.com URLs
    let normalized = if raw.starts_with("http://") || raw.starts_with("https://") {
        Some(raw.to_string())
    } else if raw.starts_with("github.com/") || raw.starts_with("www.github.com/") {
        Some(format!("https://{raw}"))
    } else if raw.starts_with("git@github.com:") {
        let rest = raw.trim_start_matches("git@github.com:");
        Some(format!("https://github.com/{rest}"))
    } else {
        None
    };

    let (owner, repo) = if let Some(url_str) = normalized {
        let parsed = Url::parse(&url_str).map_err(|_| ParseRepoError::InvalidFormat)?;
        let host = parsed.host_str().unwrap_or_default().to_ascii_lowercase();
        if host != "github.com" && host != "www.github.com" {
            return Err(ParseRepoError::NotGitHub);
        }
        let segments: Vec<&str> = parsed
            .path_segments()
            .map(|s| s.filter(|seg| !seg.is_empty()).collect())
            .unwrap_or_default();
        if segments.len() < 2 {
            return Err(ParseRepoError::InvalidFormat);
        }
        (segments[0].to_string(), segments[1].to_string())
    } else {
        if raw.contains("://") {
            return Err(ParseRepoError::NotGitHub);
        }
        let trimmed = raw.trim_matches('/');
        let parts: Vec<&str> = trimmed.split('/').filter(|p| !p.is_empty()).collect();
        if parts.len() != 2 {
            return Err(ParseRepoError::InvalidFormat);
        }
        (parts[0].to_string(), parts[1].to_string())
    };

    let repo = repo.strip_suffix(".git").unwrap_or(&repo).to_string();

    if !is_valid_owner(&owner) || !is_valid_repo(&repo) {
        return Err(ParseRepoError::InvalidName);
    }

    Ok(RepoId { owner, repo })
}

fn is_valid_owner(owner: &str) -> bool {
    if owner.is_empty() || owner.len() > 39 {
        return false;
    }
    if owner.starts_with('-') || owner.ends_with('-') {
        return false;
    }
    owner.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn is_valid_repo(repo: &str) -> bool {
    if repo.is_empty() || repo.len() > 100 || repo == "." || repo == ".." {
        return false;
    }
    repo.chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_owner_repo_shorthand() {
        assert_eq!(
            parse_repo_input("Tombytee/RustyGet").unwrap(),
            RepoId {
                owner: "Tombytee".into(),
                repo: "RustyGet".into()
            }
        );
        assert_eq!(
            parse_repo_input("  microsoft/terminal/  ").unwrap(),
            RepoId {
                owner: "microsoft".into(),
                repo: "terminal".into()
            }
        );
    }

    #[test]
    fn parses_github_urls_with_subpaths_and_git_suffix() {
        assert_eq!(
            parse_repo_input("https://github.com/BurntSushi/ripgrep/releases/latest").unwrap(),
            RepoId {
                owner: "BurntSushi".into(),
                repo: "ripgrep".into()
            }
        );
        assert_eq!(
            parse_repo_input("http://www.github.com/sharkdp/bat.git?tab=readme#top").unwrap(),
            RepoId {
                owner: "sharkdp".into(),
                repo: "bat".into()
            }
        );
        assert_eq!(
            parse_repo_input("github.com/cli/cli/releases/tag/v2.60.0").unwrap(),
            RepoId {
                owner: "cli".into(),
                repo: "cli".into()
            }
        );
        assert_eq!(
            parse_repo_input("git@github.com:rust-lang/rustup.git").unwrap(),
            RepoId {
                owner: "rust-lang".into(),
                repo: "rustup".into()
            }
        );
    }

    #[test]
    fn rejects_invalid_and_non_github_inputs() {
        assert_eq!(parse_repo_input("   "), Err(ParseRepoError::Empty));
        assert_eq!(
            parse_repo_input("https://gitlab.com/user/repo"),
            Err(ParseRepoError::NotGitHub)
        );
        assert_eq!(
            parse_repo_input("just-a-word"),
            Err(ParseRepoError::InvalidFormat)
        );
        assert_eq!(
            parse_repo_input("owner/repo/extra"),
            Err(ParseRepoError::InvalidFormat)
        );
        assert_eq!(
            parse_repo_input("-bad/repo"),
            Err(ParseRepoError::InvalidName)
        );
        assert_eq!(
            parse_repo_input("https://github.com/onlyowner"),
            Err(ParseRepoError::InvalidFormat)
        );
    }
}
