//! 持久化配置与加速源 (对应 Python 的 config.py / accel.py).
//! 配置文件是 TOML, 带注释, 可手改喵~

use anyhow::{bail, Result};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

pub const PROVIDERS: &[(&str, &str)] = &[
    ("v6", "https://v6.gh-proxy.org"),
    ("v4", "https://v4.gh-proxy.org"),
    ("gh-proxy", "https://gh-proxy.com"),
];

pub const TARGETS: &[&str] = &[
    "https://github.com/",
    "https://raw.githubusercontent.com/",
    "https://api.github.com/",
];

#[derive(Clone, Debug)]
pub struct Config {
    pub proxy: String,
    pub release_proxy: String,
    pub branch: String,
    pub dest: String,
    pub workspace: String,
    pub resume: bool,
    pub message: String,
    pub sync_rebase: bool,
    pub token: String,
    pub cache: bool,
    pub cache_ttl: i64,
    pub daemon: bool,
    pub daemon_idle: i64,
    pub palette: String,
    pub remote: String,
    pub search_limit: i64,
    pub repos_limit: i64,
    pub color: String,
    pub assume_yes: bool,
    pub extra: BTreeMap<String, toml::Value>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            proxy: "v6".into(),
            release_proxy: String::new(),
            branch: String::new(),
            dest: String::new(),
            workspace: String::new(),
            resume: true,
            message: "日常同步更新".into(),
            sync_rebase: true,
            token: String::new(),
            cache: true,
            cache_ttl: 300,
            daemon: false,
            daemon_idle: 300,
            palette: "auto".into(),
            remote: "origin".into(),
            search_limit: 10,
            repos_limit: 30,
            color: "auto".into(),
            assume_yes: false,
            extra: BTreeMap::new(),
        }
    }
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

pub fn config_dir() -> PathBuf {
    match std::env::var_os("XDG_CONFIG_HOME") {
        Some(dir) => PathBuf::from(dir).join("gitx"),
        None => home().join(".config/gitx"),
    }
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.toml")
}

pub fn cache_dir() -> PathBuf {
    match std::env::var_os("XDG_CACHE_HOME") {
        Some(dir) => PathBuf::from(dir).join("gitx"),
        None => home().join(".cache/gitx"),
    }
}

pub fn expand_tilde(path: &str) -> String {
    if path == "~" {
        return home().to_string_lossy().into_owned();
    }
    if let Some(rest) = path.strip_prefix("~/") {
        return home().join(rest).to_string_lossy().into_owned();
    }
    path.to_string()
}

pub fn resolve(name: &str) -> Result<Option<String>> {
    if name.is_empty() || name == "off" {
        return Ok(None);
    }
    for (key, value) in PROVIDERS {
        if name == *key {
            return Ok(Some((*value).into()));
        }
    }
    if name.starts_with("http://") || name.starts_with("https://") {
        return Ok(Some(name.trim_end_matches('/').to_string()));
    }
    bail!(
        "未知加速源: {name} (可选: v6, v4, gh-proxy, off 或自定义 URL)"
    )
}

pub fn wrap(url: &str, prefix: Option<&str>) -> String {
    match prefix {
        Some(p) => {
            for target in TARGETS {
                if url.starts_with(target) {
                    return format!("{p}/{url}");
                }
            }
            url.to_string()
        }
        None => url.to_string(),
    }
}

fn parse_bool(word: &str) -> Option<bool> {
    match word.trim().to_lowercase().as_str() {
        "true" | "yes" | "on" | "1" | "y" | "是" | "对" => Some(true),
        "false" | "no" | "off" | "0" | "n" | "否" | "不" => Some(false),
        _ => None,
    }
}

fn value_str(value: &toml::Value) -> String {
    match value {
        toml::Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn value_bool(value: &toml::Value) -> bool {
    match value {
        toml::Value::Boolean(b) => *b,
        toml::Value::Integer(i) => *i != 0,
        toml::Value::String(s) => parse_bool(s).unwrap_or(false),
        _ => false,
    }
}

fn value_int(value: &toml::Value) -> i64 {
    match value {
        toml::Value::Integer(i) => *i,
        toml::Value::String(s) => s.trim().parse().unwrap_or(0),
        _ => 0,
    }
}

pub fn load() -> Config {
    let path = config_path();
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(_) => {
            // 旧版 config.json 自动迁移
            let legacy = config_dir().join("config.json");
            if let Ok(raw) = fs::read_to_string(&legacy) {
                if let Ok(value) = serde_json::from_str::<toml::Value>(&raw) {
                    let mut cfg = Config::default();
                    apply_toml(&mut cfg, &value);
                    let _ = save(&cfg);
                    let _ = fs::rename(&legacy, config_dir().join("config.json.bak"));
                    return cfg;
                }
            }
            return Config::default();
        }
    };
    let value: toml::Value = match toml::from_str(&text) {
        Ok(v) => v,
        Err(_) => return Config::default(),
    };
    let mut cfg = Config::default();
    apply_toml(&mut cfg, &value);
    cfg
}

fn apply_toml(cfg: &mut Config, value: &toml::Value) {
    let Some(table) = value.as_table() else { return };
    for (key, value) in table {
        match key.as_str() {
            "proxy" => cfg.proxy = value_str(value),
            "release_proxy" => cfg.release_proxy = value_str(value),
            "branch" => cfg.branch = value_str(value),
            "dest" => cfg.dest = value_str(value),
            "workspace" => cfg.workspace = value_str(value),
            "resume" => cfg.resume = value_bool(value),
            "message" => cfg.message = value_str(value),
            "sync_rebase" => cfg.sync_rebase = value_bool(value),
            "token" => cfg.token = value_str(value),
            "cache" => cfg.cache = value_bool(value),
            "cache_ttl" => cfg.cache_ttl = value_int(value),
            "daemon" => cfg.daemon = value_bool(value),
            "daemon_idle" => cfg.daemon_idle = value_int(value),
            "palette" => cfg.palette = value_str(value),
            "remote" => cfg.remote = value_str(value),
            "search_limit" => cfg.search_limit = value_int(value),
            "repos_limit" => cfg.repos_limit = value_int(value),
            "color" => cfg.color = value_str(value),
            "assume_yes" => cfg.assume_yes = value_bool(value),
            "depth" => {}
            other => {
                cfg.extra.insert(other.to_string(), value.clone());
            }
        }
    }
    if !cfg.proxy.is_empty() && resolve(&cfg.proxy).is_err() {
        cfg.proxy = "v6".into();
    }
    if !cfg.release_proxy.is_empty() && resolve(&cfg.release_proxy).is_err() {
        cfg.release_proxy = String::new();
    }
}

fn toml_line(key: &str, value: &toml::Value) -> String {
    match value {
        toml::Value::String(s) => format!(
            "{key} = {}",
            serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
        ),
        other => format!("{key} = {other}"),
    }
}

pub fn save(cfg: &Config) -> Result<()> {
    let path = config_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut text = String::from(
        "# gitx 配置 (TOML) —— 可直接用文本编辑器修改, 改完即生效; 注释不会丢。\n\
         # 查看: gitx config   |   编辑: gitx config edit   |   路径: gitx config path\n\n",
    );
    let groups: &[(&str, &[(&str, toml::Value, &str)])] = &[
        (
            "加速",
            &[
                ("proxy", toml::Value::String(cfg.proxy.clone()), "加速源: v6 / v4 / gh-proxy / off / 自定义 https://..."),
                ("release_proxy", toml::Value::String(cfg.release_proxy.clone()), "Release 专用加速源; 留空 = 跟随 proxy"),
            ],
        ),
        (
            "下载",
            &[
                ("branch", toml::Value::String(cfg.branch.clone()), "下载时未指定分支则用它; 留空 = 探测远端默认分支"),
                ("dest", toml::Value::String(cfg.dest.clone()), "默认下载目录 (支持 ~); 留空 = 当前目录"),
                ("resume", toml::Value::Boolean(cfg.resume), "断点续传: true 时中断的下载留下 .part"),
            ],
        ),
        (
            "工作区",
            &[("workspace", toml::Value::String(cfg.workspace.clone()), "工作区根目录; 留空 = ~/gitx-workspaces")],
        ),
        (
            "同步",
            &[
                ("message", toml::Value::String(cfg.message.clone()), "gitx push / sync 默认提交信息"),
                ("sync_rebase", toml::Value::Boolean(cfg.sync_rebase), "gitx sync 用变基(true)还是合并(false)"),
            ],
        ),
        (
            "API 与缓存",
            &[
                ("token", toml::Value::String(cfg.token.clone()), "GitHub API token, 把限额从 60 提到 5000 次/小时"),
                ("cache", toml::Value::Boolean(cfg.cache), "启用 ~/.cache/gitx 缓存"),
                ("cache_ttl", toml::Value::Integer(cfg.cache_ttl), "接口结果缓存秒数 (0 = 不缓存)"),
            ],
        ),
        (
            "性能",
            &[
                ("daemon", toml::Value::Boolean(cfg.daemon), "Rust 版无需守护进程, 保留兼容"),
                ("daemon_idle", toml::Value::Integer(cfg.daemon_idle), "守护进程空闲秒数 (兼容项)"),
            ],
        ),
        (
            "界面",
            &[
                ("color", toml::Value::String(cfg.color.clone()), "彩色输出: auto / never"),
                ("palette", toml::Value::String(cfg.palette.clone()), "配色: auto / terminal / mocha"),
                ("assume_yes", toml::Value::Boolean(cfg.assume_yes), "处处跳过确认, 相当于每条命令都带 -y"),
            ],
        ),
        (
            "默认值",
            &[
                ("remote", toml::Value::String(cfg.remote.clone()), "默认远程名"),
                ("search_limit", toml::Value::Integer(cfg.search_limit), "gitx search 默认条数"),
                ("repos_limit", toml::Value::Integer(cfg.repos_limit), "gitx repos 默认条数"),
            ],
        ),
    ];
    for (title, items) in groups {
        text.push_str(&format!("# ── {title} ──\n"));
        for (key, value, comment) in *items {
            let line = toml_line(key, value);
            let pad = 30usize.saturating_sub(line.chars().count()).max(1);
            text.push_str(&format!("{line}{}# {comment}\n", " ".repeat(pad)));
        }
        text.push('\n');
    }
    if !cfg.extra.is_empty() {
        text.push_str("# ── 内部记录 (一般不要手改) ──\n");
        for (key, value) in &cfg.extra {
            text.push_str(&toml_line(key, value));
            text.push('\n');
        }
        text.push('\n');
    }
    fs::write(path, text)?;
    Ok(())
}

pub fn ensure_file() {
    if !config_path().exists() {
        let _ = save(&Config::default());
    }
}

impl Config {
    pub fn set(&mut self, key: &str, raw: &str) -> Result<()> {
        let value = raw.trim();
        match key {
            "proxy" | "release_proxy" => {
                resolve(value)?;
                if key == "proxy" {
                    self.proxy = value.into();
                } else {
                    self.release_proxy = value.into();
                }
            }
            "branch" => self.branch = value.into(),
            "dest" => self.dest = value.into(),
            "workspace" => self.workspace = value.into(),
            "resume" => self.resume = parse_bool(value).ok_or_else(|| anyhow::anyhow!("不是布尔值: {raw}"))?,
            "message" => self.message = value.into(),
            "sync_rebase" => self.sync_rebase = parse_bool(value).ok_or_else(|| anyhow::anyhow!("不是布尔值: {raw}"))?,
            "token" => self.token = value.into(),
            "cache" => self.cache = parse_bool(value).ok_or_else(|| anyhow::anyhow!("不是布尔值: {raw}"))?,
            "cache_ttl" => self.cache_ttl = value.parse()?,
            "daemon" => self.daemon = parse_bool(value).ok_or_else(|| anyhow::anyhow!("不是布尔值: {raw}"))?,
            "daemon_idle" => self.daemon_idle = value.parse()?,
            "palette" => {
                if !["auto", "terminal", "mocha"].contains(&value) {
                    bail!("palette 只能是 auto / terminal / mocha");
                }
                self.palette = value.into();
            }
            "remote" => self.remote = value.into(),
            "search_limit" => self.search_limit = value.parse()?,
            "repos_limit" => self.repos_limit = value.parse()?,
            "color" => {
                if !["auto", "never"].contains(&value) {
                    bail!("color 只能是 auto / never");
                }
                self.color = value.into();
            }
            "assume_yes" => self.assume_yes = parse_bool(value).ok_or_else(|| anyhow::anyhow!("不是布尔值: {raw}"))?,
            _ => bail!(
                "未知配置键: {key} (可用: proxy/release_proxy/branch/dest/workspace/resume/message/sync_rebase/token/cache/cache_ttl/daemon/daemon_idle/palette/remote/search_limit/repos_limit/color/assume_yes)"
            ),
        }
        Ok(())
    }

    pub fn display(&self, key: &str) -> String {
        let value = match key {
            "proxy" => self.proxy.clone(),
            "release_proxy" => self.release_proxy.clone(),
            "branch" => self.branch.clone(),
            "dest" => self.dest.clone(),
            "workspace" => self.workspace.clone(),
            "resume" => self.resume.to_string(),
            "message" => self.message.clone(),
            "sync_rebase" => self.sync_rebase.to_string(),
            "token" => self.token.clone(),
            "cache" => self.cache.to_string(),
            "cache_ttl" => self.cache_ttl.to_string(),
            "daemon" => self.daemon.to_string(),
            "daemon_idle" => self.daemon_idle.to_string(),
            "palette" => self.palette.clone(),
            "remote" => self.remote.clone(),
            "search_limit" => self.search_limit.to_string(),
            "repos_limit" => self.repos_limit.to_string(),
            "color" => self.color.clone(),
            "assume_yes" => self.assume_yes.to_string(),
            _ => self.extra.get(key).map(|v| v.to_string()).unwrap_or_default(),
        };
        if key == "token" && !value.is_empty() {
            if value.len() > 4 {
                format!("********{}", &value[value.len() - 4..])
            } else {
                "*".repeat(value.len())
            }
        } else {
            value
        }
    }

    pub fn keys(&self) -> Vec<&'static str> {
        vec![
            "proxy", "release_proxy", "branch", "dest", "workspace", "resume", "message",
            "sync_rebase", "token", "cache", "cache_ttl", "daemon", "daemon_idle", "palette",
            "remote", "search_limit", "repos_limit", "color", "assume_yes",
        ]
    }
}

pub fn default_dest(cfg: &Config) -> String {
    let dest = cfg.dest.trim();
    if dest.is_empty() {
        String::new()
    } else {
        expand_tilde(dest)
    }
}

pub fn default_limit(cfg: &Config, key: &str, fallback: i64) -> i64 {
    let value = if key == "search_limit" { cfg.search_limit } else { cfg.repos_limit };
    if value > 0 { value } else { fallback }
}

pub fn active_proxy(flag: Option<&str>, no_proxy: bool, release: bool, cfg: &Config) -> Result<Option<String>> {
    if no_proxy {
        return Ok(None);
    }
    let name = if release {
        flag
            .map(str::to_string)
            .or_else(|| std::env::var("GITX_RELEASE_PROXY").ok().filter(|s| !s.is_empty()))
            .or_else(|| (!cfg.release_proxy.is_empty()).then(|| cfg.release_proxy.clone()))
            .or_else(|| std::env::var("GITX_PROXY").ok().filter(|s| !s.is_empty()))
            .unwrap_or_else(|| cfg.proxy.clone())
    } else {
        flag.map(str::to_string)
            .or_else(|| std::env::var("GITX_PROXY").ok().filter(|s| !s.is_empty()))
            .unwrap_or_else(|| cfg.proxy.clone())
    };
    resolve(&name)
}

/// git 的 insteadOf 加速参数 (只在本次命令生效).
pub fn proxy_args(prefix: Option<&str>) -> Vec<String> {
    let Some(prefix) = prefix else { return Vec::new() };
    let mut args = Vec::new();
    for target in TARGETS {
        args.push("-c".into());
        args.push(format!("url.{prefix}/{target}.insteadOf={target}"));
    }
    args
}

pub fn installed_prefix(path: &str) -> String {
    let mut args = vec!["git".to_string()];
    if !path.is_empty() {
        args.push("-C".into());
        args.push(path.into());
    }
    args.extend(["config".into(), "--get-regexp".into(), r"url\..*insteadOf".into()]);
    let output = std::process::Command::new(&args[0]).args(&args[1..]).output();
    let Ok(output) = output else { return String::new() };
    if !output.status.success() {
        return String::new();
    }
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        let key = line.split_whitespace().next().unwrap_or("");
        let mut inner = key.strip_prefix("url.").unwrap_or(key);
        if inner.to_lowercase().ends_with(".insteadof") {
            inner = &inner[..inner.len() - ".insteadof".len()];
        }
        inner = inner.trim_matches('"');
        for target in TARGETS {
            let suffix = format!("/{target}");
            if inner.to_lowercase().ends_with(&suffix.to_lowercase()) {
                return inner[..inner.len() - suffix.len()].to_string();
            }
        }
    }
    String::new()
}

pub fn install_rewrite(prefix: &str, scope: &str) -> Result<()> {
    for target in TARGETS {
        let key = format!("url.{prefix}/{target}.insteadOf");
        let status = std::process::Command::new("git")
            .args(["config", scope, &key, target])
            .status()?;
        if !status.success() {
            bail!("写入 git insteadOf 失败");
        }
    }
    Ok(())
}

pub fn uninstall_rewrite(prefix: &str, scope: &str) {
    for target in TARGETS {
        let key = format!("url.{prefix}/{target}.insteadOf");
        let _ = std::process::Command::new("git")
            .args(["config", scope, "--unset-all", &key])
            .output();
    }
}

/// 加速源重试链: 指定的源优先, 然后其它公共源; 只有显式直连 (None) 才走直连.
pub fn proxy_chain(active: Option<&str>) -> Vec<Option<String>> {
    let mut out: Vec<Option<String>> = Vec::new();
    if let Some(prefix) = active {
        out.push(Some(prefix.to_string()));
        for (_, provider) in PROVIDERS {
            if Some(*provider) != active {
                out.push(Some((*provider).to_string()));
            }
        }
    } else {
        out.push(None);
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|item| seen.insert(item.clone()));
    out
}

pub fn probe(prefix: Option<&str>) -> (f64, bool) {
    let url = wrap("https://github.com/octocat/Hello-World.git", prefix);
    let started = std::time::Instant::now();
    let output = std::process::Command::new("git")
        .args(["ls-remote", "--symref", &url, "HEAD"])
        .env("GIT_TERMINAL_PROMPT", "0")
        .output();
    let ok = output.map(|o| o.status.success()).unwrap_or(false);
    (started.elapsed().as_secs_f64() * 1000.0, ok)
}
