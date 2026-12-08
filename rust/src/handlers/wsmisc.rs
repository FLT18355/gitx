//! ws / config / cache / daemon / upgrade / doctor 处理喵~

use crate::cache;
use crate::cli::*;
use crate::console;
use crate::settings;
use crate::upgrade as up;
use crate::workspace;

pub fn ws(a: WsCli) {
    let parent_space = a.space.clone();
    match a.cmd {
        None => workspace::list_repos(&parent_space),
        Some(WsCmd::List { space }) => workspace::list_repos(&pick_space(&parent_space, &space)),
        Some(WsCmd::Clone { target, dest, depth, branch, submodules, root_override, name, proxy, no_proxy, space }) => {
            let chosen = pick_space(&parent_space, &space);
            let opts = workspace::CloneOpts { depth, branch, proxy, no_proxy, submodules, name, root_override, space: chosen };
            workspace::clone(&target, dest.as_deref().unwrap_or(""), &opts);
        }
        Some(WsCmd::Add { paths, name, space }) => {
            let chosen = pick_space(&parent_space, &space);
            for path in &paths {
                workspace::register_path(path, if paths.len() == 1 { &name } else { "" }, &chosen);
            }
        }
        Some(WsCmd::Rm { names, delete, yes, space }) => workspace::remove(&names, delete, yes || crate::config::load().assume_yes, &pick_space(&parent_space, &space)),
        Some(WsCmd::Status { names, all, space }) => workspace::status(&names, all, &pick_space(&parent_space, &space)),
        Some(WsCmd::Sync { names, all, jobs, proxy, no_proxy, space }) => workspace::sync(&names, true, all, proxy.as_deref(), no_proxy, jobs, &pick_space(&parent_space, &space), false),
        Some(WsCmd::Fetch { names, all, jobs, fetch_only, proxy, no_proxy, space }) => workspace::sync(&names, true, all, proxy.as_deref(), no_proxy, jobs, &pick_space(&parent_space, &space), fetch_only),
        Some(WsCmd::Info { name, space }) => workspace::info(&name, &pick_space(&parent_space, &space)),
        Some(WsCmd::Path { name, space }) => {
            let path = workspace::resolve_path(&name, &pick_space(&parent_space, &space));
            console::print(&path);
        }
        Some(WsCmd::Cd { name, shell, space }) => {
            let path = workspace::resolve_path(&name, &pick_space(&parent_space, &space));
            if shell {
                console::print(&format!("cd \"{path}\""));
            } else {
                console::print(&path);
                console::hint(&format!("进入: cd \"{path}\"   |   或 eval \"$(gitx ws cd {name} --shell)\""));
            }
        }
        Some(WsCmd::Each { command, names, all, space }) => workspace::each(&command, &names, all, &pick_space(&parent_space, &space)),
        Some(WsCmd::Find { keyword, space }) => workspace::find(&keyword, &pick_space(&parent_space, &space)),
        Some(WsCmd::Root { path, space }) => {
            let chosen = pick_space(&parent_space, &space);
            if let Some(path) = path {
                workspace::set_root(&path, &chosen);
            } else {
                console::info(&format!("工作区 {chosen} 的根目录: {}", workspace::root(&chosen)));
            }
        }
        Some(WsCmd::Prune { space }) => workspace::prune(&pick_space(&parent_space, &space)),
        Some(WsCmd::Use { name, path, root }) => {
            let dir = if !root.is_empty() { root } else { path.unwrap_or_default() };
            workspace::use_or_show(name.as_deref().unwrap_or(""), &dir);
        }
        Some(WsCmd::Move { dest, space }) => workspace::move_space(&dest, &pick_space(&parent_space, &space)),
        Some(WsCmd::Spaces {}) => workspace::list_spaces(),
        Some(WsCmd::Drop { name, delete, yes }) => workspace::drop_space(&name, delete, yes || crate::config::load().assume_yes),
        Some(WsCmd::Create { name, dir, use_ }) => workspace::create_space(&name, &dir, use_),
    }
}

fn pick_space(parent: &str, child: &str) -> String {
    if child.is_empty() { parent.to_string() } else { child.to_string() }
}

pub fn config(a: ConfigCli) {
    match a.cmd {
        None => settings::config_list(),
        Some(ConfigCmd::List {}) => settings::config_list(),
        Some(ConfigCmd::Get { key }) => settings::config_get(&key),
        Some(ConfigCmd::Set { key, value }) => settings::config_set(&key, &value),
        Some(ConfigCmd::Reset {}) => settings::config_reset(),
        Some(ConfigCmd::Path {}) => settings::config_path(),
        Some(ConfigCmd::Edit {}) => settings::config_edit(),
        Some(ConfigCmd::Zh { global }) => settings::config_zh(global),
    }
}

pub fn cache(a: CacheCli) {
    match a.cmd {
        None => cache::info(),
        Some(CacheCmd::Info {}) => cache::info(),
        Some(CacheCmd::List { all }) => cache::list_entries(all),
        Some(CacheCmd::Prune {}) => cache::prune(),
        Some(CacheCmd::Clear { yes }) => cache::clear(yes || crate::config::load().assume_yes),
    }
}

pub fn daemon(a: DaemonCli) {
    match a.cmd {
        None => settings::daemon_status(),
        Some(DaemonCmd::Status {}) => settings::daemon_status(),
        Some(DaemonCmd::Start {}) => settings::daemon_control("start"),
        Some(DaemonCmd::Stop {}) => settings::daemon_control("stop"),
        Some(DaemonCmd::Restart {}) => settings::daemon_control("restart"),
        Some(DaemonCmd::Bench { runs, cmd }) => settings::daemon_bench(runs, &cmd),
        Some(DaemonCmd::Serve {}) => settings::daemon_serve(),
    }
}

pub fn upgrade(a: UpgradeArgs) {
    up::run(a.check, a.force, a.no_proxy);
}

pub fn doctor(a: DoctorArgs) {
    settings::doctor(a.fix);
}