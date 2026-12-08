//! 工作区: 克隆 GitHub 项目到指定目录, 并统一管理所有已克隆的仓库喵~

mod ops;

pub use ops::{each, find, info, list_spaces, list_repos, prune, remove, resolve_path, status, sync};

use crate::config;
use crate::console;
use crate::download;
use crate::git;
use crate::github;
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const DEFAULT_ROOT: &str = "~/gitx-workspaces";
pub const DEFAULT_SPACE: &str = "default";

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct RepoItem {
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub owner: String,
    #[serde(default)]
    pub repo: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub added: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Space {
    #[serde(default)]
    pub root: String,
    #[serde(default)]
    pub repos: BTreeMap<String, RepoItem>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Registry {
    #[serde(default = "default_version")]
    pub version: i64,
    #[serde(default = "default_name")]
    pub default: String,
    #[serde(default)]
    pub spaces: BTreeMap<String, Space>,
}

fn default_version() -> i64 {
    2
}

fn default_name() -> String {
    DEFAULT_SPACE.into()
}

pub fn registry_path() -> PathBuf {
    config::config_dir().join("workspaces.json")
}

fn default_root() -> String {
    let configured = config::load().workspace;
    let value = if configured.trim().is_empty() { DEFAULT_ROOT } else { configured.trim() };
    std::fs::canonicalize(config::expand_tilde(value)).unwrap_or_else(|_| PathBuf::from(config::expand_tilde(value))).to_string_lossy().into_owned()
}

fn space_root(name: &str, configured: &str) -> String {
    if !configured.is_empty() {
        return std::fs::canonicalize(config::expand_tilde(configured))
            .unwrap_or_else(|_| PathBuf::from(config::expand_tilde(configured)))
            .to_string_lossy()
            .into_owned();
    }
    if name == DEFAULT_SPACE {
        return default_root();
    }
    Path::new(&default_root()).join(name).to_string_lossy().into_owned()
}

pub fn normalize(mut data: Registry) -> Registry {
    if data.version != 2 && data.spaces.is_empty() {
        let mut space = Space { root: default_root(), repos: BTreeMap::new() };
        let _ = &mut space;
        data.spaces.insert(DEFAULT_SPACE.into(), space);
    }
    for (name, space) in data.spaces.iter_mut() {
        if space.root.is_empty() {
            space.root = space_root(name, "");
        }
    }
    data.spaces.entry(DEFAULT_SPACE.into()).or_insert_with(|| Space { root: default_root(), repos: BTreeMap::new() });
    if !data.spaces.contains_key(&data.default) {
        data.default = data.spaces.keys().next().cloned().unwrap_or_else(|| DEFAULT_SPACE.into());
    }
    data.version = 2;
    data
}

pub fn load_registry() -> Registry {
    let path = registry_path();
    let text = fs::read_to_string(&path).ok();
    let data = text
        .as_deref()
        .and_then(parse_registry)
        .unwrap_or_else(|| Registry {
            version: 2,
            default: DEFAULT_SPACE.into(),
            spaces: BTreeMap::from([(DEFAULT_SPACE.into(), Space { root: default_root(), repos: BTreeMap::new() })]),
        });
    let normalized = normalize(data);
    if !path.exists() {
        let _ = save_registry(&normalized);
    }
    normalized
}

fn parse_registry(text: &str) -> Option<Registry> {
    if let Ok(registry) = serde_json::from_str::<Registry>(text) {
        return Some(registry);
    }
    // 旧版单工作区清单: {repos: {...}} / {version:1, repos: {...}}
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let repos_value = value.get("repos")?.as_object()?;
    let mut repos = BTreeMap::new();
    for (key, item) in repos_value {
        if let Ok(repo) = serde_json::from_value::<RepoItem>(item.clone()) {
            repos.insert(key.clone(), repo);
        }
    }
    Some(Registry {
        version: 2,
        default: DEFAULT_SPACE.into(),
        spaces: BTreeMap::from([(DEFAULT_SPACE.into(), Space { root: default_root(), repos })]),
    })
}

pub fn save_registry(data: &Registry) -> Result<()> {
    let normalized = normalize(data.clone());
    let path = registry_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&path, serde_json::to_string_pretty(&normalized)?)?;
    let mut cfg = config::load();
    let root = normalized.spaces.get(&normalized.default).map(|s| s.root.clone()).unwrap_or_default();
    if cfg.workspace != root {
        cfg.workspace = root;
        config::save(&cfg)?;
    }
    Ok(())
}

pub fn space_name(flag: &str) -> String {
    if !flag.is_empty() {
        return flag.into();
    }
    if let Ok(env) = std::env::var("GITX_WS_SPACE") {
        if !env.trim().is_empty() {
            return env.trim().into();
        }
    }
    load_registry().default
}

pub fn get_space(name: &str, required: bool) -> (String, Space) {
    let chosen = space_name(name);
    let data = load_registry();
    if required && !data.spaces.contains_key(&chosen) {
        console::error(&format!(
            "没有工作区 {chosen:?} (现有: {})\n提示: 新建并切换: gitx ws use {chosen} [--root 目录]",
            data.spaces.keys().cloned().collect::<Vec<_>>().join(", ")
        ));
    }
    let space = data.spaces.get(&chosen).cloned().unwrap_or_else(|| Space { root: space_root(&chosen, ""), repos: BTreeMap::new() });
    (chosen, space)
}

pub fn root(name: &str) -> String {
    get_space(name, false).1.root
}

pub fn set_root(path: &str, name: &str) {
    let (chosen, _) = get_space(name, false);
    let value = std::fs::canonicalize(config::expand_tilde(path)).unwrap_or_else(|_| PathBuf::from(config::expand_tilde(path)));
    let _ = fs::create_dir_all(&value);
    let mut data = load_registry();
    let entry = data.spaces.entry(chosen.clone()).or_default();
    entry.root = value.to_string_lossy().into_owned();
    let _ = save_registry(&data);
    console::done(&format!("工作区 {chosen} 的根目录: {}", value.display()));
}

pub fn use_space(name: &str, dir: &str) {
    let mut data = load_registry();
    if !data.spaces.contains_key(name) {
        let root_path = if dir.is_empty() { space_root(name, "") } else { std::fs::canonicalize(config::expand_tilde(dir)).unwrap_or_else(|_| PathBuf::from(config::expand_tilde(dir))).to_string_lossy().into_owned() };
        let _ = fs::create_dir_all(&root_path);
        data.spaces.insert(name.into(), Space { root: root_path.clone(), repos: BTreeMap::new() });
        console::info(&format!("已新建工作区 {name}: {root_path}"));
    } else if !dir.is_empty() {
        if let Some(space) = data.spaces.get_mut(name) {
            space.root = std::fs::canonicalize(config::expand_tilde(dir)).unwrap_or_else(|_| PathBuf::from(config::expand_tilde(dir))).to_string_lossy().into_owned();
        }
    }
    data.default = name.into();
    let _ = save_registry(&data);
    let space = &data.spaces[name];
    console::done(&format!("默认工作区: {name} ({}, {} 个仓库)", space.root, space.repos.len()));
}

fn unique_name(repos: &BTreeMap<String, RepoItem>, name: &str) -> String {
    if !repos.contains_key(name) {
        return name.into();
    }
    let mut i = 2;
    while repos.contains_key(&format!("{name}-{i}")) {
        i += 1;
    }
    format!("{name}-{i}")
}

pub fn register(path: &str, owner: &str, repo: &str, url: &str, name: &str, space: &str) -> String {
    let mut data = load_registry();
    let chosen = space_name(space);
    let entry = data.spaces.entry(chosen).or_default();
    let absolute = fs::canonicalize(Path::new(path)).unwrap_or_else(|_| PathBuf::from(path)).to_string_lossy().into_owned();
    for (key, item) in entry.repos.iter_mut() {
        if item.path == absolute {
            if !owner.is_empty() { item.owner = owner.into(); }
            if !repo.is_empty() { item.repo = repo.into(); }
            if !url.is_empty() { item.url = url.into(); }
            let key = key.clone();
            let _ = save_registry(&data);
            return key;
        }
    }
    let base = if name.is_empty() { Path::new(&absolute).file_name().and_then(|s| s.to_str()).unwrap_or("repo") } else { name };
    let key = unique_name(&entry.repos, base);
    entry.repos.insert(key.clone(), RepoItem { path: absolute, owner: owner.into(), repo: repo.into(), url: url.into(), added: now_text() });
    let _ = save_registry(&data);
    key
}

fn now_text() -> String {
    let output = Command::new("date").arg("+%Y-%m-%d %H:%M:%S").output();
    output.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

pub fn describe(item: &RepoItem) -> String {
    if !item.owner.is_empty() && !item.repo.is_empty() {
        format!("{}/{}", item.owner, item.repo)
    } else {
        Path::new(&item.path).file_name().and_then(|s| s.to_str()).unwrap_or("").into()
    }
}

pub fn register_path(path: &str, name: &str, space: &str) -> String {
    let absolute = config::expand_tilde(path);
    let bare = git::capture(&git::g(&["git", "-C", &absolute, "rev-parse", "--is-bare-repository"])).1 == "true";
    if bare {
        console::error(&format!("{absolute} 是裸仓库 (bare), 不能作为工作区仓库"));
    }
    git::require_repo(&absolute);
    let cfg = config::load();
    let parsed = github::owner_repo(&git::remote_url(&cfg.remote, &absolute));
    let (owner, repo) = parsed.unwrap_or_default();
    let key = register(&absolute, &owner, &repo, "", name, space);
    console::done(&format!("已登记 {key}: {absolute}"));
    absolute
}

pub struct CloneOpts {
    pub depth: Option<i64>,
    pub branch: String,
    pub proxy: Option<String>,
    pub no_proxy: bool,
    pub submodules: bool,
    pub name: String,
    pub root_override: String,
    pub space: String,
}

pub fn clone(target: &str, dest: &str, opts: &CloneOpts) -> String {
    let chosen = space_name(&opts.space);
    if Path::new(target).is_dir() && dest.is_empty() {
        return register_path(target, &opts.name, &opts.space);
    }
    let info = match github::parse_url(target) {
        Ok(info) => info,
        Err(err) => {
            if target.starts_with("file://") || target.starts_with("git://") || target.starts_with("ssh://") || target.starts_with('/') || target.starts_with("./") || target.starts_with('~') || Path::new(target).is_dir() {
                return clone_local(target, dest, opts, &chosen);
            }
            console::error(&format!("{err}\n提示: 也支持 owner/repo 简写, 如 gitx ws cli/cli"));
        }
    };
    if info.mode != github::Mode::Repo {
        console::error(&format!("只支持整仓库链接 ({} 链接请用 gitx download)", info.mode.as_str()));
    }
    let base = if opts.root_override.is_empty() { root(&opts.space) } else { config::expand_tilde(&opts.root_override) };
    let path = if !dest.is_empty() {
        let p = PathBuf::from(config::expand_tilde(dest));
        if p.is_dir() && !p.ends_with(&info.repo) {
            p.join(&info.repo)
        } else {
            p
        }
    } else {
        Path::new(&base).join(if opts.name.is_empty() { &info.repo } else { &opts.name })
    };
    let path_str = path.to_string_lossy().into_owned();
    if path.is_dir() {
        if git::is_repo(&path_str) {
            let key = register(&path_str, &info.owner, &info.repo, &format!("https://github.com/{}/{}", info.owner, info.repo), if opts.name.is_empty() { &info.repo } else { &opts.name }, &chosen);
            console::info(&format!("目录已存在, 已登记为 {key}: {path_str}"));
            return path_str;
        }
        console::error(&format!("目标已存在且不是 git 仓库: {path_str}"));
    }
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let cfg = config::load();
    let prefix = config::active_proxy(opts.proxy.as_deref(), opts.no_proxy, false, &cfg).unwrap_or(None);
    let options = download::Options { depth: opts.depth.unwrap_or(0), branch: opts.branch.clone(), archive: false, extract: false, submodules: opts.submodules, resume: true };
    if let Err(err) = download::run(&info, &path_str, prefix.as_deref(), &options) {
        let _ = fs::remove_dir_all(&path);
        console::error(&format!("{err}"));
    }
    let key = register(&path_str, &info.owner, &info.repo, &format!("https://github.com/{}/{}", info.owner, info.repo), if opts.name.is_empty() { &info.repo } else { &opts.name }, &chosen);
    console::info(&format!("已登记为 {key}  |  进入: cd \"$(gitx ws path {key})\""));
    path_str
}

fn clone_local(source: &str, dest: &str, opts: &CloneOpts, chosen: &str) -> String {
    let src = if source.starts_with("file://") || source.starts_with("git://") || source.starts_with("ssh://") {
        source.to_string()
    } else {
        std::fs::canonicalize(config::expand_tilde(source)).unwrap_or_else(|_| PathBuf::from(config::expand_tilde(source))).to_string_lossy().into_owned()
    };
    let repo_name = Path::new(src.trim_end_matches('/')).file_name().and_then(|s| s.to_str()).unwrap_or("repo").trim_end_matches(".git").to_string();
    let base = if opts.root_override.is_empty() { root(&opts.space) } else { config::expand_tilde(&opts.root_override) };
    let path = if dest.is_empty() { Path::new(&base).join(if opts.name.is_empty() { &repo_name } else { &opts.name }) } else { PathBuf::from(config::expand_tilde(dest)) };
    let path_str = path.to_string_lossy().into_owned();
    if path.is_dir() && git::is_repo(&path_str) {
        console::info(&format!("目录已存在, 已登记: {path_str}"));
        return register_path(&path_str, if opts.name.is_empty() { &repo_name } else { &opts.name }, &opts.space);
    }
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let mut args = vec!["git".to_string(), "clone".into()];
    if let Some(depth) = opts.depth {
        if depth > 0 {
            args.extend(["--depth".into(), depth.to_string()]);
        }
    }
    if !opts.branch.is_empty() {
        args.extend(["--branch".into(), opts.branch.clone()]);
    }
    if opts.submodules {
        args.push("--recurse-submodules".into());
    }
    args.extend([src.clone(), path_str.clone()]);
    console::step(&format!("正在克隆 {src}"));
    if Command::new(&args[0]).args(&args[1..]).status().map(|s| !s.success()).unwrap_or(true) {
        let _ = fs::remove_dir_all(&path);
        console::error("克隆失败 (检查地址 / 权限)");
    }
    let key = register(&path_str, "", "", "", if opts.name.is_empty() { &repo_name } else { &opts.name }, chosen);
    console::done(&format!("完成! 已登记为 {key}: {path_str}"));
    path_str
}

pub fn use_or_show(name: &str, dir: &str) {
    if name.is_empty() {
        let data = load_registry();
        let space = data.spaces.get(&data.default).cloned().unwrap_or_default();
        console::info(&format!("默认工作区: {} ({}, {} 个仓库)", data.default, space.root, space.repos.len()));
        console::hint("切换: gitx ws use <名字> [目录]   |   全部工作区: gitx ws spaces");
        return;
    }
    use_space(name, dir);
}

pub fn create_space(name: &str, dir: &str, use_: bool) {
    let mut data = load_registry();
    let existed = data.spaces.contains_key(name);
    if existed && dir.is_empty() {
        console::error(&format!("工作区 {name:?} 已存在 ({})", data.spaces[name].root));
    }
    let root_path = if dir.is_empty() { space_root(name, "") } else { std::fs::canonicalize(config::expand_tilde(dir)).unwrap_or_else(|_| PathBuf::from(config::expand_tilde(dir))).to_string_lossy().into_owned() };
    let _ = fs::create_dir_all(&root_path);
    data.spaces.entry(name.into()).or_default().root = root_path.clone();
    if use_ {
        data.default = name.into();
    }
    let _ = save_registry(&data);
    console::done(&format!("工作区 {name} {}: {root_path}", if existed { "已存在, 根目录已更新" } else { "已新建" }));
    if use_ {
        console::done(&format!("默认工作区: {name}"));
    }
}

pub fn drop_space(name: &str, delete: bool, yes: bool) {
    let mut data = load_registry();
    if !data.spaces.contains_key(name) {
        console::error(&format!("没有工作区 {name:?}"));
    }
    if data.spaces.len() == 1 {
        console::error("只剩一个工作区, 不能删除 (可用 gitx ws rm 移除仓库)");
    }
    let repos = &data.spaces[name].repos;
    if !repos.is_empty() && delete {
        if !yes && !console::ask(&format!("确认删除 {name} 里的 {} 个目录?", repos.len()), false) {
            console::error("已取消");
        }
        for item in repos.values() {
            if Path::new(&item.path).is_dir() {
                let _ = fs::remove_dir_all(&item.path);
            }
        }
    }
    data.spaces.remove(name);
    if data.default == name {
        data.default = data.spaces.keys().next().cloned().unwrap_or_else(|| DEFAULT_SPACE.into());
    }
    let _ = save_registry(&data);
    console::done(&format!("已删除工作区 {name}{}", if delete { " (目录已删除)" } else { " (目录保留)" }));
    console::info(&format!("默认工作区: {}", data.default));
}

pub fn move_space(dest: &str, space: &str) {
    let chosen = space_name(space);
    let mut data = load_registry();
    let Some(current) = data.spaces.get(&chosen).cloned() else {
        console::error(&format!("没有工作区 {chosen:?}"));
    };
    let old_root = current.root.clone();
    let new_root = std::fs::canonicalize(config::expand_tilde(dest)).unwrap_or_else(|_| PathBuf::from(config::expand_tilde(dest)));
    if new_root.to_string_lossy() == old_root {
        console::info(&format!("工作区 {chosen} 已经在这里: {}", new_root.display()));
        return;
    }
    let _ = fs::create_dir_all(&new_root);
    let mut moved = 0;
    let mut skipped = 0;
    let mut updated = current.clone();
    for (key, item) in updated.repos.iter_mut() {
        let path = Path::new(&item.path);
        if !path.is_dir() {
            skipped += 1;
            continue;
        }
        let old = Path::new(&old_root);
        let Ok(rel) = path.strip_prefix(old) else {
            skipped += 1;
            continue;
        };
        let target = new_root.join(rel);
        if target.exists() {
            console::warn(&format!("目标已存在, 跳过 {key}: {}", target.display()));
            skipped += 1;
            continue;
        }
        if let Some(parent) = target.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if fs::rename(path, &target).is_ok() {
            item.path = target.to_string_lossy().into_owned();
            moved += 1;
        } else {
            skipped += 1;
        }
    }
    updated.root = new_root.to_string_lossy().into_owned();
    let _ = updated;
    data.spaces.insert(chosen.clone(), updated);
    let _ = save_registry(&data);
    console::done(&format!("工作区 {chosen} 已搬到 {}{}", new_root.display(), if skipped > 0 { format!(" (移动 {moved} 个仓库, 跳过 {skipped} 个)") } else { format!(" (移动 {moved} 个仓库)") }));
}

pub fn repo_brief(item: &RepoItem) -> String {
    let line = git::commit_brief("HEAD", &item.path);
    if line.is_empty() {
        return "-".into();
    }
    let parts: Vec<&str> = line.splitn(4, '|').collect();
    format!("{} {} {}", parts.first().copied().unwrap_or(""), parts.get(1).copied().unwrap_or(""), parts.get(3).copied().unwrap_or("").chars().take(32).collect::<String>())
}

