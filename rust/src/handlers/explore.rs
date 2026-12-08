//! 探索命令处理: search / stat / web / ignore 喵~

use crate::cli::*;
use crate::config;
use crate::console;
use crate::download as dl;
use crate::github;
use crate::hub;

fn download_search_result(full: &str, dest: Option<&str>, depth: Option<i64>, proxy: Option<&str>, no_proxy: bool) {
    let info = github::RepoInfo { mode: github::Mode::Repo, owner: full.split('/').next().unwrap_or("").into(), repo: full.split('/').nth(1).unwrap_or("").into(), ..Default::default() };
    let cfg = config::load();
    let prefix = config::active_proxy(proxy, no_proxy, false, &cfg).unwrap_or(None);
    let base = dest.map(str::to_string).unwrap_or_else(|| config::default_dest(&cfg));
    let target = if base.is_empty() { info.repo.clone() } else { std::path::Path::new(&base).join(&info.repo).to_string_lossy().into_owned() };
    let opts = dl::Options { depth: depth.unwrap_or(0), ..Default::default() };
    if let Err(err) = dl::run(&info, &target, prefix.as_deref(), &opts) {
        console::error(&format!("{err}"));
    }
}

pub fn search(a: SearchArgs) {
    if !hub::SEARCH_SORTS.contains(&a.sort.as_str()) {
        console::error(&format!("不支持的排序: {} (可选: stars, forks, updated)", a.sort));
    }
    let cfg = config::load();
    let limit = a.limit.unwrap_or_else(|| config::default_limit(&cfg, "search_limit", 10));
    let prefix = config::active_proxy(a.proxy.as_deref(), a.no_proxy, false, &cfg).unwrap_or(None);
    let interactive = a.keyword.is_none() || a.interactive;
    if !interactive {
        let items = hub::search(a.keyword.as_deref().unwrap_or(""), prefix.as_deref(), limit, &a.sort, &a.language);
        if a.download && !items.is_empty() {
            let index = if items.len() > 1 && console::is_terminal() {
                let labels: Vec<String> = items.iter().map(|repo| format!("{}  ★{}  {}", repo.get("full_name").and_then(|v| v.as_str()).unwrap_or(""), repo.get("stargazers_count").and_then(|v| v.as_i64()).unwrap_or(0), repo.get("description").and_then(|v| v.as_str()).unwrap_or(""))).collect();
                match console::select("要下载哪个?", &labels) { Some(i) => i, None => { console::warn("已取消下载"); return; } }
            } else { 0 };
            let full = items[index].get("full_name").and_then(|v| v.as_str()).unwrap_or("");
            download_search_result(full, a.dest.as_deref(), a.depth, a.proxy.as_deref(), a.no_proxy);
        }
        return;
    }
    if !console::is_terminal() {
        console::error("交互式搜索需要交互终端\n提示: 直接给关键词, 如 gitx search \"cli 工具\"");
    }
    let mut keyword = a.keyword.clone().unwrap_or_default();
    loop {
        let prompt = if a.language.is_empty() { "搜索关键词".to_string() } else { format!("搜索关键词 (当前: {})", a.language) };
        let Some(answer) = console::text(&prompt, &keyword) else {
            console::warn("已退出交互式搜索");
            return;
        };
        keyword = answer.trim().to_string();
        if keyword.is_empty() {
            console::warn("关键词不能为空");
            continue;
        }
        let (total, items) = hub::query(&keyword, prefix.as_deref(), limit, &a.sort, &a.language);
        hub::render_results(total, &items, &keyword);
        if items.is_empty() {
            continue;
        }
        loop {
            let labels: Vec<String> = items.iter().map(|repo| format!("{}  ★{}  {}", repo.get("full_name").and_then(|v| v.as_str()).unwrap_or(""), repo.get("stargazers_count").and_then(|v| v.as_i64()).unwrap_or(0), repo.get("description").and_then(|v| v.as_str()).unwrap_or(""))).collect();
            let Some(index) = console::select("挑一个仓库", &labels) else { return };
            let repo = &items[index];
            let full = repo.get("full_name").and_then(|v| v.as_str()).unwrap_or("");
            let actions = ["下载到本地 (走加速)", "看仓库概览", "打开仓库网页", "换个关键词再搜", "退出搜索"];
            let Some(action) = console::select(&format!("{full} 要做什么?"), &actions.iter().map(|s| s.to_string()).collect::<Vec<_>>()) else { return };
            match action {
                0 => download_search_result(full, a.dest.as_deref(), a.depth, a.proxy.as_deref(), a.no_proxy),
                1 => hub::stat(full, prefix.as_deref(), false),
                2 => {
                    let url = repo.get("html_url").and_then(|v| v.as_str()).map(str::to_string).unwrap_or_else(|| format!("https://github.com/{full}"));
                    console::print(&console::paint(&url, console::S::Key));
                    console::open_browser(&url);
                }
                3 => break,
                _ => return,
            }
        }
    }
}

pub fn stat(a: StatArgs) {
    let cfg = config::load();
    let prefix = config::active_proxy(a.proxy.as_deref(), a.no_proxy, false, &cfg).unwrap_or(None);
    hub::stat(a.target.as_deref().unwrap_or(""), prefix.as_deref(), a.json_out);
}

pub fn web(a: WebArgs) {
    hub::web(&a.path, a.what.as_deref().unwrap_or(""), !a.no_open);
}

pub fn ignore(a: IgnoreArgs) {
    let cfg = config::load();
    let prefix = config::active_proxy(a.proxy.as_deref(), a.no_proxy, false, &cfg).unwrap_or(None);
    if a.list_only {
        hub::list_templates(&a.names.join(" "), prefix.as_deref());
        return;
    }
    hub::ignore(&a.names, &a.output, a.force, prefix.as_deref());
}