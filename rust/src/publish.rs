//! 发行版管理 (发布方): 列表 / 查看 / 创建 / 上传 / 编辑 / 删除喵~

use crate::cache;
use crate::console;
use crate::gh;
use serde_json::Value;
use std::fs;
use std::path::Path;

const LIST_FIELDS: &str = "tagName,name,isDraft,isPrerelease,isLatest,createdAt,publishedAt";
const VIEW_FIELDS: &str = "tagName,name,isDraft,isPrerelease,publishedAt,createdAt,body,url,assets,targetCommitish";

fn get_gh() -> String {
    gh::require("管理发行版", "只下载附件用 gitx release, 不需要 gh")
}

fn state(rel: &Value) -> &'static str {
    if rel.get("isDraft").and_then(|v| v.as_bool()).unwrap_or(false) {
        "草稿"
    } else if rel.get("isPrerelease").and_then(|v| v.as_bool()).unwrap_or(false) {
        if rel.get("isLatest").and_then(|v| v.as_bool()).unwrap_or(false) { "预发布|最新" } else { "预发布" }
    } else if rel.get("isLatest").and_then(|v| v.as_bool()).unwrap_or(false) {
        "最新"
    } else {
        "正式"
    }
}

fn state_style(rel: &Value) -> console::S {
    if rel.get("isDraft").and_then(|v| v.as_bool()).unwrap_or(false) || rel.get("isPrerelease").and_then(|v| v.as_bool()).unwrap_or(false) {
        console::S::Warn
    } else if rel.get("isLatest").and_then(|v| v.as_bool()).unwrap_or(false) {
        console::S::Ok
    } else {
        console::S::Normal
    }
}

pub fn list_releases(target: &str, limit: i64, drafts: bool, prereleases: bool) {
    let gh = get_gh();
    let mut args = vec!["release".to_string(), "list".into(), "-L".into(), limit.max(1).to_string(), "--json".into(), LIST_FIELDS.into()];
    args.extend(gh::repo_args(target));
    if !drafts { args.push("--exclude-drafts".into()); }
    if !prereleases { args.push("--exclude-pre-releases".into()); }
    let data = gh::json_out(&gh, &args, "列出发行版");
    let items = data.as_array().cloned().unwrap_or_default();
    if items.is_empty() {
        console::info("还没有任何发行版\n提示: gitx publish create <标签> --notes-file 说明.md 创建第一个");
        return;
    }
    let mut table = console::Table::new(&["标签", "名称", "状态", "发布", "创建"]).title(&format!("发行版 {} 个", items.len()));
    for rel in &items {
        table.row(vec![
            (rel.get("tagName").and_then(|v| v.as_str()).unwrap_or("").into(), console::S::Key),
            (rel.get("name").and_then(|v| v.as_str()).unwrap_or("").chars().take(48).collect(), console::S::Normal),
            (state(rel).into(), state_style(rel)),
            (rel.get("publishedAt").and_then(|v| v.as_str()).unwrap_or("").chars().take(10).collect(), console::S::Dim),
            (rel.get("createdAt").and_then(|v| v.as_str()).unwrap_or("").chars().take(10).collect(), console::S::Dim),
        ]);
    }
    table.print();
    console::info("看详情: gitx publish view <标签>   |   发布草稿: gitx publish edit <标签> --no-draft");
}

pub fn view(tag: &str, target: &str, browse: bool, notes: bool) {
    let gh = get_gh();
    let mut args = vec!["release".to_string(), "view".into()];
    if !tag.is_empty() { args.push(tag.into()); }
    args.extend(gh::repo_args(target));
    if browse {
        args.push("--web".into());
        gh::run(&gh, &args, "打开发行版");
        return;
    }
    args.extend(["--json".into(), VIEW_FIELDS.into()]);
    let rel = gh::json_out(&gh, &args, "查看发行版");
    if !rel.is_object() {
        console::error("发行版数据异常, 请稍后重试");
    }
    let name = rel.get("name").and_then(|v| v.as_str()).unwrap_or("");
    console::print(&format!("{}  {}  {}", console::paint(rel.get("tagName").and_then(|v| v.as_str()).unwrap_or(if tag.is_empty() { "(最新)" } else { tag }), console::S::Key), name, console::paint(&format!("({})", state(&rel)), console::S::Dim)));
    console::print(&format!("发布: {}    目标: {}", rel.get("publishedAt").and_then(|v| v.as_str()).unwrap_or("").chars().take(10).collect::<String>(), rel.get("targetCommitish").and_then(|v| v.as_str()).unwrap_or("-")));
    if let Some(url) = rel.get("url").and_then(|v| v.as_str()) {
        console::print(&console::paint(url, console::S::Dim));
    }
    let body = rel.get("body").and_then(|v| v.as_str()).unwrap_or("").trim();
    if notes {
        console::print(if body.is_empty() { "(没有说明)" } else { body });
    } else {
        let first = body.lines().next().unwrap_or("");
        let first_text = if first.is_empty() { "(没有说明)".to_string() } else { first.chars().take(120).collect::<String>() };
        console::print(&first_text);
    }
    let assets = rel.get("assets").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    if assets.is_empty() {
        console::warn("附件 0 个 (只有源码包)");
    } else {
        let mut table = console::Table::new(&["#", "附件", "大小", "下载"]).title(&format!("附件 {} 个", assets.len()));
        for (i, asset) in assets.iter().enumerate() {
            table.row(vec![
                ((i + 1).to_string(), console::S::Num),
                (asset.get("name").and_then(|v| v.as_str()).unwrap_or("").into(), console::S::Normal),
                (console::human_size(asset.get("size").and_then(|v| v.as_u64()).unwrap_or(0)), console::S::Normal),
                (asset.get("downloadCount").and_then(|v| v.as_i64()).map(|n| n.to_string()).unwrap_or_else(|| "-".into()), console::S::Normal),
            ]);
        }
        table.print();
    }
    let shown_tag = rel.get("tagName").and_then(|v| v.as_str()).unwrap_or(tag);
    if !notes && body.lines().count() > 1 {
        console::info(&format!("完整说明: gitx publish view {shown_tag} --notes"));
    }
    console::info(&format!("下载附件: gitx release <仓库> --tag {shown_tag}"));
}

fn bool_flag(name: &str, value: Option<bool>) -> Vec<String> {
    match value {
        Some(value) => vec![format!("{name}={}", if value { "true" } else { "false" })],
        None => Vec::new(),
    }
}

fn check_files(files: &[String]) {
    for name in files {
        if !Path::new(name).exists() && !name.contains(['*', '?', '[']) {
            console::error(&format!("附件不存在: {name}\n提示: 先构建产物 (uv build --out-dir dist) 再上传"));
        }
    }
}

pub struct CreateOpts<'a> {
    pub target: &'a str,
    pub title: &'a str,
    pub notes: &'a str,
    pub notes_file: &'a str,
    pub prerelease: bool,
    pub draft: bool,
    pub latest: Option<bool>,
    pub commitish: &'a str,
    pub generate_notes: bool,
    pub verify_tag: bool,
}

pub fn create(tag: &str, files: &[String], opts: &CreateOpts) {
    let gh = get_gh();
    let mut args = vec!["release".to_string(), "create".into(), tag.into()];
    args.extend(gh::repo_args(opts.target));
    if !opts.title.is_empty() { args.extend(["--title".into(), opts.title.into()]); }
    if !opts.notes.is_empty() { args.extend(["--notes".into(), opts.notes.into()]); }
    if !opts.notes_file.is_empty() { args.extend(["--notes-file".into(), opts.notes_file.into()]); }
    if opts.prerelease { args.push("--prerelease".into()); }
    if opts.draft { args.push("--draft".into()); }
    args.extend(bool_flag("--latest", opts.latest));
    if !opts.commitish.is_empty() { args.extend(["--target".into(), opts.commitish.into()]); }
    if opts.generate_notes { args.push("--generate-notes".into()); }
    if opts.verify_tag { args.push("--verify-tag".into()); }
    check_files(files);
    args.extend(files.iter().cloned());
    console::step(&format!("创建发行版 {tag}{}{}{}", if opts.prerelease { " (预发布)" } else { "" }, if opts.draft { " (草稿)" } else { "" }, if files.is_empty() { String::new() } else { format!(" 附件 {} 个", files.len()) }));
    gh::run(&gh, &args, "创建发行版");
    cache::flush();
    console::done(&format!("发行版 {tag} 已创建   查看: gitx publish view {tag}"));
}

pub fn upload(tag: &str, files: &[String], target: &str, clobber: bool) {
    let gh = get_gh();
    if files.is_empty() {
        console::error("请给出要上传的附件: gitx publish upload <标签> <文件...> [--clobber]");
    }
    check_files(files);
    let mut args = vec!["release".to_string(), "upload".into(), tag.into()];
    args.extend(files.iter().cloned());
    args.extend(gh::repo_args(target));
    if clobber { args.push("--clobber".into()); }
    console::step(&format!("上传 {} 个附件到 {tag} ...", files.len()));
    gh::run(&gh, &args, "上传附件");
    cache::flush();
    console::done(&format!("已上传到发行版 {tag}"));
}

pub struct EditOpts<'a> {
    pub new_tag: &'a str,
    pub target: &'a str,
    pub title: &'a str,
    pub notes: &'a str,
    pub notes_file: &'a str,
    pub prerelease: Option<bool>,
    pub draft: Option<bool>,
    pub latest: Option<bool>,
}

pub fn edit(tag: &str, opts: &EditOpts) {
    let gh = get_gh();
    let mut args = vec!["release".to_string(), "edit".into(), tag.into()];
    args.extend(gh::repo_args(opts.target));
    if !opts.new_tag.is_empty() { args.extend(["--tag".into(), opts.new_tag.into()]); }
    if !opts.title.is_empty() { args.extend(["--title".into(), opts.title.into()]); }
    if !opts.notes.is_empty() { args.extend(["--notes".into(), opts.notes.into()]); }
    if !opts.notes_file.is_empty() { args.extend(["--notes-file".into(), opts.notes_file.into()]); }
    args.extend(bool_flag("--prerelease", opts.prerelease));
    args.extend(bool_flag("--draft", opts.draft));
    args.extend(bool_flag("--latest", opts.latest));
    console::step(&format!("更新发行版 {tag} ..."));
    gh::run(&gh, &args, "更新发行版");
    cache::flush();
    console::done(&format!("发行版 {} 已更新", if opts.new_tag.is_empty() { tag } else { opts.new_tag }));
}

pub fn delete(tag: &str, target: &str, cleanup_tag: bool, yes: bool) {
    let gh = get_gh();
    if !yes && !console::ask(&format!("删除发行版 {tag}{}?", if cleanup_tag { " 和它的 git 标签" } else { "" }), false) {
        console::warn("已取消");
        return;
    }
    let mut args = vec!["release".to_string(), "delete".into(), tag.into(), "-y".into()];
    args.extend(gh::repo_args(target));
    if cleanup_tag { args.push("--cleanup-tag".into()); }
    gh::run(&gh, &args, "删除发行版");
    cache::flush();
    console::done(&format!("发行版 {tag} 已删除{}", if cleanup_tag { " (标签一并删除)" } else { "" }));
}

pub fn check_notes_file(path: &str) {
    if !path.is_empty() && path != "-" && !fs::read_to_string(path).is_ok() {
        console::error(&format!("读取说明文件失败: {path}"));
    }
}