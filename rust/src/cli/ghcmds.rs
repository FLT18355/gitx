//! gh 相关分组: actions / publish / proxy / auth 喵~

use clap::{Args, Subcommand};

#[derive(Args, Debug)]
pub struct ActionsCli {
    #[command(subcommand)]
    pub cmd: Option<ActionsCmd>,
    #[arg(short = 'n', long, default_value_t = 20)]
    pub limit: i64,
    #[arg(short = 'w', long, default_value = "")]
    pub workflow: String,
    #[arg(short = 'b', long, default_value = "")]
    pub branch: String,
    #[arg(short = 's', long, default_value = "")]
    pub status: String,
    #[arg(short = 'e', long, default_value = "")]
    pub event: String,
    #[arg(short = 'u', long, default_value = "")]
    pub user: String,
    #[arg(short = 'R', long, default_value = "", help = "目标仓库")]
    pub repo: String,
}

#[derive(Subcommand, Debug)]
pub enum ActionsCmd {
    /// 列出最近运行
    List {
        #[arg(short = 'n', long, default_value_t = 20)]
        limit: i64,
        #[arg(short = 'w', long, default_value = "")]
        workflow: String,
        #[arg(short = 'b', long, default_value = "")]
        branch: String,
        #[arg(short = 's', long, default_value = "")]
        status: String,
        #[arg(short = 'e', long, default_value = "")]
        event: String,
        #[arg(short = 'u', long, default_value = "")]
        user: String,
        #[arg(short = 'a', long)]
        all: bool,
        #[arg(short = 'R', long, default_value = "")]
        repo: String,
    },
    /// 看运行详情
    View {
        run: Option<String>,
        #[arg(short = 'j', long, default_value = "")]
        job: String,
        #[arg(short = 'a', long, default_value_t = 0)]
        attempt: i64,
        #[arg(long)]
        log: bool,
        #[arg(long)]
        log_failed: bool,
        #[arg(short = 'v', long)]
        verbose: bool,
        #[arg(short = 'w', long)]
        web: bool,
        #[arg(long)]
        exit_status: bool,
        #[arg(short = 'R', long, default_value = "")]
        repo: String,
    },
    /// 实时盯一个运行到结束
    Watch {
        run: Option<String>,
        #[arg(short = 'i', long, default_value_t = 0)]
        interval: i64,
        #[arg(long)]
        compact: bool,
        #[arg(long)]
        exit_status: bool,
        #[arg(short = 'R', long, default_value = "")]
        repo: String,
    },
    /// 重跑运行
    Rerun {
        run: Option<String>,
        #[arg(long)]
        failed: bool,
        #[arg(short = 'j', long, default_value = "")]
        job: String,
        #[arg(long)]
        debug: bool,
        #[arg(short = 'R', long, default_value = "")]
        repo: String,
    },
    /// 取消运行
    Cancel {
        run: Option<String>,
        #[arg(long)]
        force: bool,
        #[arg(short = 'R', long, default_value = "")]
        repo: String,
    },
    /// 下载运行产物
    Download {
        run: Option<String>,
        #[arg(short = 'D', long = "dir", default_value = ".")]
        dest: String,
        #[arg(short = 'N', long = "name")]
        names: Vec<String>,
        #[arg(short = 'p', long = "pattern")]
        patterns: Vec<String>,
        #[arg(short = 'R', long, default_value = "")]
        repo: String,
    },
    /// 列出工作流
    Workflows {
        #[arg(short = 'n', long, default_value_t = 50)]
        limit: i64,
        #[arg(short = 'a', long)]
        all: bool,
        #[arg(short = 'R', long, default_value = "")]
        repo: String,
    },
    /// 手动触发工作流
    Dispatch {
        workflow: String,
        #[arg(short = 'r', long = "ref", default_value = "")]
        ref_: String,
        #[arg(short = 'F', long = "field")]
        fields: Vec<String>,
        #[arg(short = 'f', long = "raw-field")]
        raw_fields: Vec<String>,
        #[arg(long)]
        json: bool,
        #[arg(short = 'R', long, default_value = "")]
        repo: String,
    },
}

#[derive(Args, Debug)]
pub struct PublishCli {
    #[command(subcommand)]
    pub cmd: Option<PublishCmd>,
    #[arg(short = 'n', long, default_value_t = 30)]
    pub limit: i64,
    #[arg(long = "drafts", default_value_t = true)]
    pub drafts: bool,
    #[arg(long = "no-drafts", help = "列表不含草稿")]
    pub no_drafts: bool,
    #[arg(long = "prereleases", default_value_t = true)]
    pub prereleases: bool,
    #[arg(long = "no-prereleases", help = "列表不含预发布")]
    pub no_prereleases: bool,
    #[arg(short = 'R', long, default_value = "", help = "目标仓库")]
    pub repo: String,
}

#[derive(Subcommand, Debug)]
pub enum PublishCmd {
    /// 列出发行版
    List {
        #[arg(short = 'n', long, default_value_t = 30)]
        limit: i64,
        #[arg(long = "no-drafts")]
        no_drafts: bool,
        #[arg(long = "no-prereleases")]
        no_prereleases: bool,
        #[arg(short = 'R', long, default_value = "")]
        repo: String,
    },
    /// 查看发行版
    View {
        tag: Option<String>,
        #[arg(short = 'R', long, default_value = "")]
        repo: String,
        #[arg(short = 'w', long)]
        web: bool,
        #[arg(short = 'n', long)]
        notes: bool,
    },
    /// 创建发行版并上传附件
    Create {
        tag: String,
        files: Vec<String>,
        #[arg(short = 'R', long, default_value = "")]
        repo: String,
        #[arg(short = 'T', long, default_value = "")]
        title: String,
        #[arg(short = 'n', long, default_value = "")]
        notes: String,
        #[arg(short = 'F', long, default_value = "")]
        notes_file: String,
        #[arg(short = 'p', long)]
        prerelease: bool,
        #[arg(short = 'd', long)]
        draft: bool,
        #[arg(long = "latest")]
        latest: bool,
        #[arg(long = "no-latest")]
        no_latest: bool,
        #[arg(long = "target", default_value = "")]
        commitish: String,
        #[arg(long)]
        generate_notes: bool,
        #[arg(long)]
        verify_tag: bool,
    },
    /// 给已有发行版补传附件
    Upload {
        tag: String,
        files: Vec<String>,
        #[arg(short = 'R', long, default_value = "")]
        repo: String,
        #[arg(long)]
        clobber: bool,
    },
    /// 修改发行版
    Edit {
        tag: String,
        #[arg(short = 'R', long, default_value = "")]
        repo: String,
        #[arg(long = "tag", default_value = "")]
        new_tag: String,
        #[arg(short = 'T', long, default_value = "")]
        title: String,
        #[arg(short = 'n', long, default_value = "")]
        notes: String,
        #[arg(short = 'F', long, default_value = "")]
        notes_file: String,
        #[arg(long = "prerelease")]
        prerelease: bool,
        #[arg(long = "no-prerelease")]
        no_prerelease: bool,
        #[arg(long = "draft")]
        draft: bool,
        #[arg(long = "no-draft")]
        no_draft: bool,
        #[arg(long = "latest")]
        latest: bool,
        #[arg(long = "no-latest")]
        no_latest: bool,
    },
    /// 删除发行版
    Delete {
        tag: String,
        #[arg(short = 'R', long, default_value = "")]
        repo: String,
        #[arg(long)]
        cleanup_tag: bool,
        #[arg(short = 'y', long)]
        yes: bool,
    },
}

#[derive(Args, Debug)]
pub struct ProxyCli {
    #[command(subcommand)]
    pub cmd: Option<ProxyCmd>,
}

#[derive(Subcommand, Debug)]
pub enum ProxyCmd {
    /// 查看加速状态
    Status {},
    /// 开启加速
    On { source: Option<String> },
    /// 关闭加速 (直连)
    Off {},
    /// 恢复默认加速源 v6
    Default {},
    /// 设置加速源
    Set { source: String },
    /// 实测各加速源并选用最快的
    Auto {},
    /// 测试当前加速源连通性
    Test {},
    /// 设置 git 的 HTTP(S) 代理
    Http {
        address: Option<String>,
        #[arg(long)]
        local: bool,
    },
    /// 写入 git insteadOf 规则
    Install {
        #[arg(long)]
        local: bool,
    },
    /// 移除 insteadOf 规则
    Uninstall {
        #[arg(long)]
        local: bool,
    },
    /// Release 专用加速
    Release(ReleaseProxyCli),
}

#[derive(Args, Debug)]
pub struct ReleaseProxyCli {
    #[command(subcommand)]
    pub cmd: Option<ReleaseProxyCmd>,
}

#[derive(Subcommand, Debug)]
pub enum ReleaseProxyCmd {
    /// 查看 Release 专用加速源
    Status {},
    /// 开启 Release 独立加速
    On { source: Option<String> },
    /// Release 直连
    Off {},
    /// 恢复为跟随全局
    Follow {},
    /// 设置 Release 专用加速源
    Set { source: String },
}

#[derive(Args, Debug)]
pub struct AuthCli {
    #[command(subcommand)]
    pub cmd: Option<AuthCmd>,
    #[arg(long = "hostname", default_value = "")]
    pub hostname: String,
    #[arg(long)]
    pub active: bool,
    #[arg(long)]
    pub show_token: bool,
}

#[derive(Subcommand, Debug)]
pub enum AuthCmd {
    /// 看登录状态
    Status {
        #[arg(long = "hostname", default_value = "")]
        hostname: String,
        #[arg(long)]
        active: bool,
        #[arg(long)]
        show_token: bool,
    },
    /// 登录 GitHub
    Login {
        #[arg(long = "hostname", default_value = "")]
        hostname: String,
        #[arg(short = 'p', long, default_value = "")]
        git_protocol: String,
        #[arg(short = 'w', long)]
        web: bool,
        #[arg(long)]
        with_token: bool,
        #[arg(short = 's', long = "scopes")]
        scopes: Vec<String>,
        #[arg(long)]
        clipboard: bool,
        #[arg(long)]
        skip_ssh_key: bool,
        #[arg(long)]
        insecure_storage: bool,
    },
    /// 退出登录
    Logout {
        user: Option<String>,
        #[arg(long = "hostname", default_value = "")]
        hostname: String,
    },
    /// 切换当前账号
    Switch {
        user: Option<String>,
        #[arg(long = "hostname", default_value = "")]
        hostname: String,
    },
    /// 调整授权范围
    Refresh {
        #[arg(long = "hostname", default_value = "")]
        hostname: String,
        #[arg(short = 's', long = "scopes")]
        scopes: Vec<String>,
        #[arg(long = "remove-scopes")]
        remove_scopes: Vec<String>,
        #[arg(long)]
        reset_scopes: bool,
        #[arg(long)]
        clipboard: bool,
        #[arg(long)]
        insecure_storage: bool,
    },
    /// 打印当前账号的令牌
    Token {
        #[arg(long = "hostname", default_value = "")]
        hostname: String,
        #[arg(short = 'u', long, default_value = "")]
        user: String,
        #[arg(long)]
        save: bool,
    },
    /// 让 git 使用 gh 的凭据
    SetupGit {
        #[arg(long = "hostname", default_value = "")]
        hostname: String,
        #[arg(short = 'f', long)]
        force: bool,
    },
}