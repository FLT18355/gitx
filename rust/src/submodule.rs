//! 子模组: 添加 / 更新 / 查看 / 同步 / 删除 (拉取走加速) 喵~

use crate::config;
use crate::console;
use crate::git;
use std::fs;
use std::path::Path;
use std::process::Command;

fn run_with_proxy(args: &mut Vec<String>, path: &str, prefix: Option<&str>) -> i32 {
    let mut full = vec!["git".to_string(), "-C".into(), path.into()];
    full.extend(config::proxy_args(prefix));
    full.append(args);
    Command::new("git").args(&full[1..]).status().map(|s| s.code()).unwrap_or(Some(1)).unwrap_or(1)
}

fn uses_github(path: &str) -> bool {
    fs::read_to_string(Path::new(path).join(".gitmodules"))
        .map(|text| text.contains("github.com"))
        .unwrap_or(false)
}

pub fn add(url: &str, sub_path: &str, name: &str, branch: &str, depth: i64, force: bool, path: &str) {
    git::require_repo(path);
    let cfg = config::load();
    let prefix = config::active_proxy(None, false, false, &cfg).unwrap_or(None);
    let mut args = vec!["submodule".to_string(), "add".into()];
    if !name.is_empty() {
        args.extend(["--name".into(), name.into()]);
    }
    if !branch.is_empty() {
        args.extend(["--branch".into(), branch.into()]);
    }
    if depth > 0 {
        args.extend(["--depth".into(), depth.to_string()]);
    }
    if force {
        args.push("--force".into());
    }
    args.push(url.into());
    if !sub_path.is_empty() {
        args.push(sub_path.into());
    }
    console::step(&format!("添加子模组 {url}{}{}", if sub_path.is_empty() { String::new() } else { format!(" -> {sub_path}") }, if prefix.is_some() && url.contains("github.com") { " [加速]" } else { "" }));
    if run_with_proxy(&mut args, path, prefix.as_deref()) != 0 {
        console::error("添加子模组失败\n提示: 检查地址是否正确、路径是否已被占用");
    }
    console::done("子模组已添加 (已写入 .gitmodules, 记得随提交一起推送)");
}

pub fn update(paths: &[String], init: bool, remote: bool, depth: i64, jobs: i64, path: &str) {
    git::require_repo(path);
    let cfg = config::load();
    let prefix = config::active_proxy(None, false, false, &cfg).unwrap_or(None);
    let mut args = vec!["submodule".to_string(), "update".into(), "--recursive".into()];
    if init {
        args.push("--init".into());
    }
    if remote {
        args.push("--remote".into());
    }
    if depth > 0 {
        args.extend(["--depth".into(), depth.to_string()]);
    }
    if jobs > 0 {
        args.extend(["--jobs".into(), jobs.to_string()]);
    }
    args.extend(paths.iter().cloned());
    console::step(&format!("更新子模组{}{}", if paths.is_empty() { String::new() } else { format!(" ({})", paths.join(", ")) }, if prefix.is_some() && uses_github(path) { " [加速]" } else { "" }));
    if run_with_proxy(&mut args, path, prefix.as_deref()) != 0 {
        console::error("更新子模组失败\n提示: 用 gitx submodule status 查看状态, 或 --no-proxy 直连重试");
    }
    console::done("子模组已更新");
}

pub fn list(path: &str) {
    git::require_repo(path);
    let (code, out) = git::capture(&git::g(&["git", "-C", path, "submodule", "status", "--recursive"]));
    if code != 0 || out.is_empty() {
        console::info("没有子模组 (添加: gitx submodule add <链接> <路径>)");
        return;
    }
    let mut table = console::Table::new(&["状态", "提交", "子模组", "说明"]).title("子模组");
    for line in out.lines() {
        let mark = line.chars().next().unwrap_or(' ');
        let rest = if " +-U".contains(mark) { &line[mark.len_utf8()..] } else { line };
        let mut parts = rest.trim().splitn(3, char::is_whitespace);
        let sha = parts.next().unwrap_or("");
        let sub = parts.next().unwrap_or("");
        let note = parts.next().unwrap_or("").trim_matches(['(', ')']);
        let label = match mark {
            '+' => "提交不一致",
            '-' => "未初始化",
            'U' => "有冲突",
            _ => "已就绪",
        };
        table.row(vec![
            (label.into(), if label == "已就绪" { console::S::Ok } else { console::S::Warn }),
            (sha.chars().take(8).collect(), console::S::Num),
            (sub.into(), console::S::Normal),
            (note.into(), console::S::Dim),
        ]);
    }
    table.print();
    console::info("拉取: gitx submodule update   |   同步地址: gitx submodule sync");
}

pub fn sync(path: &str) {
    git::require_repo(path);
    let status = Command::new("git").args(["-C", path, "submodule", "sync", "--recursive"]).status();
    if !status.map(|s| s.success()).unwrap_or(false) {
        console::error("同步子模组地址失败");
    }
    console::done("子模组地址已同步");
}

fn module_name(sub_path: &str, path: &str) -> String {
    let (code, out) = git::capture(&git::g(&["git", "-C", path, "config", "-f", ".gitmodules", "--get-regexp", "^submodule\\..*\\.path$"]));
    if code != 0 {
        return String::new();
    }
    let want = sub_path.trim_matches('/');
    for line in out.lines() {
        if let Some((key, value)) = line.split_once(' ') {
            if value.trim().trim_matches('/') == want {
                return key.trim_start_matches("submodule.").trim_end_matches(".path").to_string();
            }
        }
    }
    String::new()
}

pub fn remove(sub_path: &str, yes: bool, path: &str) {
    git::require_repo(path);
    if sub_path.is_empty() {
        console::error("请给出子模组路径 (见 gitx submodule status)");
    }
    if !yes && !console::ask(&format!("删除子模组 {sub_path} (含 .gitmodules 条目与本地缓存)?"), false) {
        console::error("已取消");
    }
    let name = module_name(sub_path, path);
    let deinit = Command::new("git").args(["-C", path, "submodule", "deinit", "-f", "--", sub_path]).output();
    if !deinit.map(|o| o.status.success()).unwrap_or(false) {
        console::error(&format!("deinit 失败: {sub_path}"));
    }
    let rm = Command::new("git").args(["-C", path, "rm", "-f", "--", sub_path]).output();
    if !rm.map(|o| o.status.success()).unwrap_or(false) {
        console::error(&format!("git rm 失败: {sub_path}"));
    }
    if !name.is_empty() {
        let _ = fs::remove_dir_all(Path::new(path).join(".git").join("modules").join(name));
    }
    console::done(&format!("已删除子模组 {sub_path} (改动已暂存, 记得提交)"));
}