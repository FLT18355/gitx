//! 基础命令处理: 下载 / 同步 / 仓库 / 分支 / 暂存 / 标签 / 远程 / 子模组 / PR 喵~

use crate::branch as br;
use crate::cli::*;
use crate::config;
use crate::console;
use crate::download as dl;
use crate::github;
use crate::pr as prmod;
use crate::release as rel;
use crate::remote as rem;
use crate::repo as rep;
use crate::stash as st;
use crate::submodule as sm;
use crate::sync as sy;
use crate::tag as tg;
use std::fs;

pub fn download(a: DownloadArgs) {
    let mut urls = a.targets.clone();
    if !a.links_file.is_empty() {
        let text = if a.links_file == "-" {
            let mut buf = String::new();
            use std::io::Read;
            std::io::stdin().read_to_string(&mut buf).ok();
            buf
        } else {
            match fs::read_to_string(&a.links_file) {
                Ok(text) => text,
                Err(err) => console::error(&format!("读取链接文件失败: {err}")),
            }
        };
        urls.extend(text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(str::to_string));
    }
    if urls.is_empty() {
        console::error("请给出至少一个 GitHub 链接 / owner/repo (或 gitx download <链接...> -f 链接文件)");
    }
    let mut dest = a.output.clone();
    if dest.is_none() && urls.len() >= 2 && !github::is_download(urls.last().unwrap()) {
        dest = urls.pop();
    }
    if urls.len() == 1 {
        if let Some(ref d) = dest {
            if std::path::Path::new(d).is_dir() || d.ends_with('/') {
                dest = Some(batch_target(&urls[0], d));
            }
        }
    }
    download_many(&urls, dest.as_deref(), &a);
}

fn batch_target(url: &str, dest: &str) -> String {
    match github::parse_url(url) {
        Ok(info) => {
            let name = if info.path.is_empty() { info.repo } else { std::path::Path::new(&info.path).file_name().and_then(|s| s.to_str()).unwrap_or("download").to_string() };
            std::path::Path::new(dest).join(name).to_string_lossy().into_owned()
        }
        Err(_) => std::path::Path::new(dest).join("download").to_string_lossy().into_owned(),
    }
}

fn clear_dest(dest: &str) {
    let path = std::path::Path::new(dest);
    if path.symlink_metadata().is_ok() {
        if !console::ask(&format!("目标已存在: {dest}, 要覆盖吗?"), false) {
            console::error("已取消");
        }
        if path.is_dir() && !path.is_symlink() {
            let _ = fs::remove_dir_all(path);
        } else {
            let _ = fs::remove_file(path);
        }
    }
}

fn download_one(url: &str, dest: Option<&str>, a: &DownloadArgs, cfg: &config::Config) {
    let info = match github::parse_url(url) {
        Ok(info) => info,
        Err(err) => console::error(&format!("{err}\n提示: 其它 git 子命令可直接透传, 如 gitx status")),
    };
    let base = config::default_dest(cfg);
    let release_mode = matches!(info.mode, github::Mode::Release | github::Mode::Asset);
    let prefix = config::active_proxy(a.proxy.as_deref(), a.no_proxy, release_mode, cfg).unwrap_or(None);
    if release_mode {
        let out = dest.map(str::to_string).or_else(|| if base.is_empty() { None } else { Some(base.clone()) }).unwrap_or_else(|| ".".into());
        let opts = rel::Opts { tag: String::new(), assets: a.assets.clone(), list_only: a.list_only, tags: false, pick: false, source: a.source, limit: a.limit, resume: !a.fresh && cfg.resume };
        if let Err(err) = rel::run(&info, &out, prefix.as_deref(), &opts) {
            console::error(&format!("{err}"));
        }
        return;
    }
    if a.archive && info.mode != github::Mode::Repo {
        console::error("--archive 只对仓库链接有效 (文件夹/单个文件请直接下载)");
    }
    let item_name = if info.path.is_empty() { info.repo.clone() } else { std::path::Path::new(&info.path).file_name().and_then(|s| s.to_str()).unwrap_or(&info.repo).to_string() };
    let target = dest.map(str::to_string).unwrap_or_else(|| if base.is_empty() { item_name.clone() } else { std::path::Path::new(&base).join(&item_name).to_string_lossy().into_owned() });
    clear_dest(&target);
    let opts = dl::Options { depth: a.depth.unwrap_or(0), branch: a.branch.clone(), archive: a.archive || a.extract, extract: a.extract, submodules: a.submodules, resume: !a.fresh && cfg.resume };
    if let Err(err) = dl::run(&info, &target, prefix.as_deref(), &opts) {
        console::error(&format!("{err}"));
    }
}

fn download_many(urls: &[String], dest: Option<&str>, a: &DownloadArgs) {
    if urls.len() == 1 {
        let cfg = config::load();
        download_one(&urls[0], dest, a, &cfg);
        return;
    }
    let exe = std::env::current_exe().unwrap_or_else(|_| "gitx".into());
    let mut ok = 0;
    let mut failed = Vec::new();
    for (index, url) in urls.iter().enumerate() {
        console::step(&format!("[{}/{}] {url}", index + 1, urls.len()));
        let target = dest.map(|d| batch_target(url, d));
        let mut cmd = std::process::Command::new(&exe);
        cmd.arg("download").arg(url);
        if let Some(target) = target {
            cmd.args(["-o", &target]);
        }
        if let Some(depth) = a.depth {
            cmd.args(["--depth", &depth.to_string()]);
        }
        if !a.branch.is_empty() {
            cmd.args(["--branch", &a.branch]);
        }
        if a.archive {
            cmd.arg("--archive");
        }
        if a.extract {
            cmd.arg("--extract");
        }
        if a.submodules {
            cmd.arg("--submodules");
        }
        if a.fresh {
            cmd.arg("--fresh");
        }
        if a.list_only {
            cmd.arg("--list");
        }
        if a.source {
            cmd.arg("--source");
        }
        for asset in &a.assets {
            cmd.args(["--asset", asset]);
        }
        if let Some(proxy) = &a.proxy {
            cmd.args(["--proxy", proxy]);
        }
        if a.no_proxy {
            cmd.arg("--no-proxy");
        }
        if cmd.status().map(|st| st.success()).unwrap_or(false) {
            ok += 1;
        } else {
            failed.push(url.clone());
        }
    }
    if !failed.is_empty() {
        console::error(&format!("批量下载结束: 成功 {ok} 个, 失败 {} 个\n  失败: {}", failed.len(), failed.join("; ")));
    }
    console::done(&format!("批量下载完成: {ok} 个链接全部成功"));
}

pub fn release(a: ReleaseArgs) {
    let info = match rel::parse_target(&a.target) {
        Ok(info) => info,
        Err(err) => console::error(&format!("{err}\n用法: gitx release <owner/repo|发布页链接> [选项]")),
    };
    let cfg = config::load();
    let prefix = config::active_proxy(a.proxy.as_deref(), a.no_proxy, true, &cfg).unwrap_or(None);
    let out = if a.output.is_empty() { config::default_dest(&cfg) } else { a.output };
    let out = if out.is_empty() { ".".into() } else { out };
    let opts = rel::Opts { tag: a.tag, assets: a.assets, list_only: a.list_only, tags: a.tags, pick: a.pick, source: a.source, limit: a.limit, resume: !a.refresh && cfg.resume };
    if let Err(err) = rel::run(&info, &out, prefix.as_deref(), &opts) {
        console::error(&format!("{err}"));
    }
}

pub fn push(a: PushArgs) {
    let mut free = a.words.clone();
    let mut to_url = String::new();
    if let Some(i) = free.iter().position(|w| w == "to") {
        if i + 1 >= free.len() {
            console::error("用法: gitx push [备注] to <仓库地址>");
        }
        to_url = free[i + 1].clone();
        free.drain(i..=i + 1);
    }
    let message = if a.message.is_empty() { free.join(" ") } else { a.message };
    sy::do_push(&a.path, &message, a.force, a.no_proxy, &to_url, &a.branch);
}

pub fn pull(a: PullArgs) {
    sy::do_pull(&a.path, a.rebase, a.no_proxy);
}

pub fn sync(a: SyncArgs) {
    let cfg = config::load();
    let rebase = if a.merge { false } else { cfg.sync_rebase };
    let message = if a.message.is_empty() { a.words.join(" ") } else { a.message };
    sy::do_sync(&a.path, &message, a.force, a.no_proxy, rebase);
}

pub fn fetch(a: FetchArgs) {
    br::fetch(&a.path, a.prune, a.all, a.tags, a.no_proxy);
}

pub fn init(a: InitArgs) {
    rep::init(&a.args, !a.no_zh);
}

pub fn info(a: PathOnly) {
    rep::info(&a.path);
}

pub fn undo(a: UndoArgs) {
    let mode = if a.hard { "hard" } else if a.mixed { "mixed" } else { "soft" };
    rep::undo(a.times, mode, &a.path, super::flags_yes(a.yes));
}

pub fn graph(a: GraphArgs) {
    rep::graph(a.limit, a.all, &a.path);
}

pub fn branches(a: BranchesArgs) {
    br::list(&a.path, a.all, a.limit);
}

pub fn tidy(a: TidyArgs) {
    rep::tidy(&a.path, a.prune, a.gc, a.aggressive, super::flags_yes(a.yes));
}

pub fn url(a: UrlArgs) {
    rep::url(&a.path, a.transport.as_deref().unwrap_or(""), &a.remote);
}

pub fn branch(a: BranchCli) {
    match a.cmd {
        None => br::list(".", a.all, a.limit),
        Some(BranchCmd::New { name, start, switch, path }) => br::create(&name, &start, switch, &path),
        Some(BranchCmd::Rename { new, old, path }) => br::rename(&old, &new, &path),
        Some(BranchCmd::Delete { names, force, remote, yes, path }) => br::delete(&names, force, remote, super::flags_yes(yes), &path),
        Some(BranchCmd::Upstream { name, set_to, unset, path }) => br::upstream(name.as_deref().unwrap_or(""), &set_to, unset, &path),
    }
}

pub fn switch(a: SwitchArgs) {
    br::do_switch(&a.name, a.create, a.force, a.detach, &a.path);
}

pub fn merge(a: MergeArgs) {
    br::merge(a.name.as_deref().unwrap_or(""), a.no_ff, a.squash, a.abort, a.continue_, &a.path);
}

pub fn rebase(a: RebaseArgs) {
    br::rebase(a.onto.as_deref().unwrap_or(""), a.interactive, a.abort, a.continue_, a.skip, &a.path);
}

pub fn stash(a: StashCli) {
    match a.cmd {
        None => st::list(".", a.limit),
        Some(StashCmd::List { limit, path }) => st::list(&path, limit),
        Some(StashCmd::Save { words, include_untracked, path }) => st::save(&words.join(" "), include_untracked, &path),
        Some(StashCmd::Pop { index, path }) => st::pop(index, &path),
        Some(StashCmd::Apply { index, path }) => st::apply(index, &path),
        Some(StashCmd::Drop { index, yes, path }) => st::drop_stash(index, super::flags_yes(yes), &path),
        Some(StashCmd::Show { index, patch, path }) => st::show(index, patch, &path),
        Some(StashCmd::Clear { yes, path }) => st::clear(super::flags_yes(yes), &path),
    }
}

pub fn tag(a: TagCli) {
    match a.cmd {
        None => tg::list(".", &a.pattern, a.limit),
        Some(TagCmd::List { pattern, limit, path }) => tg::list(&path, &pattern, limit),
        Some(TagCmd::New { name, words, annotate, path }) => tg::create(&name, &words.join(" "), annotate, &path),
        Some(TagCmd::Delete { names, remote, yes, path }) => tg::delete(&names, remote, super::flags_yes(yes), &path),
        Some(TagCmd::Push { names, remote, path }) => tg::push(&names, &remote, &path),
    }
}

pub fn commit(a: CommitArgs) {
    rep::commit(&a.message, a.all, a.amend, a.no_edit, a.allow_empty, &a.path);
}

pub fn diff(a: DiffArgs) {
    rep::diff(&a.paths, a.staged, a.stat, a.name_only, &a.path);
}

pub fn discard(a: DiscardArgs) {
    rep::discard(&a.paths, a.staged, super::flags_yes(a.yes), &a.path);
}

pub fn clean(a: CleanArgs) {
    rep::clean(a.directories, a.ignored, super::flags_yes(a.yes), &a.path);
}

pub fn remote(a: RemoteCli) {
    match a.cmd {
        None => rem::list(&a.path),
        Some(RemoteCmd::List {}) => rem::list(&a.path),
        Some(RemoteCmd::Add { name, url, push }) => rem::add(&name, &url, &push, &a.path),
        Some(RemoteCmd::Remove { name, yes }) => rem::remove(&name, super::flags_yes(yes), &a.path),
        Some(RemoteCmd::Rename { old, new }) => rem::rename(&old, &new, &a.path),
        Some(RemoteCmd::SetUrl { name, url, push_only }) => rem::set_url(&name, &url, push_only, &a.path),
        Some(RemoteCmd::Show { name }) => rem::show(&name, &a.path),
    }
}

pub fn submodule(a: SubmoduleCli) {
    match a.cmd {
        None => sm::list(&a.path),
        Some(SubmoduleCmd::List {}) | Some(SubmoduleCmd::Status {}) => sm::list(&a.path),
        Some(SubmoduleCmd::Add { url, sub_path, name, branch, depth, force }) => sm::add(&url, sub_path.as_deref().unwrap_or(""), &name, &branch, depth, force, &a.path),
        Some(SubmoduleCmd::Update { paths, init, no_init, remote, depth, jobs }) => sm::update(&paths, init && !no_init, remote, depth, jobs, &a.path),
        Some(SubmoduleCmd::Sync {}) => sm::sync(&a.path),
        Some(SubmoduleCmd::Remove { sub_path, yes }) => sm::remove(&sub_path, super::flags_yes(yes), &a.path),
    }
}

pub fn pr(a: PrCli) {
    let cfg = config::load();
    match a.cmd {
        None => prmod::list_pulls("", "open", 20, config::active_proxy(None, false, false, &cfg).unwrap_or(None).as_deref(), &a.path),
        Some(PrCmd::List { target, state, limit, proxy, no_proxy }) => {
            let prefix = config::active_proxy(proxy.as_deref(), no_proxy, false, &cfg).unwrap_or(None);
            prmod::list_pulls(target.as_deref().unwrap_or(""), &state, limit, prefix.as_deref(), &a.path);
        }
        Some(PrCmd::View { number, target, web, proxy, no_proxy }) => {
            let prefix = config::active_proxy(proxy.as_deref(), no_proxy, false, &cfg).unwrap_or(None);
            prmod::view(number, target.as_deref().unwrap_or(""), prefix.as_deref(), web, &a.path);
        }
        Some(PrCmd::Create { title, body, base, head, fill, draft }) => prmod::create(&title, &body, &base, &head, fill, draft, &a.path),
    }
}