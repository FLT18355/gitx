//! 账号: 登录 / 退出 / 切换 / 权限 / 令牌 (交给 gh) 喵~

use crate::config;
use crate::console;
use crate::gh;
use serde_json::Value;

fn accounts(gh: &str, hostname: &str) -> Vec<Value> {
    let mut args = vec!["auth".to_string(), "status".into(), "--json".into(), "hosts".into()];
    if !hostname.is_empty() {
        args.extend(["--hostname".into(), hostname.into()]);
    }
    let (code, out, _) = gh::capture(gh, &args);
    if code != 0 {
        return Vec::new();
    }
    let Ok(data) = serde_json::from_str::<Value>(&out) else { return Vec::new() };
    let Some(hosts) = data.get("hosts").and_then(|v| v.as_object()) else { return Vec::new() };
    let mut items = Vec::new();
    for value in hosts.values() {
        if let Some(list) = value.as_array() {
            items.extend(list.iter().filter(|v| v.is_object()).cloned());
        }
    }
    items
}

pub fn status(hostname: &str, active_only: bool, show_token: bool) {
    let gh = gh::find("查看登录状态");
    let mut items = accounts(&gh, hostname);
    if items.is_empty() {
        console::error("没有登录任何 GitHub 账号\n提示: gitx auth login 登录 (--web 走浏览器, --with-token 读标准输入)");
    }
    if show_token {
        let mut args = vec!["auth".to_string(), "status".into()];
        if !hostname.is_empty() {
            args.extend(["--hostname".into(), hostname.into()]);
        }
        args.push("--show-token".into());
        gh::run(&gh, &args, "查看登录状态");
        return;
    }
    if active_only {
        items.retain(|item| item.get("active").and_then(|v| v.as_bool()).unwrap_or(false));
        if items.is_empty() {
            console::warn("没有当前账号 (登录了但没有活跃账号)");
            console::info("切换账号: gitx auth switch");
            return;
        }
    }
    let mut table = console::Table::new(&["主机", "账号", "状态", "git 协议"]).title(&format!("已登录 {} 个账号", items.len()));
    for item in &items {
        let ok = item.get("state").and_then(|v| v.as_str()) == Some("success");
        let mark = if item.get("active").and_then(|v| v.as_bool()).unwrap_or(false) { "当前" } else if ok { "正常" } else { "异常" };
        table.row(vec![
            (item.get("host").and_then(|v| v.as_str()).unwrap_or("").into(), console::S::Normal),
            (item.get("login").and_then(|v| v.as_str()).unwrap_or("").into(), console::S::Key),
            (mark.into(), if ok { console::S::Ok } else { console::S::Warn }),
            (item.get("gitProtocol").and_then(|v| v.as_str()).unwrap_or("").into(), console::S::Dim),
        ]);
    }
    table.print();
    console::info("切换账号: gitx auth switch   |   权限范围: gitx auth refresh -s workflow");
}

pub struct LoginOpts<'a> {
    pub hostname: &'a str,
    pub git_protocol: &'a str,
    pub web: bool,
    pub with_token: bool,
    pub scopes: &'a [String],
    pub clipboard: bool,
    pub skip_ssh_key: bool,
    pub insecure_storage: bool,
}

pub fn login(opts: &LoginOpts) {
    let gh = gh::find("登录");
    let mut args = vec!["auth".to_string(), "login".into()];
    if !opts.hostname.is_empty() { args.extend(["--hostname".into(), opts.hostname.into()]); }
    if !opts.git_protocol.is_empty() { args.extend(["--git-protocol".into(), opts.git_protocol.into()]); }
    if opts.web { args.push("--web".into()); }
    if opts.with_token { args.push("--with-token".into()); }
    for scope in opts.scopes { args.extend(["--scopes".into(), scope.clone()]); }
    if opts.clipboard { args.push("--clipboard".into()); }
    if opts.skip_ssh_key { args.push("--skip-ssh-key".into()); }
    if opts.insecure_storage { args.push("--insecure-storage".into()); }
    gh::run(&gh, &args, "登录");
    console::done("登录完成   查看状态: gitx auth");
}

pub fn logout(user: &str, hostname: &str) {
    let gh = gh::require("退出登录", "");
    let mut args = vec!["auth".to_string(), "logout".into()];
    if !user.is_empty() { args.extend(["--user".into(), user.into()]); }
    if !hostname.is_empty() { args.extend(["--hostname".into(), hostname.into()]); }
    gh::run(&gh, &args, "退出登录");
    console::done("已退出登录");
}

pub fn switch(user: &str, hostname: &str) {
    let gh = gh::require("切换账号", "");
    let mut args = vec!["auth".to_string(), "switch".into()];
    if !user.is_empty() { args.extend(["--user".into(), user.into()]); }
    if !hostname.is_empty() { args.extend(["--hostname".into(), hostname.into()]); }
    gh::run(&gh, &args, "切换账号");
    console::done("已切换当前账号   查看状态: gitx auth");
}

pub struct RefreshOpts<'a> {
    pub hostname: &'a str,
    pub scopes: &'a [String],
    pub remove_scopes: &'a [String],
    pub reset_scopes: bool,
    pub clipboard: bool,
    pub insecure_storage: bool,
}

pub fn refresh(opts: &RefreshOpts) {
    let gh = gh::require("调整授权范围", "");
    let mut args = vec!["auth".to_string(), "refresh".into()];
    if !opts.hostname.is_empty() { args.extend(["--hostname".into(), opts.hostname.into()]); }
    for scope in opts.scopes { args.extend(["--scopes".into(), scope.clone()]); }
    for scope in opts.remove_scopes { args.extend(["--remove-scopes".into(), scope.clone()]); }
    if opts.reset_scopes { args.push("--reset-scopes".into()); }
    if opts.clipboard { args.push("--clipboard".into()); }
    if opts.insecure_storage { args.push("--insecure-storage".into()); }
    if args.len() == 2 {
        console::error("请说明要改的范围: gitx auth refresh -s workflow (或 --remove-scopes / --reset-scopes)");
    }
    gh::run(&gh, &args, "调整授权范围");
    console::done("授权范围已更新   查看状态: gitx auth");
}

pub fn token(hostname: &str, user: &str, save: bool) {
    let gh = gh::require("取令牌", "");
    let mut args = vec!["auth".to_string(), "token".into()];
    if !hostname.is_empty() { args.extend(["--hostname".into(), hostname.into()]); }
    if !user.is_empty() { args.extend(["--user".into(), user.into()]); }
    if !save {
        gh::run(&gh, &args, "取令牌");
        return;
    }
    let (code, out, err) = gh::capture(&gh, &args);
    if code != 0 {
        let msg = if err.is_empty() { "取令牌失败".to_string() } else { format!("取令牌失败\n{err}") };
        console::error(&msg);
    }
    let value = out.trim();
    if value.is_empty() {
        console::error("gh 没有返回令牌\n提示: 先 gitx auth login");
    }
    let mut cfg = config::load();
    cfg.token = value.to_string();
    if let Err(err) = config::save(&cfg) {
        console::error(&format!("写入配置失败: {err}"));
    }
    console::done(&format!("令牌已写入 {} (token 项, 共 {} 位)", config::config_path().display(), value.len()));
}

pub fn setup_git(hostname: &str, force: bool) {
    let gh = gh::require("配置 git 凭据", "");
    let mut args = vec!["auth".to_string(), "setup-git".into()];
    if !hostname.is_empty() { args.extend(["--hostname".into(), hostname.into()]); }
    if force { args.push("--force".into()); }
    gh::run(&gh, &args, "配置 git 凭据");
    console::done("已把 gh 的凭据接进 git");
}