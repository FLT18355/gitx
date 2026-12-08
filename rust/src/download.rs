//! 下载 GitHub 仓库 / 文件夹 / 单文件 / 源码包 (默认走加速) 喵~

use crate::config;
use crate::console;
use crate::git;
use crate::github::{self, Mode, RepoInfo};
use crate::net;
use anyhow::{bail, Result};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct Options {
    pub depth: i64,
    pub branch: String,
    pub archive: bool,
    pub extract: bool,
    pub submodules: bool,
    pub resume: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self { depth: 0, branch: String::new(), archive: false, extract: false, submodules: false, resume: true }
    }
}

fn tmp_dir(prefix: &str) -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!("{prefix}-{}-{stamp}", std::process::id()));
    let _ = fs::create_dir_all(&path);
    path
}

fn copy_dir(src: &Path, dest: &Path) -> Result<()> {
    fs::create_dir_all(dest)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let target = dest.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

pub fn run(info: &RepoInfo, dest: &str, prefix: Option<&str>, opts: &Options) -> Result<()> {
    let branch_note = if info.branch.is_empty() { String::new() } else { format!(" | 分支: {}", info.branch) };
    console::info(&format!("模式: {} | 仓库: {}/{}{branch_note}", info.mode.as_str(), info.owner, info.repo));
    match info.mode {
        Mode::Release | Mode::Asset => bail!(
            "这是发布页链接, 请用: gitx release {}/{}",
            info.owner, info.repo
        ),
        Mode::Folder => download_folder(info, dest, prefix, opts),
        Mode::File => download_file(info, dest, prefix, opts.resume),
        Mode::Repo => {
            if opts.archive {
                download_archive(info, dest, prefix, opts)
            } else {
                download_repo(info, dest, prefix, opts)
            }
        }
    }
}

fn configured_branch() -> String {
    config::load().branch
}

fn pick_branch(info: &RepoInfo, prefix: Option<&str>, override_branch: &str) -> String {
    if !override_branch.is_empty() {
        return override_branch.into();
    }
    if !info.branch.is_empty() {
        return info.branch.clone();
    }
    let configured = configured_branch();
    if !configured.is_empty() {
        return configured;
    }
    detect_branch(info, prefix)
}

/// 探测默认分支: 依次通过加速源 ls-remote / API, 不直连.
fn detect_branch(info: &RepoInfo, prefix: Option<&str>) -> String {
    let direct = github::repo_clone_url(&info.owner, &info.repo);
    for candidate in config::proxy_chain(prefix) {
        let branch = git::default_branch(&config::wrap(&direct, candidate.as_deref()));
        if !branch.is_empty() {
            return branch;
        }
        if let Some(data) = net::api_try(&github::api_url(&info.owner, &info.repo, ""), candidate.as_deref()) {
            if let Some(branch) = data.get("default_branch").and_then(|v| v.as_str()) {
                return branch.to_string();
            }
        }
    }
    String::new()
}

fn git_clone(url: &str, dest: &str, depth: i64, branch: &str, extra: &[String], prefix: Option<&str>) -> i32 {
    let mut args = vec!["git".to_string()];
    args.extend(config::proxy_args(prefix));
    args.push("clone".into());
    if depth > 0 {
        args.extend(["--depth".into(), depth.to_string()]);
    }
    if !branch.is_empty() {
        args.extend(["--branch".into(), branch.into()]);
    }
    args.extend(extra.iter().cloned());
    args.push(url.into());
    args.push(dest.into());
    Command::new(&args[0]).args(&args[1..]).status().map(|s| s.code()).unwrap_or(Some(1)).unwrap_or(1)
}

pub fn download_repo(info: &RepoInfo, dest: &str, prefix: Option<&str>, opts: &Options) -> Result<()> {
    let direct = github::repo_clone_url(&info.owner, &info.repo);
    let branch = pick_branch(info, prefix, &opts.branch);
    let mut extra = Vec::new();
    if opts.submodules {
        extra.extend(["--recurse-submodules".into(), "--shallow-submodules".into(), "-j".into(), "4".into()]);
    }
    let mut cloned_with = None;
    for candidate in config::proxy_chain(prefix) {
        let clone_url = config::wrap(&direct, candidate.as_deref());
        console::step(&format!(
            "正在克隆 {}/{}{}{}",
            info.owner,
            info.repo,
            if branch.is_empty() { String::new() } else { format!(" (分支 {branch})") },
            if candidate.is_some() { " [加速]" } else { "" }
        ));
        if git_clone(&clone_url, dest, opts.depth, &branch, &extra, candidate.as_deref()) == 0 {
            cloned_with = Some(candidate);
            break;
        }
        let _ = fs::remove_dir_all(dest);
        console::warn("加速源克隆失败, 换下一个节点重试...");
    }
    let Some(used_prefix) = cloned_with else {
        bail!("克隆失败, 请检查网络或加速源 (gitx proxy test)");
    };
    if used_prefix.is_some() {
        let _ = Command::new("git")
            .args(["-C", dest, "remote", "set-url", "origin", &direct])
            .output();
        let push_url = git::github_push_url(&direct, dest);
        let _ = Command::new("git")
            .args(["-C", dest, "remote", "set-url", "--push", "origin", &push_url])
            .output();
    }
    console::done(&format!("完成! 已保存到: {}", fs::canonicalize(dest).unwrap_or_else(|_| PathBuf::from(dest)).display()));
    Ok(())
}

fn download_folder(info: &RepoInfo, dest: &str, prefix: Option<&str>, opts: &Options) -> Result<()> {
    let direct = github::repo_clone_url(&info.owner, &info.repo);
    let branch = pick_branch(info, prefix, &opts.branch);
    if branch.is_empty() {
        bail!("无法确定分支, 请用 --branch 指定");
    }
    let tmp = tmp_dir("gitx-sparse");
    let result = (|| -> Result<()> {
        console::step(&format!("正在下载文件夹 {} (部分克隆 + 稀疏检出, 分支 {})", info.path, branch));
        let mut cloned = false;
        for candidate in config::proxy_chain(prefix) {
            let _ = fs::remove_dir_all(&tmp);
            let _ = fs::create_dir_all(&tmp);
            let mut args = vec!["git".to_string()];
            args.extend(config::proxy_args(candidate.as_deref()));
            args.extend(["clone".into(), "--no-checkout".into(), "--sparse".into(), "--filter=blob:none".into()]);
            if opts.depth > 0 {
                args.extend(["--depth".into(), opts.depth.to_string()]);
            }
            let clone_url = config::wrap(&direct, candidate.as_deref());
            args.extend(["--branch".into(), branch.clone(), clone_url, tmp.to_string_lossy().into_owned()]);
            if Command::new(&args[0]).args(&args[1..]).status().map(|s| s.success()).unwrap_or(false) {
                cloned = true;
                break;
            }
            console::warn("加速源克隆失败, 换下一个节点重试...");
        }
        if !cloned {
            bail!("克隆失败, 请检查网络或加速源 (gitx proxy test)");
        }
        for step_args in [
            vec!["sparse-checkout".to_string(), "set".into(), "--no-cone".into(), info.path.clone()],
            vec!["checkout".into(), branch.clone()],
        ] {
            let mut full = vec!["-C".to_string(), tmp.to_string_lossy().into_owned()];
            full.extend(step_args);
            if Command::new("git").args(&full).output().map(|o| !o.status.success()).unwrap_or(true) {
                bail!("设置稀疏检出路径或检出文件失败: {}", info.path);
            }
        }
        let src = tmp.join(&info.path);
        if !src.exists() {
            bail!("路径不存在: {} (检查分支名与路径)", info.path);
        }
        if let Some(parent) = Path::new(dest).parent() {
            fs::create_dir_all(parent)?;
        }
        if src.is_dir() {
            copy_dir(&src, Path::new(dest))?;
        } else {
            fs::copy(&src, dest)?;
        }
        console::done(&format!("完成! 已保存到: {}", fs::canonicalize(dest).unwrap_or_else(|_| PathBuf::from(dest)).display()));
        Ok(())
    })();
    let _ = fs::remove_dir_all(&tmp);
    result
}

fn download_file(info: &RepoInfo, dest: &str, prefix: Option<&str>, resume: bool) -> Result<()> {
    let raw = github::raw_url(&info.owner, &info.repo, &info.branch, &info.path);
    console::step(&format!("正在下载文件 {}{}", info.path, if prefix.is_some() { " [加速]" } else { "" }));
    net::fetch_to(&raw, dest, prefix, 0, resume)?;
    let size = fs::metadata(dest).map(|m| m.len()).unwrap_or(0);
    console::done(&format!("{} {}", Path::new(dest).file_name().and_then(|s| s.to_str()).unwrap_or(dest), console::human_size(size)));
    Ok(())
}

fn download_archive(info: &RepoInfo, dest: &str, prefix: Option<&str>, opts: &Options) -> Result<()> {
    let mut refname = if !opts.branch.is_empty() { opts.branch.clone() } else { info.branch.clone() };
    if refname.is_empty() {
        refname = configured_branch();
    }
    if refname.is_empty() {
        refname = detect_branch(info, prefix);
    }
    if refname.is_empty() {
        bail!("无法确定分支, 请用 --branch 指定");
    }
    let url = github::api_url(&info.owner, &info.repo, &format!("/tarball/{refname}"));
    let name = format!("{}-{refname}.tar.gz", info.repo);
    console::step(&format!(
        "正在下载源码包 {}/{}@{refname} (tar.gz){}",
        info.owner,
        info.repo,
        if prefix.is_some() { " [加速]" } else { "" }
    ));
    if !opts.extract {
        let target = if dest.ends_with(".tar.gz") || dest.ends_with(".tgz") {
            dest.to_string()
        } else {
            Path::new(dest).join(&name).to_string_lossy().into_owned()
        };
        net::fetch_to(&url, &target, prefix, 0, opts.resume)?;
        console::done(&format!("完成! 已保存到: {}", fs::canonicalize(&target).unwrap_or_else(|_| PathBuf::from(&target)).display()));
        return Ok(());
    }
    let tmp = tmp_dir("gitx-archive");
    let archive = tmp.join(&name);
    let result = (|| -> Result<()> {
        net::fetch_to(&url, &archive.to_string_lossy(), prefix, 0, opts.resume)?;
        let target_dir = if dest == "." || dest.is_empty() { &info.repo } else { dest };
        unpack(&archive, target_dir)?;
        console::done(&format!("完成! 已解压到: {}", fs::canonicalize(target_dir).unwrap_or_else(|_| PathBuf::from(target_dir)).display()));
        Ok(())
    })();
    let _ = fs::remove_dir_all(&tmp);
    result
}

/// 解开 GitHub 源码包, 去掉最外层 <repo>-<sha>/ 目录.
pub fn unpack(archive: &Path, dest: &str) -> Result<()> {
    let file = fs::File::open(archive)?;
    let decoder = flate2::read::GzDecoder::new(file);
    let mut tar = tar::Archive::new(decoder);
    let mut entries: Vec<(PathBuf, bool)> = Vec::new();
    // 先读一遍目录项, 求共同顶层目录
    let mut raw_entries = Vec::new();
    for entry in tar.entries()? {
        let entry = entry?;
        let path = entry.path()?.to_path_buf();
        raw_entries.push((path, entry.header().entry_type().is_dir()));
    }
    if raw_entries.is_empty() {
        bail!("源码包是空的");
    }
    let tops: std::collections::HashSet<String> = raw_entries
        .iter()
        .filter_map(|(p, _)| p.components().next().map(|c| c.as_os_str().to_string_lossy().into_owned()))
        .collect();
    let strip = if tops.len() == 1 { tops.into_iter().next().unwrap() } else { String::new() };
    fs::create_dir_all(dest)?;
    let file = fs::File::open(archive)?;
    let decoder = flate2::read::GzDecoder::new(file);
    let mut tar = tar::Archive::new(decoder);
    for entry in tar.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.to_path_buf();
        let relative = if strip.is_empty() {
            path
        } else {
            match path.strip_prefix(&strip) {
                Ok(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
                _ => continue,
            }
        };
        if relative.as_os_str().is_empty()
            || relative.components().any(|c| matches!(c, std::path::Component::ParentDir | std::path::Component::RootDir | std::path::Component::Prefix(_)))
        {
            continue;
        }
        if entry.header().entry_type().is_symlink() {
            continue;
        }
        let target = Path::new(dest).join(relative);
        if entry.header().entry_type().is_dir() {
            fs::create_dir_all(&target)?;
        } else {
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            entry.unpack(&target)?;
        }
    }
    let _ = entries.drain(..);
    Ok(())
}