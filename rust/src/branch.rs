//! 分支: 列表 / 新建 / 切换 / 重命名 / 删除 / 上游 / 合并 / 变基 / fetch 喵~

use crate::config;
use crate::console;
use crate::git;
use std::process::Command;

fn head_text(path: &str) -> String {
    let brief = git::commit_brief("HEAD", path);
    if brief.is_empty() {
        return "(尚无提交)".into();
    }
    let parts: Vec<&str> = brief.splitn(4, '|').collect();
    format!("{} ({}, {}) {}", parts[0], parts.get(1).unwrap_or(&""), parts.get(2).unwrap_or(&""), parts.get(3).unwrap_or(&""))
}

fn tracking_exists(name: &str, path: &str) -> bool {
    let (_, out) = git::capture(&git::g(&["git", "-C", path, "for-each-ref", "--format=%(refname:short)", &format!("refs/remotes/*/{name}")]));
    !out.is_empty()
}

pub fn list(path: &str, include_remote: bool, limit: i64) {
    git::require_repo(path);
    let rows = git::branches_info(path, include_remote);
    if rows.is_empty() {
        console::error("还没有分支 (仓库没有提交)");
    }
    let mut table = console::Table::new(&["", "分支", "上游", "同步", "最近提交", "说明"])
        .title(&format!("分支 {} 个{}", rows.len(), if include_remote { " (含远端跟踪)" } else { "" }));
    for row in rows.iter().take(limit.max(1) as usize) {
        let sync = if row.upstream.is_empty() {
            ("未关联".to_string(), console::S::Dim)
        } else if row.track == "[gone]" {
            ("上游已删除".into(), console::S::Warn)
        } else if row.ahead > 0 || row.behind > 0 {
            (format!("↑{} ↓{}", row.ahead, row.behind), console::S::Num)
        } else {
            ("一致".into(), console::S::Ok)
        };
        table.row(vec![
            (if row.head { "*" } else { "" }.into(), console::S::Ok),
            (row.name.clone(), console::S::Key),
            (if row.upstream.is_empty() { "-".into() } else { row.upstream.clone() }, console::S::Normal),
            sync,
            (format!("{} {}", row.sha, row.date), console::S::Dim),
            (row.subject.chars().take(40).collect(), console::S::Normal),
        ]);
    }
    table.print();
    console::info("切换: gitx switch <分支>   |   新建: gitx branch new <分支>   |   清理: gitx tidy --prune");
}

pub fn create(name: &str, start: &str, switch: bool, path: &str) {
    git::require_repo(path);
    if name.is_empty() {
        console::error("用法: gitx branch new <分支名> [--from <起点>] [--switch]");
    }
    if git::local_branch_exists(name, path) {
        console::error(&format!("分支已存在: {name} (切换: gitx switch {name})"));
    }
    let mut args = vec!["git".to_string(), "-C".into(), path.into(), "branch".into(), name.into()];
    if !start.is_empty() {
        args.push(start.into());
    }
    let (code, _, err) = git::capture_stdout_stderr(&args);
    if code != 0 {
        console::error(&format!("新建分支失败: {err}"));
    }
    console::done(&format!("已新建分支: {name}{}", if start.is_empty() { format!(" (起点 {})", head_text(path)) } else { format!(" (起点 {start})") }));
    if switch {
        do_switch(name, false, false, false, path);
    }
}

pub fn do_switch(name: &str, create: bool, force: bool, detach: bool, path: &str) {
    git::require_repo(path);
    if name.is_empty() {
        console::error("用法: gitx switch <分支> [-c 新建] [-f 强制] [--detach]");
    }
    let before = git::current_branch(path);
    let mut args = vec!["git".to_string(), "-C".into(), path.into(), "switch".into()];
    if create {
        args.extend(["-c".into(), name.into()]);
    } else {
        if detach {
            args.push("--detach".into());
        } else if force {
            args.push("--force".into());
        }
        if name != "-" && !detach && !git::local_branch_exists(name, path) && !tracking_exists(name, path) {
            console::error(&format!(
                "没有分支 {name}\n  新建并切换: gitx switch -c {name}\n  切到某次提交: gitx switch --detach {name}   (也可用标签 / 哈希)"
            ));
        }
        args.push(name.into());
    }
    let (code, _, err) = git::capture_stdout_stderr(&args);
    if code != 0 {
        console::error(&format!("切换失败: {err}\n提示: 有未提交改动时先 gitx stash, 或加 -f 强制切换"));
    }
    let now = git::current_branch(path);
    if create {
        console::done(&format!("已新建并切换到: {}", if now.is_empty() { name } else { &now }));
    } else {
        console::done(&format!("已切换: {} -> {}", if before.is_empty() { "?" } else { &before }, if now.is_empty() { format!("{name} (游离 HEAD)") } else { now.clone() }));
    }
    let (behind, ahead) = git::behind_ahead(path);
    if behind > 0 {
        console::warn(&format!("当前分支落后远端 {behind} 个提交 (gitx pull 拉取)"));
    } else if ahead > 0 {
        console::info(&format!("当前分支领先远端 {ahead} 个提交 (gitx push 推送)"));
    }
}

pub fn rename(old: &str, new: &str, path: &str) {
    git::require_repo(path);
    if new.is_empty() {
        console::error("用法: gitx branch rename [<旧名>] <新名>");
    }
    let label = if old.is_empty() { git::current_branch(path) } else { old.to_string() };
    if !old.is_empty() && !git::local_branch_exists(old, path) {
        console::error(&format!("没有分支: {old}"));
    }
    if git::local_branch_exists(new, path) {
        console::error(&format!("分支已存在: {new}"));
    }
    let mut args = vec!["git".to_string(), "-C".into(), path.into(), "branch".into(), "-m".into()];
    if !old.is_empty() {
        args.push(old.into());
    }
    args.push(new.into());
    let (code, _, err) = git::capture_stdout_stderr(&args);
    if code != 0 {
        console::error(&format!("重命名失败: {err}"));
    }
    console::done(&format!("已重命名: {label} -> {new}"));
}

pub fn delete(names: &[String], force: bool, remote: bool, yes: bool, path: &str) {
    git::require_repo(path);
    if names.is_empty() {
        console::error("用法: gitx branch delete <分支...> [--force] [--remote]");
    }
    let cfg = config::load();
    if remote {
        let rname = cfg.remote.clone();
        if git::remote_url(&rname, path).is_empty() {
            console::error(&format!("没有 {rname} 远程 (gitx push to <仓库地址> 关联)"));
        }
        let prefix = config::active_proxy(None, false, false, &cfg).unwrap_or(None);
        for name in names {
            if !git::remote_branch_exists(&rname, name, path, prefix.as_deref()) {
                console::warn(&format!("远端没有分支: {rname}/{name}"));
                continue;
            }
            console::step(&format!("删除远端分支 {rname}/{name}..."));
            let (code, err) = git::delete_remote_ref(path, &rname, &format!("refs/heads/{name}"));
            if code != 0 {
                console::error(&format!("删除失败: {rname}/{name} (受保护分支或网络问题)\n{err}"));
            }
            console::done(&format!("已删除远端分支: {rname}/{name}"));
        }
        return;
    }
    let current = git::current_branch(path);
    if names.contains(&current) {
        console::error(&format!("不能删除当前分支: {current} (先 gitx switch 到别的分支)"));
    }
    if force && !yes && !console::ask(&format!("-D 会强制删除 {} 个分支 (未合并的提交将丢失), 继续?", names.len()), false) {
        console::error("已取消");
    }
    for name in names {
        if !git::local_branch_exists(name, path) {
            console::warn(&format!("没有分支: {name}"));
            continue;
        }
        if git::delete_branch(name, path, force) {
            console::done(&format!("已删除分支: {name}"));
        } else {
            console::warn(&format!("分支 {name} 尚未合并, 未删除 (确认无误: gitx branch delete {name} --force)"));
        }
    }
}

pub fn upstream(branch: &str, set_to: &str, unset: bool, path: &str) {
    git::require_repo(path);
    let target = if branch.is_empty() { git::current_branch(path) } else { branch.to_string() };
    if target.is_empty() {
        console::error("无法确定分支 (仓库还没有提交)");
    }
    if !git::local_branch_exists(&target, path) {
        console::error(&format!("没有分支: {target}"));
    }
    if unset {
        let ok = Command::new("git").args(["-C", path, "branch", "--unset-upstream", &target]).output().map(|o| o.status.success()).unwrap_or(false);
        if !ok {
            console::error(&format!("{target} 没有上游分支"));
        }
        console::done(&format!("已取消 {target} 的上游关联"));
        return;
    }
    if !set_to.is_empty() {
        let (code, _, err) = git::capture_stdout_stderr(&git::g(&["git", "-C", path, "branch", &format!("--set-upstream-to={set_to}"), &target]));
        if code != 0 {
            console::error(&format!("设置上游失败: {err}\n提示: 先 gitx fetch 同步远端分支, 或检查名字"));
        }
        console::done(&format!("{target} 的上游已设为: {set_to}"));
        return;
    }
    let current = git::upstream_of(&target, path);
    if current.is_empty() {
        console::info(&format!("{target} 未关联上游"));
        console::hint(&format!("设置: gitx branch upstream {target} --set origin/{target}"));
        return;
    }
    let (behind, ahead) = git::diverge(&current, &target, path);
    let sync = if behind < 0 {
        "?".into()
    } else if behind == 0 && ahead == 0 {
        "与上游一致".into()
    } else {
        format!("领先 {ahead} | 落后 {behind}")
    };
    console::info(&format!("{target} -> {current}   ({sync})"));
}

pub fn merge(branch: &str, no_ff: bool, squash: bool, abort: bool, continue_: bool, path: &str) {
    git::require_commits(path);
    if abort || continue_ {
        let flag = if abort { "--abort" } else { "--continue" };
        let (code, _, err) = git::capture_stdout_stderr(&git::g(&["git", "-C", path, "merge", flag]));
        if code != 0 {
            console::error(&format!("merge {flag} 失败: {err}\n提示: 只有在合并冲突未解决时才需要 {flag}"));
        }
        console::done(if abort { "已中止合并, 恢复到合并前状态" } else { "合并已提交" });
        return;
    }
    if branch.is_empty() {
        console::error("用法: gitx merge <分支> [--no-ff] [--squash] [--abort]");
    }
    if !git::local_branch_exists(branch, path) && !tracking_exists(branch, path) && git::resolve_sha(branch, path).is_empty() {
        console::error(&format!("没有分支或提交: {branch} (先 gitx fetch 更新远端分支)"));
    }
    let current = git::current_branch(path);
    let (staged, modified, _, _) = git::status_counts(path);
    if staged + modified > 0 {
        console::warn(&format!("工作区有 {} 个未提交改动, 合并可能被拒 (先 gitx commit 或 gitx stash)", staged + modified));
    }
    let mut args = vec!["git".to_string(), "-C".into(), path.into(), "merge".into()];
    if no_ff {
        args.push("--no-ff".into());
    }
    if squash {
        args.push("--squash".into());
    }
    args.push(branch.into());
    console::step(&format!("合并 {branch} 到 {current}..."));
    let mut last = String::new();
    let mut ok = false;
    for _ in 0..3 {
        git::refresh_index(path);
        let (code, _, err) = git::capture_stdout_stderr(&args);
        last = err;
        if code == 0 {
            ok = true;
            break;
        }
        if !last.contains("stash failed") && !last.contains("储藏失败") {
            break;
        }
    }
    if !ok {
        let conflicts = git::status_counts(path).3;
        if conflicts > 0 {
            console::error(&format!(
                "合并产生 {conflicts} 个冲突文件\n  解决冲突后: gitx commit -m '合并'   (或原生 git add 后再 gitx commit)\n  放弃合并: gitx merge --abort"
            ));
        }
        console::error(&format!("合并失败: {last}"));
    }
    if squash {
        console::done(&format!("已把 {branch} 的改动合并进暂存区 (下一步: gitx commit -m '...')"));
    } else {
        console::done(&format!("已合并 {branch} 到 {current}"));
        console::info(&format!("现在 HEAD: {}", head_text(path)));
    }
}

pub fn rebase(onto: &str, interactive: bool, abort: bool, continue_: bool, skip: bool, path: &str) {
    git::require_commits(path);
    let flag = if abort { "--abort" } else if continue_ { "--continue" } else if skip { "--skip" } else { "" };
    if !flag.is_empty() {
        let (code, _, err) = git::capture_stdout_stderr(&git::g(&["git", "-C", path, "rebase", flag]));
        if code != 0 {
            console::error(&format!("变基 {flag} 失败: {err}\n提示: 只有在变基冲突未解决时才需要 {flag}"));
        }
        console::done(&format!("变基 {flag} 完成"));
        return;
    }
    if onto.is_empty() {
        console::error("用法: gitx rebase <目标> [--interactive] [--continue|--abort|--skip]");
    }
    let current = git::current_branch(path);
    console::step(&format!("把 {current} 变基到 {onto}..."));
    if interactive {
        let status = Command::new("git").args(["-C", path, "rebase", "--interactive", onto]).status();
        if !status.map(|s| s.success()).unwrap_or(false) {
            console::error("交互式变基未完成 (可 gitx rebase --abort 放弃)");
        }
        console::done("交互式变基完成");
        return;
    }
    let (code, _, err) = git::capture_stdout_stderr(&git::g(&["git", "-C", path, "rebase", onto]));
    if code != 0 {
        let conflicts = git::status_counts(path).3;
        if conflicts > 0 {
            console::error(&format!(
                "变基产生 {conflicts} 个冲突文件\n  解决后: gitx rebase --continue   (或 git add 后执行)\n  跳过本次: gitx rebase --skip      放弃: gitx rebase --abort"
            ));
        }
        console::error(&format!("变基失败: {err}"));
    }
    console::done(&format!("已把 {current} 变基到 {onto}"));
    console::info(&format!("现在 HEAD: {}", head_text(path)));
}

pub fn fetch(path: &str, prune: bool, all_remotes: bool, tags: bool, no_proxy: bool) {
    git::require_repo(path);
    if git::remote_names(path).is_empty() {
        console::error("没有远程仓库 (gitx push to <仓库地址> 关联)");
    }
    let cfg = config::load();
    let prefix = config::active_proxy(None, no_proxy, false, &cfg).unwrap_or(None);
    console::step(&format!("正在更新远端引用...{}", if prefix.is_some() { " [加速]" } else { "" }));
    let (ok, out) = git::fetch_remote_detail(path, &cfg.remote, prefix.as_deref(), prune, all_remotes, tags);
    if !ok {
        console::error(&format!("更新失败 (可尝试 --no-proxy 直连)\n{out}"));
    }
    console::done(&format!("远端引用已更新{}", if prune { " (已清理远端删除的分支)" } else { "" }));
    let (behind, ahead) = git::behind_ahead(path);
    if behind > 0 {
        console::info(&format!("当前分支落后远端 {behind} 个提交 (gitx pull 拉取)"));
    } else if ahead > 0 {
        console::info(&format!("当前分支领先远端 {ahead} 个提交"));
    }
}