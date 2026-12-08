//! git 命令封装: 捕获输出 / 仓库状态 / 加速参数 / 推送直连喵~

use crate::config;
use crate::console;
use std::io::Write;
use std::process::{Command, Stdio};

pub fn run(args: &[String]) -> i32 {
    match Command::new("git").args(args).status() {
        Ok(status) => status.code().unwrap_or(1),
        Err(_) => {
            eprintln!("gitx: 未找到 git, 请先安装 git 并确保在 PATH 中");
            127
        }
    }
}

pub fn run_interactive(args: &[String]) -> i32 {
    match Command::new("git").args(args).stdin(Stdio::inherit()).stdout(Stdio::inherit()).stderr(Stdio::inherit()).status() {
        Ok(status) => status.code().unwrap_or(1),
        Err(_) => 127,
    }
}

pub fn capture(args: &[String]) -> (i32, String) {
    match Command::new(args[0].as_str()).args(&args[1..]).output() {
        Ok(output) => (
            output.status.code().unwrap_or(1),
            String::from_utf8_lossy(&output.stdout).trim().to_string(),
        ),
        Err(_) => (127, String::new()),
    }
}

pub fn capture_raw(args: &[String]) -> (i32, String) {
    match Command::new(args[0].as_str()).args(&args[1..]).output() {
        Ok(output) => (
            output.status.code().unwrap_or(1),
            String::from_utf8_lossy(&output.stdout).to_string(),
        ),
        Err(_) => (127, String::new()),
    }
}

pub fn capture_stdout_stderr(args: &[String]) -> (i32, String, String) {
    match Command::new(args[0].as_str()).args(&args[1..]).output() {
        Ok(output) => (
            output.status.code().unwrap_or(1),
            String::from_utf8_lossy(&output.stdout).to_string(),
            String::from_utf8_lossy(&output.stderr).trim().to_string(),
        ),
        Err(_) => (127, String::new(), "未找到命令".into()),
    }
}

pub fn g(args: &[&str]) -> Vec<String> {
    args.iter().map(|s| s.to_string()).collect()
}

pub fn is_repo(path: &str) -> bool {
    capture(&g(&["git", "-C", path, "rev-parse", "--is-inside-work-tree"])).0 == 0
}

pub fn require_repo(path: &str) {
    if !is_repo(path) {
        console::error(&format!("{path} 不是 git 仓库"));
    }
}

pub fn has_commits(path: &str) -> bool {
    capture(&g(&["git", "-C", path, "rev-parse", "--verify", "HEAD"])).0 == 0
}

pub fn require_commits(path: &str) {
    require_repo(path);
    if !has_commits(path) {
        console::error("仓库还没有提交 (gitx push 一次就有历史了)");
    }
}

pub fn current_branch(path: &str) -> String {
    capture(&g(&["git", "-C", path, "branch", "--show-current"])).1
}

pub fn remote_url(name: &str, path: &str) -> String {
    capture(&g(&["git", "-C", path, "remote", "get-url", name])).1
}

pub fn remote_push_url(name: &str, path: &str) -> String {
    let (code, out) = capture(&g(&["git", "-C", path, "remote", "get-url", "--push", name]));
    if code == 0 { out } else { String::new() }
}

pub fn remote_names(path: &str) -> Vec<String> {
    capture(&g(&["git", "-C", path, "remote"]))
        .1
        .lines()
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

pub fn ensure_remote(name: &str, fetch_url: &str, push_url: Option<&str>, path: &str) -> bool {
    let cur_fetch = remote_url(name, path);
    let cur_push = remote_push_url(name, path);
    let want_push = push_url.unwrap_or(fetch_url);
    if cur_fetch == fetch_url && cur_push == want_push {
        return false;
    }
    if !cur_fetch.is_empty() {
        let _ = Command::new("git").args(["-C", path, "remote", "remove", name]).status();
    }
    let _ = Command::new("git").args(["-C", path, "remote", "add", name, fetch_url]).status();
    if !want_push.is_empty() && want_push != fetch_url {
        let _ = Command::new("git").args(["-C", path, "remote", "set-url", "--push", name, want_push]).status();
    }
    true
}

pub fn set_remote_urls(name: &str, fetch: &str, push: &str, path: &str) -> bool {
    let mut ok = Command::new("git")
        .args(["-C", path, "remote", "set-url", name, fetch])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !push.is_empty() && push != fetch {
        ok &= Command::new("git")
            .args(["-C", path, "remote", "set-url", "--push", name, push])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
    }
    ok
}

pub fn default_branch(url: &str) -> String {
    let (code, out) = capture(&g(&["git", "ls-remote", "--symref", url, "HEAD"]));
    if code != 0 {
        return String::new();
    }
    for line in out.lines() {
        if let Some(rest) = line.strip_prefix("ref:") {
            let refname = rest.trim().split('\t').next().unwrap_or("").trim();
            return refname.rsplit('/').next().unwrap_or("").to_string();
        }
    }
    String::new()
}

pub fn remote_branch_exists(remote: &str, branch: &str, path: &str, prefix: Option<&str>) -> bool {
    let mut args = vec!["git".into(), "-C".into(), path.into()];
    args.extend(config::proxy_args(prefix));
    args.extend(["ls-remote".into(), "--heads".into(), remote.into(), branch.into()]);
    let (code, out) = capture(&args);
    code == 0 && !out.is_empty()
}

pub fn set_upstream(remote: &str, branch: &str, path: &str) -> bool {
    Command::new("git")
        .args(["-C", path, "branch", &format!("--set-upstream-to={remote}/{branch}"), branch])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn upstream_of(refname: &str, path: &str) -> String {
    let (code, out) = capture(&g(&[
        "git", "-C", path, "rev-parse", "--abbrev-ref", "--symbolic-full-name",
        &format!("{refname}@{{upstream}}"),
    ]));
    if code == 0 { out } else { String::new() }
}

pub fn has_upstream(path: &str) -> bool {
    capture(&g(&["git", "-C", path, "rev-parse", "--abbrev-ref", "@{upstream}"])).0 == 0
}

pub fn commit_count(path: &str) -> i64 {
    let (code, out) = capture(&g(&["git", "-C", path, "rev-list", "--count", "HEAD"]));
    if code == 0 { out.parse().unwrap_or(0) } else { 0 }
}

pub fn resolve_sha(refname: &str, path: &str) -> String {
    let (code, out) = capture(&g(&["git", "-C", path, "rev-parse", refname]));
    if code == 0 { out } else { String::new() }
}

pub fn commit_brief(refname: &str, path: &str) -> String {
    let (code, out) = capture(&g(&["git", "-C", path, "log", "-1", "--pretty=format:%h|%ar|%an|%s", refname]));
    if code == 0 { out } else { String::new() }
}

pub fn status_counts(path: &str) -> (i64, i64, i64, i64) {
    let (code, out) = capture_raw(&g(&["git", "-C", path, "status", "--porcelain"]));
    if code != 0 {
        return (0, 0, 0, 0);
    }
    let (mut staged, mut modified, mut untracked, mut conflicts) = (0, 0, 0, 0);
    for line in out.lines() {
        if line.len() < 2 {
            continue;
        }
        let chars: Vec<char> = line.chars().collect();
        let (x, y) = (chars[0], chars[1]);
        if x == '?' || y == '?' {
            untracked += 1;
        } else if x == 'U' || y == 'U' || (x == 'A' && y == 'A') || (x == 'D' && y == 'D') {
            conflicts += 1;
        } else {
            if x != ' ' && x != '!' {
                staged += 1;
            }
            if y != ' ' && y != '!' {
                modified += 1;
            }
        }
    }
    (staged, modified, untracked, conflicts)
}

pub fn diverge(upstream: &str, refname: &str, path: &str) -> (i64, i64) {
    let (code, out) = capture(&g(&[
        "git", "-C", path, "rev-list", "--left-right", "--count",
        &format!("{upstream}...{refname}"),
    ]));
    if code != 0 {
        return (-1, -1);
    }
    let parts: Vec<&str> = out.split_whitespace().collect();
    if parts.len() != 2 {
        return (-1, -1);
    }
    (parts[0].parse().unwrap_or(-1), parts[1].parse().unwrap_or(-1))
}

pub fn behind_ahead(path: &str) -> (i64, i64) {
    diverge("@{upstream}", "HEAD", path)
}

pub fn local_branch_exists(name: &str, path: &str) -> bool {
    capture(&g(&[
        "git", "-C", path, "show-ref", "--verify", "--quiet",
        &format!("refs/heads/{name}"),
    ]))
    .0 == 0
}

pub fn refresh_index(path: &str) {
    let _ = Command::new("git")
        .args(["-C", path, "update-index", "-q", "--refresh"])
        .output();
}

pub fn pull_capture(path: &str, rebase: bool, prefix: Option<&str>) -> (bool, String) {
    let mut args = vec!["git".into(), "-C".into(), path.into()];
    args.extend(config::proxy_args(prefix));
    args.extend([
        "pull".into(),
        if rebase { "--rebase".into() } else { "--no-rebase".into() },
    ]);
    refresh_index(path);
    let (code, out, err) = capture_stdout_stderr(&args);
    (code == 0, if err.is_empty() { out } else { err })
}

pub fn fetch_remote_detail(
    path: &str,
    remote: &str,
    prefix: Option<&str>,
    prune: bool,
    all_remotes: bool,
    tags: bool,
) -> (bool, String) {
    let mut args = vec!["git".into(), "-C".into(), path.into()];
    args.extend(config::proxy_args(prefix));
    args.push("fetch".into());
    if all_remotes {
        args.push("--all".into());
    } else {
        args.push(remote.into());
    }
    if prune {
        args.push("--prune".into());
    }
    if tags {
        args.push("--tags".into());
    }
    let (code, out, err) = capture_stdout_stderr(&args);
    (code == 0, if err.is_empty() { out } else { err })
}

fn push_override(path: &str, remote: &str) -> Option<String> {
    let fetch = remote_url(remote, path);
    let m = github_owner_repo_simple(&fetch)?;
    if config::installed_prefix(path).is_empty() {
        return None;
    }
    let (code, out) = capture(&g(&["git", "-C", path, "config", "--get-all", &format!("remote.{remote}.pushurl")]));
    if code == 0 && !out.trim().is_empty() {
        return None;
    }
    Some(format!("remote.{remote}.pushurl=git@github.com:{}/{}.git", m.0, m.1))
}

fn github_owner_repo_simple(url: &str) -> Option<(String, String)> {
    let re = regex_lite_find(url, "https://github.com/")?;
    let rest = &url[re + "https://github.com/".len()..];
    let rest = rest.trim_end_matches('/').trim_end_matches(".git");
    let mut parts = rest.split('/');
    Some((parts.next()?.to_string(), parts.next()?.to_string()))
}

// tiny helper: avoid a regex dependency for one match
fn regex_lite_find(text: &str, needle: &str) -> Option<usize> {
    text.rfind(needle)
}

pub fn github_push_url(url: &str, path: &str) -> String {
    if let Some((owner, repo)) = crate::github::owner_repo(url) {
        if !config::installed_prefix(path).is_empty() {
            return format!("git@github.com:{owner}/{repo}.git");
        }
        return format!("https://github.com/{owner}/{repo}.git");
    }
    url.to_string()
}

pub fn push(path: &str, remote: &str, branch: &str, force: bool) -> bool {
    let mut args = vec!["git".into(), "-C".into(), path.into()];
    if let Some(over) = push_override(path, remote) {
        args.push("-c".into());
        args.push(over);
    }
    args.push("push".into());
    if force {
        args.push("--force".into());
    }
    if branch.is_empty() {
        args.push(remote.into());
    } else {
        args.push(remote.into());
        args.push(branch.into());
    }
    Command::new(&args[0]).args(&args[1..]).status().map(|s| s.success()).unwrap_or(false)
}

pub fn refspec_push(
    path: &str,
    remote: &str,
    refs: &[String],
    delete_refs: &[String],
    tags_all: bool,
    force: bool,
) -> (i32, String) {
    let mut args = vec!["git".into(), "-C".into(), path.into()];
    if let Some(over) = push_override(path, remote) {
        args.push("-c".into());
        args.push(over);
    }
    args.push("push".into());
    if force {
        args.push("--force".into());
    }
    if tags_all {
        args.push("--tags".into());
    }
    args.push(remote.into());
    args.extend(refs.iter().cloned());
    for name in delete_refs {
        args.push(format!(":refs/tags/{name}"));
    }
    let (code, _out, err) = capture_stdout_stderr(&args);
    (code, err)
}

pub fn delete_remote_ref(path: &str, remote: &str, refname: &str) -> (i32, String) {
    let mut args = vec!["git".into(), "-C".into(), path.into()];
    if let Some(over) = push_override(path, remote) {
        args.push("-c".into());
        args.push(over);
    }
    args.extend(["push".into(), remote.into(), format!(":{refname}")]);
    let (code, _out, err) = capture_stdout_stderr(&args);
    (code, err)
}

pub fn apply_zh_config(scope: &str, path: &str) -> Vec<String> {
    let wanted = [
        ("core.quotepath", "false"),
        ("i18n.commitEncoding", "utf-8"),
        ("i18n.logOutputEncoding", "utf-8"),
        ("gui.encoding", "utf-8"),
    ];
    let (code, out) = capture(&g(&["git", "-C", path, "config", scope, "--list"]));
    let mut current = std::collections::HashMap::new();
    if code == 0 {
        for line in out.lines() {
            if let Some((k, v)) = line.split_once('=') {
                current.insert(k.trim().to_lowercase(), v.to_string());
            }
        }
    }
    let mut changed = Vec::new();
    for (key, value) in wanted {
        if current.get(&key.to_lowercase()).map(|s| s.as_str()) == Some(value) {
            continue;
        }
        let _ = Command::new("git")
            .args(["-C", path, "config", scope, key, value])
            .output();
        changed.push(key.to_string());
    }
    changed
}

pub struct BranchRow {
    pub name: String,
    pub upstream: String,
    pub track: String,
    pub head: bool,
    pub date: String,
    pub sha: String,
    pub subject: String,
    pub ahead: i64,
    pub behind: i64,
}

pub fn branches_info(path: &str, include_remote: bool) -> Vec<BranchRow> {
    let fmt = "%(refname:short)%00%(upstream:short)%00%(upstream:track)%00%(HEAD)%00%(committerdate:relative)%00%(objectname:short)%00%(subject)";
    let mut args = g(&["git", "-C", path, "for-each-ref", &format!("--format={fmt}"), "--sort=-committerdate", "refs/heads"]);
    if include_remote {
        args.push("refs/remotes".into());
    }
    let (code, out) = capture(&args);
    if code != 0 {
        return Vec::new();
    }
    let mut rows = Vec::new();
    for line in out.lines() {
        let parts: Vec<&str> = line.split('\0').collect();
        let get = |i: usize| parts.get(i).copied().unwrap_or("");
        let track = get(2);
        let mut ahead = 0;
        let mut behind = 0;
        for word in track.split([',', '[', ']']).map(str::trim) {
            if let Some(n) = word.strip_prefix("ahead ") {
                ahead = n.parse().unwrap_or(0);
            } else if let Some(n) = word.strip_prefix("behind ") {
                behind = n.parse().unwrap_or(0);
            }
        }
        rows.push(BranchRow {
            name: get(0).into(),
            upstream: get(1).into(),
            track: track.into(),
            head: get(3).trim() == "*",
            date: get(4).into(),
            sha: get(5).into(),
            subject: get(6).into(),
            ahead,
            behind,
        });
    }
    rows
}

pub fn graph_lines(limit: i64, all_refs: bool, path: &str) -> Vec<String> {
    let mut args = g(&[
        "git", "-C", path, "log", "--graph", "--oneline", "--decorate=short",
        "--color=never", "-n", &limit.to_string(),
    ]);
    if all_refs {
        args.push("--all".into());
    }
    let (code, out) = capture_raw(&args);
    if code == 0 { out.lines().map(str::to_string).collect() } else { Vec::new() }
}

pub struct RepoSize {
    pub loose: u64,
    pub pack: u64,
    pub garbage: u64,
    pub loose_objects: u64,
    pub pack_objects: u64,
    pub packs: u64,
}

pub fn repo_size(path: &str) -> RepoSize {
    let (_, out) = capture(&g(&["git", "-C", path, "count-objects", "-v"]));
    let mut data = std::collections::HashMap::new();
    for line in out.lines() {
        if let Some((k, v)) = line.split_once(": ") {
            if let Ok(n) = v.trim().parse::<u64>() {
                data.insert(k.trim().to_string(), n);
            }
        }
    }
    RepoSize {
        loose: data.get("size").copied().unwrap_or(0) * 1024,
        pack: data.get("size-pack").copied().unwrap_or(0) * 1024,
        garbage: data.get("size-garbage").copied().unwrap_or(0) * 1024,
        loose_objects: data.get("count").copied().unwrap_or(0),
        pack_objects: data.get("in-pack").copied().unwrap_or(0),
        packs: data.get("packs").copied().unwrap_or(0),
    }
}

pub fn merged_branches(path: &str) -> Vec<String> {
    let (code, out) = capture(&g(&[
        "git", "-C", path, "branch", "--merged", "HEAD", "--format=%(refname:short)",
    ]));
    if code != 0 {
        return Vec::new();
    }
    let current = current_branch(path);
    out.lines().filter(|s| !s.is_empty() && *s != current).map(str::to_string).collect()
}

pub fn delete_branch(name: &str, path: &str, force: bool) -> bool {
    Command::new("git")
        .args(["-C", path, "branch", if force { "-D" } else { "-d" }, name])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn gc(path: &str, aggressive: bool) -> bool {
    let mut args = g(&["git", "-C", path, "gc", "--prune=now"]);
    if aggressive {
        args.push("--aggressive".into());
    }
    Command::new("git").args(&args[1..]).status().map(|s| s.success()).unwrap_or(false)
}

pub fn exec_git(args: &[String]) -> i32 {
    match Command::new("git").args(args).status() {
        Ok(status) => status.code().unwrap_or(1),
        Err(_) => {
            eprintln!("gitx: 未找到 git, 请先安装 git 并确保在 PATH 中");
            127
        }
    }
}

pub fn write_stdin(text: &str) {
    let _ = std::io::stdout().write_all(text.as_bytes());
}