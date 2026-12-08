//! ws / config / cache / daemon 分组喵~

use clap::{Args, Subcommand};

#[derive(Args, Debug)]
pub struct WsCli {
    #[command(subcommand)]
    pub cmd: Option<WsCmd>,
    #[arg(short = 's', long = "space", default_value = "", help = "操作哪个工作区")]
    pub space: String,
}

#[derive(Subcommand, Debug)]
pub enum WsCmd {
    /// 列出工作区里的全部仓库
    List {
        #[arg(short = 's', long = "space", default_value = "")]
        space: String,
    },
    /// 克隆并登记一个仓库
    Clone {
        target: String,
        dest: Option<String>,
        #[arg(short = 'd', long)]
        depth: Option<i64>,
        #[arg(short = 'b', long, default_value = "")]
        branch: String,
        #[arg(long)]
        submodules: bool,
        #[arg(long = "root", default_value = "")]
        root_override: String,
        #[arg(short = 'n', long = "name", default_value = "")]
        name: String,
        #[arg(long)]
        proxy: Option<String>,
        #[arg(long)]
        no_proxy: bool,
        #[arg(short = 's', long = "space", default_value = "")]
        space: String,
    },
    /// 把已有本地克隆登记进工作区
    Add {
        #[arg(required = true)]
        paths: Vec<String>,
        #[arg(short = 'n', long = "name", default_value = "")]
        name: String,
        #[arg(short = 's', long = "space", default_value = "")]
        space: String,
    },
    /// 从工作区移除仓库
    Rm {
        #[arg(required = true)]
        names: Vec<String>,
        #[arg(long)]
        delete: bool,
        #[arg(short = 'y', long)]
        yes: bool,
        #[arg(short = 's', long = "space", default_value = "")]
        space: String,
    },
    /// 逐个仓库看改动与领先 / 落后
    Status {
        names: Vec<String>,
        #[arg(short = 'a', long)]
        all: bool,
        #[arg(short = 's', long = "space", default_value = "")]
        space: String,
    },
    /// 逐个拉取 (fetch + 变基)
    Sync {
        names: Vec<String>,
        #[arg(short = 'a', long)]
        all: bool,
        #[arg(short = 'j', long, default_value_t = 1)]
        jobs: i64,
        #[arg(long)]
        proxy: Option<String>,
        #[arg(long)]
        no_proxy: bool,
        #[arg(short = 's', long = "space", default_value = "")]
        space: String,
    },
    /// 逐个拉取最新提交
    Fetch {
        names: Vec<String>,
        #[arg(short = 'a', long)]
        all: bool,
        #[arg(short = 'j', long, default_value_t = 1)]
        jobs: i64,
        #[arg(long)]
        fetch_only: bool,
        #[arg(long)]
        proxy: Option<String>,
        #[arg(long)]
        no_proxy: bool,
        #[arg(short = 's', long = "space", default_value = "")]
        space: String,
    },
    /// 看某个仓库的概览
    Info {
        name: String,
        #[arg(short = 's', long = "space", default_value = "")]
        space: String,
    },
    /// 只打印绝对路径
    Path {
        name: String,
        #[arg(short = 's', long = "space", default_value = "")]
        space: String,
    },
    /// 打印仓库路径与进入方法
    Cd {
        name: String,
        #[arg(long)]
        shell: bool,
        #[arg(short = 's', long = "space", default_value = "")]
        space: String,
    },
    /// 在每个仓库执行同一条命令
    Each {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true, required = true)]
        command: Vec<String>,
        #[arg(short = 'n', long = "name")]
        names: Vec<String>,
        #[arg(short = 'a', long)]
        all: bool,
        #[arg(short = 's', long = "space", default_value = "")]
        space: String,
    },
    /// 按关键词找仓库
    Find {
        keyword: String,
        #[arg(short = 's', long = "space", default_value = "")]
        space: String,
    },
    /// 查看或设置工作区根目录
    Root {
        path: Option<String>,
        #[arg(short = 's', long = "space", default_value = "")]
        space: String,
    },
    /// 清理目录已不存在的清单项
    Prune {
        #[arg(short = 's', long = "space", default_value = "")]
        space: String,
    },
    /// 切换默认工作区
    Use {
        name: Option<String>,
        path: Option<String>,
        #[arg(long = "root", default_value = "")]
        root: String,
    },
    /// 把工作区整个搬到别处
    Move {
        dest: String,
        #[arg(short = 's', long = "space", default_value = "")]
        space: String,
    },
    /// 列出所有工作区
    Spaces {},
    /// 删除工作区
    Drop {
        name: String,
        #[arg(long)]
        delete: bool,
        #[arg(short = 'y', long)]
        yes: bool,
    },
    /// 新建工作区
    Create {
        name: String,
        #[arg(short = 'd', long = "dir", default_value = "")]
        dir: String,
        #[arg(long = "use")]
        use_: bool,
    },
}

#[derive(Args, Debug)]
pub struct ConfigCli {
    #[command(subcommand)]
    pub cmd: Option<ConfigCmd>,
}

#[derive(Subcommand, Debug)]
pub enum ConfigCmd {
    /// 查看全部配置
    List {},
    /// 查看单个配置项
    Get { key: String },
    /// 修改配置项
    Set { key: String, value: String },
    /// 恢复默认配置
    Reset {},
    /// 打印配置文件路径
    Path {},
    /// 用编辑器打开配置文件
    Edit {},
    /// 一键中文友好配置
    Zh {
        #[arg(long = "global")]
        global: bool,
    },
}

#[derive(Args, Debug)]
pub struct CacheCli {
    #[command(subcommand)]
    pub cmd: Option<CacheCmd>,
}

#[derive(Subcommand, Debug)]
pub enum CacheCmd {
    /// 查看缓存目录与占用
    Info {},
    /// 列出缓存明细
    List {
        #[arg(short = 'a', long)]
        all: bool,
    },
    /// 只清掉已过期的缓存
    Prune {},
    /// 清空缓存
    Clear {
        #[arg(short = 'y', long)]
        yes: bool,
    },
}

#[derive(Args, Debug)]
pub struct DaemonCli {
    #[command(subcommand)]
    pub cmd: Option<DaemonCmd>,
}

#[derive(Subcommand, Debug)]
pub enum DaemonCmd {
    /// 守护进程状态
    Status {},
    /// 启动守护进程 (兼容命令)
    Start {},
    /// 停止守护进程 (兼容命令)
    Stop {},
    /// 重启守护进程 (兼容命令)
    Restart {},
    /// 实测启动耗时
    Bench {
        #[arg(short = 'n', long = "runs", default_value_t = 3)]
        runs: i64,
        #[arg(long = "cmd", default_value = "config path")]
        cmd: String,
    },
    /// (内部) 前台运行守护进程
    Serve {},
}