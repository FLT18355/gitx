//! 加速管理: 拉取走加速, 推送直连喵~

use crate::config;
use crate::console;
use crate::git;
use std::process::Command;

fn checked_source(source: &str) -> String {
    match config::resolve(source) {
        Ok(_) => source.to_string(),
        Err(err) => console::error(&format!("{err}")),
    }
}

fn resolvable(name: &str) -> Option<String> {
    config::resolve(name).unwrap_or(None)
}

fn release_label(cfg: &config::Config) -> (String, Option<String>, bool) {
    let raw = cfg.release_proxy.clone();
    let env = std::env::var("GITX_RELEASE_PROXY").unwrap_or_default();
    let global = cfg.proxy.clone();
    let (chosen, independent) = if !raw.is_empty() {
        (raw.clone(), true)
    } else if !env.is_empty() {
        (format!("{env} (环境变量 GITX_RELEASE_PROXY)"), true)
    } else {
        (format!("跟随全局 ({global})"), false)
    };
    let target = if !raw.is_empty() { raw } else if !env.is_empty() { env } else { global };
    (chosen, config::resolve(&target).unwrap_or(None), independent)
}

pub fn status() {
    let cfg = config::load();
    let name = cfg.proxy.clone();
    let prefix = config::resolve(&name).unwrap_or(None);
    let installed = config::installed_prefix("");
    let (rel_name, rel_prefix, independent) = release_label(&cfg);
    let mut table = console::Table::new(&["项目", "值"]).title("加速状态");
    table.row(vec![
        ("加速源".into(), console::S::Normal),
        (if prefix.is_some() { format!("{name} ({})", prefix.clone().unwrap()) } else { format!("{name} (直连, 未加速)") }, console::S::Key),
    ]);
    table.row(vec![
        ("Release 加速源".into(), console::S::Normal),
        (format!(
            "{}{}",
            if rel_prefix.is_some() { format!("{rel_name} ({})", rel_prefix.unwrap()) } else { format!("{rel_name} (直连, 未加速)") },
            if independent { "" } else { "  —  未单独设置" }
        ), console::S::Normal),
    ]);
    table.row(vec![
        ("insteadOf".into(), console::S::Normal),
        (if installed.is_empty() { "未安装 (只影响 gitx 自身)".into() } else { format!("{installed} (普通 git 命令也走加速)") }, if installed.is_empty() { console::S::Dim } else { console::S::Ok }),
    ]);
    table.row(vec![("配置文件".into(), console::S::Normal), (config::config_path().display().to_string(), console::S::Dim)]);
    table.print();
    console::info("开启/切换: gitx proxy on | auto 测速 | off 直连 | install 让 git 也走加速");
    console::info("Release 单独设置: gitx proxy release on <源> | off 直连 | follow 跟随全局");
}

pub fn on(source: &str) {
    let source = checked_source(source);
    let mut cfg = config::load();
    cfg.proxy = source.clone();
    let _ = config::save(&cfg);
    console::done(&format!("已开启加速: {source}"));
}

pub fn off() {
    let mut cfg = config::load();
    cfg.proxy = "off".into();
    let _ = config::save(&cfg);
    console::done("已关闭加速 (直连)");
}

pub fn default_source() {
    let mut cfg = config::load();
    cfg.proxy = "v6".into();
    let _ = config::save(&cfg);
    console::done(&format!("已恢复默认加速源: v6 ({})", config::PROVIDERS[0].1));
}

pub fn set(source: &str) {
    let source = checked_source(source);
    let mut cfg = config::load();
    cfg.proxy = source.clone();
    let _ = config::save(&cfg);
    console::done(&format!("加速源已设为: {source}"));
}

pub fn auto() {
    let mut cfg = config::load();
    console::step("正在测速 (git 克隆端点, 越小越快)...");
    let mut probed = Vec::new();
    for (name, prefix) in config::PROVIDERS.iter().map(|(n, p)| (*n, Some(*p))).chain(std::iter::once(("off", None))) {
        let (ms, ok) = config::probe(prefix);
        probed.push((name, prefix, ms, ok));
    }
    let reachable: Vec<(&str, f64)> = probed.iter().filter(|(_, _, _, ok)| *ok).map(|(name, _, ms, _)| (*name, *ms)).collect();
    if reachable.is_empty() {
        console::error("所有加速源都不可达, 请检查网络 (gitx proxy test)");
    }
    let best = reachable.iter().min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal)).map(|(name, _)| *name).unwrap();
    let mut table = console::Table::new(&["加速源", "地址", "耗时", "结果"]).title("加速源测速");
    for (name, prefix, ms, ok) in &probed {
        table.row(vec![
            ((*name).into(), console::S::Normal),
            (prefix.unwrap_or("直连").into(), console::S::Dim),
            (if *ok { format!("{ms:.0} ms") } else { "-".into() }, console::S::Normal),
            (if *ok && *name == best { "最快".into() } else if !*ok { "不可达".into() } else { String::new() }, if *ok && *name == best { console::S::Ok } else { console::S::Dim }),
        ]);
    }
    table.print();
    cfg.proxy = best.into();
    let _ = config::save(&cfg);
    let label = config::PROVIDERS.iter().find(|(n, _)| *n == best).map(|(_, p)| format!(" ({p})")).unwrap_or_else(|| " 直连".into());
    console::done(&format!("已选择最快: {best}{label}"));
}

pub fn test() {
    let cfg = config::load();
    probe_source(&cfg.proxy, "连通性");
    let rel = if !cfg.release_proxy.is_empty() { cfg.release_proxy.clone() } else { std::env::var("GITX_RELEASE_PROXY").unwrap_or_default() };
    if !rel.is_empty() && rel != cfg.proxy {
        probe_source(&rel, "Release 连通性");
    }
}

fn probe_source(name: &str, title: &str) {
    let prefix = match config::resolve(name) {
        Ok(prefix) => prefix,
        Err(err) => console::error(&format!("{err}")),
    };
    let Some(prefix) = prefix else {
        console::info(&format!("加速源 {name}: 直连模式, 跳过测试"));
        return;
    };
    console::step(&format!("测试加速源: {name} ({prefix})"));
    let mut table = console::Table::new(&["端点", "结果"]).title(title);
    let output = Command::new("git")
        .args(["ls-remote", "--symref", &format!("{prefix}/https://github.com/octocat/Hello-World.git"), "HEAD"])
        .output();
    table.row(vec![("git 克隆".into(), console::S::Normal), (if output.map(|o| o.status.success()).unwrap_or(false) { "可达".into() } else { "失败".into() }, console::S::Normal)]);
    for (label, url) in [
        ("raw", format!("{prefix}/https://raw.githubusercontent.com/octocat/Hello-World/master/README")),
        ("api", format!("{prefix}/https://api.github.com/repos/octocat/Hello-World")),
    ] {
        let result = match ureq::get(&url).header("User-Agent", &crate::net::user_agent()).call() {
            Ok(resp) => format!("HTTP {}", resp.status().as_u16()),
            Err(err) => format!("失败 ({err})"),
        };
        table.row(vec![(label.into(), console::S::Normal), (result, console::S::Normal)]);
    }
    table.print();
}

pub fn http(address: &str, local: bool) {
    let scope = if local { "--local" } else { "--global" };
    for key in ["http.proxy", "https.proxy"] {
        if !address.is_empty() && !["off", "none", "取消"].contains(&address) {
            if !address.starts_with("http://") && !address.starts_with("https://") && !address.starts_with("socks5://") && !address.starts_with("socks5h://") {
                console::error(&format!("代理地址应以 http:// 或 socks5:// 开头: {address}"));
            }
            let _ = Command::new("git").args(["config", scope, key, address]).output();
        } else if !address.is_empty() {
            let _ = Command::new("git").args(["config", scope, "--unset-all", key]).output();
        } else {
            let (code, out) = git::capture(&git::g(&["git", "config", scope, "--get", key]));
            if code == 0 && !out.is_empty() {
                console::info(&format!("git {scope} {key} = {out}"));
            }
        }
    }
    if !address.is_empty() {
        if ["off", "none", "取消"].contains(&address) {
            console::done(&format!("已取消 git {scope} HTTP(S) 代理"));
        } else {
            console::done(&format!("已设置 git {scope} 代理: {address}"));
        }
    } else if !["http.proxy", "https.proxy"].iter().any(|key| !git::capture(&git::g(&["git", "config", scope, "--get", key])).1.is_empty()) {
        console::info(&format!("git {scope} 代理: 未设置"));
    }
    console::info("用法: gitx proxy http http://127.0.0.1:7890 | off | --local");
}

pub fn install(local: bool) {
    let cfg = config::load();
    let scope = if local { "--local" } else { "--global" };
    let prefix = config::resolve(&cfg.proxy).unwrap_or(None);
    let Some(prefix) = prefix else {
        console::error("当前是直连模式, 先: gitx proxy on");
    };
    if let Err(err) = config::install_rewrite(&prefix, scope) {
        console::error(&format!("{err}"));
    }
    let mut cfg = config::load();
    cfg.extra.insert("installed_prefix".into(), toml::Value::String(prefix.clone()));
    cfg.extra.insert("installed_scope".into(), toml::Value::String(scope.into()));
    let _ = config::save(&cfg);
    console::done(&format!("已写入 git {scope} insteadOf 规则: 普通 git 命令也走加速 {prefix}"));
}

pub fn uninstall(local: bool) {
    let cfg = config::load();
    let scope = if local {
        "--local".to_string()
    } else {
        cfg.extra.get("installed_scope").and_then(|v| v.as_str()).unwrap_or("--global").to_string()
    };
    let prefix = cfg.extra.get("installed_prefix").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let prefix = if prefix.is_empty() { config::resolve(&cfg.proxy).unwrap_or(None).unwrap_or_default() } else { prefix };
    if !prefix.is_empty() {
        config::uninstall_rewrite(&prefix, &scope);
    }
    let mut cfg = config::load();
    cfg.extra.remove("installed_prefix");
    cfg.extra.remove("installed_scope");
    let _ = config::save(&cfg);
    console::done("已移除 insteadOf 规则");
}

pub fn release_status() {
    let cfg = config::load();
    let (name, prefix, independent) = release_label(&cfg);
    let mut table = console::Table::new(&["项目", "值"]).title("Release 加速状态");
    table.row(vec![("Release 加速源".into(), console::S::Normal), (if prefix.is_some() { format!("{name} ({})", prefix.unwrap()) } else { format!("{name} (直连, 未加速)") }, console::S::Key)]);
    let global = config::resolve(&cfg.proxy).unwrap_or(None);
    table.row(vec![("全局加速源".into(), console::S::Normal), (if global.is_some() { format!("{} ({})", cfg.proxy, global.unwrap()) } else { format!("{} (直连, 未加速)", cfg.proxy) }, console::S::Normal)]);
    table.row(vec![("生效范围".into(), console::S::Normal), ("Release 附件与发布列表 (API)".into(), console::S::Normal)]);
    table.row(vec![("配置文件".into(), console::S::Normal), (config::config_path().display().to_string(), console::S::Dim)]);
    table.print();
    if independent {
        console::info("取消独立设置: gitx proxy release follow (改为跟随全局)");
    } else {
        console::info("单独设置: gitx proxy release on gh-proxy | off 直连 | follow 跟随全局");
    }
}

pub fn release_on(source: &str) {
    let source = checked_source(source);
    let mut cfg = config::load();
    cfg.release_proxy = source.clone();
    let _ = config::save(&cfg);
    console::done(&format!("Release 已独立加速: {source} ({})", config::resolve(&source).unwrap_or(None).unwrap_or_default()));
}

pub fn release_off() {
    let mut cfg = config::load();
    cfg.release_proxy = "off".into();
    let _ = config::save(&cfg);
    console::done("Release 已设为直连 (其它功能不受影响)");
}

pub fn release_follow() {
    let mut cfg = config::load();
    cfg.release_proxy.clear();
    let _ = config::save(&cfg);
    console::done("Release 已恢复为跟随全局加速源");
}

pub fn release_set(source: &str) {
    let source = checked_source(source);
    let mut cfg = config::load();
    cfg.release_proxy = source.clone();
    let _ = config::save(&cfg);
    console::done(&format!("Release 加速源已设为: {source}"));
}

pub fn status_text(cfg: &config::Config) -> String {
    let name = cfg.proxy.clone();
    match resolvable(&name) {
        Some(prefix) => format!("{name} ({prefix})"),
        None => format!("{name} (直连, 未加速)"),
    }
}