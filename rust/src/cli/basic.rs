//! 基础分组: branch / stash / tag / remote / submodule / pr 喵~

use clap::{Args, Subcommand};

#[derive(Args, Debug)]
pub struct BranchCli {
    #[command(subcommand)]
    pub cmd: Option<BranchCmd>,
    #[arg(short = 'a', long, help = "含远端跟踪分支")]
    pub all: bool,
    #[arg(short = 'n', long, default_value_t = 20, help = "最多显示多少个分支")]
    pub limit: i64,
}

#[derive(Subcommand, Debug)]
pub enum BranchCmd {
    /// 新建分支
    New {
        name: String,
        #[arg(short = 'b', long = "from", default_value = "", help = "起点 (分支 / 标签 / 提交)")]
        start: String,
        #[arg(short = 's', long, help = "建完立即切换过去")]
        switch: bool,
        #[arg(short = 'C', long, default_value = ".")]
        path: String,
    },
    /// 重命名分支
    Rename {
        new: String,
        #[arg(short = 'o', long = "from", default_value = "", help = "旧分支名")]
        old: String,
        #[arg(short = 'C', long, default_value = ".")]
        path: String,
    },
    /// 删除本地或远端分支
    Delete {
        #[arg(required = true)]
        names: Vec<String>,
        #[arg(short = 'D', long, help = "强制删除未合并的分支")]
        force: bool,
        #[arg(short = 'r', long, help = "删除 origin 上的远端分支")]
        remote: bool,
        #[arg(short = 'y', long)]
        yes: bool,
        #[arg(short = 'C', long, default_value = ".")]
        path: String,
    },
    /// 查看 / 设置 / 取消上游分支
    Upstream {
        name: Option<String>,
        #[arg(long = "set", default_value = "", help = "设置上游, 如 origin/main")]
        set_to: String,
        #[arg(long)]
        unset: bool,
        #[arg(short = 'C', long, default_value = ".")]
        path: String,
    },
}

#[derive(Args, Debug)]
pub struct StashCli {
    #[command(subcommand)]
    pub cmd: Option<StashCmd>,
    #[arg(short = 'n', long, default_value_t = 20, help = "最多显示多少条")]
    pub limit: i64,
}

#[derive(Subcommand, Debug)]
pub enum StashCmd {
    /// 列出暂存内容
    List {
        #[arg(short = 'n', long, default_value_t = 20)]
        limit: i64,
        #[arg(short = 'C', long, default_value = ".")]
        path: String,
    },
    /// 保存当前改动
    Save {
        words: Vec<String>,
        #[arg(short = 'u', long)]
        include_untracked: bool,
        #[arg(short = 'C', long, default_value = ".")]
        path: String,
    },
    /// 恢复并删除该条暂存
    Pop {
        #[arg(default_value_t = 0)]
        index: i64,
        #[arg(short = 'C', long, default_value = ".")]
        path: String,
    },
    /// 恢复但保留该条暂存
    Apply {
        #[arg(default_value_t = 0)]
        index: i64,
        #[arg(short = 'C', long, default_value = ".")]
        path: String,
    },
    /// 删除一条暂存
    Drop {
        #[arg(default_value_t = 0)]
        index: i64,
        #[arg(short = 'y', long)]
        yes: bool,
        #[arg(short = 'C', long, default_value = ".")]
        path: String,
    },
    /// 查看某条暂存的改动
    Show {
        #[arg(default_value_t = 0)]
        index: i64,
        #[arg(short = 'p', long)]
        patch: bool,
        #[arg(short = 'C', long, default_value = ".")]
        path: String,
    },
    /// 清空所有暂存
    Clear {
        #[arg(short = 'y', long)]
        yes: bool,
        #[arg(short = 'C', long, default_value = ".")]
        path: String,
    },
}

#[derive(Args, Debug)]
pub struct TagCli {
    #[command(subcommand)]
    pub cmd: Option<TagCmd>,
    #[arg(short = 'p', long = "pattern", default_value = "", help = "只显示匹配的标签")]
    pub pattern: String,
    #[arg(short = 'n', long, default_value_t = 30)]
    pub limit: i64,
}

#[derive(Subcommand, Debug)]
pub enum TagCmd {
    /// 列出标签
    List {
        #[arg(short = 'p', long = "pattern", default_value = "")]
        pattern: String,
        #[arg(short = 'n', long, default_value_t = 30)]
        limit: i64,
        #[arg(short = 'C', long, default_value = ".")]
        path: String,
    },
    /// 新建标签
    New {
        name: String,
        words: Vec<String>,
        #[arg(short = 'a', long)]
        annotate: bool,
        #[arg(short = 'C', long, default_value = ".")]
        path: String,
    },
    /// 删除标签
    Delete {
        #[arg(required = true)]
        names: Vec<String>,
        #[arg(short = 'r', long)]
        remote: bool,
        #[arg(short = 'y', long)]
        yes: bool,
        #[arg(short = 'C', long, default_value = ".")]
        path: String,
    },
    /// 推送标签到远端
    Push {
        names: Vec<String>,
        #[arg(short = 'r', long, default_value = "")]
        remote: String,
        #[arg(short = 'C', long, default_value = ".")]
        path: String,
    },
}

#[derive(Args, Debug)]
pub struct RemoteCli {
    #[command(subcommand)]
    pub cmd: Option<RemoteCmd>,
    #[arg(short = 'C', long, default_value = ".", global = true)]
    pub path: String,
}

#[derive(Subcommand, Debug)]
pub enum RemoteCmd {
    /// 列出全部远程
    List {},
    /// 添加远程
    Add {
        name: String,
        url: String,
        #[arg(long, default_value = "")]
        push: String,
    },
    /// 删除远程
    Remove {
        name: String,
        #[arg(short = 'y', long)]
        yes: bool,
    },
    /// 重命名远程
    Rename { old: String, new: String },
    /// 修改远程地址
    SetUrl {
        name: String,
        url: String,
        #[arg(long)]
        push_only: bool,
    },
    /// 查看单个远程
    Show { name: String },
}

#[derive(Args, Debug)]
pub struct SubmoduleCli {
    #[command(subcommand)]
    pub cmd: Option<SubmoduleCmd>,
    #[arg(short = 'C', long, default_value = ".", global = true)]
    pub path: String,
}

#[derive(Subcommand, Debug)]
pub enum SubmoduleCmd {
    /// 列出子模组状态
    List {},
    /// 列出子模组状态 (同 list)
    Status {},
    /// 添加子模组
    Add {
        url: String,
        sub_path: Option<String>,
        #[arg(long, default_value = "")]
        name: String,
        #[arg(short = 'b', long, default_value = "")]
        branch: String,
        #[arg(long, default_value_t = 0)]
        depth: i64,
        #[arg(short = 'f', long)]
        force: bool,
    },
    /// 拉取子模组内容
    Update {
        paths: Vec<String>,
        #[arg(long = "init", default_value_t = true)]
        init: bool,
        #[arg(long = "no-init", help = "不初始化未初始化的子模组")]
        no_init: bool,
        #[arg(long)]
        remote: bool,
        #[arg(long, default_value_t = 0)]
        depth: i64,
        #[arg(short = 'j', long, default_value_t = 0)]
        jobs: i64,
    },
    /// 同步子模组远端地址
    Sync {},
    /// 删除子模组
    Remove {
        sub_path: String,
        #[arg(short = 'y', long)]
        yes: bool,
    },
}

#[derive(Args, Debug)]
pub struct PrCli {
    #[command(subcommand)]
    pub cmd: Option<PrCmd>,
    #[arg(short = 'C', long, default_value = ".", global = true)]
    pub path: String,
}

#[derive(Subcommand, Debug)]
pub enum PrCmd {
    /// 列出 Pull Request
    List {
        target: Option<String>,
        #[arg(long, default_value = "open")]
        state: String,
        #[arg(short = 'n', long, default_value_t = 20)]
        limit: i64,
        #[arg(long)]
        proxy: Option<String>,
        #[arg(long)]
        no_proxy: bool,
    },
    /// 查看单个 PR
    View {
        number: i64,
        target: Option<String>,
        #[arg(long)]
        web: bool,
        #[arg(long)]
        proxy: Option<String>,
        #[arg(long)]
        no_proxy: bool,
    },
    /// 创建 Pull Request
    Create {
        #[arg(short = 't', long, default_value = "")]
        title: String,
        #[arg(short = 'b', long, default_value = "")]
        body: String,
        #[arg(long, default_value = "")]
        base: String,
        #[arg(long, default_value = "")]
        head: String,
        #[arg(long)]
        fill: bool,
        #[arg(long)]
        draft: bool,
    },
}