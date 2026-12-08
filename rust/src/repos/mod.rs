//! 我的仓库: 列出 / 查看 / 编辑 / 克隆 / 复刻 / 归档 / 删除 (交给 gh) 喵~

mod shell;

pub use shell::{edit_target, shell};

use crate::config;
use crate::console;
use crate::download;
use crate::gh;
use crate::github;
use serde_json::Value;
use std::fs;
use std::path::Path;

pub const LIST_FIELDS: &str = "nameWithOwner,description,visibility,isPrivate,isFork,isArchived,isTemplate,viewerHasStarred,viewerCanAdminister,stargazerCount,forkCount,primaryLanguage,homepageUrl,repositoryTopics,defaultBranchRef,hasIssuesEnabled,hasWikiEnabled,hasProjectsEnabled,hasDiscussionsEnabled,updatedAt,pushedAt,url";
pub const VIEW_FIELDS: &str = "nameWithOwner,description,visibility,isPrivate,isFork,isArchived,isTemplate,viewerHasStarred,viewerCanAdminister,stargazerCount,forkCount,primaryLanguage,homepageUrl,repositoryTopics,defaultBranchRef,hasIssuesEnabled,hasWikiEnabled,hasProjectsEnabled,hasDiscussionsEnabled,updatedAt,pushedAt,url,isInOrganization";

#[derive(Clone, Debug, Default)]
pub struct Filters {
    pub owner: String,
    pub limit: i64,
    pub visibility: String,
    pub language: String,
    pub topic: String,
    pub source: bool,
    pub forks: bool,
    pub archived: bool,
    pub no_archived: bool,
    pub keyword: String,
    pub fresh: bool,
}

fn gh_require() -> String {
    gh::require("管理仓库", "只读的仓库查询用 gitx stat / gitx search, 不需要 gh")
}

fn to_nwo(target: &str) -> String {
    let args = gh::repo_args(target);
    if args.len() == 2 { args[1].clone() } else { String::new() }
}

fn need_target(target: &str, what: &str) -> String {
    let nwo = to_nwo(target);
    if nwo.is_empty() {
        console::error(&format!("请给出仓库: gitx repos {what} <owner/repo>\n提示: 直接 gitx repos 可以挑一个"));
    }
    nwo
}

fn filter_args(filters: &Filters) -> Vec<String> {
    if filters.archived && filters.no_archived {
        console::error("--archived 与 --no-archived 只能选一个");
    }
    if filters.source && filters.forks {
        console::error("--source 与 --fork 只能选一个");
    }
    let mut args = Vec::new();
    if !filters.visibility.is_empty() { args.extend(["--visibility".into(), filters.visibility.clone()]); }
    if filters.source { args.push("--source".into()); }
    if filters.forks { args.push("--fork".into()); }
    if filters.archived { args.push("--archived".into()); }
    if filters.no_archived { args.push("--no-archived".into()); }
    if !filters.language.is_empty() { args.extend(["--language".into(), filters.language.clone()]); }
    if !filters.topic.is_empty() { args.extend(["--topic".into(), filters.topic.clone()]); }
    args
}

fn fetch_repos(filters: &Filters) -> Vec<Value> {
    let _ = filters.fresh;
    let gh = gh_require();
    let mut args = vec!["repo".to_string(), "list".into()];
    if !filters.owner.is_empty() { args.push(filters.owner.clone()); }
    args.extend(["-L".into(), filters.limit.max(1).to_string(), "--json".into(), LIST_FIELDS.into()]);
    args.extend(filter_args(filters));
    console::step(&format!("正在取{}仓库 (前 {} 个) ...", if filters.owner.is_empty() { "我的" } else { &filters.owner }, filters.limit.max(1)));
    let data = gh::json_out(&gh, &args, "列出仓库");
    data.as_array().cloned().unwrap_or_default()
}

fn search_repos(filters: &Filters) -> Vec<Value> {
    let gh = gh_require();
    let mut args = vec!["search".to_string(), "repos".into(), filters.keyword.clone(), "--owner".into(), if filters.owner.is_empty() { "@me".into() } else { filters.owner.clone() }, "-L".into(), filters.limit.max(1).to_string(), "--json".into(), "fullName,description,visibility,isPrivate,isFork,isArchived,stargazersCount,language,defaultBranch,homepage,updatedAt,pushedAt,url".into()];
    if !filters.visibility.is_empty() { args.extend(["--visibility".into(), filters.visibility.clone()]); }
    if !filters.language.is_empty() { args.extend(["--language".into(), filters.language.clone()]); }
    if !filters.topic.is_empty() { args.extend(["--topic".into(), filters.topic.clone()]); }
    if filters.archived { args.push("--archived=true".into()); }
    else if filters.no_archived { args.push("--archived=false".into()); }
    if filters.source { args.push("--include-forks=false".into()); }
    else if filters.forks { args.push("--include-forks=only".into()); }
    console::step(&format!("搜索{}仓库: {}", if filters.owner.is_empty() { "我的" } else { &filters.owner }, filters.keyword));
    let data = gh::json_out(&gh, &args, "搜索仓库");
    data.as_array().cloned().unwrap_or_default().into_iter().map(|item| {
        let lang = item.get("language").and_then(|v| v.as_str()).unwrap_or("");
        let branch = item.get("defaultBranch").and_then(|v| v.as_str()).unwrap_or("");
        serde_json::json!({
            "nameWithOwner": item.get("fullName").and_then(|v| v.as_str()).unwrap_or(""),
            "description": item.get("description").and_then(|v| v.as_str()).unwrap_or(""),
            "visibility": item.get("visibility").and_then(|v| v.as_str()).unwrap_or(""),
            "isPrivate": item.get("isPrivate").and_then(|v| v.as_bool()).unwrap_or(false),
            "isFork": item.get("isFork").and_then(|v| v.as_bool()).unwrap_or(false),
            "isArchived": item.get("isArchived").and_then(|v| v.as_bool()).unwrap_or(false),
            "isTemplate": false,
            "viewerHasStarred": false,
            "stargazerCount": item.get("stargazersCount").and_then(|v| v.as_i64()).unwrap_or(0),
            "primaryLanguage": if lang.is_empty() { Value::Null } else { serde_json::json!({"name": lang}) },
            "homepageUrl": item.get("homepage").and_then(|v| v.as_str()).unwrap_or(""),
            "defaultBranchRef": if branch.is_empty() { Value::Null } else { serde_json::json!({"name": branch}) },
            "repositoryTopics": [],
            "updatedAt": item.get("updatedAt").and_then(|v| v.as_str()).unwrap_or(""),
            "pushedAt": item.get("pushedAt").and_then(|v| v.as_str()).unwrap_or(""),
            "url": item.get("url").and_then(|v| v.as_str()).unwrap_or(""),
        })
    }).collect()
}

pub fn fetch(filters: &Filters) -> Vec<Value> {
    if filters.keyword.trim().is_empty() { fetch_repos(filters) } else { search_repos(filters) }
}

fn repo_table(repos: &[Value], title: &str) {
    let mut table = console::Table::new(&["仓库", "描述", "可见性", "★", "语言", "更新", "标记"]).title(title);
    for repo in repos {
        let lang = repo.get("primaryLanguage").and_then(|v| v.get("name")).and_then(|v| v.as_str()).unwrap_or("-");
        let mut marks = Vec::new();
        if repo.get("isArchived").and_then(|v| v.as_bool()).unwrap_or(false) { marks.push("已归档"); }
        if repo.get("isFork").and_then(|v| v.as_bool()).unwrap_or(false) { marks.push("复刻"); }
        if repo.get("isTemplate").and_then(|v| v.as_bool()).unwrap_or(false) { marks.push("模板"); }
        if repo.get("viewerHasStarred").and_then(|v| v.as_bool()).unwrap_or(false) { marks.push("已收藏"); }
        table.row(vec![
            (repo.get("nameWithOwner").and_then(|v| v.as_str()).unwrap_or("").into(), console::S::Key),
            (repo.get("description").and_then(|v| v.as_str()).unwrap_or("").chars().take(48).collect(), console::S::Normal),
            (repo.get("visibility").and_then(|v| v.as_str()).unwrap_or("-").to_lowercase(), console::S::Dim),
            (repo.get("stargazerCount").and_then(|v| v.as_i64()).unwrap_or(0).to_string(), console::S::Num),
            (lang.into(), console::S::Normal),
            (repo.get("updatedAt").and_then(|v| v.as_str()).unwrap_or("").chars().take(10).collect(), console::S::Dim),
            (if marks.is_empty() { "-".into() } else { marks.join("/") }, console::S::Warn),
        ]);
    }
    table.print();
}

pub fn list_repos(filters: &Filters, json_out: bool) {
    let repos = fetch(filters);
    if json_out {
        console::print(&serde_json::to_string_pretty(&repos).unwrap_or_default());
        return;
    }
    if repos.is_empty() {
        if !filters.keyword.is_empty() {
            console::info(&format!("没有匹配 {:?} 的仓库 (换个词试试)\n提示: 不带 -q 就是按最近推送列出前 -n 个", filters.keyword));
        } else {
            console::info("仓库 0 个 (换个过滤条件看看)\n提示: gitx repos list --no-archived --source 只看未归档的非复刻仓库");
        }
        return;
    }
    let title = if filters.keyword.is_empty() {
        format!("{}仓库 {} 个", if filters.owner.is_empty() { "我的" } else { &filters.owner }, repos.len())
    } else {
        format!("搜索 {:?}: {} 个", filters.keyword, repos.len())
    };
    repo_table(&repos, &title);
    let more = if repos.len() as i64 >= filters.limit { format!(" (只取了前 {} 个, 可能还有更多: 加大 -n 或 -q 关键词搜索)", filters.limit) } else { String::new() };
    console::info(&format!("进交互界面改设置: gitx repos   |   看某一个: gitx repos view <owner/repo>{more}"));
}

pub fn fetch_repo(target: &str) -> Value {
    let nwo = need_target(target, "view");
    let gh = gh_require();
    let repo = gh::json_out(&gh, &["repo".into(), "view".into(), nwo.clone(), "--json".into(), VIEW_FIELDS.into()], &format!("查看仓库 {nwo}"));
    if !repo.is_object() {
        console::error("仓库数据异常, 请稍后重试");
    }
    repo
}

pub fn view(target: &str, web: bool, json_out: bool) {
    let gh = gh_require();
    let nwo = to_nwo(target);
    let mut args = vec!["repo".to_string(), "view".into()];
    if !nwo.is_empty() { args.push(nwo.clone()); }
    if web {
        args.push("--web".into());
        gh::run(&gh, &args, "打开仓库网页");
        return;
    }
    args.extend(["--json".into(), VIEW_FIELDS.into()]);
    let repo = gh::json_out(&gh, &args, "查看仓库");
    if !repo.is_object() {
        console::error("仓库数据异常, 请稍后重试");
    }
    if json_out {
        console::print(&serde_json::to_string_pretty(&repo).unwrap_or_default());
        return;
    }
    show_settings(&repo);
    console::info(&format!("改设置: gitx repos edit {}   |   进交互式编辑界面: gitx repos", repo.get("nameWithOwner").and_then(|v| v.as_str()).unwrap_or("")));
}

pub fn show_settings(repo: &Value) {
    let nwo = repo.get("nameWithOwner").and_then(|v| v.as_str()).unwrap_or("");
    console::print(&format!("{}{}", console::paint(nwo, console::S::Key), if repo.get("isArchived").and_then(|v| v.as_bool()).unwrap_or(false) { console::paint("  已归档", console::S::Warn) } else { String::new() }));
    if let Some(url) = repo.get("url").and_then(|v| v.as_str()) {
        console::print(&console::paint(url, console::S::Dim));
    }
    let lang = repo.get("primaryLanguage").and_then(|v| v.get("name")).and_then(|v| v.as_str()).unwrap_or("-");
    let topics: Vec<&str> = repo.get("repositoryTopics").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|t| t.get("name").and_then(|v| v.as_str())).collect()).unwrap_or_default();
    let branch = repo.get("defaultBranchRef").and_then(|v| v.get("name")).and_then(|v| v.as_str()).unwrap_or("-");
    let mut table = console::Table::new(&["项", "当前值"]).title("仓库设置");
    table.row(vec![("描述".into(), console::S::Normal), (repo.get("description").and_then(|v| v.as_str()).unwrap_or("(空)").into(), console::S::Normal)]);
    table.row(vec![("主页".into(), console::S::Normal), (repo.get("homepageUrl").and_then(|v| v.as_str()).unwrap_or("(空)").into(), console::S::Normal)]);
    table.row(vec![("话题".into(), console::S::Normal), (if topics.is_empty() { "(无)".into() } else { topics.join(", ") }, console::S::Normal)]);
    table.row(vec![("可见性".into(), console::S::Normal), (repo.get("visibility").and_then(|v| v.as_str()).unwrap_or("-").to_lowercase(), console::S::Normal)]);
    table.row(vec![("默认分支".into(), console::S::Normal), (branch.into(), console::S::Normal)]);
    let mut features = Vec::new();
    for (field, zh) in [("hasIssuesEnabled", "议题"), ("hasWikiEnabled", "Wiki"), ("hasProjectsEnabled", "项目"), ("hasDiscussionsEnabled", "讨论")] {
        features.push(format!("{zh}{}", if repo.get(field).and_then(|v| v.as_bool()).unwrap_or(false) { "开" } else { "关" }));
    }
    table.row(vec![("功能".into(), console::S::Normal), (features.join(" / "), console::S::Normal)]);
    table.row(vec![("模板仓库".into(), console::S::Normal), ((if repo.get("isTemplate").and_then(|v| v.as_bool()).unwrap_or(false) { "是" } else { "否" }).to_string(), console::S::Normal)]);
    table.row(vec![("统计".into(), console::S::Normal), (format!("★ {} | fork {} | 语言 {}", repo.get("stargazerCount").and_then(|v| v.as_i64()).unwrap_or(0), repo.get("forkCount").and_then(|v| v.as_i64()).unwrap_or(0), lang), console::S::Normal)]);
    table.row(vec![("更新".into(), console::S::Normal), (repo.get("updatedAt").and_then(|v| v.as_str()).unwrap_or("-").chars().take(10).collect(), console::S::Dim)]);
    if !repo.get("viewerCanAdminister").and_then(|v| v.as_bool()).unwrap_or(true) {
        table.row(vec![("权限".into(), console::S::Normal), ("没有管理权限 (写操作会被 GitHub 拒绝)".into(), console::S::Warn)]);
    }
    table.print();
}

pub struct EditOpts<'a> {
    pub description: Option<&'a str>,
    pub homepage: Option<&'a str>,
    pub add_topics: &'a [String],
    pub remove_topics: &'a [String],
    pub visibility: &'a str,
    pub default_branch: &'a str,
    pub template: Option<bool>,
    pub features: &'a [(String, bool)],
}

pub fn edit_args(opts: &EditOpts) -> Vec<String> {
    let mut args = Vec::new();
    if let Some(description) = opts.description {
        args.extend(["--description".into(), description.into()]);
    }
    if let Some(homepage) = opts.homepage {
        args.extend(["--homepage".into(), homepage.into()]);
    }
    for topic in opts.add_topics { args.extend(["--add-topic".into(), topic.clone()]); }
    for topic in opts.remove_topics { args.extend(["--remove-topic".into(), topic.clone()]); }
    if !opts.visibility.is_empty() {
        args.extend(["--visibility".into(), opts.visibility.into(), "--accept-visibility-change-consequences".into()]);
    }
    if !opts.default_branch.is_empty() {
        args.extend(["--default-branch".into(), opts.default_branch.into()]);
    }
    if let Some(template) = opts.template {
        args.push(format!("--template={}", if template { "true" } else { "false" }));
    }
    for (field, enabled) in opts.features {
        let flag = match field.as_str() {
            "hasIssuesEnabled" => "--enable-issues",
            "hasWikiEnabled" => "--enable-wiki",
            "hasProjectsEnabled" => "--enable-projects",
            "hasDiscussionsEnabled" => "--enable-discussions",
            _ => continue,
        };
        args.push(format!("{flag}={}", if *enabled { "true" } else { "false" }));
    }
    args
}

pub fn edit(target: &str, opts: &EditOpts) -> bool {
    let gh = gh_require();
    let nwo = need_target(target, "edit");
    let args = edit_args(opts);
    if args.is_empty() {
        console::warn("没有要改的项");
        return false;
    }
    console::step(&format!("更新 {nwo} 的设置 ({} 个参数) ...", args.len()));
    let mut full = vec!["repo".to_string(), "edit".into(), nwo.clone()];
    full.extend(args);
    gh::run(&gh, &full, "修改仓库设置");
    console::done(&format!("{nwo} 已更新"));
    true
}

pub fn star(target: &str, on: bool) {
    let gh = gh_require();
    let nwo = need_target(target, "star");
    let args = vec!["api".to_string(), "-X".into(), if on { "PUT".into() } else { "DELETE".into() }, format!("/user/starred/{nwo}")];
    gh::run(&gh, &args, if on { "收藏仓库" } else { "取消收藏" });
    console::done(&format!("{nwo} 已{}", if on { "收藏" } else { "取消收藏" }));
}

pub fn rename(target: &str, new_name: &str) -> String {
    let gh = gh_require();
    let nwo = need_target(target, "rename");
    if new_name.is_empty() {
        console::error("请给出新名字: gitx repos rename <owner/repo> <新名字>");
    }
    let name = new_name.rsplit('/').next().unwrap_or(new_name);
    console::step(&format!("{nwo} 改名为 {name} ..."));
    gh::run(&gh, &["repo".into(), "rename".into(), name.into(), "--repo".into(), nwo.clone(), "--yes".into()], "改名");
    let owner = nwo.split('/').next().unwrap_or("");
    console::done(&format!("{nwo} 已改名为 {owner}/{name}"));
    format!("{owner}/{name}")
}

pub fn delete(target: &str, yes: bool) {
    let gh = gh_require();
    let nwo = need_target(target, "delete");
    if !yes && !console::ask(&format!("永久删除仓库 {nwo}? 此操作不可恢复"), false) {
        console::warn("已取消");
        return;
    }
    gh::run(&gh, &["repo".into(), "delete".into(), nwo.clone(), "--yes".into()], "删除仓库");
    console::done(&format!("{nwo} 已删除"));
}

pub fn archive(target: &str, archived: bool) {
    let gh = gh_require();
    let nwo = need_target(target, "archive");
    let action = if archived { "archive" } else { "unarchive" };
    gh::run(&gh, &["repo".into(), action.into(), nwo.clone()], if archived { "归档仓库" } else { "取消归档" });
    console::done(&format!("{nwo} 已{}", if archived { "归档" } else { "取消归档" }));
}

pub fn sync(target: &str, source: &str, branch: &str, force: bool) {
    let gh = gh_require();
    let nwo = need_target(target, "sync");
    let mut args = vec!["repo".to_string(), "sync".into(), nwo.clone()];
    if !source.is_empty() { args.extend(["--source".into(), to_nwo(source)]); }
    if !branch.is_empty() { args.extend(["--branch".into(), branch.into()]); }
    if force { args.push("--force".into()); }
    console::step(&format!("同步 {nwo}{} ...", if source.is_empty() { " (源 = 它的上游)".into() } else { format!(" (源 {source})") }));
    gh::run(&gh, &args, "同步仓库");
    console::done(&format!("{nwo} 已同步"));
}

pub fn set_default(target: &str) {
    let gh = gh_require();
    let nwo = need_target(target, "set-default");
    gh::run(&gh, &["repo".into(), "set-default".into(), nwo.clone()], "设置默认仓库");
    console::done(&format!("当前目录的默认仓库已设为 {nwo}"));
}

pub struct CreateOpts<'a> {
    pub visibility: &'a str,
    pub description: &'a str,
    pub homepage: &'a str,
    pub readme: bool,
    pub gitignore: &'a str,
    pub license: &'a str,
    pub template: &'a str,
    pub source: &'a str,
    pub push: bool,
    pub clone: bool,
    pub disable_issues: bool,
    pub disable_wiki: bool,
    pub team: &'a str,
}

pub fn create(name: &str, opts: &CreateOpts) {
    let gh = gh_require();
    if !opts.visibility.is_empty() && !["public", "private", "internal"].contains(&opts.visibility) {
        console::error("可见性只能是 public / private / internal");
    }
    let mut args = vec!["repo".to_string(), "create".into(), name.into()];
    if !opts.visibility.is_empty() { args.push(format!("--{}", opts.visibility)); }
    if !opts.description.is_empty() { args.extend(["--description".into(), opts.description.into()]); }
    if !opts.homepage.is_empty() { args.extend(["--homepage".into(), opts.homepage.into()]); }
    if opts.readme { args.push("--add-readme".into()); }
    if !opts.gitignore.is_empty() { args.extend(["--gitignore".into(), opts.gitignore.into()]); }
    if !opts.license.is_empty() { args.extend(["--license".into(), opts.license.into()]); }
    if !opts.template.is_empty() { args.extend(["--template".into(), to_nwo(opts.template)]); }
    if !opts.team.is_empty() { args.extend(["--team".into(), opts.team.into()]); }
    if !opts.source.is_empty() { args.extend(["--source".into(), opts.source.into()]); }
    if opts.push { args.push("--push".into()); }
    if opts.clone { args.push("--clone".into()); }
    if opts.disable_issues { args.push("--disable-issues".into()); }
    if opts.disable_wiki { args.push("--disable-wiki".into()); }
    console::step(&format!("新建仓库 {name}{} ...", if opts.visibility == "private" { " (私有)" } else { "" }));
    gh::run(&gh, &args, "新建仓库");
    console::done(&format!("{name} 已创建"));
}

pub struct ForkOpts<'a> {
    pub clone: bool,
    pub remote: bool,
    pub org: &'a str,
    pub fork_name: &'a str,
    pub default_branch_only: bool,
}

pub fn fork(target: &str, opts: &ForkOpts) {
    let gh = gh_require();
    let nwo = need_target(target, "fork");
    let mut args = vec!["repo".to_string(), "fork".into(), nwo.clone()];
    if opts.clone { args.push("--clone".into()); }
    if opts.remote { args.push("--remote".into()); }
    if !opts.org.is_empty() { args.extend(["--org".into(), opts.org.into()]); }
    if !opts.fork_name.is_empty() { args.extend(["--fork-name".into(), opts.fork_name.into()]); }
    if opts.default_branch_only { args.push("--default-branch-only".into()); }
    console::step(&format!("复刻 {nwo} ..."));
    gh::run(&gh, &args, "复刻仓库");
    console::done(&format!("{nwo} 已复刻"));
}

pub fn clone(target: &str, dest: &str, depth: i64) {
    let gh = gh_require();
    let nwo = need_target(target, "clone");
    let name = nwo.rsplit('/').next().unwrap_or("repo");
    let base = if dest.is_empty() { config::default_dest(&config::load()) } else { config::expand_tilde(dest) };
    let base = if base.is_empty() { ".".into() } else { base };
    let path = Path::new(&base).join(name);
    let path_str = path.to_string_lossy().into_owned();
    if path.exists() {
        console::error(&format!("目标已存在: {path_str}\n提示: 换个目录 (--dir) 或先删掉它"));
    }
    let repo = gh::json_out(&gh, &["repo".into(), "view".into(), nwo.clone(), "--json".into(), "visibility".into()], "查看仓库可见性");
    let private = repo.get("visibility").and_then(|v| v.as_str()).unwrap_or("public") != "public";
    if private {
        console::step(&format!("私有仓库 {nwo}: 交给 gh 克隆 (自带登录凭据, 不走加速镜像) ..."));
        gh::run(&gh, &["repo".into(), "clone".into(), nwo.clone(), path_str.clone()], "克隆仓库");
        console::done(&format!("完成! 已保存到: {}", fs::canonicalize(&path).unwrap_or(path).display()));
        return;
    }
    let cfg = config::load();
    let prefix = config::active_proxy(None, false, false, &cfg).unwrap_or(None);
    let info = github::RepoInfo { mode: github::Mode::Repo, owner: nwo.split('/').next().unwrap_or("").into(), repo: name.into(), ..Default::default() };
    let opts = download::Options { depth, ..Default::default() };
    if let Err(err) = download::run(&info, &path_str, prefix.as_deref(), &opts) {
        console::error(&format!("{err}"));
    }
}

pub fn pick_repo(filters: &Filters, message: &str) -> String {
    let repos = fetch(filters);
    if repos.is_empty() {
        console::error("没有仓库可挑 (换个过滤条件, 或用 -q 搜索)");
    }
    let labels: Vec<String> = repos.iter().map(|repo| {
        format!("{}  ★{}  {}", repo.get("nameWithOwner").and_then(|v| v.as_str()).unwrap_or(""), repo.get("stargazerCount").and_then(|v| v.as_i64()).unwrap_or(0), repo.get("description").and_then(|v| v.as_str()).unwrap_or(""))
    }).collect();
    match console::select(message, &labels) {
        Some(index) => repos[index].get("nameWithOwner").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        None => {
            console::warn("已取消");
            std::process::exit(0);
        }
    }
}

pub fn resolve(target: &str, filters: &Filters, what: &str) -> String {
    if !target.is_empty() {
        return need_target(target, what);
    }
    pick_repo(filters, "挑一个仓库")
}

pub fn starred_list(count: i64, owner: &str, sort: &str, order: &str, all_pages: bool, json_out: bool) {
    if !["created", "updated"].contains(&sort) {
        console::error(&format!("不支持的排序: {sort} (可选: created, updated)"));
    }
    let gh = gh_require();
    let mut items = Vec::new();
    let mut page = 1;
    loop {
        let endpoint = if owner.is_empty() { "user/starred".to_string() } else { format!("users/{owner}/starred") };
        let url = format!("{endpoint}?sort={sort}&direction={order}&per_page={}", if all_pages { 100 } else { count.max(1) });
        let mut args = vec!["api".to_string(), url];
        if page > 1 { args.extend(["--method".into(), "GET".into(), "-f".into(), format!("page={page}")]); }
        let data = gh::json_out(&gh, &args, "列出收藏");
        let batch = data.as_array().cloned().unwrap_or_default();
        let len = batch.len();
        items.extend(batch);
        if !all_pages || len == 0 || len < 100 {
            break;
        }
        page += 1;
        if page > 100 {
            break;
        }
    }
    if json_out {
        console::print(&serde_json::to_string_pretty(&items).unwrap_or_default());
        return;
    }
    if items.is_empty() {
        console::info("没有收藏的仓库");
        return;
    }
    let mut table = console::Table::new(&["仓库", "描述", "★", "语言", "更新"]).title(&format!("收藏 {} 个", items.len()));
    for repo in &items {
        table.row(vec![
            (repo.get("full_name").and_then(|v| v.as_str()).unwrap_or("").into(), console::S::Key),
            (repo.get("description").and_then(|v| v.as_str()).unwrap_or("").chars().take(48).collect(), console::S::Normal),
            (repo.get("stargazers_count").and_then(|v| v.as_i64()).unwrap_or(0).to_string(), console::S::Num),
            (repo.get("language").and_then(|v| v.as_str()).unwrap_or("-").into(), console::S::Normal),
            (repo.get("updated_at").and_then(|v| v.as_str()).unwrap_or("").chars().take(10).collect(), console::S::Dim),
        ]);
    }
    table.print();
}

pub fn starred_shell(owner: &str, page_size: i64, sort: &str, order: &str) {
    let gh = gh_require();
    let endpoint = if owner.is_empty() { "user/starred".to_string() } else { format!("users/{owner}/starred") };
    let args = vec!["api".to_string(), format!("{endpoint}?sort={sort}&direction={order}&per_page={}", page_size.max(1))];
    let data = gh::json_out(&gh, &args, "列出收藏");
    let items = data.as_array().cloned().unwrap_or_default();
    if items.is_empty() {
        console::info("没有收藏的仓库");
        return;
    }
    let labels: Vec<String> = items.iter().map(|repo| format!("{}  ★{}  {}", repo.get("full_name").and_then(|v| v.as_str()).unwrap_or(""), repo.get("stargazers_count").and_then(|v| v.as_i64()).unwrap_or(0), repo.get("description").and_then(|v| v.as_str()).unwrap_or(""))).collect();
    let Some(index) = console::select("挑一个收藏的仓库", &labels) else {
        console::warn("已取消");
        return;
    };
    let full = items[index].get("full_name").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let actions = ["克隆到本地", "看仓库概览", "打开仓库网页", "取消收藏", "退出"];
    let Some(action) = console::select(&format!("{full} 要做什么?"), &actions.iter().map(|s| s.to_string()).collect::<Vec<_>>()) else { return };
    match action {
        0 => clone(&full, "", 0),
        1 => {
            let cfg = config::load();
            let prefix = config::active_proxy(None, false, false, &cfg).unwrap_or(None);
            crate::hub::stat(&full, prefix.as_deref(), false);
        }
        2 => console::open_browser(&format!("https://github.com/{full}")),
        3 => star(&full, false),
        _ => {}
    }
}

