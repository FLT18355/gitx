//! clap 命令树 (纯 CLI, 无 TUI 库) 喵~

mod basic;
mod ghcmds;
mod repos;
mod ws;

pub use basic::*;
pub use ghcmds::*;
pub use repos::{RepoFilterArgs, ReposCli, ReposCmd};
pub use ws::*;

use clap::{Args, Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(
    name = "gitx",
    version,
    about = "给中国人用的 GitHub 加速与同步工具",
    long_about = "gitx -- 给中国人用的 GitHub 加速与同步工具\n\n拉取 (克隆 / 文件 / Release 附件 / API) 默认走加速镜像, 推送直连 GitHub。\n直接给一个 GitHub 链接或 owner/repo 即可下载: gitx cli/cli\n其它词一律透传 git: gitx status / gitx log --oneline",
    arg_required_else_help = false,
    disable_help_subcommand = false
)]
pub struct Cli {
    #[command(subcommand)]
    pub cmd: Option<Cmd>,
}

#[derive(Subcommand, Debug)]
pub enum Cmd {
    /// 下载仓库 / 文件夹 / 单个文件 / 源码包 / Release 附件 (默认走加速)
    #[command(alias = "clone")]
    Download(DownloadArgs),
    /// 通过 GitHub API 列出并下载 Release 附件
    Release(ReleaseArgs),
    /// 提交并推送 (推送直连, 拉取走加速)
    Push(PushArgs),
    /// 拉取远端更新 (走加速)
    Pull(PullArgs),
    /// 先拉取再推送, 一步完成日常同步
    Sync(SyncArgs),
    /// 更新远端跟踪引用 (走加速)
    Fetch(FetchArgs),
    /// 初始化仓库: 分支 main + 中文友好配置
    Init(InitArgs),
    /// 仓库概览: 状态 / 领先落后 / 最近提交
    Info(PathOnly),
    /// 撤销最近 N 个提交
    Undo(UndoArgs),
    /// 带图形的提交历史 (git log --graph 的上色版)
    #[command(alias = "lg")]
    Graph(GraphArgs),
    /// 分支列表 (等价 gitx branch)
    Branches(BranchesArgs),
    /// 仓库体检: 体积 / 已合并分支 / 打包瘦身
    Tidy(TidyArgs),
    /// 查看或切换远端地址形态 (accel / https / ssh)
    Url(UrlArgs),
    /// 分支: 列表 / 新建 / 重命名 / 删除 / 上游
    Branch(BranchCli),
    /// 切换分支 (新建: gitx switch -c <分支>)
    Switch(SwitchArgs),
    /// 合并分支到当前分支
    Merge(MergeArgs),
    /// 变基
    Rebase(RebaseArgs),
    /// 暂存: 保存 / 查看 / 恢复 / 删除
    Stash(StashCli),
    /// 标签: 列表 / 新建 / 删除 / 推送
    Tag(TagCli),
    /// 提交改动
    Commit(CommitArgs),
    /// 查看改动 diff
    Diff(DiffArgs),
    /// 丢弃工作区 / 暂存区改动
    Discard(DiscardArgs),
    /// 删除未跟踪文件
    Clean(CleanArgs),
    /// 搜索 GitHub 仓库
    Search(SearchArgs),
    /// 查看仓库信息: star / fork / topics / 语言 / 贡献者 / 最新发布
    Stat(StatArgs),
    /// 用浏览器打开当前仓库的 GitHub 页面
    Web(WebArgs),
    /// 从 github/gitignore 拉取 .gitignore 模板
    Ignore(IgnoreArgs),
    /// 远程管理: 查看 / 添加 / 删除 / 重命名 / 改地址
    Remote(RemoteCli),
    /// 子模组: 添加 / 更新 / 查看 / 同步 / 删除
    Submodule(SubmoduleCli),
    /// Pull Request: 列表 / 详情 / 创建
    Pr(PrCli),
    /// 工作流 (Actions): 运行列表 / 日志 / 重跑 / 产物下载
    Actions(ActionsCli),
    /// 发行版管理: 创建 / 上传附件 / 编辑 / 删除
    Publish(PublishCli),
    /// 我的仓库: 挑一个 -> 编辑设置 / 克隆 / 复刻 / 归档 / 删除
    Repos(ReposCli),
    /// 加速管理: 拉取走加速, 推送直连
    Proxy(ProxyCli),
    /// 账号: 登录 / 退出 / 切换 / 权限 / 令牌
    Auth(AuthCli),
    /// 直通 gh api
    Api(ApiArgs),
    /// 工作区: 克隆并统一管理本地仓库
    #[command(alias = "workspace")]
    Ws(WsCli),
    /// 持久化配置
    Config(ConfigCli),
    /// 缓存管理
    Cache(CacheCli),
    /// 守护进程兼容命令 (Rust 版无需 daemon)
    Daemon(DaemonCli),
    /// 自更新到最新版本
    Upgrade(UpgradeArgs),
    /// 环境自检
    Doctor(DoctorArgs),
}

#[derive(Args, Debug)]
pub struct DownloadArgs {
    #[arg(help = "一个或多个 GitHub 链接 (也可写 owner/repo)")]
    pub targets: Vec<String>,
    #[arg(short = 'b', long, default_value = "", help = "指定分支")]
    pub branch: String,
    #[arg(short = 'd', long, help = "克隆深度, 0 = 完整历史")]
    pub depth: Option<i64>,
    #[arg(short = 'x', long, alias = "tarball", help = "下载源码包 tar.gz")]
    pub archive: bool,
    #[arg(short = 'X', long, help = "下载源码包并直接解压 (隐含 -x)")]
    pub extract: bool,
    #[arg(long, help = "连同子模组一起拉取")]
    pub submodules: bool,
    #[arg(long, help = "忽略 .part 断点, 从零下载")]
    pub fresh: bool,
    #[arg(short = 'l', long = "list", help = "仅列出附件 (发布页链接)")]
    pub list_only: bool,
    #[arg(short = 'n', long, default_value_t = 10, help = "发布列表条数")]
    pub limit: i64,
    #[arg(short = 'a', long = "asset", help = "仅下载匹配的附件, 可重复")]
    pub assets: Vec<String>,
    #[arg(long, help = "额外下载源码包 (发布页链接)")]
    pub source: bool,
    #[arg(short = 'o', long, help = "保存路径")]
    pub output: Option<String>,
    #[arg(short = 'f', long = "file", default_value = "", help = "从文本文件读取链接")]
    pub links_file: String,
    #[arg(long, help = "本次使用的加速源")]
    pub proxy: Option<String>,
    #[arg(long, help = "本次直连, 不走加速")]
    pub no_proxy: bool,
}

#[derive(Args, Debug)]
pub struct ReleaseArgs {
    #[arg(help = "owner/repo 或发布页 / 附件链接")]
    pub target: String,
    #[arg(short = 't', long, default_value = "", help = "Release 标签, 默认最新")]
    pub tag: String,
    #[arg(long, help = "列出最近的 Release, 不下载")]
    pub tags: bool,
    #[arg(short = 'n', long, default_value_t = 10, help = "发布列表条数")]
    pub limit: i64,
    #[arg(short = 'a', long = "asset", help = "只下载匹配的附件")]
    pub assets: Vec<String>,
    #[arg(short = 'i', long = "pick", alias = "choose", help = "交互式挑选发布与附件")]
    pub pick: bool,
    #[arg(short = 'l', long = "list", help = "只列出附件清单")]
    pub list_only: bool,
    #[arg(long, help = "额外下载源码包")]
    pub source: bool,
    #[arg(short = 'o', long, default_value = ".", help = "保存目录")]
    pub output: String,
    #[arg(long = "fresh", help = "忽略 .part 断点")]
    pub refresh: bool,
    #[arg(long, help = "本次使用的加速源")]
    pub proxy: Option<String>,
    #[arg(long, help = "本次直连")]
    pub no_proxy: bool,
}

#[derive(Args, Debug)]
pub struct PushArgs {
    #[arg(help = "提交备注; 可加 to <地址> 关联远程")]
    pub words: Vec<String>,
    #[arg(short = 'm', long, default_value = "", help = "提交信息")]
    pub message: String,
    #[arg(short = 'f', long, help = "强制推送")]
    pub force: bool,
    #[arg(short = 'b', long, default_value = "", help = "推送分支, 默认当前分支")]
    pub branch: String,
    #[arg(short = 'C', long, default_value = ".", help = "仓库路径")]
    pub path: String,
    #[arg(long, help = "本次直连")]
    pub no_proxy: bool,
}

#[derive(Args, Debug)]
pub struct PullArgs {
    #[arg(default_value = ".", help = "仓库路径")]
    pub path: String,
    #[arg(long, help = "用变基而不是合并")]
    pub rebase: bool,
    #[arg(long, help = "本次直连")]
    pub no_proxy: bool,
}

#[derive(Args, Debug)]
pub struct SyncArgs {
    #[arg(help = "提交备注")]
    pub words: Vec<String>,
    #[arg(short = 'm', long, default_value = "", help = "提交信息")]
    pub message: String,
    #[arg(long, help = "用合并而不是变基")]
    pub merge: bool,
    #[arg(short = 'f', long, help = "强制推送")]
    pub force: bool,
    #[arg(short = 'C', long, default_value = ".", help = "仓库路径")]
    pub path: String,
    #[arg(long, help = "本次直连")]
    pub no_proxy: bool,
}

#[derive(Args, Debug)]
pub struct FetchArgs {
    #[arg(short = 'p', long, help = "清理远端已删除的分支")]
    pub prune: bool,
    #[arg(short = 'a', long, help = "所有远程")]
    pub all: bool,
    #[arg(long, help = "同时拉取标签")]
    pub tags: bool,
    #[arg(long, help = "本次直连")]
    pub no_proxy: bool,
    #[arg(short = 'C', long, default_value = ".", help = "仓库路径")]
    pub path: String,
}

#[derive(Args, Debug)]
pub struct InitArgs {
    #[arg(trailing_var_arg = true, allow_hyphen_values = true, help = "目录与额外的 git init 参数")]
    pub args: Vec<String>,
    #[arg(long, help = "不写入中文友好配置")]
    pub no_zh: bool,
}

#[derive(Args, Debug)]
pub struct PathOnly {
    #[arg(default_value = ".", help = "仓库路径")]
    pub path: String,
}

#[derive(Args, Debug)]
pub struct UndoArgs {
    #[arg(default_value_t = 1, help = "撤销最近的 N 个提交")]
    pub times: i64,
    #[arg(long, help = "改动保留在暂存区 (默认)")]
    pub soft: bool,
    #[arg(long, help = "改动回到工作区")]
    pub mixed: bool,
    #[arg(long, help = "连改动一起丢弃 (会确认)")]
    pub hard: bool,
    #[arg(short = 'C', long, default_value = ".", help = "仓库路径")]
    pub path: String,
    #[arg(short = 'y', long, help = "跳过确认")]
    pub yes: bool,
}

#[derive(Args, Debug)]
pub struct GraphArgs {
    #[arg(short = 'n', long, default_value_t = 15, help = "显示多少条提交")]
    pub limit: i64,
    #[arg(short = 'a', long, help = "显示所有引用")]
    pub all: bool,
    #[arg(short = 'C', long, default_value = ".", help = "仓库路径")]
    pub path: String,
}

#[derive(Args, Debug)]
pub struct BranchesArgs {
    #[arg(default_value = ".", help = "仓库路径")]
    pub path: String,
    #[arg(short = 'a', long, help = "含远端跟踪分支")]
    pub all: bool,
    #[arg(short = 'n', long, default_value_t = 20, help = "最多显示多少个分支")]
    pub limit: i64,
}

#[derive(Args, Debug)]
pub struct TidyArgs {
    #[arg(short = 'C', long, default_value = ".", help = "仓库路径")]
    pub path: String,
    #[arg(long, help = "删除已合并的本地分支 (会确认)")]
    pub prune: bool,
    #[arg(long = "gc", help = "运行 git gc 打包瘦身")]
    pub gc: bool,
    #[arg(long, help = "--gc 时更彻底 (更慢)")]
    pub aggressive: bool,
    #[arg(short = 'y', long, help = "跳过确认")]
    pub yes: bool,
}

#[derive(Args, Debug)]
pub struct UrlArgs {
    #[arg(help = "accel / https / ssh; 缺省则查看")]
    pub transport: Option<String>,
    #[arg(short = 'r', long, default_value = "", help = "远程名")]
    pub remote: String,
    #[arg(short = 'C', long, default_value = ".", help = "仓库路径")]
    pub path: String,
}

#[derive(Args, Debug)]
pub struct SwitchArgs {
    #[arg(help = "分支名; - 表示上一个分支")]
    pub name: String,
    #[arg(short = 'c', long, help = "新建并切换")]
    pub create: bool,
    #[arg(short = 'f', long, help = "有未提交改动也强制切换")]
    pub force: bool,
    #[arg(long, help = "切到某次提交 (游离 HEAD)")]
    pub detach: bool,
    #[arg(short = 'C', long, default_value = ".", help = "仓库路径")]
    pub path: String,
}

#[derive(Args, Debug)]
pub struct MergeArgs {
    #[arg(help = "要合并进来的分支")]
    pub name: Option<String>,
    #[arg(long, help = "总是生成合并提交")]
    pub no_ff: bool,
    #[arg(long, help = "只把改动放进暂存区, 不提交")]
    pub squash: bool,
    #[arg(long, help = "放弃正在进行的合并")]
    pub abort: bool,
    #[arg(long = "continue", help = "冲突解决后完成合并")]
    pub continue_: bool,
    #[arg(short = 'C', long, default_value = ".", help = "仓库路径")]
    pub path: String,
}

#[derive(Args, Debug)]
pub struct RebaseArgs {
    #[arg(help = "变基目标 (分支 / 标签)")]
    pub onto: Option<String>,
    #[arg(short = 'i', long, help = "交互式变基")]
    pub interactive: bool,
    #[arg(long, help = "放弃正在进行的变基")]
    pub abort: bool,
    #[arg(long = "continue", help = "冲突解决后继续变基")]
    pub continue_: bool,
    #[arg(long, help = "跳过当前这次提交")]
    pub skip: bool,
    #[arg(short = 'C', long, default_value = ".", help = "仓库路径")]
    pub path: String,
}

#[derive(Args, Debug)]
pub struct CommitArgs {
    #[arg(short = 'm', long, default_value = "", help = "提交信息")]
    pub message: String,
    #[arg(short = 'a', long, help = "提交所有已跟踪文件的改动")]
    pub all: bool,
    #[arg(long, help = "修订上一次提交")]
    pub amend: bool,
    #[arg(long, help = "修订时沿用原提交信息")]
    pub no_edit: bool,
    #[arg(long, help = "允许空提交")]
    pub allow_empty: bool,
    #[arg(short = 'C', long, default_value = ".", help = "仓库路径")]
    pub path: String,
}

#[derive(Args, Debug)]
pub struct DiffArgs {
    #[arg(help = "只看这些路径")]
    pub paths: Vec<String>,
    #[arg(short = 's', long, help = "看暂存区与 HEAD 的差异")]
    pub staged: bool,
    #[arg(long, help = "只看统计")]
    pub stat: bool,
    #[arg(long, help = "只列文件名")]
    pub name_only: bool,
    #[arg(short = 'C', long, default_value = ".", help = "仓库路径")]
    pub path: String,
}

#[derive(Args, Debug)]
pub struct DiscardArgs {
    #[arg(required = true, help = "要丢弃改动的文件 / 目录")]
    pub paths: Vec<String>,
    #[arg(short = 's', long, help = "只取消暂存, 保留文件改动")]
    pub staged: bool,
    #[arg(short = 'y', long, help = "跳过确认")]
    pub yes: bool,
    #[arg(short = 'C', long, default_value = ".", help = "仓库路径")]
    pub path: String,
}

#[derive(Args, Debug)]
pub struct CleanArgs {
    #[arg(short = 'd', long = "directories", help = "连未跟踪的目录一起删")]
    pub directories: bool,
    #[arg(short = 'x', long = "ignored", help = "连 .gitignore 忽略的文件一起删")]
    pub ignored: bool,
    #[arg(short = 'y', long, help = "跳过确认")]
    pub yes: bool,
    #[arg(short = 'C', long, default_value = ".", help = "仓库路径")]
    pub path: String,
}

#[derive(Args, Debug)]
pub struct SearchArgs {
    #[arg(help = "搜索词; 留空 = 交互式搜索")]
    pub keyword: Option<String>,
    #[arg(short = 'n', long, help = "显示多少个结果")]
    pub limit: Option<i64>,
    #[arg(long, default_value = "stars", help = "排序: stars / forks / updated")]
    pub sort: String,
    #[arg(short = 'L', long, default_value = "", help = "限定语言")]
    pub language: String,
    #[arg(short = 'i', long, help = "交互式挑选")]
    pub interactive: bool,
    #[arg(short = 'd', long, help = "直接下载选中的仓库")]
    pub download: bool,
    #[arg(short = 'o', long, help = "下载目标路径")]
    pub dest: Option<String>,
    #[arg(long, help = "克隆深度")]
    pub depth: Option<i64>,
    #[arg(long, help = "本次使用的加速源")]
    pub proxy: Option<String>,
    #[arg(long, help = "本次直连")]
    pub no_proxy: bool,
}

#[derive(Args, Debug)]
pub struct StatArgs {
    #[arg(help = "owner/repo 或 GitHub 链接; 缺省取当前仓库 origin")]
    pub target: Option<String>,
    #[arg(long = "json", help = "输出 JSON")]
    pub json_out: bool,
    #[arg(long, help = "本次使用的加速源")]
    pub proxy: Option<String>,
    #[arg(long, help = "本次直连")]
    pub no_proxy: bool,
}

#[derive(Args, Debug)]
pub struct WebArgs {
    #[arg(help = "issues / pulls / releases / actions / wiki / branch / commit")]
    pub what: Option<String>,
    #[arg(short = 'C', long, default_value = ".", help = "仓库路径")]
    pub path: String,
    #[arg(long = "print", help = "只打印地址, 不打开浏览器")]
    pub no_open: bool,
}

#[derive(Args, Debug)]
pub struct IgnoreArgs {
    #[arg(help = "如 python node macos")]
    pub names: Vec<String>,
    #[arg(short = 'l', long = "list", help = "列出可用模板")]
    pub list_only: bool,
    #[arg(short = 'f', long, help = "覆盖已有 .gitignore")]
    pub force: bool,
    #[arg(short = 'o', long, default_value = ".", help = "写入目录")]
    pub output: String,
    #[arg(long, help = "本次使用的加速源")]
    pub proxy: Option<String>,
    #[arg(long, help = "本次直连")]
    pub no_proxy: bool,
}

#[derive(Args, Debug)]
pub struct ApiArgs {
    #[arg(trailing_var_arg = true, allow_hyphen_values = true, help = "gh api 参数")]
    pub args: Vec<String>,
}

#[derive(Args, Debug)]
pub struct UpgradeArgs {
    #[arg(long, help = "只检查是否有新版本, 不安装")]
    pub check: bool,
    #[arg(long, help = "同版本或更旧也强制重装")]
    pub force: bool,
    #[arg(long, help = "本次直连")]
    pub no_proxy: bool,
}

#[derive(Args, Debug)]
pub struct DoctorArgs {
    #[arg(long, help = "交互式修复可自动处理的问题")]
    pub fix: bool,
}

