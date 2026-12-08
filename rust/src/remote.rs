//! 远程仓库管理: 查看 / 添加 / 删除 / 重命名 / 改地址喵~

use crate::config;
use crate::console;
use crate::git;
use crate::github;

fn split(url: &str, push_url: &str, path: &str) -> (String, String) {
    let Some((owner, repo)) = github::owner_repo(url) else {
        return (url.to_string(), push_url.to_string());
    };
    let direct = github::repo_clone_url(&owner, &repo);
    let cfg = config::load();
    let prefix = config::active_proxy(None, false, false, &cfg).unwrap_or(None);
    let fetch = config::wrap(&direct, prefix.as_deref());
    let push = if push_url.is_empty() { git::github_push_url(&direct, path) } else { push_url.to_string() };
    (fetch, push)
}

pub fn list(path: &str) {
    git::require_repo(path);
    let names = git::remote_names(path);
    if names.is_empty() {
        console::info("没有配置远程仓库 (添加: gitx remote add origin <仓库地址>)");
        return;
    }
    let mut table = console::Table::new(&["远程", "拉取", "推送"]).title("远程仓库");
    for name in names {
        let fetch = git::remote_url(&name, path);
        let push = {
            let p = git::remote_push_url(&name, path);
            if p.is_empty() { fetch.clone() } else { p }
        };
        table.row(vec![
            (name, console::S::Key),
            (fetch.clone(), console::S::Normal),
            (format!("{push}{}", if push == fetch { "  (同上)" } else { "" }), console::S::Normal),
        ]);
    }
    table.print();
    console::info("添加: gitx remote add <名> <地址>   |   改址: gitx remote set-url <名> <地址>");
}

pub fn add(name: &str, url: &str, push_url: &str, path: &str) {
    git::require_repo(path);
    if git::remote_names(path).contains(&name.to_string()) {
        console::error(&format!("远程 {name} 已存在 (改地址用: gitx remote set-url {name} <地址>)"));
    }
    let (fetch, push) = split(url, push_url, path);
    git::ensure_remote(name, &fetch, Some(&push), path);
    console::done(&format!("已添加远程 {name}: 拉取 {fetch}{}", if push != fetch { format!("  推送 {push}") } else { String::new() }));
}

pub fn remove(name: &str, yes: bool, path: &str) {
    git::require_repo(path);
    if !git::remote_names(path).contains(&name.to_string()) {
        console::error(&format!("没有名为 {name} 的远程"));
    }
    if !yes && !console::ask(&format!("删除远程 {name}?"), false) {
        console::error("已取消");
    }
    let (code, _) = git::capture(&git::g(&["git", "-C", path, "remote", "remove", name]));
    if code != 0 {
        console::error(&format!("删除远程 {name} 失败"));
    }
    console::done(&format!("已删除远程 {name}"));
}

pub fn rename(old: &str, new: &str, path: &str) {
    git::require_repo(path);
    let names = git::remote_names(path);
    if !names.contains(&old.to_string()) {
        console::error(&format!("没有名为 {old} 的远程"));
    }
    if names.contains(&new.to_string()) {
        console::error(&format!("远程 {new} 已存在"));
    }
    let (code, _, err) = git::capture_stdout_stderr(&git::g(&["git", "-C", path, "remote", "rename", old, new]));
    if code != 0 {
        console::error(&format!("重命名失败: {err}"));
    }
    console::done(&format!("远程 {old} 已重命名为 {new}"));
}

pub fn set_url(name: &str, url: &str, push_only: bool, path: &str) {
    git::require_repo(path);
    let names = git::remote_names(path);
    if !names.contains(&name.to_string()) {
        console::error(&format!("没有名为 {name} 的远程 (现有: {})", names.join(", ")));
    }
    let (fetch, push) = split(url, "", path);
    let fetch = if push_only { git::remote_url(name, path) } else { fetch };
    if !git::set_remote_urls(name, &fetch, &push, path) {
        console::error(&format!("修改远程 {name} 地址失败"));
    }
    console::done(&format!("远程 {name}: 拉取 {fetch}{}", if push != fetch { format!("  推送 {push}") } else { String::new() }));
}

pub fn show(name: &str, path: &str) {
    git::require_repo(path);
    if !git::remote_names(path).contains(&name.to_string()) {
        console::error(&format!("没有名为 {name} 的远程"));
    }
    let fetch = git::remote_url(name, path);
    let push = {
        let p = git::remote_push_url(name, path);
        if p.is_empty() { fetch.clone() } else { p }
    };
    let mut table = console::Table::new(&["项目", "值"]).title(&format!("远程 {name}"));
    table.row(vec![("拉取".into(), console::S::Normal), (fetch.clone(), console::S::Normal)]);
    table.row(vec![("推送".into(), console::S::Normal), (push.clone(), console::S::Normal)]);
    table.row(vec![("形态".into(), console::S::Normal), (label(&fetch, &push), console::S::Normal)]);
    table.print();
}

fn label(fetch: &str, push: &str) -> String {
    if fetch.starts_with("git@") {
        "ssh".into()
    } else if !fetch.contains("github.com") {
        "非 GitHub 远端".into()
    } else if fetch.starts_with("https://github.com/") {
        "https 直连".into()
    } else {
        format!("加速{}", if push.starts_with("git@") { " (推送走 ssh)" } else { "" })
    }
}