//! GitHub 链接解析与 URL 构造 (对应 github.py) 喵~

use anyhow::{bail, Result};

#[derive(Clone, Debug, Default)]
pub struct RepoInfo {
    pub mode: Mode,
    pub owner: String,
    pub repo: String,
    pub branch: String,
    pub path: String,
    pub tag: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Mode {
    #[default]
    Repo,
    Folder,
    File,
    Release,
    Asset,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Repo => "repo",
            Mode::Folder => "folder",
            Mode::File => "file",
            Mode::Release => "release",
            Mode::Asset => "asset",
        }
    }
}

pub fn parse_url(input: &str) -> Result<RepoInfo> {
    let mut url = input.trim().trim_end_matches('/').split('?').next().unwrap_or("").to_string();
    if url.starts_with("github.com/") {
        url = format!("https://{url}");
    }
    if url.starts_with("git@github.com:") {
        let rest = url.trim_start_matches("git@github.com:").trim_end_matches(".git");
        let mut parts = rest.splitn(2, '/');
        if let (Some(owner), Some(repo)) = (parts.next(), parts.next()) {
            return Ok(RepoInfo { mode: Mode::Repo, owner: owner.into(), repo: repo.into(), ..Default::default() });
        }
    }
    if !url.contains("://") {
        if let Ok((owner, repo)) = parse_repo(&url) {
            return Ok(RepoInfo { mode: Mode::Repo, owner, repo, ..Default::default() });
        }
    }
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(&url);
    let rest = rest.strip_prefix("github.com/").unwrap_or(rest);
    let rest = rest.trim_end_matches('/');
    let mut parts = rest.split('/');
    let owner = parts.next().unwrap_or("");
    let repo = parts.next().unwrap_or("").trim_end_matches(".git");
    if owner.is_empty() || repo.is_empty() {
        bail!("无法识别 GitHub 链接: {input}");
    }
    let segments: Vec<&str> = parts.collect();
    if segments.is_empty() {
        return Ok(RepoInfo { mode: Mode::Repo, owner: owner.into(), repo: repo.into(), ..Default::default() });
    }
    match segments[0] {
        "tree" => {
            let branch = segments.get(1).unwrap_or(&"").to_string();
            let path = segments.iter().skip(2).cloned().collect::<Vec<_>>().join("/");
            if path.is_empty() {
                Ok(RepoInfo { mode: Mode::Repo, owner: owner.into(), repo: repo.into(), branch, ..Default::default() })
            } else {
                Ok(RepoInfo { mode: Mode::Folder, owner: owner.into(), repo: repo.into(), branch, path, ..Default::default() })
            }
        }
        "blob" | "raw" => {
            let branch = segments.get(1).unwrap_or(&"").to_string();
            let path = segments.iter().skip(2).cloned().collect::<Vec<_>>().join("/");
            Ok(RepoInfo { mode: Mode::File, owner: owner.into(), repo: repo.into(), branch, path, ..Default::default() })
        }
        "releases" => {
            if segments.get(1) == Some(&"download") {
                let tag = segments.get(2).unwrap_or(&"").to_string();
                let path = segments.iter().skip(3).cloned().collect::<Vec<_>>().join("/");
                Ok(RepoInfo { mode: Mode::Asset, owner: owner.into(), repo: repo.into(), tag, path, ..Default::default() })
            } else if segments.get(1) == Some(&"tag") || segments.get(1) == Some(&"expanded_assets") {
                let tag = segments.get(2).unwrap_or(&"").to_string();
                let tag = if tag == "latest" { String::new() } else { tag };
                Ok(RepoInfo { mode: Mode::Release, owner: owner.into(), repo: repo.into(), tag, ..Default::default() })
            } else if segments.get(1) == Some(&"latest") {
                Ok(RepoInfo { mode: Mode::Release, owner: owner.into(), repo: repo.into(), ..Default::default() })
            } else {
                Ok(RepoInfo { mode: Mode::Release, owner: owner.into(), repo: repo.into(), ..Default::default() })
            }
        }
        _ => Ok(RepoInfo { mode: Mode::Repo, owner: owner.into(), repo: repo.into(), ..Default::default() }),
    }
}

pub fn parse_repo(arg: &str) -> Result<(String, String)> {
    let arg = arg.trim();
    let mut parts = arg.splitn(2, '/');
    let owner = parts.next().unwrap_or("");
    let repo = parts.next().unwrap_or("");
    let valid = |s: &str| {
        !s.is_empty()
            && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    if !valid(owner) || !valid(repo) {
        bail!("无法识别仓库: {arg} (形如 owner/repo)");
    }
    Ok((owner.into(), repo.into()))
}

pub fn owner_repo(url: &str) -> Option<(String, String)> {
    let text = url.trim();
    let pos = text.rfind("github.com/")?;
    let rest = &text[pos + "github.com/".len()..];
    let rest = rest.trim_end_matches('/').trim_end_matches(".git");
    let mut parts = rest.split('/');
    let owner = parts.next()?;
    let repo = parts.next()?;
    if owner.is_empty() || repo.is_empty() {
        return None;
    }
    Some((owner.to_string(), repo.to_string()))
}

pub fn repo_clone_url(owner: &str, repo: &str) -> String {
    format!("https://github.com/{owner}/{repo}.git")
}

pub fn raw_url(owner: &str, repo: &str, branch: &str, path: &str) -> String {
    format!("https://raw.githubusercontent.com/{owner}/{repo}/{branch}/{path}")
}

pub fn api_url(owner: &str, repo: &str, path: &str) -> String {
    format!("https://api.github.com/repos/{owner}/{repo}{path}")
}

pub fn github_url(owner: &str, repo: &str, path: &str) -> String {
    format!("https://github.com/{owner}/{repo}{path}")
}

pub fn is_download(token: &str) -> bool {
    if token.starts_with("http://")
        || token.starts_with("https://")
        || token.starts_with("git@")
        || token.starts_with("git://")
        || token.starts_with("ssh://")
        || token.starts_with("www.")
        || token.starts_with("github.com/")
    {
        return true;
    }
    parse_repo(token).is_ok() && !std::path::Path::new(token).exists()
}