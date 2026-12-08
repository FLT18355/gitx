//! gh CLI 共用层: 定位 / 登录态 / 调用 / 限额表格喵~

use crate::config;
use crate::console;
use crate::github;
use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;
use std::sync::LazyLock;

pub fn which(program: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(program);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn find(feature: &str) -> String {
    match which("gh") {
        Some(path) => path.to_string_lossy().into_owned(),
        None => console::error(&format!(
            "{feature}需要已安装的 gh CLI (https://cli.github.com)\n提示: 装好 gh 并 gitx auth login 之后重试"
        )),
    }
}

static LOGGED_IN: LazyLock<bool> = LazyLock::new(|| {
    Command::new("gh")
        .args(["auth", "token"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
});

pub fn logged_in() -> bool {
    *LOGGED_IN
}

pub fn require(feature: &str, hint: &str) -> String {
    let path = match which("gh") {
        Some(path) => path.to_string_lossy().into_owned(),
        None => {
            let tail = if hint.is_empty() { String::new() } else { format!("; {hint}") };
            console::error(&format!(
                "{feature}需要已安装的 gh CLI (https://cli.github.com)\n提示: 安装并 gh auth login 之后重试{tail}"
            ))
        }
    };
    if !logged_in() {
        console::error(&format!(
            "gh 未登录, 无法{feature}\n提示: 先执行 gitx auth login (写操作需要仓库写权限)"
        ));
    }
    path
}

pub fn run(gh: &str, args: &[String], action: &str) {
    if !Command::new(gh).args(args).status().map(|s| s.success()).unwrap_or(false) {
        console::error(&format!("{action}失败 (gh 已打印原因)"));
    }
}

pub fn capture(gh: &str, args: &[String]) -> (i32, String, String) {
    match Command::new(gh).args(args).output() {
        Ok(output) => (
            output.status.code().unwrap_or(1),
            String::from_utf8_lossy(&output.stdout).to_string(),
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ),
        Err(_) => (127, String::new(), "未找到 gh".into()),
    }
}

pub fn json_out(gh: &str, args: &[String], action: &str) -> Value {
    let (code, out, err) = capture(gh, args);
    if code != 0 {
        let msg = if err.is_empty() { format!("{action}失败") } else { format!("{action}失败\n{err}") };
        console::error(&msg);
    }
    match serde_json::from_str(&out) {
        Ok(value) => value,
        Err(_) => console::error(&format!("{action}失败: gh 的输出不是有效 JSON")),
    }
}

pub fn repo_args(target: &str) -> Vec<String> {
    if target.is_empty() {
        return Vec::new();
    }
    let parsed = if target.contains("://") || target.contains("github.com") {
        github::owner_repo(target)
    } else {
        github::parse_repo(target).ok()
    };
    match parsed {
        Some((owner, repo)) => vec!["--repo".into(), format!("{owner}/{repo}")],
        None => console::error(&format!("无法识别仓库: {target} (形如 owner/repo)")),
    }
}

const RATE_NAMES: &[(&str, &str)] = &[
    ("core", "核心 REST"),
    ("search", "搜索"),
    ("graphql", "GraphQL"),
    ("integration_manifest", "集成清单"),
    ("source_import", "源码导入"),
    ("code_search", "代码搜索"),
    ("code_scanning_autofix", "代码扫描修复"),
    ("code_scanning_upload", "代码扫描上传"),
    ("actions_runner_registration", "Actions Runner 注册"),
    ("scim", "SCIM"),
    ("dependency_snapshots", "依赖快照"),
    ("dependency_sbom", "依赖 SBOM"),
    ("audit_log", "审计日志"),
    ("audit_log_streaming", "审计日志流"),
];

fn rate_name(key: &str) -> &str {
    RATE_NAMES.iter().find(|(k, _)| *k == key).map(|(_, name)| *name).unwrap_or(key)
}

fn reset_text(timestamp: i64, now: f64) -> String {
    if timestamp <= 0 {
        return "-".into();
    }
    let when = crate::cache::time_text(timestamp as f64);
    let left = ((timestamp as f64 - now) / 60.0) as i64;
    if timestamp as f64 <= now {
        return format!("{when} (已重置)");
    }
    if left <= 0 {
        return format!("{when} (即将重置)");
    }
    if left < 60 {
        return format!("{when} ({left} 分钟后)");
    }
    format!("{when} ({} 小时 {} 分后)", left / 60, left % 60)
}

fn render_rate_limit(data: &Value) -> bool {
    let Some(resources) = data.get("resources").and_then(|v| v.as_object()) else { return false };
    if resources.is_empty() {
        return false;
    }
    let mut keys: Vec<&String> = ["core", "search", "graphql"].iter().filter_map(|k| resources.get_key_value(*k).map(|(k, _)| k)).collect();
    let mut rest: Vec<&String> = resources.keys().filter(|k| !keys.contains(k)).collect();
    rest.sort();
    keys.extend(rest);
    let mut table = console::Table::new(&["资源", "限额", "已用", "剩余", "重置时间"]).title("GitHub API 限额");
    let now = crate::cache::now();
    for key in keys {
        let Some(info) = resources.get(key) else { continue };
        let limit = info.get("limit").and_then(|v| v.as_i64()).unwrap_or(0);
        let used = info.get("used").and_then(|v| v.as_i64()).unwrap_or(0);
        let remaining = info.get("remaining").and_then(|v| v.as_i64()).unwrap_or(0);
        let reset = info.get("reset").and_then(|v| v.as_i64()).unwrap_or(0);
        let (limit_text, used_text, remain_text) = if limit < 0 {
            ("不限".to_string(), "-".to_string(), "-".to_string())
        } else {
            let pct = if limit > 0 { format!(" ({}%)", remaining * 100 / limit) } else { String::new() };
            (limit.to_string(), used.to_string(), format!("{remaining}{pct}"))
        };
        table.row(vec![
            (rate_name(key).into(), console::S::Normal),
            (limit_text, console::S::Normal),
            (used_text, console::S::Normal),
            (remain_text, console::S::Num),
            (reset_text(reset, now), console::S::Dim),
        ]);
    }
    table.print();
    if let Some(core) = resources.get("core") {
        let limit = core.get("limit").and_then(|v| v.as_i64()).unwrap_or(0);
        if limit > 0 && limit <= 60 {
            console::info("当前是低限额 (60 次/小时): 运行 gitx auth token --save 可提升到 5000 次/小时");
        }
    }
    console::hint("原始 JSON: gitx api rate_limit --raw   |   单看某一块: gitx api rate_limit --jq .resources.core");
    true
}

pub fn api(raw_args: &[String]) {
    let gh = require("调用 GitHub API", "");
    let raw = raw_args.iter().any(|a| a == "--raw");
    let mut args: Vec<String> = raw_args.iter().filter(|a| *a != "--raw").cloned().collect();
    if args.is_empty() {
        args.push("rate_limit".into());
    }
    if !raw && (args == ["rate_limit"] || args == ["/rate_limit"]) {
        let (code, out, err) = capture(&gh, &["api".into(), "rate_limit".into()]);
        if code != 0 {
            let msg = if err.is_empty() { "读取 API 限额失败".to_string() } else { format!("读取 API 限额失败\n{err}") };
            console::error(&msg);
        }
        if let Ok(data) = serde_json::from_str::<Value>(&out) {
            if render_rate_limit(&data) {
                return;
            }
        }
        console::warn("限额数据格式不认识, 改为打印原始输出");
        console::print(&out);
        return;
    }
    let mut full = vec!["api".to_string()];
    full.extend(args);
    run(&gh, &full, "调用 GitHub API");
}

pub fn default_repo() -> Option<String> {
    let cfg = config::load();
    let url = crate::git::remote_url(&cfg.remote, ".");
    github::owner_repo(&url).map(|(o, r)| format!("{o}/{r}"))
}