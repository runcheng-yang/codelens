use crate::error::{AppError, AppResult};
use serde::Deserialize;

#[derive(Debug, Clone)]
pub struct GithubRef {
    pub owner: String,
    pub repo: String,
    pub branch: Option<String>,
}

pub fn parse_github_url(url: &str) -> AppResult<GithubRef> {
    let trimmed = url
        .trim()
        .trim_end_matches('/')
        .trim_end_matches(".git");
    // Accept https://github.com/owner/repo or git@github.com:owner/repo
    let lower = trimmed.to_lowercase();
    if let Some(rest) = lower
        .strip_prefix("https://github.com/")
        .or_else(|| lower.strip_prefix("http://github.com/"))
        .or_else(|| lower.strip_prefix("github.com/"))
    {
        let parts: Vec<&str> = rest.split('/').collect();
        if parts.len() < 2 {
            return Err(AppError::BadRequest("GitHub URL 格式不正确".into()));
        }
        // Use the original (case-preserving) URL pieces:
        let original_rest = trimmed
            .trim_start_matches("https://github.com/")
            .trim_start_matches("http://github.com/")
            .trim_start_matches("github.com/");
        let oparts: Vec<&str> = original_rest.split('/').collect();
        return Ok(GithubRef {
            owner: oparts[0].to_string(),
            repo: oparts[1].to_string(),
            branch: oparts.get(3).map(|s| s.to_string()),
        });
    }
    if let Some(rest) = trimmed.strip_prefix("git@github.com:") {
        let parts: Vec<&str> = rest.split('/').collect();
        if parts.len() < 2 {
            return Err(AppError::BadRequest("GitHub URL 格式不正确".into()));
        }
        return Ok(GithubRef {
            owner: parts[0].to_string(),
            repo: parts[1].to_string(),
            branch: None,
        });
    }
    Err(AppError::BadRequest("不是有效的 GitHub URL".into()))
}

#[derive(Debug, Deserialize)]
struct GhRepo {
    default_branch: String,
}

#[derive(Debug, Deserialize)]
struct GhCommit {
    sha: String,
}

pub async fn resolve_default_branch(
    http: &reqwest::Client,
    gref: &GithubRef,
) -> AppResult<String> {
    if let Some(b) = &gref.branch {
        return Ok(b.clone());
    }
    let url = format!(
        "https://api.github.com/repos/{}/{}",
        gref.owner, gref.repo
    );
    let resp = http
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(AppError::Ai(format!(
            "GitHub API failed ({}): {}",
            resp.status(),
            url
        )));
    }
    let r: GhRepo = resp.json().await?;
    Ok(r.default_branch)
}

pub async fn resolve_commit_sha(
    http: &reqwest::Client,
    gref: &GithubRef,
    branch: &str,
) -> AppResult<String> {
    let url = format!(
        "https://api.github.com/repos/{}/{}/commits/{}",
        gref.owner, gref.repo, branch
    );
    let resp = http
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(AppError::Ai(format!(
            "GitHub commit lookup failed ({}): {}",
            resp.status(),
            url
        )));
    }
    let c: GhCommit = resp.json().await?;
    Ok(c.sha)
}

pub async fn download_zipball(
    http: &reqwest::Client,
    gref: &GithubRef,
    branch: &str,
    out_path: &std::path::Path,
) -> AppResult<()> {
    let url = format!(
        "https://codeload.github.com/{}/{}/zip/refs/heads/{}",
        gref.owner, gref.repo, branch
    );
    let resp = http.get(&url).send().await?;
    if !resp.status().is_success() {
        return Err(AppError::Ai(format!(
            "下载 zipball 失败 ({}): {}",
            resp.status(),
            url
        )));
    }
    let bytes = resp.bytes().await?;
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(out_path, &bytes)?;
    Ok(())
}
