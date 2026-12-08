//! push / pull / sync 流程喵~

use crate::config;
use crate::console;
use crate::github;
use crate::git;

pub fn do_pull(path: &str, rebase: bool, no_proxy: bool) {
    git::require_repo(path);
    let cfg = config::load();
    let remote = cfg.remote.clone();
    if git::remote_url(&remote, path).is_empty() {
        console::error("没有远程仓库, 用: gitx push to <仓库地址> 先关联");
    }
    let prefix = config::active_proxy(None, no_proxy, false, &cfg).unwrap_or(None);
    let branch = git::current_branch(path);
    if !branch.is_empty() && !git::has_upstream(path) {
        if git::remote_branch_exists(&remote, &branch, path, prefix.as_deref()) {
            git::set_upstream(&remote, &branch, path);
            console::info(&format!("已关联上游: {remote}/{branch}"));
        } else {
            console::info(&format!("远端还没有分支 {branch}, 无需拉取 (直接 gitx push 即可)"));
            return;
        }
    }
    console::step(&format!("正在拉取...{}", if prefix.is_some() { " [加速]" } else { "" }));
    let (ok, out) = git::pull_capture(path, rebase, prefix.as_deref());
    if !ok {
        console::error(&format!("拉取失败 (可尝试 --no-proxy 直连)\n{out}"));
    }
    console::done("拉取完成!");
}

pub fn do_push(path: &str, message: &str, force: bool, no_proxy: bool, to_url: &str, branch_arg: &str) {
    if !git::is_repo(path) {
        console::error(&format!("{path} 不是 git 仓库 (先 gitx <github-url> 下载, 或 gitx init)"));
    }
    let mut branch = branch_arg.to_string();
    if branch.is_empty() {
        branch = git::current_branch(path);
    }
    if branch.is_empty() {
        console::error("无法确定当前分支 (仓库还没有提交, 请先: gitx push -m \"初始提交\")");
    }
    let cfg = config::load();
    let prefix = config::active_proxy(None, no_proxy, false, &cfg).unwrap_or(None);
    if !to_url.is_empty() {
        let info = match github::parse_url(to_url) {
            Ok(info) => info,
            Err(err) => console::error(&format!("{err}")),
        };
        let direct = github::repo_clone_url(&info.owner, &info.repo);
        let fetch = config::wrap(&direct, prefix.as_deref());
        let push_url = git::github_push_url(&direct, path);
        let changed = git::ensure_remote("origin", &fetch, Some(&push_url), path);
        console::info(&format!(
            "远程: {}/{}{}{}",
            info.owner,
            info.repo,
            if prefix.is_some() { " [拉取加速]" } else { "" },
            if changed { " (已更新)" } else { "" }
        ));
    } else if git::remote_url("origin", path).is_empty() {
        console::error("没有远程仓库, 用: gitx push to <仓库地址> 先关联");
    }
    for key in ["user.name", "user.email"] {
        let (code, out) = git::capture(&git::g(&["git", "-C", path, "config", key]));
        if code != 0 || out.is_empty() {
            console::error(&format!("git 缺少 {key}, 请先配置: git config --global {key} \"...\""));
        }
    }
    let message = if message.is_empty() { cfg.message.clone() } else { message.to_string() };
    let (_, status) = git::capture(&git::g(&["git", "-C", path, "status", "--porcelain"]));
    if status.trim().is_empty() {
        console::info("没有需要提交的变更");
    } else {
        let _ = std::process::Command::new("git").args(["-C", path, "add", "-A"]).status();
        let ok = std::process::Command::new("git")
            .args(["-C", path, "commit", "-m", &message])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            console::error("提交失败");
        }
        console::done(&format!("已提交: {message}"));
    }
    console::step("正在推送 (推送走直连, 不走加速)...");
    if !git::push(path, "origin", &branch, force) {
        git::fetch_remote_detail(path, "origin", prefix.as_deref(), false, false, false);
        let (behind, _) = git::behind_ahead(path);
        if behind > 0 {
            console::error(&format!(
                "推送失败: 远端有 {behind} 个新提交\n提示: 先 gitx pull --rebase (或 gitx sync) 再推送"
            ));
        }
        console::error("推送失败\n提示: 加速镜像不支持推送, 推送为直连; 检查网络或运行 gitx doctor");
    }
    console::done("推送成功!");
}

pub fn do_sync(path: &str, message: &str, force: bool, no_proxy: bool, rebase: bool) {
    console::step("同步: 先拉取, 再推送");
    do_pull(path, rebase, no_proxy);
    do_push(path, message, force, no_proxy, "", "");
}