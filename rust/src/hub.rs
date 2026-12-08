//! 探索: 搜索仓库 / 打开网页 / .gitignore 模板 / 仓库概览喵~

use crate::config;
use crate::console;
use crate::git;
use crate::github;
use crate::net;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub const SEARCH_SORTS: &[&str] = &["stars", "forks", "updated"];

pub fn query(keyword: &str, prefix: Option<&str>, limit: i64, sort: &str, language: &str) -> (i64, Vec<Value>) {
    let mut text = keyword.trim().to_string();
    if text.is_empty() {
        console::error("请给搜索词: gitx search <关键词>\n提示: 不带关键词 = 交互式搜索");
    }
    if !language.is_empty() {
        text += &format!(" language:{language}");
    }
    let mut params = vec![format!("q={}", net::urlencode(&text)), format!("per_page={}", limit.clamp(1, 50))];
    if SEARCH_SORTS.contains(&sort) {
        params.push(format!("sort={sort}"));
    }
    console::step(&format!("搜索 GitHub 仓库: {keyword}{}", if prefix.is_some() { " [加速]" } else { "" }));
    let data = net::api(&format!("https://api.github.com/search/repositories?{}", params.join("&")), prefix);
    let total = data.get("total_count").and_then(|v| v.as_i64()).unwrap_or(0);
    let items = data.get("items").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    (total, items.into_iter().take(limit.max(1) as usize).collect())
}

pub fn render_results(total: i64, items: &[Value], keyword: &str) {
    if items.is_empty() {
        console::warn(&format!("没有匹配 {keyword:?} 的仓库"));
        return;
    }
    let mut table = console::Table::new(&["#", "仓库", "★ star", "语言", "最近更新", "简介"])
        .title(&format!("共 {total} 个结果, 显示前 {} 个", items.len()));
    for (i, repo) in items.iter().enumerate() {
        table.row(vec![
            ((i + 1).to_string(), console::S::Num),
            (repo.get("full_name").and_then(|v| v.as_str()).unwrap_or("").into(), console::S::Key),
            (repo.get("stargazers_count").and_then(|v| v.as_i64()).unwrap_or(0).to_string(), console::S::Normal),
            (repo.get("language").and_then(|v| v.as_str()).unwrap_or("-").into(), console::S::Normal),
            (repo.get("pushed_at").and_then(|v| v.as_str()).unwrap_or("").chars().take(10).collect(), console::S::Dim),
            (repo.get("description").and_then(|v| v.as_str()).unwrap_or("").chars().take(60).collect(), console::S::Normal),
        ]);
    }
    table.print();
}

pub fn search(keyword: &str, prefix: Option<&str>, limit: i64, sort: &str, language: &str) -> Vec<Value> {
    let (total, items) = query(keyword, prefix, limit, sort, language);
    render_results(total, &items, keyword);
    if !items.is_empty() {
        console::info("下载: gitx <仓库链接>   |   看发布: gitx release owner/repo --tags");
    }
    items
}

const WEB_PATHS: &[(&str, &str)] = &[
    ("issues", "/issues"),
    ("pulls", "/pulls"),
    ("releases", "/releases"),
    ("actions", "/actions"),
    ("wiki", "/wiki"),
    ("settings", "/settings"),
];

pub fn web(path: &str, what: &str, browse: bool) -> String {
    if !git::is_repo(path) {
        console::error(&format!("{path} 不是 git 仓库"));
    }
    let remote = config::load().remote;
    let Some((owner, repo)) = github::owner_repo(&git::remote_url(&remote, path)) else {
        console::error("origin 不是 GitHub 地址 (可先: gitx push to <仓库地址>)");
    };
    let base = format!("https://github.com/{owner}/{repo}");
    let url = if let Some((_, suffix)) = WEB_PATHS.iter().find(|(name, _)| *name == what) {
        format!("{base}{suffix}")
    } else if what == "branch" {
        let branch = git::current_branch(path);
        format!("{base}/tree/{}", if branch.is_empty() { "main".into() } else { branch })
    } else if what == "commit" {
        format!("{base}/commit/{}", git::resolve_sha("HEAD", path))
    } else {
        if !what.is_empty() {
            console::warn(&format!("未知页面: {what} (可选: issues / pulls / releases / actions / wiki / settings, branch, commit), 已打开首页"));
        }
        base
    };
    console::print(&console::paint(&url, console::S::Key));
    if browse {
        console::open_browser(&url);
    }
    url
}

fn templates(prefix: Option<&str>, refresh: bool) -> BTreeMap<String, String> {
    let cache = config::cache_dir().join("gitignore.json");
    if !refresh && cache.exists() {
        if let Ok(text) = fs::read_to_string(&cache) {
            if let Ok(blob) = serde_json::from_str::<Value>(&text) {
                let fetched = blob.get("fetched").and_then(|v| v.as_f64()).unwrap_or(0.0);
                if crate::cache::now() - fetched < 7.0 * 24.0 * 3600.0 {
                    if let Some(items) = blob.get("items").and_then(|v| v.as_object()) {
                        return items.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string()))).collect();
                    }
                }
            }
        }
    }
    let data = net::api("https://api.github.com/repos/github/gitignore/git/trees/main?recursive=1", prefix);
    let mut items = BTreeMap::new();
    if let Some(tree) = data.get("tree").and_then(|v| v.as_array()) {
        for entry in tree {
            let path = entry.get("path").and_then(|v| v.as_str()).unwrap_or("");
            if !path.ends_with(".gitignore") || entry.get("type").and_then(|v| v.as_str()) != Some("blob") {
                continue;
            }
            let stem = path.trim_end_matches(".gitignore");
            items.entry(stem.to_lowercase()).or_insert_with(|| path.to_string());
            if let Some(base) = stem.rsplit('/').next() {
                items.entry(base.to_lowercase()).or_insert_with(|| path.to_string());
            }
        }
    }
    if items.is_empty() {
        console::error("模板索引为空, 请检查网络 (gitx proxy test)");
    }
    let blob = json!({"fetched": crate::cache::now(), "items": items});
    if let Some(parent) = cache.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(cache, blob.to_string());
    items
}

pub fn list_templates(keyword: &str, prefix: Option<&str>) {
    let index = templates(prefix, false);
    let mut names: Vec<String> = index.values().map(|p| p.trim_end_matches(".gitignore").to_string()).collect();
    names.sort();
    names.dedup();
    if !keyword.is_empty() {
        names.retain(|name| name.to_lowercase().contains(&keyword.to_lowercase()));
    }
    if names.is_empty() {
        console::warn(&format!("没有匹配 {keyword:?} 的模板"));
        return;
    }
    console::title(&format!("github/gitignore 模板 {} 个 (gitx ignore <名字> 写入)", names.len()));
    for chunk in names.chunks(4) {
        println!("  {}", chunk.join("    "));
    }
    console::info("提示: 多个一起写, 如 gitx ignore python node macos");
}

pub fn ignore(names: &[String], dest: &str, force: bool, prefix: Option<&str>) {
    if names.is_empty() {
        console::error("用法: gitx ignore python node  |  查看可用模板: gitx ignore --list");
    }
    let index = templates(prefix, false);
    let mut resolved = Vec::new();
    let mut missing = Vec::new();
    for name in names {
        let key = name.trim().to_lowercase();
        let key = key.trim_end_matches(".gitignore");
        match index.get(key) {
            Some(path) => resolved.push((name.clone(), path.clone())),
            None => missing.push(name.clone()),
        }
    }
    if !missing.is_empty() {
        console::error(&format!("没有这些模板: {}\n提示: gitx ignore --list 查看全部可用模板", missing.join(", ")));
    }
    let mut body = String::new();
    for (_, path) in &resolved {
        let url = format!("https://raw.githubusercontent.com/github/gitignore/main/{path}");
        let text = match net::get_text(&url, prefix) {
            Ok(text) => text.trim_matches('\n').to_string(),
            Err(err) => console::error(&format!("获取模板失败: {err}")),
        };
        body.push_str(&format!("# --- {} (github/gitignore) ---\n{text}\n\n", path.trim_end_matches(".gitignore")));
    }
    let target = Path::new(dest).join(".gitignore");
    if force || !target.exists() {
        let _ = fs::write(&target, &body);
        console::done(&format!("已写入 {}: {}", fs::canonicalize(&target).unwrap_or(target.clone()).display(), resolved.iter().map(|(_, p)| p.trim_end_matches(".gitignore")).collect::<Vec<_>>().join(", ")));
    } else {
        let mut existing = fs::read_to_string(&target).unwrap_or_default();
        if !existing.is_empty() && !existing.ends_with('\n') {
            existing.push('\n');
        }
        existing.push_str(&body);
        let _ = fs::write(&target, existing);
        console::done(&format!("已追加到 {}: {}", fs::canonicalize(&target).unwrap_or(target.clone()).display(), resolved.iter().map(|(_, p)| p.trim_end_matches(".gitignore")).collect::<Vec<_>>().join(", ")));
    }
}

pub fn resolve_target(target: &str) -> (String, String) {
    let arg = target.trim();
    if arg.is_empty() {
        if !git::is_repo(".") {
            console::error("当前目录不是 git 仓库\n用法: gitx stat <owner/repo|链接>");
        }
        let remote = config::load().remote;
        if let Some(parsed) = github::owner_repo(&git::remote_url(&remote, ".")) {
            return parsed;
        }
        console::error("origin 不是 GitHub 地址 (可先: gitx push to <仓库地址>)");
    }
    if arg.starts_with("http://") || arg.starts_with("https://") || arg.starts_with("git@") || arg.starts_with("github.com/") {
        if let Some(parsed) = github::owner_repo(arg) {
            return parsed;
        }
        console::error(&format!("无法识别 GitHub 地址: {arg}"));
    }
    match github::parse_repo(arg) {
        Ok(parsed) => parsed,
        Err(err) => console::error(&format!("{err}\n用法: gitx stat <owner/repo|链接>")),
    }
}

fn license_name(data: &Value) -> String {
    let lic = data.get("license").cloned().unwrap_or(Value::Null);
    let name = lic.get("spdx_id").and_then(|v| v.as_str()).or_else(|| lic.get("name").and_then(|v| v.as_str())).unwrap_or("");
    if name.is_empty() || name == "NOASSERTION" { "无".into() } else { name.into() }
}

fn flags(data: &Value) -> String {
    let mut marks = vec![];
    marks.push(
        data.get("visibility")
            .and_then(|v| v.as_str())
            .map(str::to_string)
            .unwrap_or_else(|| if data.get("private").and_then(|v| v.as_bool()).unwrap_or(false) { "private".into() } else { "public".into() }),
    );
    if data.get("archived").and_then(|v| v.as_bool()).unwrap_or(false) {
        marks.push("已归档".into());
    }
    if data.get("disabled").and_then(|v| v.as_bool()).unwrap_or(false) {
        marks.push("已禁用".into());
    }
    if data.get("is_template").and_then(|v| v.as_bool()).unwrap_or(false) {
        marks.push("模板".into());
    }
    if data.get("fork").and_then(|v| v.as_bool()).unwrap_or(false) {
        let parent = data.get("parent").and_then(|p| p.get("full_name")).and_then(|v| v.as_str());
        marks.push(match parent { Some(p) => format!("复刻自 {p}"), None => "复刻".into() });
    }
    marks.join(" | ")
}

fn date(data: &Value, key: &str) -> String {
    data.get(key).and_then(|v| v.as_str()).unwrap_or("").chars().take(10).collect()
}

pub fn stat(target: &str, prefix: Option<&str>, json_out: bool) {
    let (owner, repo) = resolve_target(target);
    console::step(&format!("获取仓库信息: {owner}/{repo}{}", if prefix.is_some() { " [加速]" } else { "" }));
    let data = net::api(&github::api_url(&owner, &repo, ""), prefix);
    if data.is_null() {
        console::error(&format!("无法获取 {owner}/{repo} 的信息"));
    }
    let langs = net::api_try(&github::api_url(&owner, &repo, "/languages"), prefix).unwrap_or(Value::Null);
    let contributors = net::api_count(&github::api_url(&owner, &repo, "/contributors?anon=true"), prefix);
    let release = net::api_try(&github::api_url(&owner, &repo, "/releases/latest"), prefix);
    let latest = release.and_then(|rel| {
        let tag = rel.get("tag_name").and_then(|v| v.as_str())?;
        Some(json!({
            "tag": tag,
            "name": rel.get("name").and_then(|v| v.as_str()).unwrap_or(""),
            "published_at": date(&rel, "published_at"),
            "assets": rel.get("assets").and_then(|v| v.as_array()).map(|a| a.len()).unwrap_or(0),
        }))
    });
    if json_out {
        let payload = json!({
            "full_name": data.get("full_name").and_then(|v| v.as_str()).unwrap_or(&format!("{owner}/{repo}")),
            "html_url": data.get("html_url").and_then(|v| v.as_str()).unwrap_or(&github::github_url(&owner, &repo, "")),
            "description": data.get("description").and_then(|v| v.as_str()).unwrap_or(""),
            "homepage": data.get("homepage").and_then(|v| v.as_str()).unwrap_or(""),
            "stars": data.get("stargazers_count").and_then(|v| v.as_i64()).unwrap_or(0),
            "forks": data.get("forks_count").and_then(|v| v.as_i64()).unwrap_or(0),
            "watchers": data.get("subscribers_count").and_then(|v| v.as_i64()).unwrap_or(0),
            "open_issues": data.get("open_issues_count").and_then(|v| v.as_i64()).unwrap_or(0),
            "network_count": data.get("network_count").and_then(|v| v.as_i64()).unwrap_or(0),
            "language": data.get("language").and_then(|v| v.as_str()).unwrap_or(""),
            "languages": langs,
            "license": license_name(&data),
            "topics": data.get("topics").cloned().unwrap_or(json!([])),
            "default_branch": data.get("default_branch").and_then(|v| v.as_str()).unwrap_or(""),
            "created_at": date(&data, "created_at"),
            "updated_at": date(&data, "updated_at"),
            "pushed_at": date(&data, "pushed_at"),
            "size_kb": data.get("size").and_then(|v| v.as_i64()).unwrap_or(0),
            "archived": data.get("archived").and_then(|v| v.as_bool()).unwrap_or(false),
            "fork": data.get("fork").and_then(|v| v.as_bool()).unwrap_or(false),
            "visibility": flags(&data),
            "contributors": contributors,
            "latest_release": latest,
        });
        console::print(&serde_json::to_string_pretty(&payload).unwrap_or_default());
        return;
    }
    let full = data.get("full_name").and_then(|v| v.as_str()).map(str::to_string).unwrap_or_else(|| format!("{owner}/{repo}"));
    let url = data.get("html_url").and_then(|v| v.as_str()).map(str::to_string).unwrap_or_else(|| github::github_url(&owner, &repo, ""));
    console::print(&format!("{}  {}", console::paint(&full, console::S::Key), console::paint(&url, console::S::Dim)));
    if let Some(desc) = data.get("description").and_then(|v| v.as_str()) {
        if !desc.is_empty() {
            console::print(&console::paint(desc, console::S::Dim));
        }
    }
    let topics: Vec<&str> = data.get("topics").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|v| v.as_str()).collect()).unwrap_or_default();
    let mut table = console::Table::new(&["项目", "值"]).title("仓库");
    table.row(vec![("主页".into(), console::S::Normal), (data.get("homepage").and_then(|v| v.as_str()).unwrap_or("-").into(), console::S::Normal)]);
    table.row(vec![("标签".into(), console::S::Normal), (if topics.is_empty() { "无".into() } else { format!("{} 个: {}", topics.len(), topics.join(", ")) }, console::S::Normal)]);
    table.row(vec![("语言".into(), console::S::Normal), (data.get("language").and_then(|v| v.as_str()).unwrap_or("-").into(), console::S::Normal)]);
    table.row(vec![("许可证".into(), console::S::Normal), (license_name(&data), console::S::Normal)]);
    table.row(vec![("默认分支".into(), console::S::Normal), (data.get("default_branch").and_then(|v| v.as_str()).unwrap_or("-").into(), console::S::Normal)]);
    table.row(vec![("体积".into(), console::S::Normal), (console::human_size(data.get("size").and_then(|v| v.as_u64()).unwrap_or(0) * 1024), console::S::Normal)]);
    table.row(vec![("创建".into(), console::S::Normal), (date(&data, "created_at"), console::S::Normal)]);
    table.row(vec![("最近更新".into(), console::S::Normal), (date(&data, "updated_at"), console::S::Normal)]);
    table.row(vec![("最近推送".into(), console::S::Normal), (date(&data, "pushed_at"), console::S::Normal)]);
    table.row(vec![("状态".into(), console::S::Normal), (flags(&data), console::S::Normal)]);
    table.print();
    let mut stats = console::Table::new(&["数据", "值"]).title("统计");
    stats.row(vec![("★ Star".into(), console::S::Num), (int_str(&data, "stargazers_count"), console::S::Num)]);
    stats.row(vec![("Fork".into(), console::S::Normal), (int_str(&data, "forks_count"), console::S::Normal)]);
    stats.row(vec![("关注 (watcher)".into(), console::S::Normal), (int_str(&data, "subscribers_count"), console::S::Normal)]);
    stats.row(vec![("开放 issue/PR".into(), console::S::Normal), (int_str(&data, "open_issues_count"), console::S::Normal)]);
    stats.row(vec![("贡献者".into(), console::S::Normal), (if contributors >= 0 { contributors.to_string() } else { "-".into() }, console::S::Normal)]);
    stats.row(vec![("网络仓库数".into(), console::S::Normal), (int_str(&data, "network_count"), console::S::Normal)]);
    stats.row(vec![("最新发布".into(), console::S::Normal), (match &latest { Some(rel) => format!("{} ({}, 附件 {})", rel["tag"].as_str().unwrap_or(""), rel["published_at"].as_str().unwrap_or(""), rel["assets"].as_i64().unwrap_or(0)), None => "无".to_string() }, console::S::Normal)]);
    stats.print();
    if let Some(langs) = langs.as_object() {
        let total: i64 = langs.values().filter_map(|v| v.as_i64()).sum();
        if total > 0 {
            let mut sorted: Vec<(&String, &Value)> = langs.iter().collect();
            sorted.sort_by_key(|(_, v)| -v.as_i64().unwrap_or(0));
            let mut table = console::Table::new(&["语言", "占比", "代码量"]).title("语言构成");
            for (name, size) in sorted.into_iter().take(8) {
                let bytes = size.as_i64().unwrap_or(0);
                table.row(vec![
                    (name.clone(), console::S::Normal),
                    (format!("{:.1}%", bytes as f64 / total as f64 * 100.0), console::S::Normal),
                    (console::human_size(bytes as u64), console::S::Normal),
                ]);
            }
            table.print();
        }
    }
    console::info(&format!("下载: gitx {url}   |   看发布: gitx release {owner}/{repo} --tags   |   原始数据: gitx stat {owner}/{repo} --json"));
}

fn int_str(data: &Value, key: &str) -> String {
    data.get(key).and_then(|v| v.as_i64()).unwrap_or(0).to_string()
}