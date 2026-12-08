//! 命令分发: 把 clap 解析结果交给各模块喵~

mod basic;
mod explore;
mod gh;
mod wsmisc;

use crate::cli::*;
use basic::*;
use explore::*;
use gh::*;
use wsmisc::*;

pub fn run(cli: Cli) -> i32 {
    let Some(cmd) = cli.cmd else {
        return 0;
    };
    match cmd {
        Cmd::Download(a) => download(a),
        Cmd::Release(a) => release(a),
        Cmd::Push(a) => push(a),
        Cmd::Pull(a) => pull(a),
        Cmd::Sync(a) => sync(a),
        Cmd::Fetch(a) => fetch(a),
        Cmd::Init(a) => init(a),
        Cmd::Info(a) => info(a),
        Cmd::Undo(a) => undo(a),
        Cmd::Graph(a) => graph(a),
        Cmd::Branches(a) => branches(a),
        Cmd::Tidy(a) => tidy(a),
        Cmd::Url(a) => url(a),
        Cmd::Branch(a) => branch(a),
        Cmd::Switch(a) => switch(a),
        Cmd::Merge(a) => merge(a),
        Cmd::Rebase(a) => rebase(a),
        Cmd::Stash(a) => stash(a),
        Cmd::Tag(a) => tag(a),
        Cmd::Commit(a) => commit(a),
        Cmd::Diff(a) => diff(a),
        Cmd::Discard(a) => discard(a),
        Cmd::Clean(a) => clean(a),
        Cmd::Search(a) => search(a),
        Cmd::Stat(a) => stat(a),
        Cmd::Web(a) => web(a),
        Cmd::Ignore(a) => ignore(a),
        Cmd::Remote(a) => remote(a),
        Cmd::Submodule(a) => submodule(a),
        Cmd::Pr(a) => pr(a),
        Cmd::Actions(a) => actions(a),
        Cmd::Publish(a) => publish(a),
        Cmd::Repos(a) => repos(a),
        Cmd::Proxy(a) => proxy(a),
        Cmd::Auth(a) => auth(a),
        Cmd::Api(a) => api(a),
        Cmd::Ws(a) => ws(a),
        Cmd::Config(a) => config(a),
        Cmd::Cache(a) => cache(a),
        Cmd::Daemon(a) => daemon(a),
        Cmd::Upgrade(a) => upgrade(a),
        Cmd::Doctor(a) => doctor(a),
    }
    0
}

pub(crate) fn flags_yes(yes: bool) -> bool {
    yes || crate::config::load().assume_yes
}