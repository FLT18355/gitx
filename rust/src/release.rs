//! GitHub Release 下载: 通过 REST API 列出附件并下载 (默认走加速) 喵~

use crate::console;
use crate::github;
use crate::net;
use anyhow::{bail, Result};
use serde_json::Value;
use std::fs;
use std::path::Path;

pub const DEFAULT_LIMIT: i64 = 10;
pub const MAX_LIMIT: i64 = 100;

pub fn parse_target(arg: &str) -> Result<github::RepoInfo> {
    if arg.starts_with("http://") || arg.starts_with("https://") || arg.starts_with("github.com/") {
        let info = github::parse_url(arg)?;
        if info.mode != github::Mode::Release && info.mode != github::Mode::Asset {
            bail!("这不是发布页链接 (示例: https://github.com/owner/repo/releases)");
        }
        return Ok(info);
    }
    let (owner, repo) = github::parse_repo(arg)?;
    Ok(github::RepoInfo { mode: github::Mode::Release, owner, repo, ..Default::default() })
}

pub fn fetch_release(owner: &str, repo: &str, tag: &str, prefix: Option<&str>) -> Option<Value> {
    let path = if !tag.is_empty() && tag != "latest" {
        format!("/releases/tags/{tag}")
    } else {
        "/releases/latest".into()
    };
    net::api_try(&github::api_url(owner, repo, &path), prefix)
}

pub fn fetch_releases(owner: &str, repo: &str, prefix: Option<&str>, limit: i64) -> Vec<Value> {
    let limit = limit.clamp(1, MAX_LIMIT);
    let value = net::api(&github::api_url(owner, repo, &format!("/releases?per_page={limit}")), prefix);
    value.as_array().cloned().unwrap_or_default()
}

fn state(rel: &Value) -> &'static str {
    if rel.get("draft").and_then(|v| v.as_bool()).unwrap_or(false) {
        "草稿"
    } else if rel.get("prerelease").and_then(|v| v.as_bool()).unwrap_or(false) {
        "预发布"
    } else {
        ""
    }
}

pub fn list_releases(owner: &str, repo: &str, prefix: Option<&str>, limit: i64) {
    let releases = fetch_releases(owner, repo, prefix, limit);
    if releases.is_empty() {
        console::error(&format!("{owner}/{repo} 还没有已发布的 Release"));
    }
    let mut table = console::Table::new(&["#", "标签", "名称", "发布", "附件", "状态"])
        .title(&format!("{owner}/{repo} 的 Release"));
    for (i, rel) in releases.iter().enumerate() {
        let assets = rel.get("assets").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0);
        table.row(vec![
            ((i + 1).to_string(), console::S::Num),
            (rel.get("tag_name").and_then(|v| v.as_str()).unwrap_or("").into(), console::S::Key),
            (rel.get("name").and_then(|v| v.as_str()).unwrap_or("").into(), console::S::Normal),
            (rel.get("published_at").and_then(|v| v.as_str()).unwrap_or("").chars().take(10).collect(), console::S::Normal),
            (assets.to_string(), console::S::Normal),
            (state(rel).into(), console::S::Warn),
        ]);
    }
    table.print();
    console::info(&format!(
        "下载指定标签: gitx release {owner}/{repo} --tag <标签>  |  多看几个: --limit {}",
        (limit * 2).min(MAX_LIMIT)
    ));
}

fn release_label(index: usize, rel: &Value) -> String {
    let tag = rel.get("tag_name").and_then(|v| v.as_str()).unwrap_or("");
    let name = rel.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let date = rel.get("published_at").and_then(|v| v.as_str()).unwrap_or("").chars().take(10).collect::<String>();
    let count = rel.get("assets").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0);
    let pre = if rel.get("prerelease").and_then(|v| v.as_bool()).unwrap_or(false) { " 预发布" } else { "" };
    format!("{}. {}  {}  ({}, 附件 {count}){pre}", index + 1, tag, name, date)
}

fn choose_release(releases: &[Value]) -> Option<usize> {
    if releases.is_empty() {
        return None;
    }
    if releases.len() == 1 || !console::is_terminal() {
        return Some(0);
    }
    let labels: Vec<String> = releases.iter().enumerate().map(|(i, r)| release_label(i, r)).collect();
    console::select(&format!("选择要下载的发布 (共 {} 个, 输入标签或名称即筛选)", releases.len()), &labels)
}

fn show_release(owner: &str, repo: &str, rel: &Value, tag: &str) {
    console::print(&format!(
        "{}  {}",
        console::paint(&format!("{owner}/{repo}"), console::S::Key),
        console::paint(tag, console::S::Num)
    ));
    let body = rel.get("body").and_then(|v| v.as_str()).unwrap_or("").trim();
    if !body.is_empty() {
        let first = body.lines().next().unwrap_or("");
        console::print(&console::paint(&first.chars().take(100).collect::<String>(), console::S::Dim));
    }
}

fn print_assets(assets: &[Value]) {
    if assets.is_empty() {
        console::warn("附件 0 个 (该 Release 只有源码包, 用 --source 下载)");
        return;
    }
    let mut table = console::Table::new(&["#", "附件", "大小"]).title(&format!("附件 {} 个", assets.len()));
    for (i, asset) in assets.iter().enumerate() {
        table.row(vec![
            ((i + 1).to_string(), console::S::Num),
            (asset.get("name").and_then(|v| v.as_str()).unwrap_or("").into(), console::S::Normal),
            (console::human_size(asset.get("size").and_then(|v| v.as_u64()).unwrap_or(0)), console::S::Normal),
        ]);
    }
    table.print();
}

fn matches(name: &str, patterns: &[String]) -> bool {
    if patterns.is_empty() {
        return true;
    }
    patterns.iter().any(|pattern| {
        glob::Pattern::new(pattern).map(|p| p.matches(name)).unwrap_or(false)
            || name.to_lowercase().contains(&pattern.to_lowercase())
    })
}

fn fetch_asset(url: &str, dest: &str, prefix: Option<&str>, size: u64, resume: bool) -> Option<String> {
    if url.is_empty() {
        console::soft_error("附件地址为空, 无法下载");
        return None;
    }
    if Path::new(dest).exists() && !console::ask(&format!("文件已存在: {dest}, 覆盖吗?"), false) {
        console::warn(&format!("跳过: {}", Path::new(dest).file_name().and_then(|s| s.to_str()).unwrap_or(dest)));
        return None;
    }
    match net::fetch_to(url, dest, prefix, size, resume) {
        Ok(_) => {
            let bytes = fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
            console::done(&format!(
                "{} {}{}",
                Path::new(dest).file_name().and_then(|s| s.to_str()).unwrap_or(dest),
                console::human_size(bytes),
                if prefix.is_some() { " [加速]" } else { "" }
            ));
            Some(dest.to_string())
        }
        Err(err) => {
            console::soft_error(&format!("{err}"));
            None
        }
    }
}

pub struct Opts {
    pub tag: String,
    pub assets: Vec<String>,
    pub list_only: bool,
    pub tags: bool,
    pub pick: bool,
    pub source: bool,
    pub limit: i64,
    pub resume: bool,
}

pub fn run(info: &github::RepoInfo, dest: &str, prefix: Option<&str>, opts: &Opts) -> Result<()> {
    let owner = &info.owner;
    let repo = &info.repo;
    let mut tag = if opts.tag.is_empty() { info.tag.clone() } else { opts.tag.clone() };
    if opts.tags {
        list_releases(owner, repo, prefix, opts.limit);
        return Ok(());
    }
    if info.mode == github::Mode::Asset {
        if tag.is_empty() {
            bail!("附件链接缺少标签, 请用 --tag 指定");
        }
        let name = Path::new(&info.path).file_name().and_then(|s| s.to_str()).unwrap_or("download");
        let url = github::github_url(owner, repo, &format!("/releases/download/{tag}/{}", info.path));
        let saved = fetch_asset(&url, &Path::new(dest).join(name).to_string_lossy(), prefix, 0, opts.resume);
        if let Some(saved) = saved {
            console::done(&format!("完成! 已保存到: {}", fs::canonicalize(&saved).unwrap_or_else(|_| Path::new(&saved).to_path_buf()).display()));
        }
        return Ok(());
    }

    let choose = opts.pick
        || (console::is_terminal() && tag.is_empty() && opts.assets.is_empty() && !opts.list_only && !opts.source);
    let release = if !tag.is_empty() && tag != "latest" {
        fetch_release(owner, repo, &tag, prefix)
    } else if choose {
        let releases = fetch_releases(owner, repo, prefix, opts.limit);
        if releases.is_empty() {
            bail!("{owner}/{repo} 还没有已发布的 Release");
        }
        let Some(index) = choose_release(&releases) else {
            console::warn("已取消下载");
            return Ok(());
        };
        Some(releases[index].clone())
    } else {
        fetch_release(owner, repo, "", prefix)
    };
    let Some(release) = release else {
        bail!("未找到发布 {owner}/{repo} {tag}");
    };
    let rel_tag = release
        .get("tag_name")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| tag.clone());
    if tag.is_empty() {
        tag = rel_tag.clone();
    }
    show_release(owner, repo, &release, &rel_tag);
    let all_assets: Vec<Value> = release.get("assets").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    if opts.list_only {
        print_assets(&all_assets);
        return Ok(());
    }
    let mut picked: Vec<Value> = all_assets
        .iter()
        .filter(|a| matches(a.get("name").and_then(|v| v.as_str()).unwrap_or(""), &opts.assets))
        .cloned()
        .collect();
    if !opts.assets.is_empty() && picked.is_empty() {
        let names = all_assets
            .iter()
            .take(10)
            .filter_map(|a| a.get("name").and_then(|v| v.as_str()))
            .collect::<Vec<_>>()
            .join(", ");
        bail!("没有匹配的附件: {}\n可用附件: {names}", opts.assets.join(", "));
    }
    if choose && !picked.is_empty() && console::is_terminal() && picked.len() > 1 {
        let labels: Vec<String> = picked
            .iter()
            .map(|a| format!("{}  ({})", a.get("name").and_then(|v| v.as_str()).unwrap_or(""), console::human_size(a.get("size").and_then(|v| v.as_u64()).unwrap_or(0))))
            .collect();
        match console::select(&format!("选择要下载的附件 (共 {} 个, 输入名称即筛选)", picked.len()), &labels) {
            Some(index) => picked = vec![picked[index].clone()],
            None => {
                console::warn("已取消下载");
                return Ok(());
            }
        }
    }
    fs::create_dir_all(dest)?;
    let mut total = 0;
    for asset in &picked {
        let name = asset.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let url = asset.get("browser_download_url").and_then(|v| v.as_str()).unwrap_or("");
        let size = asset.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
        if fetch_asset(url, &Path::new(dest).join(name).to_string_lossy(), prefix, size, opts.resume).is_some() {
            total += 1;
        }
    }
    if opts.source || picked.is_empty() {
        if picked.is_empty() {
            console::warn("该 Release 没有匹配的附件, 改为下载源码包");
        }
        let url = release
            .get("tarball_url")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .unwrap_or_else(|| github::api_url(owner, repo, &format!("/tarball/{rel_tag}")));
        let target = Path::new(dest).join(format!("{repo}-{rel_tag}.tar.gz"));
        if fetch_asset(&url, &target.to_string_lossy(), prefix, 0, opts.resume).is_some() {
            total += 1;
        }
    }
    console::done(&format!("完成: 共 {total} 个文件 -> {}", fs::canonicalize(dest).unwrap_or_else(|_| Path::new(dest).to_path_buf()).display()));
    Ok(())
}