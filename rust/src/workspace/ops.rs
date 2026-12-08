//! 工作区批量子命令: 列表 / 状态 / 同步 / 每个仓库执行 / 清理喵~

use super::{
    describe, get_space, load_registry, repo_brief, save_registry, space_name, RepoItem,
};
use crate::config;
use crate::console;
use crate::git;
use crate::repo;
use std::fs;
use std::path::Path;
use std::process::Command;

fn select(names: &[String], all: bool, space: &str) -> Vec<(String, RepoItem)> {
    let (chosen, item) = get_space(space, true);
    let repos = item.repos;
    if repos.is_empty() {
        console::error(&format!("工作区 {chosen} 还是空的, 先克隆一个: gitx ws owner/repo"));
    }
    if names.is_empty() {
        if all {
            return repos.into_iter().collect();
        }
        return repos.into_iter().collect();
    }
    let mut picked = Vec::new();
    for query in names {
        let q = query.trim().trim_end_matches('/');
        let mut hit = false;
        for (key, value) in &repos {
            let matches = q == key
                || q == describe(value)
                || q == Path::new(&value.path).file_name().and_then(|s| s.to_str()).unwrap_or("")
                || value.path.contains(q);
            if matches && !picked.iter().any(|(k, _): &(String, RepoItem)| k == key) {
                picked.push((key.clone(), value.clone()));
                hit = true;
            }
        }
        if !hit {
            console::error(&format!("清单里没有匹配 {query:?} 的仓库 (gitx ws list)"));
        }
    }
    picked
}

pub fn list_repos(space: &str) {
    let (chosen, current) = get_space(space, true);
    if current.repos.is_empty() {
        console::info(&format!("工作区 {chosen} 是空的 (根目录 {})", current.root));
        console::info("克隆: gitx ws owner/repo   |   登记已有目录: gitx ws add <目录>");
        return;
    }
    let mut table = console::Table::new(&["名称", "仓库", "分支", "改动", "领先/落后", "最近提交", "路径"])
        .title(&format!("工作区 {chosen} (共 {} 个)", current.repos.len()));
    let mut missing = 0;
    for (key, item) in &current.repos {
        if !Path::new(&item.path).is_dir() || !git::is_repo(&item.path) {
            missing += 1;
            table.row(vec![
                (key.clone(), console::S::Key),
                (describe(item), console::S::Normal),
                ("-".into(), console::S::Normal),
                ("缺失".into(), console::S::Err),
                ("-".into(), console::S::Normal),
                ("-".into(), console::S::Normal),
                (format!("{} (可 gitx ws prune)", item.path), console::S::Dim),
            ]);
            continue;
        }
        let (staged, modified, untracked, conflicts) = git::status_counts(&item.path);
        let mut changes = Vec::new();
        if staged > 0 { changes.push(format!("+{staged}")); }
        if modified > 0 { changes.push(format!("~{modified}")); }
        if untracked > 0 { changes.push(format!("?{untracked}")); }
        if conflicts > 0 { changes.push(format!("!{conflicts}")); }
        let (behind, ahead) = git::behind_ahead(&item.path);
        table.row(vec![
            (key.clone(), console::S::Key),
            (describe(item), console::S::Normal),
            (git::current_branch(&item.path), console::S::Normal),
            (if changes.is_empty() { "干净".into() } else { changes.join(" ") }, if changes.is_empty() { console::S::Ok } else { console::S::Warn }),
            (if behind >= 0 { format!("{ahead}/{behind}") } else { "-".into() }, console::S::Normal),
            (repo_brief(item), console::S::Dim),
            (item.path.clone(), console::S::Normal),
        ]);
    }
    table.print();
    console::info(&format!("根目录 {}  |  清单 {}  |  克隆: gitx ws owner/repo", current.root, super::registry_path().display()));
    if missing > 0 {
        console::warn(&format!("{missing} 个目录已不存在, 可: gitx ws prune"));
    }
}

pub fn status(names: &[String], _all: bool, space: &str) {
    let picked = select(names, true, space);
    for (key, item) in picked {
        console::print(&format!("{} {}", console::paint(&key, console::S::Key), console::paint(&describe(&item), console::S::Dim)));
        if !Path::new(&item.path).is_dir() || !git::is_repo(&item.path) {
            console::warn(&format!("目录不存在 / 不是仓库: {}", item.path));
            continue;
        }
        let (staged, modified, untracked, conflicts) = git::status_counts(&item.path);
        let (behind, ahead) = git::behind_ahead(&item.path);
        let upstream = git::upstream_of("HEAD", &item.path);
        console::print(&format!("  分支 {}  ->  {}   领先 {} / 落后 {}", git::current_branch(&item.path), if upstream.is_empty() { "(无上游)".into() } else { upstream }, if ahead >= 0 { ahead.to_string() } else { "-".into() }, if behind >= 0 { behind.to_string() } else { "-".into() }));
        console::print(&format!("  暂存 {staged}  已修改 {modified}  未跟踪 {untracked}  冲突 {conflicts}"));
        console::print(&format!("  {}", item.path));
    }
}

fn error_line(output: &str) -> String {
    output
        .lines()
        .map(str::trim)
        .find(|line| line.to_lowercase().contains("fatal") || line.to_lowercase().contains("error") || line.contains("致命") || line.contains("错误"))
        .map(|line| line.trim_start_matches("fatal: ").trim_start_matches("error: ").trim_start_matches("致命错误：").trim_start_matches("错误：").chars().take(120).collect())
        .unwrap_or_default()
}

fn changes_text(path: &str) -> String {
    let (staged, modified, untracked, conflicts) = git::status_counts(path);
    let mut bits = Vec::new();
    if staged > 0 { bits.push(format!("暂存 {staged}")); }
    if modified > 0 { bits.push(format!("修改 {modified}")); }
    if untracked > 0 { bits.push(format!("未跟踪 {untracked}")); }
    if conflicts > 0 { bits.push(format!("冲突 {conflicts}")); }
    if bits.is_empty() { "工作区干净".into() } else { bits.join(" / ") }
}

fn track_detail(path: &str) -> String {
    let (behind, ahead) = git::behind_ahead(path);
    if behind < 0 {
        return "无上游, 仅更新远端引用".into();
    }
    let mut bits = Vec::new();
    if behind > 0 { bits.push(format!("落后 {behind} 个提交")); }
    if ahead > 0 { bits.push(format!("领先 {ahead} 个提交")); }
    if bits.is_empty() { "已是最新".into() } else { bits.join(", ") }
}

fn canonicalize_remote(item: &RepoItem) {
    let cfg = config::load();
    let (code, url) = git::capture(&git::g(&["git", "-C", &item.path, "config", "--get", &format!("remote.{}.url", cfg.remote)]));
    if code != 0 || url.is_empty() || url.starts_with("https://github.com/") || !url.starts_with("https://") {
        return;
    }
    if let Some((owner, repo)) = crate::github::owner_repo(&url) {
        let direct = crate::github::repo_clone_url(&owner, &repo);
        if direct != url {
            let _ = Command::new("git").args(["-C", &item.path, "remote", "set-url", &cfg.remote, &direct]).output();
        }
    }
}

fn fetch_or_pull(item: &RepoItem, prefix: Option<&str>, pull: bool) -> (String, String, String) {
    if !Path::new(&item.path).is_dir() {
        return ("-".into(), "缺失".into(), format!("目录不存在: {} (可 gitx ws prune)", item.path));
    }
    if !git::is_repo(&item.path) {
        return ("-".into(), "缺失".into(), format!("不是 git 仓库: {}", item.path));
    }
    let cfg = config::load();
    let remote = cfg.remote.clone();
    if git::remote_url(&remote, &item.path).is_empty() {
        return ("-".into(), "无远程".into(), format!("没有 {remote} 远程 (gitx push to <仓库地址>)"));
    }
    canonicalize_remote(item);
    let branch = git::current_branch(&item.path);
    let (ok, output) = git::fetch_remote_detail(&item.path, &remote, prefix, false, false, false);
    if !ok {
        return (branch, "失败".into(), format!("fetch 失败: {}{}", if error_line(&output).is_empty() { "未知错误".into() } else { error_line(&output) }, if prefix.is_some() { " (可 --no-proxy 直连)" } else { "" }));
    }
    if !pull {
        return (branch, "已更新".into(), track_detail(&item.path));
    }
    if !git::has_upstream(&item.path) {
        return (branch, "仅 fetch".into(), "分支没有上游, 跳过合并".into());
    }
    let (staged, modified, untracked, _) = git::status_counts(&item.path);
    if staged + modified + untracked > 0 {
        return (branch, "仅 fetch".into(), format!("工作区有改动 ({}), 跳过合并", changes_text(&item.path)));
    }
    let (behind, ahead) = git::behind_ahead(&item.path);
    let rebase = cfg.sync_rebase;
    let (ok, output) = git::pull_capture(&item.path, rebase, prefix);
    if !ok {
        if git::status_counts(&item.path).3 > 0 {
            return (branch, "失败".into(), "拉取失败: 变基停在冲突, 解决后 git rebase --continue (或 gitx rebase --abort)".into());
        }
        return (branch, "失败".into(), format!("拉取失败: {}{}", error_line(&output), if prefix.is_some() { "" } else { "" }));
    }
    if behind > 0 {
        return (branch, "已同步".into(), format!("拉取 {behind} 个提交{}", if rebase { " (变基)" } else { "" }));
    }
    if ahead > 0 {
        return (branch, "已同步".into(), format!("已是最新 (本地领先 {ahead} 个提交)"));
    }
    (branch, "已同步".into(), "已是最新".into())
}

pub fn sync(names: &[String], pull: bool, _all: bool, proxy: Option<&str>, no_proxy: bool, _jobs: i64, space: &str, fetch_only: bool) {
    let picked = select(names, true, space);
    let cfg = config::load();
    let prefix = config::active_proxy(proxy, no_proxy, false, &cfg).unwrap_or(None);
    let do_pull = pull && !fetch_only;
    let total = picked.len();
    console::step(&format!("{} {total} 个仓库{}", if do_pull { "同步" } else { "更新" }, if prefix.is_some() { " [加速]" } else { "" }));
    let started = std::time::Instant::now();
    let mut table = console::Table::new(&["名称", "分支", "结果", "说明"]);
    let mut counts: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut bad = 0;
    for (index, (key, item)) in picked.iter().enumerate() {
        console::step(&format!("{} {key} ({}/{total})", if do_pull { "同步" } else { "更新" }, index + 1));
        let (branch, state, detail) = fetch_or_pull(item, prefix.as_deref(), do_pull);
        *counts.entry(state.clone()).or_default() += 1;
        if !["已同步", "已更新", "仅 fetch"].contains(&state.as_str()) {
            bad += 1;
        }
        let style = match state.as_str() {
            "已同步" | "已更新" => console::S::Ok,
            "仅 fetch" | "无远程" => console::S::Warn,
            _ => console::S::Err,
        };
        table.row(vec![
            (key.clone(), console::S::Key),
            (branch, console::S::Normal),
            (state, style),
            (detail, console::S::Dim),
        ]);
    }
    table.print();
    let tally = counts.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(" · ");
    console::info(&format!("{total} 个仓库: {tally}  |  用时 {:.1}s", started.elapsed().as_secs_f64()));
    if bad > 0 {
        console::warn(&format!("{bad} 个仓库未能{}", if do_pull { "同步" } else { "更新" }));
    } else {
        console::done("全部完成");
    }
}

pub fn info(name: &str, space: &str) {
    let picked = select(&[name.to_string()], false, space);
    if let Some((_, item)) = picked.first() {
        repo::info(&item.path);
    }
}

pub fn resolve_path(name: &str, space: &str) -> String {
    let picked = select(&[name.to_string()], false, space);
    picked.first().map(|(_, item)| item.path.clone()).unwrap_or_default()
}

pub fn find(keyword: &str, space: &str) {
    let repos = get_space(space, true).1.repos;
    let q = keyword.to_lowercase();
    let mut table = console::Table::new(&["名称", "仓库", "路径"]).title(&format!("匹配 {keyword:?}"));
    let mut hits = 0;
    for (key, item) in &repos {
        if key.to_lowercase().contains(&q) || describe(item).to_lowercase().contains(&q) || item.path.to_lowercase().contains(&q) {
            table.row(vec![
                (key.clone(), console::S::Key),
                (describe(item), console::S::Normal),
                (item.path.clone(), console::S::Normal),
            ]);
            hits += 1;
        }
    }
    if hits == 0 {
        console::warn(&format!("没有匹配 {keyword:?} 的仓库"));
        return;
    }
    table.print();
}

pub fn each(command: &[String], names: &[String], _all: bool, space: &str) {
    if command.is_empty() {
        console::error("用法: gitx ws each <命令...>  例: gitx ws each git status -s");
    }
    let picked = select(names, true, space);
    let mut failed = Vec::new();
    for (key, item) in &picked {
        console::print(&format!("{} {}", console::paint(&format!("==> {key}"), console::S::Key), console::paint(&item.path, console::S::Dim)));
        if !Path::new(&item.path).is_dir() {
            console::warn("目录不存在, 跳过");
            failed.push(key.clone());
            continue;
        }
        if !Command::new(&command[0]).args(&command[1..]).current_dir(&item.path).status().map(|s| s.success()).unwrap_or(false) {
            failed.push(key.clone());
        }
    }
    if !failed.is_empty() {
        console::error(&format!("执行失败的仓库: {}", failed.join(", ")));
    }
    console::done(&format!("已在 {} 个仓库执行完成", picked.len() - failed.len()));
}

pub fn remove(names: &[String], delete: bool, yes: bool, space: &str) {
    let chosen = space_name(space);
    let picked = select(names, false, &chosen);
    let mut data = load_registry();
    let Some(repos) = data.spaces.get_mut(&chosen).map(|s| &mut s.repos) else {
        console::error(&format!("没有工作区 {chosen:?}"));
    };
    for (key, item) in picked {
        if delete && Path::new(&item.path).is_dir() {
            console::warn(&format!("将删除目录: {}", item.path));
            if !yes && !console::ask(&format!("确认删除 {key} 的整个目录?"), false) {
                console::info(&format!("跳过 {key}"));
                continue;
            }
            let _ = fs::remove_dir_all(&item.path);
        }
        repos.remove(&key);
        console::done(&format!("已从清单移除 {key}{}", if delete { " (目录已删除)" } else { "" }));
    }
    let _ = save_registry(&data);
}

pub fn prune(space: &str) {
    let chosen = space_name(space);
    let mut data = load_registry();
    let Some(repos) = data.spaces.get_mut(&chosen).map(|s| &mut s.repos) else {
        console::error(&format!("没有工作区 {chosen:?}"));
    };
    let gone: Vec<String> = repos.iter().filter(|(_, item)| !Path::new(&item.path).is_dir()).map(|(k, _)| k.clone()).collect();
    if gone.is_empty() {
        console::info("清单干净, 没有失效项");
        return;
    }
    for key in &gone {
        console::print(&console::paint(&format!("  移除 {key}"), console::S::Dim));
        repos.remove(key);
    }
    let _ = save_registry(&data);
    console::done(&format!("工作区 {chosen}: 已清理 {} 个失效项", gone.len()));
}

pub fn list_spaces() {
    let data = load_registry();
    let mut table = console::Table::new(&["工作区", "仓库", "根目录"]);
    for (name, item) in &data.spaces {
        let label = if *name == data.default { format!("{name}  (默认)") } else { name.clone() };
        table.row(vec![
            (label, console::S::Key),
            (item.repos.len().to_string(), console::S::Normal),
            (item.root.clone(), console::S::Normal),
        ]);
    }
    table.print();
    console::info("切换/新建默认工作区: gitx ws use <名字> [--root 目录]   |   删除: gitx ws drop <名字>");
}

