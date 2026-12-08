//! 暂存: 列表 / 保存 / 弹出 / 应用 / 删除 / 查看 / 清空喵~

use crate::console;
use crate::git;

pub fn list(path: &str, limit: i64) {
    git::require_repo(path);
    let (code, out) = git::capture(&git::g(&["git", "-C", path, "stash", "list", "--format=%gd%x00%cr%x00%gs"]));
    let lines: Vec<&str> = if code == 0 { out.lines().collect() } else { Vec::new() };
    if lines.is_empty() {
        console::info("没有暂存的改动");
        return;
    }
    let mut table = console::Table::new(&["序号", "时间", "说明"]).title(&format!("暂存 {} 条", lines.len()));
    for line in lines.iter().take(limit.max(1) as usize) {
        let parts: Vec<&str> = line.split('\0').collect();
        let note = parts.get(2).copied().unwrap_or("").trim_start_matches("On ").splitn(2, ": ").last().unwrap_or("");
        table.row(vec![
            (parts.first().copied().unwrap_or("").into(), console::S::Num),
            (parts.get(1).copied().unwrap_or("").into(), console::S::Dim),
            (note.into(), console::S::Normal),
        ]);
    }
    table.print();
    console::hint("恢复用 gitx stash pop  (查看详情: gitx stash show [序号])");
}

fn exists(index: i64, path: &str) -> bool {
    if index < 0 {
        return false;
    }
    let (code, out) = git::capture(&git::g(&["git", "-C", path, "stash", "list", "--format=%gd"]));
    code == 0 && (index as usize) < out.lines().count()
}

pub fn save(message: &str, include_untracked: bool, path: &str) {
    git::require_repo(path);
    let (code, out) = git::capture(&git::g(&["git", "-C", path, "status", "--porcelain"]));
    if code != 0 || out.trim().is_empty() {
        console::info("没有需要暂存的改动");
        return;
    }
    let changed = out.lines().filter(|l| !l.trim().is_empty()).count();
    let note = if message.is_empty() { "gitx 暂存" } else { message };
    let mut args = vec!["git".to_string(), "-C".into(), path.into(), "stash".into(), "push".into(), "-m".into(), note.into()];
    if include_untracked {
        args.push("-u".into());
    }
    let (code, _, err) = git::capture_stdout_stderr(&args);
    if code != 0 {
        console::error(&format!("暂存失败: {err}"));
    }
    console::done(&format!("已暂存改动: {note} (共 {changed} 处){}", if include_untracked { " [含未跟踪文件]" } else { "" }));
    console::hint("恢复用 gitx stash pop  (查看列表: gitx stash list)");
}

fn restore(action: &str, index: i64, path: &str) {
    git::require_repo(path);
    if !exists(index, path) {
        console::error(&format!("没有 stash@{{{index}}} (查看列表: gitx stash list)"));
    }
    let (code, _, err) = git::capture_stdout_stderr(&git::g(&["git", "-C", path, "stash", action, &format!("stash@{{{index}}}")]));
    if code != 0 {
        console::error(&format!("恢复 stash@{{{index}}} 失败: {err}"));
    }
    console::done(&format!("{}: stash@{{{index}}}", if action == "pop" { "已弹出并恢复" } else { "已应用" }));
    if action != "pop" {
        console::hint(&format!("不再需要可删除: gitx stash drop {index}"));
    }
}

pub fn pop(index: i64, path: &str) {
    restore("pop", index, path);
}

pub fn apply(index: i64, path: &str) {
    restore("apply", index, path);
}

pub fn drop_stash(index: i64, yes: bool, path: &str) {
    git::require_repo(path);
    if !exists(index, path) {
        console::error(&format!("没有 stash@{{{index}}} (查看列表: gitx stash list)"));
    }
    if !yes && !console::ask(&format!("删除 stash@{{{index}}}?"), false) {
        console::error("已取消");
    }
    let (code, _, err) = git::capture_stdout_stderr(&git::g(&["git", "-C", path, "stash", "drop", &format!("stash@{{{index}}}")]));
    if code != 0 {
        console::error(&format!("删除失败: {err}"));
    }
    console::done(&format!("已删除: stash@{{{index}}}"));
}

pub fn show(index: i64, patch: bool, path: &str) {
    git::require_repo(path);
    if !exists(index, path) {
        console::error(&format!("没有 stash@{{{index}}} (查看列表: gitx stash list)"));
    }
    let args = if patch {
        git::g(&["git", "-C", path, "stash", "show", "-p", "--color=never", &format!("stash@{{{index}}}")])
    } else {
        git::g(&["git", "-C", path, "stash", "show", "--stat", &format!("stash@{{{index}}}")])
    };
    let (code, out) = git::capture(&args);
    if code != 0 || out.is_empty() {
        console::info(&format!("stash@{{{index}}} 没有可显示的改动"));
        return;
    }
    console::print(&out);
}

pub fn clear(yes: bool, path: &str) {
    git::require_repo(path);
    if !exists(0, path) {
        console::info("没有暂存的改动");
        return;
    }
    if !yes && !console::ask("清空全部暂存?", false) {
        console::error("已取消");
    }
    let (code, _, err) = git::capture_stdout_stderr(&git::g(&["git", "-C", path, "stash", "clear"]));
    if code != 0 {
        console::error(&format!("清空失败: {err}"));
    }
    console::done("已清空全部暂存");
}