//! 自更新: 查最新 Release -> 下载二进制 -> 替换当前可执行文件喵~

use crate::config;
use crate::console;
use crate::release;
use std::fs;
use std::path::Path;
use std::process::Command;

const OWNER: &str = "FLT18355";
const REPO: &str = "gitx";

fn version_tuple(text: &str) -> Vec<u64> {
    let mut nums = Vec::new();
    let mut current = String::new();
    for ch in text.chars() {
        if ch.is_ascii_digit() {
            current.push(ch);
        } else if !current.is_empty() {
            nums.push(current.parse().unwrap_or(0));
            current.clear();
        }
    }
    if !current.is_empty() {
        nums.push(current.parse().unwrap_or(0));
    }
    if nums.is_empty() { vec![0] } else { nums }
}

fn newer(a: &[u64], b: &[u64]) -> bool {
    for i in 0..a.len().max(b.len()) {
        let x = *a.get(i).unwrap_or(&0);
        let y = *b.get(i).unwrap_or(&0);
        if x != y {
            return x > y;
        }
    }
    false
}

pub fn run(check_only: bool, force: bool, no_proxy: bool) {
    let cfg = config::load();
    let prefix = config::active_proxy(None, no_proxy, true, &cfg).unwrap_or(None);
    console::step(&format!("查询最新版本: {OWNER}/{REPO}{}", if prefix.is_some() { " [加速]" } else { "" }));
    let Some(rel) = release::fetch_release(OWNER, REPO, "", prefix.as_deref()) else {
        console::error("无法获取最新版本 (检查网络或加速源)");
    };
    let tag = rel.get("tag_name").and_then(|v| v.as_str()).unwrap_or("").trim_start_matches('v').to_string();
    if tag.is_empty() {
        console::error("无法确定最新版本 (最新发布没有 tag)");
    }
    let current = env!("CARGO_PKG_VERSION");
    let newest = version_tuple(&tag);
    let now = version_tuple(current);
    if check_only {
        if newer(&newest, &now) {
            console::info(&format!("有新版本可用: {current} -> {tag}   (运行 gitx upgrade 更新)"));
        } else {
            console::done(&format!("已是最新版本 {current}"));
        }
        return;
    }
    if !newer(&newest, &now) && !force {
        console::done(&format!("已是最新版本 {current} (要强制重装加 --force)"));
        return;
    }
    let assets = rel.get("assets").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let arch = std::env::consts::ARCH;
    let chosen = assets.iter().find(|asset| {
        let name = asset.get("name").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
        (name.contains("linux") || name.contains("unknown-linux")) && (name.contains(arch) || name.contains("aarch64") || name.contains("x86_64"))
    }).or_else(|| assets.first());
    let Some(asset) = chosen else {
        console::error("最新发布没有可下载的附件 (二进制 / 源码包)");
    };
    let url = asset.get("browser_download_url").and_then(|v| v.as_str()).unwrap_or("");
    let name = asset.get("name").and_then(|v| v.as_str()).unwrap_or("gitx");
    let size = asset.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
    if url.is_empty() {
        console::error("最新发布没有可下载的附件地址");
    }
    let tmp = std::env::temp_dir().join(format!("gitx-upgrade-{}-{name}", std::process::id()));
    console::step(&format!("下载 {name}{}", if size > 0 { format!(" ({})", console::human_size(size)) } else { String::new() }));
    if let Err(err) = crate::net::fetch_to(url, &tmp.to_string_lossy(), prefix.as_deref(), size, true) {
        console::error(&format!("下载失败: {err}"));
    }
    let exe = std::env::current_exe().unwrap_or_else(|_| Path::new("gitx").to_path_buf());
    if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        console::warn(&format!("下载的是源码包: {}; 请手动解压并把二进制放到 {}", tmp.display(), exe.display()));
        return;
    }
    if name.ends_with(".whl") || name.ends_with(".tar.zst") {
        console::warn(&format!("最新发布附件不是当前平台的二进制: {url}\n请到 Release 页面手动下载"));
        return;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = fs::metadata(&tmp) {
            let mut perms = meta.permissions();
            perms.set_mode(0o755);
            let _ = fs::set_permissions(&tmp, perms);
        }
    }
    let backup = exe.with_extension("old");
    let _ = fs::remove_file(&backup);
    if let Err(err) = fs::rename(&exe, &backup) {
        console::error(&format!("替换可执行文件失败 (先备份原文件): {err}"));
    }
    if let Err(err) = fs::rename(&tmp, &exe) {
        let _ = fs::rename(&backup, &exe);
        console::error(&format!("替换可执行文件失败: {err}"));
    }
    let _ = Command::new(&exe).arg("--version").output();
    console::done(&format!("已更新到 {tag} ({} -> {})", exe.display(), current));
}