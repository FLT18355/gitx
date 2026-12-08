//! Pull Request: 列表 / 详情 / 创建喵~

use crate::config;
use crate::console;
use crate::git;
use crate::github;
use crate::net;
use serde_json::Value;
use std::process::Command;

pub const STATES: &[&str] = &["open", "closed", "all"];

fn resolve(target: &str, path: &str) -> (String, String) {
    if !target.is_empty() {
        if !target.contains("://") && !target.contains("github.com") {
            return match github::parse_repo(target) {
                Ok(parsed) => parsed,
                Err(err) => console::error(&format!("{err}")),
            };
        }
        if let Some(parsed) = github::owner_repo(target) {
            return parsed;
        }
        console::error(&format!("无法识别仓库: {target} (形如 owner/repo)"));
    }
    let remote = config::load().remote;
    match github::owner_repo(&git::remote_url(&remote, path)) {
        Some(parsed) => parsed,
        None => console::error("当前仓库没有 GitHub origin\n提示: 用 gitx pr list owner/repo, 或在仓库目录里运行"),
    }
}

pub fn list_pulls(target: &str, state: &str, limit: i64, prefix: Option<&str>, path: &str) {
    if !STATES.contains(&state) {
        console::error(&format!("不支持的 state: {state} (可选: open, closed, all)"));
    }
    let (owner, repo) = resolve(target, path);
    let data = net::api(&github::api_url(&owner, &repo, &format!("/pulls?state={state}&per_page={}", limit.clamp(1, 100))), prefix);
    let items = data.as_array().cloned().unwrap_or_default();
    if items.is_empty() {
        console::info(&format!("{owner}/{repo} 没有 {state} 状态的 Pull Request"));
        return;
    }
    let mut table = console::Table::new(&["#", "标题", "作者", "来源 -> 目标", "更新", "状态"])
        .title(&format!("{owner}/{repo} 的 PR"));
    for pr in &items {
        let head = pr.get("head").and_then(|h| h.get("ref")).and_then(|v| v.as_str()).unwrap_or("");
        let base = pr.get("base").and_then(|b| b.get("ref")).and_then(|v| v.as_str()).unwrap_or("");
        let mark: String = if pr.get("draft").and_then(|v| v.as_bool()).unwrap_or(false) {
            "草稿".to_string()
        } else if pr.get("merged_at").map(|v| !v.is_null()).unwrap_or(false) {
            "已合并".to_string()
        } else {
            pr.get("state").and_then(|v| v.as_str()).unwrap_or(state).to_string()
        };
        table.row(vec![
            (pr.get("number").and_then(|v| v.as_i64()).unwrap_or(0).to_string(), console::S::Num),
            (pr.get("title").and_then(|v| v.as_str()).unwrap_or("").chars().take(60).collect(), console::S::Normal),
            (pr.get("user").and_then(|u| u.get("login")).and_then(|v| v.as_str()).unwrap_or("").into(), console::S::Normal),
            (format!("{head} -> {base}"), console::S::Dim),
            (pr.get("updated_at").and_then(|v| v.as_str()).unwrap_or("").chars().take(10).collect(), console::S::Normal),
            (mark, console::S::Warn),
        ]);
    }
    table.print();
    console::info("看详情: gitx pr view <编号>   |   其它状态: --state all / closed");
}

pub fn view(number: i64, target: &str, prefix: Option<&str>, browse: bool, path: &str) {
    let (owner, repo) = resolve(target, path);
    let pr = net::api(&github::api_url(&owner, &repo, &format!("/pulls/{number}")), prefix);
    if !pr.is_object() {
        console::error(&format!("没有找到 PR #{number}"));
    }
    let url = pr.get("html_url").and_then(|v| v.as_str()).unwrap_or("");
    let state: String = if pr.get("merged_at").map(|v| !v.is_null()).unwrap_or(false) {
        "已合并".into()
    } else {
        pr.get("state").and_then(|v| v.as_str()).unwrap_or("").into()
    };
    let title = pr.get("title").and_then(|v| v.as_str()).unwrap_or("");
    console::print(&format!("{} {}  {}", console::paint(&format!("#{number}"), console::S::Key), title, console::paint(&format!("({state})"), console::S::Dim)));
    let author = pr.get("user").and_then(|u| u.get("login")).and_then(|v| v.as_str()).unwrap_or("");
    let head = pr.get("head").and_then(|h| h.get("ref")).and_then(|v| v.as_str()).unwrap_or("");
    let base = pr.get("base").and_then(|b| b.get("ref")).and_then(|v| v.as_str()).unwrap_or("");
    console::print(&format!("作者: {author}    分支: {head} -> {base}"));
    if !url.is_empty() {
        console::print(&console::paint(url, console::S::Dim));
    }
    console::print("");
    let body = pr.get("body").and_then(|v| v.as_str()).unwrap_or("").trim();
    console::print(if body.is_empty() { "(没有正文)" } else { body });
    if browse && !url.is_empty() {
        console::open_browser(url);
    }
}

pub fn create(title: &str, body: &str, base: &str, head: &str, fill: bool, draft: bool, path: &str) {
    git::require_repo(path);
    let gh = crate::gh::require("创建 PR", "也可以直接 gitx web pulls 去网页创建");
    let mut args = vec!["pr".to_string(), "create".into()];
    if !title.is_empty() {
        args.extend(["--title".into(), title.into()]);
    }
    if !body.is_empty() {
        args.extend(["--body".into(), body.into()]);
    }
    if fill {
        args.push("--fill".into());
    }
    if !base.is_empty() {
        args.extend(["--base".into(), base.into()]);
    }
    if !head.is_empty() {
        args.extend(["--head".into(), head.into()]);
    }
    if draft {
        args.push("--draft".into());
    }
    console::step("创建 Pull Request...");
    let ok = Command::new(&gh).args(&args).current_dir(path).status().map(|s| s.success()).unwrap_or(false);
    if !ok {
        console::error("创建 PR 失败\n提示: 确认分支已推送 (gitx push), 或改用 gitx web pulls 在网页创建");
    }
}