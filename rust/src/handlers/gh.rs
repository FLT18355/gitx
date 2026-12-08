//! gh 命令处理: actions / publish / repos 喵~

use crate::cli::*;
use crate::config;
use crate::console;
use crate::gh;
use crate::publish as pubmod;
use crate::repos;
use crate::actions;

fn target_opt(value: &Option<String>) -> &str {
    value.as_deref().unwrap_or("")
}

pub fn actions(a: ActionsCli) {
    match a.cmd {
        None => actions::list_runs(&a.repo, &actions::ListOpts { workflow: &a.workflow, branch: &a.branch, status: &a.status, event: &a.event, user: &a.user, limit: a.limit, all: false }),
        Some(ActionsCmd::List { limit, workflow, branch, status, event, user, all, repo }) => {
            actions::list_runs(&repo, &actions::ListOpts { workflow: &workflow, branch: &branch, status: &status, event: &event, user: &user, limit, all })
        }
        Some(ActionsCmd::View { run, job, attempt, log, log_failed, verbose, web, exit_status, repo }) => {
            actions::view(run.as_deref().unwrap_or(""), &repo, &actions::ViewOpts { job: &job, attempt, log, log_failed, verbose, web, exit_status });
        }
        Some(ActionsCmd::Watch { run, interval, compact, exit_status, repo }) => actions::watch(run.as_deref().unwrap_or(""), &repo, interval, compact, exit_status),
        Some(ActionsCmd::Rerun { run, failed, job, debug, repo }) => actions::rerun(run.as_deref().unwrap_or(""), &repo, failed, &job, debug),
        Some(ActionsCmd::Cancel { run, force, repo }) => actions::cancel(run.as_deref().unwrap_or(""), &repo, force),
        Some(ActionsCmd::Download { run, dest, names, patterns, repo }) => actions::download(run.as_deref().unwrap_or(""), &repo, &dest, &names, &patterns),
        Some(ActionsCmd::Workflows { limit, all, repo }) => actions::workflows(&repo, limit, all),
        Some(ActionsCmd::Dispatch { workflow, ref_, fields, raw_fields, json, repo }) => actions::dispatch(&workflow, &repo, &ref_, &fields, &raw_fields, json),
    }
}

pub fn publish(a: PublishCli) {
    let drafts = !a.no_drafts;
    let prereleases = !a.no_prereleases;
    match a.cmd {
        None => pubmod::list_releases(&a.repo, a.limit, drafts, prereleases),
        Some(PublishCmd::List { limit, no_drafts, no_prereleases, repo }) => pubmod::list_releases(&repo, limit, !no_drafts, !no_prereleases),
        Some(PublishCmd::View { tag, repo, web, notes }) => pubmod::view(tag.as_deref().unwrap_or(""), &repo, web, notes),
        Some(PublishCmd::Create { tag, files, repo, title, notes, notes_file, prerelease, draft, latest, no_latest, commitish, generate_notes, verify_tag }) => {
            let latest = if latest { Some(true) } else if no_latest { Some(false) } else { None };
            let opts = pubmod::CreateOpts { target: &repo, title: &title, notes: &notes, notes_file: &notes_file, prerelease, draft, latest, commitish: &commitish, generate_notes, verify_tag };
            pubmod::create(&tag, &files, &opts);
        }
        Some(PublishCmd::Upload { tag, files, repo, clobber }) => pubmod::upload(&tag, &files, &repo, clobber),
        Some(PublishCmd::Edit { tag, repo, new_tag, title, notes, notes_file, prerelease, no_prerelease, draft, no_draft, latest, no_latest }) => {
            let prerelease = if prerelease { Some(true) } else if no_prerelease { Some(false) } else { None };
            let draft = if draft { Some(true) } else if no_draft { Some(false) } else { None };
            let latest = if latest { Some(true) } else if no_latest { Some(false) } else { None };
            let opts = pubmod::EditOpts { new_tag: &new_tag, target: &repo, title: &title, notes: &notes, notes_file: &notes_file, prerelease, draft, latest };
            pubmod::edit(&tag, &opts);
        }
        Some(PublishCmd::Delete { tag, repo, cleanup_tag, yes }) => pubmod::delete(&tag, &repo, cleanup_tag, yes || config::load().assume_yes),
    }
}

fn merged(base: &RepoFilterArgs, sub: &RepoFilterArgs) -> RepoFilterArgs {
    base.merge(sub)
}

fn resolve(target: &Option<String>, filters: &RepoFilterArgs, what: &str) -> String {
    let cfg = config::load();
    let limit = filters.limit.unwrap_or_else(|| config::default_limit(&cfg, "repos_limit", 30));
    repos::resolve(target_opt(target), &filters.to_filters(limit), what)
}

pub fn repos(a: ReposCli) {
    let cfg = config::load();
    let default_limit = config::default_limit(&cfg, "repos_limit", 30);
    match a.cmd {
        None => {
            let filters = a.filters.to_filters(default_limit);
            repos::shell(&filters);
        }
        Some(ReposCmd::List { filters, json_out }) => {
            let merged = merged(&a.filters, &filters);
            repos::list_repos(&merged.to_filters(default_limit), json_out);
        }
        Some(ReposCmd::Edit { target, description, homepage, add_topic, remove_topic, visibility, default_branch, template, no_template, issues, no_issues, wiki, no_wiki, projects, no_projects, discussions, no_discussions, yes, filters }) => {
            let merged = merged(&a.filters, &filters);
            let has_option = description.is_some() || homepage.is_some() || !add_topic.is_empty() || !remove_topic.is_empty() || !visibility.is_empty() || !default_branch.is_empty() || template || no_template || issues || no_issues || wiki || no_wiki || projects || no_projects || discussions || no_discussions;
            if !has_option {
                if !console::is_terminal() {
                    console::error("没有要改的项\n提示: 直接给选项, 如 gitx repos edit owner/repo -d \"新描述\"");
                }
                let filters = merged.to_filters(default_limit);
                if let Some(target) = target {
                    let filters = merged.to_filters(default_limit);
                    let nwo = repos::resolve(&target, &filters, "edit");
                    repos::edit_target(&nwo);
                } else {
                    repos::shell(&filters);
                }
                return;
            }
            let nwo = resolve(&target, &merged, "edit");
            if !visibility.is_empty() && !["public", "private", "internal"].contains(&visibility.as_str()) {
                console::error("可见性只能是 public / private / internal");
            }
            if !visibility.is_empty() && !yes && !config::load().assume_yes {
                console::warn("改可见性有副作用: 会掉 star / 断掉复刻关系 / 关闭推送规则集");
                if !console::ask(&format!("确认把 {nwo} 改成 {visibility}?"), false) {
                    console::warn("已取消");
                    return;
                }
            }
            let template_choice = if template { Some(true) } else if no_template { Some(false) } else { None };
            let mut features: Vec<(String, bool)> = Vec::new();
            for (field, on, off) in [("hasIssuesEnabled", issues, no_issues), ("hasWikiEnabled", wiki, no_wiki), ("hasProjectsEnabled", projects, no_projects), ("hasDiscussionsEnabled", discussions, no_discussions)] {
                if on { features.push((field.into(), true)); }
                if off { features.push((field.into(), false)); }
            }
            let opts = repos::EditOpts { description: description.as_deref(), homepage: homepage.as_deref(), add_topics: &add_topic, remove_topics: &remove_topic, visibility: &visibility, default_branch: &default_branch, template: template_choice, features: &features };
            repos::edit(&nwo, &opts);
        }
        Some(ReposCmd::View { target, web, json_out, filters }) => {
            let merged = merged(&a.filters, &filters);
            let nwo = resolve(&target, &merged, "view");
            repos::view(&nwo, web, json_out);
        }
        Some(ReposCmd::Clone { target, dest, depth, filters }) => {
            let merged = merged(&a.filters, &filters);
            let nwo = resolve(&target, &merged, "clone");
            repos::clone(&nwo, &dest, depth);
        }
        Some(ReposCmd::Create { name, description, homepage, visibility, readme, gitignore, license, template, source, push, clone, no_issues, no_wiki, team }) => {
            let opts = repos::CreateOpts { visibility: &visibility, description: &description, homepage: &homepage, readme, gitignore: &gitignore, license: &license, template: &template, source: &source, push, clone, disable_issues: no_issues, disable_wiki: no_wiki, team: &team };
            repos::create(&name, &opts);
        }
        Some(ReposCmd::Fork { target, clone, remote, org, fork_name, default_branch_only, filters }) => {
            let merged = merged(&a.filters, &filters);
            let nwo = resolve(&target, &merged, "fork");
            let opts = repos::ForkOpts { clone, remote, org: &org, fork_name: &fork_name, default_branch_only };
            repos::fork(&nwo, &opts);
        }
        Some(ReposCmd::Rename { target, new_name, filters }) => {
            let merged = merged(&a.filters, &filters);
            let nwo = resolve(&target, &merged, "rename");
            let new_name = match new_name {
                Some(name) => name,
                None => console::text("新仓库名 (不含 owner)", nwo.rsplit('/').next().unwrap_or("")).unwrap_or_default(),
            };
            if new_name.is_empty() {
                console::error("请给出新名字: gitx repos rename owner/repo 新名字");
            }
            repos::rename(&nwo, &new_name);
        }
        Some(ReposCmd::Archive { target, filters }) => {
            let merged = merged(&a.filters, &filters);
            let nwo = resolve(&target, &merged, "archive");
            repos::archive(&nwo, true);
        }
        Some(ReposCmd::Unarchive { target, filters }) => {
            let merged = merged(&a.filters, &filters);
            let nwo = resolve(&target, &merged, "unarchive");
            repos::archive(&nwo, false);
        }
        Some(ReposCmd::Sync { target, source, branch, force, filters }) => {
            let merged = merged(&a.filters, &filters);
            let nwo = resolve(&target, &merged, "sync");
            repos::sync(&nwo, &source, &branch, force);
        }
        Some(ReposCmd::Starred { limit, owner, sort, order, list, all, json_out, fresh }) => {
            let _ = fresh;
            if all || list || json_out {
                repos::starred_list(limit, &owner, &sort, &order, all, json_out);
            } else {
                repos::starred_shell(&owner, limit, &sort, &order);
            }
        }
        Some(ReposCmd::Star { target, filters }) => {
            let merged = merged(&a.filters, &filters);
            let nwo = resolve(&target, &merged, "star");
            repos::star(&nwo, true);
        }
        Some(ReposCmd::Unstar { target, filters }) => {
            let merged = merged(&a.filters, &filters);
            let nwo = resolve(&target, &merged, "unstar");
            repos::star(&nwo, false);
        }
        Some(ReposCmd::SetDefault { target, filters }) => {
            let merged = merged(&a.filters, &filters);
            let nwo = resolve(&target, &merged, "set-default");
            repos::set_default(&nwo);
        }
        Some(ReposCmd::Delete { target, yes, filters }) => {
            let merged = merged(&a.filters, &filters);
            let nwo = resolve(&target, &merged, "delete");
            repos::delete(&nwo, yes || config::load().assume_yes);
        }
    }
}

pub fn api(a: ApiArgs) {
    gh::api(&a.args);
}
pub fn proxy(a: ProxyCli) {
    use crate::proxy as px;
    match a.cmd {
        None => px::status(),
        Some(ProxyCmd::Status {}) => px::status(),
        Some(ProxyCmd::On { source }) => px::on(source.as_deref().unwrap_or("v6")),
        Some(ProxyCmd::Off {}) => px::off(),
        Some(ProxyCmd::Default {}) => px::default_source(),
        Some(ProxyCmd::Set { source }) => px::set(&source),
        Some(ProxyCmd::Auto {}) => px::auto(),
        Some(ProxyCmd::Test {}) => px::test(),
        Some(ProxyCmd::Http { address, local }) => px::http(address.as_deref().unwrap_or(""), local),
        Some(ProxyCmd::Install { local }) => px::install(local),
        Some(ProxyCmd::Uninstall { local }) => px::uninstall(local),
        Some(ProxyCmd::Release(release)) => match release.cmd {
            None => px::release_status(),
            Some(ReleaseProxyCmd::Status {}) => px::release_status(),
            Some(ReleaseProxyCmd::On { source }) => px::release_on(source.as_deref().unwrap_or("v6")),
            Some(ReleaseProxyCmd::Off {}) => px::release_off(),
            Some(ReleaseProxyCmd::Follow {}) => px::release_follow(),
            Some(ReleaseProxyCmd::Set { source }) => px::release_set(&source),
        },
    }
}

pub fn auth(a: AuthCli) {
    use crate::auth as au;
    match a.cmd {
        None => au::status(&a.hostname, a.active, a.show_token),
        Some(AuthCmd::Status { hostname, active, show_token }) => au::status(&hostname, active, show_token),
        Some(AuthCmd::Login { hostname, git_protocol, web, with_token, scopes, clipboard, skip_ssh_key, insecure_storage }) => {
            let opts = au::LoginOpts { hostname: &hostname, git_protocol: &git_protocol, web, with_token, scopes: &scopes, clipboard, skip_ssh_key, insecure_storage };
            au::login(&opts);
        }
        Some(AuthCmd::Logout { user, hostname }) => au::logout(user.as_deref().unwrap_or(""), &hostname),
        Some(AuthCmd::Switch { user, hostname }) => au::switch(user.as_deref().unwrap_or(""), &hostname),
        Some(AuthCmd::Refresh { hostname, scopes, remove_scopes, reset_scopes, clipboard, insecure_storage }) => {
            let opts = au::RefreshOpts { hostname: &hostname, scopes: &scopes, remove_scopes: &remove_scopes, reset_scopes, clipboard, insecure_storage };
            au::refresh(&opts);
        }
        Some(AuthCmd::Token { hostname, user, save }) => au::token(&hostname, &user, save),
        Some(AuthCmd::SetupGit { hostname, force }) => au::setup_git(&hostname, force),
    }
}
