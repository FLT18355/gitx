//! 仓库级操作: init / info / undo / graph / tidy / url / commit / diff / discard / clean 喵~

use crate::config;
use crate::console;
use crate::git;
use crate::github;
use std::fs;
use std::path::Path;
use std::process::Command;

pub fn init(args: &[String], zh: bool) {
    let mut command = vec!["git".to_string(), "init".into()];
    let has_branch = args.iter().any(|a| a == "-b" || a == "--initial-branch" || a.starts_with("--initial-branch="));
    if !has_branch {
        command.push("--initial-branch=main".into());
    }
    command.extend(args.iter().cloned());
    let target = args
        .iter()
        .find(|a| !a.starts_with('-'))
        .cloned()
        .unwrap_or_else(|| ".".into());
    if Command::new("git").args(&command[1..]).status().map(|s| !s.success()).unwrap_or(true) {
        console::error("初始化失败");
    }
    console::done(&format!("仓库: {}", fs::canonicalize(&target).unwrap_or_else(|_| Path::new(&target).to_path_buf()).display()));
    if zh {
        let changed = git::apply_zh_config("--local", &target);
        console::done(&format!("中文友好配置: {}", if changed.is_empty() { "已是最新".into() } else { changed.join(", ") }));
    }
    let branch = git::current_branch(&target);
    console::info(&format!(
        "分支: {}  |  下一步: gitx push to <仓库地址> 关联远程并推送",
        if branch.is_empty() { "main" } else { &branch }
    ));
}

fn brief_text(refname: &str, path: &str) -> String {
    let brief = git::commit_brief(refname, path);
    if brief.is_empty() {
        return "(尚无提交)".into();
    }
    let parts: Vec<&str> = brief.splitn(4, '|').collect();
    format!(
        "{} ({}, {}) {}",
        parts.first().unwrap_or(&""),
        parts.get(1).unwrap_or(&""),
        parts.get(2).unwrap_or(&""),
        parts.get(3).unwrap_or(&"")
    )
}

fn ref_counts(path: &str) -> (i64, i64) {
    let (code, out) = git::capture(&git::g(&["git", "-C", path, "for-each-ref", "--format=%(refname)", "refs/heads", "refs/tags"]));
    if code != 0 {
        return (0, 0);
    }
    let heads = out.lines().filter(|l| l.starts_with("refs/heads/")).count() as i64;
    let tags = out.lines().filter(|l| l.starts_with("refs/tags/")).count() as i64;
    (heads, tags)
}

pub fn info(path: &str) {
    git::require_repo(path);
    let root = git::capture(&git::g(&["git", "-C", path, "rev-parse", "--show-toplevel"])).1;
    let cfg = config::load();
    let upstream = git::upstream_of("HEAD", path);
    let commits = git::commit_count(path);
    let branch = git::current_branch(path);
    let branch_text = if !branch.is_empty() {
        branch.clone()
    } else if commits > 0 {
        format!("(分离 HEAD @ {})", git::resolve_sha("HEAD", path).chars().take(7).collect::<String>())
    } else {
        "(尚无提交)".into()
    };
    let remote_name = cfg.remote.clone();
    let fetch = git::remote_url(&remote_name, path);
    let push = git::remote_push_url(&remote_name, path);
    let remote = if fetch.is_empty() {
        "未关联 (用 gitx push to <仓库地址> 关联)".to_string()
    } else if !push.is_empty() && push != fetch {
        format!("{fetch}  (推送: {push})")
    } else {
        fetch.clone()
    };
    let (staged, modified, untracked, conflicts) = git::status_counts(path);
    let (behind, ahead) = git::behind_ahead(path);
    let track = if behind < 0 {
        "无上游分支".to_string()
    } else if behind == 0 && ahead == 0 {
        format!("{upstream} · 与远端一致")
    } else {
        format!("{upstream} · 领先 {ahead} | 落后 {behind}")
    };
    let (state, style) = if conflicts > 0 {
        (format!("暂存 {staged} | 修改 {modified} | 未跟踪 {untracked} | 冲突 {conflicts}"), console::S::Err)
    } else if staged + modified + untracked > 0 {
        (format!("暂存 {staged} | 修改 {modified} | 未跟踪 {untracked} | 冲突 0"), console::S::Warn)
    } else {
        ("干净".into(), console::S::Ok)
    };
    let (heads, tags) = ref_counts(path);
    let prefix = config::active_proxy(None, false, false, &cfg).unwrap_or(None);
    let mut speed = if prefix.is_some() {
        format!("{} ({}) [拉取加速 / 推送直连]", cfg.proxy, prefix.unwrap())
    } else {
        "直连".into()
    };
    if !cfg.release_proxy.is_empty() {
        let rel = config::active_proxy(None, false, true, &cfg).unwrap_or(None);
        speed += &format!(" | Release: {} ({})", cfg.release_proxy, rel.unwrap_or_else(|| "直连".into()));
    }
    let mut table = console::Table::new(&["项目", "值"]).title("仓库");
    table.row(vec![("路径".into(), console::S::Normal), (root.clone(), console::S::Normal)]);
    table.row(vec![("分支".into(), console::S::Normal), (branch_text, console::S::Key)]);
    table.row(vec![("上游".into(), console::S::Normal), (if upstream.is_empty() { "-".into() } else { upstream.clone() }, console::S::Normal)]);
    table.row(vec![("远端".into(), console::S::Normal), (remote, console::S::Normal)]);
    table.row(vec![("状态".into(), console::S::Normal), (state, style)]);
    table.row(vec![("对比远端".into(), console::S::Normal), (track, if behind > 0 { console::S::Warn } else { console::S::Normal })]);
    table.row(vec![("规模".into(), console::S::Normal), (format!("提交 {commits} | 本地分支 {heads} | 标签 {tags}"), console::S::Normal)]);
    table.row(vec![("最近提交".into(), console::S::Normal), (brief_text("HEAD", path), console::S::Normal)]);
    table.row(vec![("加速".into(), console::S::Normal), (speed, console::S::Dim)]);
    table.print();
    if fetch.is_empty() {
        console::warn("远端: 未关联 (用 gitx push to <仓库地址> 关联)");
    }
    if commits == 0 {
        console::warn("最近提交: 还没有提交");
    }
    if !fetch.is_empty() && commits > 0 && !upstream.is_empty() && behind > 0 {
        console::hint("拉取: gitx pull  |  带变基: gitx sync");
    } else if ahead > 0 {
        console::hint("推送: gitx push");
    }
    if conflicts > 0 {
        console::hint("冲突: gitx status 看文件  |  gitx diff 看差异");
    }
    if !fetch.is_empty() && commits > 0 && upstream.is_empty() && !branch.is_empty() {
        console::hint(&format!("关联上游: gitx branch upstream {branch} --set {remote_name}/{branch}"));
    }
    let quotepath = git::capture(&git::g(&["git", "-C", path, "config", "--get", "core.quotepath"])).1;
    if !["false", "0", "off"].contains(&quotepath.as_str()) {
        console::warn("中文文件名会被转义显示, 建议执行: gitx config zh");
    }
}

pub fn undo(times: i64, mode: &str, path: &str, yes: bool) {
    git::require_repo(path);
    git::require_commits(path);
    let total = git::commit_count(path);
    if times < 1 || times > total {
        console::error(&format!("撤销次数不合法: 仓库共 {total} 个提交, 无法撤销 {times} 个"));
    }
    let old_sha = git::resolve_sha("HEAD", path);
    console::info(&format!("将撤销最近 {times} 个提交 ({mode}), 当前 HEAD: {}", brief_text("HEAD", path)));
    if times == total {
        if mode == "hard" {
            console::error("撤销全部提交时无法同时丢弃文件, 请改用 --soft (默认) 或 --mixed");
        }
        let ok = Command::new("git")
            .args(["-C", path, "update-ref", "-d", "HEAD"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            console::error("撤销失败");
        }
        if mode == "mixed" {
            let _ = Command::new("git").args(["-C", path, "rm", "-r", "--cached", "-q", "."]).output();
        }
    } else {
        if mode == "hard" {
            let (staged, modified, _, _) = git::status_counts(path);
            if staged + modified > 0 && !yes
                && !console::ask(&format!("--hard 会丢弃 {} 个文件的未提交改动, 继续?", staged + modified), false)
            {
                console::error("已取消");
            }
        }
        let ok = Command::new("git")
            .args(["-C", path, "reset", &format!("--{mode}"), &format!("HEAD~{times}")])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            console::error("撤销失败");
        }
    }
    console::done(&format!("已撤销最近 {times} 个提交 ({mode})"));
    console::info(&format!("现在 HEAD: {}", brief_text("HEAD", path)));
    let (staged, modified, untracked, _) = git::status_counts(path);
    console::info(&format!("改动: 暂存 {staged} | 工作区修改 {modified} | 未跟踪 {untracked}"));
    console::info(&format!("如需恢复: git reset --hard {}   (原提交仍在 reflog 中)", old_sha.chars().take(7).collect::<String>()));
}

pub fn graph(limit: i64, all_refs: bool, path: &str) {
    git::require_repo(path);
    git::require_commits(path);
    let lines = git::graph_lines(limit, all_refs, path);
    if lines.is_empty() {
        console::error("没有可显示的提交");
    }
    let name = Path::new(path).canonicalize().ok().and_then(|p| p.file_name().map(|s| s.to_string_lossy().into_owned())).unwrap_or_else(|| path.into());
    console::title(&format!("{name} 最近 {} 次提交{}", lines.len(), if all_refs { " (全部引用)" } else { "" }));
    for line in lines {
        // 图形用紫色, 哈希用蓝色, 其余原样
        if let Some(pos) = line.find(|c: char| c.is_ascii_hexdigit()) {
            let (graph, rest) = line.split_at(pos);
            let end = rest.find(|c: char| !c.is_ascii_hexdigit()).unwrap_or(rest.len());
            let (hash, tail) = rest.split_at(end);
            println!("{}{}{}", console::paint(graph, console::S::Key), console::paint(hash, console::S::Num), tail);
        } else {
            println!("{}", console::paint(&line, console::S::Key));
        }
    }
    console::info("更多: gitx graph -n 50 | gitx graph --all | gitx log --oneline (原生 git)");
}

pub fn tidy(path: &str, prune: bool, run_gc: bool, aggressive: bool, yes: bool) {
    git::require_repo(path);
    let size = git::repo_size(path);
    let total = size.loose + size.pack + size.garbage;
    let mut table = console::Table::new(&["项目", "值"]).title("仓库体积");
    table.row(vec![("松散对象".into(), console::S::Normal), (format!("{} ({} 个)", console::human_size(size.loose), size.loose_objects), console::S::Normal)]);
    table.row(vec![("打包对象".into(), console::S::Normal), (format!("{} ({} 个, {} 个包)", console::human_size(size.pack), size.pack_objects, size.packs), console::S::Normal)]);
    table.row(vec![("垃圾".into(), console::S::Normal), (console::human_size(size.garbage), console::S::Normal)]);
    table.row(vec![("合计".into(), console::S::Normal), (console::human_size(total), console::S::Num)]);
    table.print();
    let merged = git::merged_branches(path);
    if merged.is_empty() {
        console::info("没有已合并的本地分支");
    } else {
        console::info(&format!("已合并分支 {} 个: {}{}", merged.len(), merged.iter().take(8).cloned().collect::<Vec<_>>().join(", "), if merged.len() > 8 { " …" } else { "" }));
    }
    if prune {
        if merged.is_empty() {
            console::warn("没有可清理的分支");
        } else {
            if !yes && !console::ask(&format!("删除这 {} 个已合并分支?", merged.len()), false) {
                console::error("已取消");
            }
            let removed = merged.iter().filter(|name| git::delete_branch(name, path, false)).count();
            console::done(&format!("已删除 {removed} 个已合并分支"));
        }
    }
    if run_gc {
        console::step("正在打包与清理 (git gc --prune=now)...");
        if !git::gc(path, aggressive) {
            console::error("git gc 失败");
        }
        let after = git::repo_size(path);
        let new_total = after.loose + after.pack + after.garbage;
        console::done(&format!("打包完成: {} -> {}", console::human_size(total), console::human_size(new_total)));
    } else {
        console::info("打包瘦身: gitx tidy --gc   (可选 --aggressive 更彻底但更慢)");
    }
}

pub fn url(path: &str, transport: &str, remote_arg: &str) {
    git::require_repo(path);
    let remote = if remote_arg.is_empty() { config::load().remote } else { remote_arg.into() };
    let names = git::remote_names(path);
    if names.is_empty() {
        console::error("没有配置远程仓库 (gitx push to <仓库地址> 关联)");
    }
    if !names.contains(&remote) {
        console::error(&format!("没有名为 {remote} 的远程 (现有: {})", names.join(", ")));
    }
    let fetch = git::remote_url(&remote, path);
    let push = {
        let p = git::remote_push_url(&remote, path);
        if p.is_empty() { fetch.clone() } else { p }
    };
    if transport.is_empty() {
        let mut table = console::Table::new(&["项目", "值"]).title(&format!("远程 {remote}"));
        table.row(vec![("拉取".into(), console::S::Normal), (fetch.clone(), console::S::Normal)]);
        table.row(vec![("推送".into(), console::S::Normal), (push.clone(), console::S::Normal)]);
        table.row(vec![("形态".into(), console::S::Normal), (transport_label(&fetch, &push), console::S::Normal)]);
        table.print();
        console::info("切换: gitx url accel (拉取加速) | gitx url https (直连) | gitx url ssh");
        return;
    }
    let Some((owner, repo)) = github::owner_repo(&fetch) else {
        console::error(&format!("远程不是 GitHub 地址, 无法自动切换: {fetch}"));
    };
    let direct = github::repo_clone_url(&owner, &repo);
    let (target, push_target) = match transport {
        "ssh" => {
            let ssh = format!("git@github.com:{owner}/{repo}.git");
            (ssh.clone(), ssh)
        }
        "https" => (direct.clone(), direct.clone()),
        _ => {
            let cfg = config::load();
            let prefix = config::active_proxy(None, false, false, &cfg).unwrap_or(None);
            if prefix.is_none() {
                console::error("当前是直连模式, 先用: gitx proxy on");
            }
            let wrapped = config::wrap(&direct, prefix.as_deref());
            let push = git::github_push_url(&direct, path);
            (wrapped, push)
        }
    };
    if !git::set_remote_urls(&remote, &target, &push_target, path) {
        console::error("切换失败, 请检查远程名与地址");
    }
    console::done(&format!(
        "{remote} 已切换为 {transport}: 拉取 {target}{}",
        if push_target != target { format!("  推送 {push_target}") } else { String::new() }
    ));
}

fn transport_label(fetch: &str, push: &str) -> String {
    if fetch.starts_with("git@") {
        return "ssh".into();
    }
    if !fetch.contains("github.com") {
        return "非 GitHub 远端".into();
    }
    if fetch.starts_with("https://github.com/") {
        return "https 直连".into();
    }
    format!("加速{}", if push.starts_with("git@") { " (推送走 ssh)" } else { "" })
}

pub fn commit(message: &str, all: bool, amend: bool, no_edit: bool, allow_empty: bool, path: &str) {
    git::require_repo(path);
    if message.is_empty() && !amend {
        console::error("用法: gitx commit -m '提交信息' [--all] [--amend]");
    }
    let (staged, _, _, _) = git::status_counts(path);
    if !amend && !allow_empty && !all && staged == 0 {
        console::info("没有已暂存的改动 (先 git add <文件>, 或用 -a 提交已跟踪文件的改动)");
        return;
    }
    let mut args = vec!["git".to_string(), "-C".into(), path.into(), "commit".into()];
    if all {
        args.push("-a".into());
    }
    if amend {
        args.push("--amend".into());
    }
    if no_edit {
        args.push("--no-edit".into());
    }
    if allow_empty {
        args.push("--allow-empty".into());
    }
    if !message.is_empty() {
        args.extend(["-m".into(), message.into()]);
    }
    let ok = Command::new(&args[0]).args(&args[1..]).status().map(|s| s.success()).unwrap_or(false);
    if !ok {
        console::error("提交失败");
    }
    console::done(&format!("已提交: {}", if message.is_empty() { "修订上次提交" } else { message }));
    console::info(&format!("现在 HEAD: {}", brief_text("HEAD", path)));
}

pub fn diff(paths: &[String], staged: bool, stat: bool, name_only: bool, path: &str) {
    git::require_repo(path);
    let mut args = vec!["git".to_string(), "-C".into(), path.into(), "diff".into(), "--no-ext-diff".into(), "--color=never".into()];
    if staged {
        args.push("--cached".into());
    }
    if stat {
        args.push("--stat".into());
    }
    if name_only {
        args.push("--name-only".into());
    }
    if !paths.is_empty() {
        args.push("--".into());
        args.extend(paths.iter().cloned());
    }
    let (code, out, err) = git::capture_stdout_stderr(&args);
    if code != 0 {
        console::error(&format!("{}", if err.is_empty() { "git diff 失败".into() } else { err }));
    }
    if out.trim().is_empty() {
        console::info(if staged { "暂存区与 HEAD 没有差异" } else { "工作区没有未暂存的改动" });
        return;
    }
    if stat || name_only {
        console::print(out.trim_end());
        return;
    }
    for line in out.lines() {
        let style = if line.starts_with("+++") || line.starts_with("---") {
            console::S::Dim
        } else if line.starts_with('+') {
            console::S::Ok
        } else if line.starts_with('-') {
            console::S::Err
        } else if line.starts_with("@@") {
            console::S::Num
        } else {
            console::S::Normal
        };
        println!("{}", console::paint(line, style));
    }
}

pub fn discard(paths: &[String], staged: bool, yes: bool, path: &str) {
    git::require_repo(path);
    if paths.is_empty() {
        console::error("用法: gitx discard <路径...> [--staged] [-y]");
    }
    if !staged && !yes && !console::ask(&format!("将丢弃 {} 个路径的未提交改动 (无法恢复), 继续?", paths.len()), false) {
        console::error("已取消");
    }
    let mut args = vec!["git".to_string(), "-C".into(), path.into(), "restore".into()];
    if staged {
        args.push("--staged".into());
    }
    args.push("--".into());
    args.extend(paths.iter().cloned());
    let (code, _out, err) = git::capture_stdout_stderr(&args);
    if code != 0 {
        console::error(&format!("{}", if err.is_empty() { "丢弃失败".into() } else { err }));
    }
    console::done(&format!("已丢弃 {} 个路径的{}", paths.len(), if staged { "暂存改动" } else { "改动" }));
}

pub fn clean(directories: bool, ignored: bool, yes: bool, path: &str) {
    git::require_repo(path);
    let mut flags = Vec::new();
    if directories {
        flags.push("-d");
    }
    if ignored {
        flags.push("-x");
    }
    let mut preview_args = vec!["git".to_string(), "-C".into(), path.into(), "clean".into(), "-n".into()];
    preview_args.extend(flags.iter().map(|s| s.to_string()));
    let (code, preview) = git::capture(&preview_args);
    if code != 0 {
        console::error(&format!("{preview}"));
    }
    if preview.trim().is_empty() {
        console::info("没有可清理的未跟踪文件");
        return;
    }
    console::print(&preview);
    if !yes {
        let question = if ignored { "-x 会连同被 .gitignore 忽略的文件一起删除, 确认删除?" } else { "确认删除以上未跟踪文件?" };
        if !console::ask(question, false) {
            console::error("已取消");
        }
    }
    let mut args = vec!["git".to_string(), "-C".into(), path.into(), "clean".into(), "-f".into()];
    args.extend(flags.iter().map(|s| s.to_string()));
    let (code, out) = git::capture(&args);
    if code != 0 {
        console::error(&format!("{out}"));
    }
    console::done("已清理未跟踪文件");
}