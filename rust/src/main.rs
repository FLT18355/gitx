//! gitx Rust 版入口: 快速分发 (git 透传 / 下载简写) + clap 喵~

mod actions;
mod auth;
mod branch;
mod cache;
mod cli;
mod config;
mod console;
mod download;
mod gh;
mod git;
mod github;
mod handlers;
mod hub;
mod net;
mod pr;
mod proxy;
mod publish;
mod release;
mod remote;
mod repo;
mod repos;
mod settings;
mod stash;
mod submodule;
mod sync;
mod tag;
mod upgrade;
mod workspace;

use clap::builder::styling::{AnsiColor, Effects, Styles};
use clap::{ColorChoice, CommandFactory, FromArgMatches};
use cli::Cli;

const OWN: &[&str] = &[
    "download", "clone", "release", "push", "pull", "sync", "fetch", "init", "info", "undo",
    "graph", "lg", "branches", "tidy", "url", "branch", "switch", "merge", "rebase", "stash",
    "tag", "commit", "diff", "discard", "clean", "search", "stat", "web", "ignore", "remote",
    "submodule", "pr", "actions", "publish", "repos", "proxy", "auth", "api", "ws", "workspace",
    "config", "cache", "upgrade", "doctor", "help",
];

const WS_SUBS: &[&str] = &[
    "list", "ls", "clone", "add", "rm", "remove", "status", "sync", "fetch", "info", "path",
    "cd", "each", "find", "root", "prune", "use", "spaces", "drop", "move", "create",
];

const WS_VALUE_OPTS: &[&str] = &["--root", "--depth", "-d", "--branch", "-b", "--name", "-n", "--proxy", "--jobs", "-j", "--space", "-s"];

const REMOTE_SUBS: &[&str] = &["list", "add", "remove", "rename", "set-url", "show"];
const SUBMODULE_SUBS: &[&str] = &["add", "update", "status", "sync", "remove", "list"];

fn main() {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        welcome();
        return;
    }
    let first = args[0].as_str();
    if first == "-V" || first == "--version" {
        println!("gitx {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    if first == "git" {
        let code = git::exec_git(&args[1..]);
        std::process::exit(code);
    }
    if first == "help" {
        print_help(&args[1..]);
        return;
    }
    if first == "-h" || first == "--help" {
        let mut command = styled_command();
        command.print_help().ok();
        println!();
        return;
    }
    let cfg = config::load();
    console::set_color(&cfg.color);

    if OWN.contains(&first) {
        if first == "remote" || first == "submodule" {
            let subs = if first == "remote" { REMOTE_SUBS } else { SUBMODULE_SUBS };
            if let Some(second) = args.get(1) {
                if second != "-h" && second != "--help" && !subs.contains(&second.as_str()) {
                    std::process::exit(git::exec_git(&args));
                }
            }
        }
        let argv = if first == "ws" || first == "workspace" {
            normalize_ws(&args)
        } else {
            args
        };
        parse_and_run(&argv);
        return;
    }
    if first == "ws" || first == "workspace" {
        parse_and_run(&normalize_ws(&args));
        return;
    }
    if first == "daemon" {
        console::soft_error("gitx 不提供 daemon 命令 (已移除, 也不会透传给 git daemon)");
        std::process::exit(2);
    }
    if github::is_download(first) {
        let mut argv = vec!["download".to_string()];
        argv.extend(args);
        parse_and_run(&argv);
        return;
    }
    let code = git::exec_git(&args);
    if code == 1 {
        if let Some(close) = close_subcommand(first) {
            eprintln!("gitx: 若想用 gitx 的自有命令, 是想用 {close} 吗? (全部命令见 gitx -h)");
        }
    }
    std::process::exit(code);
}

fn parse_and_run(argv: &[String]) {
    let mut full = vec!["gitx".to_string()];
    full.extend(argv.iter().cloned());
    let wants_help = argv.iter().any(|arg| arg == "-h" || arg == "--help");
    let command = if wants_help {
        // proot/Termux 里 isatty 探测不可靠, 帮助一律强制上色喵~
        styled_command()
    } else {
        Cli::command()
    };
    match command.try_get_matches_from(full.iter()) {
        Ok(matches) => {
            let cli = match Cli::from_arg_matches(&matches) {
                Ok(cli) => cli,
                Err(err) => {
                    let _ = err.print();
                    std::process::exit(err.exit_code());
                }
            };
            let code = handlers::run(cli);
            std::process::exit(code);
        }
        Err(err) => {
            let _ = err.print();
            std::process::exit(err.exit_code());
        }
    }
}

fn normalize_ws(args: &[String]) -> Vec<String> {
    let mut out: Vec<String> = vec!["ws".into()];
    let rest = &args[1..];
    if rest.is_empty() {
        return out;
    }
    if rest[0] == "-l" || rest[0] == "--list" {
        out.push("list".into());
        out.extend(rest[1..].iter().cloned());
        return out;
    }
    let positional = first_positional(rest);
    if let Some(word) = positional {
        if !WS_SUBS.contains(&word.as_str()) {
            out.push("clone".into());
        }
    }
    out.extend(rest.iter().cloned());
    out
}

fn first_positional(args: &[String]) -> Option<String> {
    let mut skip = false;
    for arg in args {
        if skip {
            skip = false;
            continue;
        }
        if arg.starts_with('-') {
            skip = WS_VALUE_OPTS.contains(&arg.as_str());
            continue;
        }
        return Some(arg.clone());
    }
    None
}

fn close_subcommand(name: &str) -> Option<&'static str> {
    let mut best: Option<(&'static str, usize)> = None;
    for candidate in OWN {
        if candidate.len() < 3 {
            continue;
        }
        let distance = levenshtein(name, candidate);
        let limit = (candidate.len() / 4).max(1);
        if distance <= limit && best.map(|(_, d)| distance < d).unwrap_or(true) {
            best = Some((candidate, distance));
        }
    }
    best.map(|(name, _)| name)
}

fn levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 0..a.len() {
        let mut current = vec![i + 1; b.len() + 1];
        for j in 0..b.len() {
            let cost = if a[i] == b[j] { 0 } else { 1 };
            current[j + 1] = (prev[j + 1] + 1).min(current[j] + 1).min(prev[j] + cost);
        }
        prev = current;
    }
    prev[b.len()]
}

fn styled_command() -> clap::Command {
    let styles = Styles::styled()
        .header(AnsiColor::Magenta.on_default().effects(Effects::BOLD))
        .usage(AnsiColor::Magenta.on_default().effects(Effects::BOLD))
        .literal(AnsiColor::Cyan.on_default())
        .placeholder(AnsiColor::BrightBlack.on_default())
        .error(AnsiColor::Red.on_default().effects(Effects::BOLD))
        .valid(AnsiColor::Green.on_default())
        .invalid(AnsiColor::Yellow.on_default());
    Cli::command().color(ColorChoice::Always).styles(styles)
}

fn print_help(rest: &[String]) {
    if rest.is_empty() {
        let mut command = styled_command();
        command.print_help().ok();
        println!();
        return;
    }
    if OWN.contains(&rest[0].as_str()) && rest[0] != "help" {
        let mut argv: Vec<String> = vec!["gitx".into()];
        argv.extend(rest.iter().cloned());
        argv.push("--help".into());
        match styled_command().try_get_matches_from(argv.iter()) {
            Ok(_) => {}
            Err(err) => {
                let _ = err.print();
            }
        }
        return;
    }
    let code = git::exec_git(&[rest[0].clone(), "--help".into()]);
    std::process::exit(code);
}

fn welcome() {
    let cfg = config::load();
    console::set_color(&cfg.color);
    println!(
        "{} {}   {}",
        console::paint("gitx", console::S::Key),
        console::paint(&format!("v{}", env!("CARGO_PKG_VERSION")), console::S::Dim),
        console::paint("给中国人用的 GitHub 加速与同步工具", console::S::Dim)
    );
    println!(
        "{} {} {}",
        console::paint("拉取", console::S::Dim),
        proxy::status_text(&cfg),
        console::paint("· 推送直连 GitHub", console::S::Dim)
    );
    println!();
    let tips = [
        ("gitx <链接|owner/repo>", "下载仓库 / 文件夹 / 文件 / 源码包 (默认加速)"),
        ("gitx ws owner/repo", "克隆到工作区并统一管理 (status / sync / each / cd)"),
        ("gitx release owner/repo", "交互式挑选并下载 Release 附件"),
        ("gitx publish", "发行版管理: 列表 / 创建 / 上传附件 / 编辑 / 删除"),
        ("gitx sync", "先拉取再推送, 一步完成日常同步 (默认变基)"),
        ("gitx push / gitx pull", "提交并推送 / 拉取远端更新"),
        ("gitx info", "仓库概览: 状态 / 领先落后 / 最近提交"),
        ("gitx branch", "分支表; 切换 switch / 合并 merge / 变基 rebase"),
        ("gitx stash / gitx tag", "暂存与标签的保存 / 查看 / 恢复"),
        ("gitx commit -m / gitx diff", "提交改动 / 查看上色 diff"),
        ("gitx search [关键词]", "搜仓库; 不写关键词 = 交互式挑"),
        ("gitx stat owner/repo", "仓库信息: star / 语言 / 贡献者 / 最新发布"),
        ("gitx proxy auto", "实测测速, 自动选用最快的加速源"),
        ("gitx remote", "查看/添加远程 (拉取加速, 推送直连)"),
        ("gitx pr / gitx submodule", "PR 列表与详情 / 子模组一条龙 (走加速)"),
        ("gitx actions", "Actions 运行: 列表 / 日志 / 重跑 / 产物下载"),
        ("gitx auth", "登录状态 / 切换账号 / 取令牌"),
        ("gitx api", "直通 gh api: 默认看限额 (rate_limit)"),
        ("gitx repos", "挑/搜我的仓库 -> 编辑设置"),
        ("gitx cache", "缓存: 查看 / 明细 / 清理 ~/.cache/gitx"),
        ("gitx upgrade", "自更新到最新版本 (下载走加速)"),
        ("gitx -h", "查看全部命令与选项"),
    ];
    let mut table = console::Table::new(&["命令", "说明"]).title("快速上手");
    for (cmd, desc) in tips {
        table.row(vec![(cmd.into(), console::S::Num), (desc.into(), console::S::Normal)]);
    }
    table.print();
    console::info("环境自检: gitx doctor   |   其它词透传 git: gitx status / gitx log --oneline");
}