//! 配置 / 自检 / 守护进程兼容命令喵~

use crate::config;
use crate::console;
use crate::git;
use crate::proxy;
use std::process::Command;
use std::time::Instant;

pub fn config_list() {
    config::ensure_file();
    let cfg = config::load();
    let mut table = console::Table::new(&["键", "值"]).title("gitx 配置");
    for key in cfg.keys() {
        table.row(vec![(key.into(), console::S::Key), (cfg.display(key), console::S::Normal)]);
    }
    table.print();
    console::info(&format!("配置文件: {}   (直接编辑: gitx config edit)", config::config_path().display()));
}

pub fn config_get(key: &str) {
    let cfg = config::load();
    if !cfg.keys().contains(&key) {
        console::error(&format!("未知配置键: {key} (可用: {})", cfg.keys().join(", ")));
    }
    console::info(&format!("{key} = {}", cfg.display(key)));
}

pub fn config_set(key: &str, value: &str) {
    let mut cfg = config::load();
    if let Err(err) = cfg.set(key, value) {
        console::error(&format!("{err}"));
    }
    if key == "workspace" {
        crate::workspace::set_root(value, "");
        return;
    }
    if let Err(err) = config::save(&cfg) {
        console::error(&format!("写入配置失败: {err}"));
    }
    console::done(&format!("{key} = {}", cfg.display(key)));
}

pub fn config_reset() {
    if let Err(err) = config::save(&config::Config::default()) {
        console::error(&format!("写入配置失败: {err}"));
    }
    console::done("配置已重置为默认");
}

pub fn config_path() {
    console::info(&config::config_path().display().to_string());
}

pub fn config_edit() {
    config::ensure_file();
    let editor = std::env::var("VISUAL").or_else(|_| std::env::var("EDITOR")).unwrap_or_else(|_| "vi".into());
    let mut parts = editor.split_whitespace();
    let Some(program) = parts.next() else {
        console::error("$VISUAL / $EDITOR 为空");
    };
    let status = Command::new(program).args(parts).arg(config::config_path()).status();
    if !status.map(|s| s.success()).unwrap_or(false) {
        console::error("编辑器退出异常");
    }
}

pub fn config_zh(global: bool) {
    let scope = if global { "--global" } else { "--local" };
    if !global && !git::is_repo(".") {
        console::error("当前目录不是 git 仓库\n  全局设置请用: gitx config zh --global");
    }
    let changed = git::apply_zh_config(scope, ".");
    console::done(&format!("已写入 {scope} 中文友好配置: {}", if changed.is_empty() { "已是最新".into() } else { changed.join(", ") }));
}

pub fn doctor(fix: bool) {
    let cfg = config::load();
    let mut table = console::Table::new(&["项目", "状态"]).title(&format!("gitx {} 环境自检", env!("CARGO_PKG_VERSION")));
    table.row(vec![("配置文件".into(), console::S::Normal), (config::config_path().display().to_string(), console::S::Normal)]);
    let gitver = git::capture(&git::g(&["git", "--version"])).1;
    table.row(vec![("git".into(), console::S::Normal), (if gitver.is_empty() { "未找到".into() } else { gitver }, console::S::Normal)]);
    let gh = crate::gh::which("gh");
    let state: String = match &gh {
        Some(_) => {
            let ok = Command::new("gh").args(["auth", "status"]).output().map(|o| o.status.success()).unwrap_or(false);
            if ok { "已登录".to_string() } else { "未登录".to_string() }
        }
        None => "未安装".to_string(),
    };
    table.row(vec![("gh".into(), console::S::Normal), (state.clone(), if state == "已登录" { console::S::Ok } else { console::S::Warn })]);
    let token = cfg.token.clone();
    table.row(vec![("API token".into(), console::S::Normal), (if !token.is_empty() { format!("已配置 ({})", cfg.display("token")) } else if state == "已登录" { "复用 gh 的 token".into() } else { "未配置 (匿名限额 60 次/小时)".into() }, console::S::Normal)]);
    table.row(vec![("缓存".into(), console::S::Normal), (config::cache_dir().display().to_string(), console::S::Dim)]);
    if git::is_repo(".") {
        let branch = git::current_branch(".");
        let origin = git::remote_url(&cfg.remote, ".");
        table.row(vec![("仓库".into(), console::S::Normal), (format!("是 | 分支 {}{}", if branch.is_empty() { "(无提交)" } else { &branch }, if origin.is_empty() { String::new() } else { format!(" | origin {origin}") }), console::S::Normal)]);
    } else {
        table.row(vec![("仓库".into(), console::S::Normal), ("否 (当前目录不是 git 仓库)".into(), console::S::Dim)]);
    }
    let quotepath = git::capture(&git::g(&["git", "config", "--global", "--get", "core.quotepath"])).1;
    table.row(vec![("编码".into(), console::S::Normal), (if ["false", "0", "off"].contains(&quotepath.as_str()) { "core.quotepath=false (中文文件名正常显示)".into() } else { "中文文件名会转义显示, 建议: gitx config zh --global".into() }, if ["false", "0", "off"].contains(&quotepath.as_str()) { console::S::Ok } else { console::S::Warn })]);
    table.print();
    if fix {
        doctor_fix();
    }
    proxy::test();
}

fn doctor_fix() {
    console::step("检查可自动修复的项...");
    let mut fixes: Vec<(String, String, Box<dyn Fn()>)> = Vec::new();
    let quotepath = git::capture(&git::g(&["git", "config", "--global", "--get", "core.quotepath"])).1;
    if !["false", "0", "off"].contains(&quotepath.as_str()) {
        fixes.push(("中文文件名会转义".into(), "写入 core.quotepath=false 与 UTF-8 日志编码".into(), Box::new(|| {
            git::apply_zh_config("--global", ".");
        })));
    }
    if git::capture(&git::g(&["git", "config", "--global", "--get", "pull.rebase"])).1.is_empty() {
        fixes.push(("git pull 未设调和策略".into(), "设置 pull.rebase=false".into(), Box::new(|| {
            let _ = Command::new("git").args(["config", "--global", "pull.rebase", "false"]).output();
        })));
    }
    if git::is_repo(".") {
        let branch = git::current_branch(".");
        let cfg = config::load();
        if !branch.is_empty() && !git::has_upstream(".") {
            let prefix = config::active_proxy(None, false, false, &cfg).unwrap_or(None);
            if git::remote_branch_exists(&cfg.remote, &branch, ".", prefix.as_deref()) {
                let remote = cfg.remote.clone();
                let branch_clone = branch.clone();
                fixes.push((format!("分支 {branch} 未关联上游"), format!("关联 {remote}/{branch}"), Box::new(move || {
                    git::set_upstream(&remote, &branch_clone, ".");
                })));
            }
        }
    }
    if fixes.is_empty() {
        console::done("没有需要修复的项");
        return;
    }
    for (title, desc, action) in fixes {
        if console::ask(&format!("{title} —— {desc}?"), true) {
            action();
            console::done(&format!("已处理: {title}"));
        } else {
            console::info(&format!("已跳过: {title}"));
        }
    }
    console::done("修复完成");
}

pub fn daemon_status() {
    let cfg = config::load();
    let mut table = console::Table::new(&["项目", "值"]).title("守护进程");
    table.row(vec![("配置 daemon".into(), console::S::Normal), (cfg.daemon.to_string(), console::S::Normal)]);
    table.row(vec![("实现".into(), console::S::Normal), ("Rust 版启动开销本身很低, 不维护后台守护进程".into(), console::S::Dim)]);
    table.row(vec![("兼容".into(), console::S::Normal), ("status / start / stop / restart 保留为无副作用命令".into(), console::S::Dim)]);
    table.print();
}

pub fn daemon_control(action: &str) {
    match action {
        "start" => console::info("Rust 版无需守护进程: 直接运行即可 (本命令不启动后台进程)"),
        "stop" => console::info("没有后台守护进程需要停止"),
        "restart" => console::info("Rust 版无需守护进程: 无需重启"),
        _ => daemon_status(),
    }
}

pub fn daemon_bench(runs: i64, cmd: &str) {
    let exe = std::env::current_exe().unwrap_or_else(|_| "gitx".into());
    let argv: Vec<String> = cmd.split_whitespace().map(str::to_string).collect();
    let count = runs.max(1);
    console::step(&format!("各跑 {count} 轮: gitx {cmd}"));
    let mut times = Vec::new();
    for _ in 0..count {
        let started = Instant::now();
        let _ = Command::new(&exe).args(&argv).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
        times.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = times[times.len() / 2];
    let mut table = console::Table::new(&["走法", "中位耗时"]).title("启动耗时实测");
    table.row(vec![("直接执行 (Rust)".into(), console::S::Normal), (format!("{median:.0} ms"), console::S::Num)]);
    table.print();
    console::info("Rust 版没有 Python 导入开销, 不需要 daemon 那层加速");
}

pub fn daemon_serve() {
    console::info("Rust 版没有前台守护进程 (serve 保留为兼容命令)");
}