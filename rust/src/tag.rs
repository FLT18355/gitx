//! 标签: 列表 / 新建 / 删除 / 推送喵~

use crate::config;
use crate::console;
use crate::git;
use std::process::Command;

fn tag_exists(name: &str, path: &str) -> bool {
    git::capture(&git::g(&["git", "-C", path, "rev-parse", "-q", "--verify", &format!("refs/tags/{name}")])).0 == 0
}

pub fn list(path: &str, pattern: &str, limit: i64) {
    git::require_repo(path);
    let fmt = "%(refname:short)%00%(objecttype)%00%(creatordate:relative)%00%(*objectname:short)%00%(objectname:short)%00%(subject)";
    let refname = if pattern.is_empty() { "refs/tags".to_string() } else { format!("refs/tags/{pattern}*") };
    let (code, out) = git::capture(&git::g(&["git", "-C", path, "for-each-ref", "--sort=-creatordate", &format!("--format={fmt}"), &refname]));
    let lines: Vec<&str> = if code == 0 { out.lines().collect() } else { Vec::new() };
    if lines.is_empty() {
        console::info("还没有标签 (创建: gitx tag new v1.0.0)");
        return;
    }
    let mut table = console::Table::new(&["标签", "类型", "时间", "提交", "说明"]).title(&format!("标签 {} 个", lines.len()));
    for line in lines.iter().take(limit.max(1) as usize) {
        let parts: Vec<&str> = line.split('\0').collect();
        let get = |i: usize| parts.get(i).copied().unwrap_or("");
        let kind = if get(1) == "tag" { "附注" } else { "轻量" };
        let commit = if get(3).is_empty() { get(4) } else { get(3) };
        table.row(vec![
            (get(0).into(), console::S::Key),
            (kind.into(), if get(1) == "tag" { console::S::Ok } else { console::S::Normal }),
            (get(2).into(), console::S::Dim),
            (commit.into(), console::S::Num),
            (get(5).into(), console::S::Normal),
        ]);
    }
    table.print();
    console::hint("推送: gitx tag push <标签>   |   删除: gitx tag delete <标签>");
}

pub fn create(name: &str, message: &str, annotated: bool, path: &str) {
    git::require_repo(path);
    if name.is_empty() {
        console::error("用法: gitx tag new <名称> [-m 说明] [--annotated]");
    }
    if tag_exists(name, path) {
        console::error(&format!("标签已存在: {name} (删除: gitx tag delete {name})"));
    }
    let mut args = vec!["git".to_string(), "-C".into(), path.into()];
    let note = if message.is_empty() { name.to_string() } else { message.to_string() };
    if !message.is_empty() || annotated {
        args.extend(["tag".into(), "-a".into(), name.into(), "-m".into(), note]);
    } else {
        args.extend(["tag".into(), name.into()]);
    }
    let (code, _, err) = git::capture_stdout_stderr(&args);
    if code != 0 {
        console::error(&format!("新建标签失败: {err}"));
    }
    let kind = if message.is_empty() && !annotated { "轻量标签" } else { "附注标签" };
    console::done(&format!("已新建{kind}: {name}"));
    console::hint(&format!("推送: gitx tag push {name}"));
}

pub fn delete(names: &[String], remote: bool, yes: bool, path: &str) {
    git::require_repo(path);
    if names.is_empty() {
        console::error("用法: gitx tag delete <标签...> [--remote] [--yes]");
    }
    if remote && git::remote_url("origin", path).is_empty() {
        console::error("没有 origin 远程 (gitx push to <仓库地址> 关联)");
    }
    let existing: Vec<&String> = names.iter().filter(|name| tag_exists(name, path)).collect();
    for name in names {
        if !tag_exists(name, path) {
            console::warn(&format!("没有标签: {name}"));
        }
    }
    if existing.is_empty() {
        console::info("没有可删除的标签");
        return;
    }
    if !yes && !console::ask(&format!("删除 {} 个{}标签: {}?", existing.len(), if remote { "远端" } else { "" }, existing.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")), false) {
        console::error("已取消");
    }
    if remote {
        let refs: Vec<String> = existing.iter().map(|s| (*s).clone()).collect();
        let (code, err) = git::refspec_push(path, "origin", &[], &refs, false, false);
        if code != 0 {
            console::error(&format!("删除远端标签失败: {err}"));
        }
        console::done(&format!("已删除远端标签 {} 个: {}", existing.len(), existing.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")));
        return;
    }
    let mut removed = 0;
    for name in &existing {
        if Command::new("git").args(["-C", path, "tag", "-d", name]).output().map(|o| o.status.success()).unwrap_or(false) {
            removed += 1;
        } else {
            console::warn(&format!("删除标签失败: {name}"));
        }
    }
    console::done(&format!("已删除本地标签 {removed} 个: {}", existing.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")));
}

pub fn push(names: &[String], remote: &str, path: &str) {
    git::require_repo(path);
    let remote = if remote.is_empty() { config::load().remote } else { remote.into() };
    if git::remote_url(&remote, path).is_empty() {
        console::error(&format!("没有 {remote} 远程 (gitx push to <仓库地址> 关联)"));
    }
    if names.is_empty() {
        let (code, err) = git::refspec_push(path, &remote, &[], &[], true, false);
        if code != 0 {
            console::error(&format!("推送标签失败: {err}\n  推送直连, 请检查网络或 gitx doctor"));
        }
        console::done(&format!("已推送 全部标签 到 {remote}"));
        return;
    }
    let valid: Vec<&String> = names.iter().filter(|name| tag_exists(name, path)).collect();
    for name in names {
        if !tag_exists(name, path) {
            console::warn(&format!("没有标签: {name}"));
        }
    }
    if valid.is_empty() {
        console::error("没有可推送的标签");
    }
    let refs: Vec<String> = valid.iter().map(|s| format!("refs/tags/{s}")).collect();
    let (code, err) = git::refspec_push(path, &remote, &refs, &[], false, false);
    if code != 0 {
        console::error(&format!("推送标签失败: {err}\n  推送直连, 请检查网络或 gitx doctor"));
    }
    console::done(&format!("已推送 {} 到 {remote}", valid.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")));
}