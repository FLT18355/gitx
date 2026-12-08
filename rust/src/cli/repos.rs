//! repos 分组 (我的仓库) 喵~

use clap::{Args, Subcommand};

#[derive(Args, Debug, Clone, Default)]
pub struct RepoFilterArgs {
    #[arg(short = 'n', long, help = "一次取几个仓库")]
    pub limit: Option<i64>,
    #[arg(short = 'o', long = "owner", default_value = "", help = "看谁的仓库")]
    pub owner: String,
    #[arg(long = "visibility", default_value = "")]
    pub visibility: String,
    #[arg(short = 'l', long = "language", default_value = "")]
    pub language: String,
    #[arg(short = 't', long = "topic", default_value = "")]
    pub topic: String,
    #[arg(long = "source")]
    pub source: bool,
    #[arg(long = "fork")]
    pub fork: bool,
    #[arg(long = "archived")]
    pub archived: bool,
    #[arg(long = "no-archived")]
    pub no_archived: bool,
    #[arg(short = 'q', long = "search", default_value = "", help = "按关键词搜")]
    pub keyword: String,
    #[arg(long = "fresh", help = "不吃本地缓存")]
    pub fresh: bool,
}

impl RepoFilterArgs {
    pub fn to_filters(&self, default_limit: i64) -> crate::repos::Filters {
        crate::repos::Filters {
            owner: self.owner.clone(),
            limit: self.limit.unwrap_or(default_limit),
            visibility: self.visibility.clone(),
            language: self.language.clone(),
            topic: self.topic.clone(),
            source: self.source,
            forks: self.fork,
            archived: self.archived,
            no_archived: self.no_archived,
            keyword: self.keyword.clone(),
            fresh: self.fresh,
        }
    }

    pub fn merge(&self, other: &Self) -> Self {
        let pick = |a: &String, b: &String| if b.is_empty() { a.clone() } else { b.clone() };
        Self {
            limit: other.limit.or(self.limit),
            owner: pick(&self.owner, &other.owner),
            visibility: pick(&self.visibility, &other.visibility),
            language: pick(&self.language, &other.language),
            topic: pick(&self.topic, &other.topic),
            source: self.source || other.source,
            fork: self.fork || other.fork,
            archived: self.archived || other.archived,
            no_archived: self.no_archived || other.no_archived,
            keyword: pick(&self.keyword, &other.keyword),
            fresh: self.fresh || other.fresh,
        }
    }
}

#[derive(Args, Debug)]
pub struct ReposCli {
    #[command(subcommand)]
    pub cmd: Option<ReposCmd>,
    #[command(flatten)]
    pub filters: RepoFilterArgs,
}

#[derive(Subcommand, Debug)]
pub enum ReposCmd {
    /// 列出仓库
    List {
        #[command(flatten)]
        filters: RepoFilterArgs,
        #[arg(long = "json")]
        json_out: bool,
    },
    /// 改仓库设置
    Edit {
        target: Option<String>,
        #[arg(short = 'd', long = "description")]
        description: Option<String>,
        #[arg(short = 'H', long = "homepage")]
        homepage: Option<String>,
        #[arg(short = 't', long = "topic")]
        add_topic: Vec<String>,
        #[arg(long = "remove-topic")]
        remove_topic: Vec<String>,
        #[arg(long = "visibility", default_value = "")]
        visibility: String,
        #[arg(short = 'b', long = "default-branch", default_value = "")]
        default_branch: String,
        #[arg(long = "template")]
        template: bool,
        #[arg(long = "no-template")]
        no_template: bool,
        #[arg(long = "issues")]
        issues: bool,
        #[arg(long = "no-issues")]
        no_issues: bool,
        #[arg(long = "wiki")]
        wiki: bool,
        #[arg(long = "no-wiki")]
        no_wiki: bool,
        #[arg(long = "projects")]
        projects: bool,
        #[arg(long = "no-projects")]
        no_projects: bool,
        #[arg(long = "discussions")]
        discussions: bool,
        #[arg(long = "no-discussions")]
        no_discussions: bool,
        #[arg(short = 'y', long)]
        yes: bool,
        #[command(flatten)]
        filters: RepoFilterArgs,
    },
    /// 查看仓库设置
    View {
        target: Option<String>,
        #[arg(short = 'w', long)]
        web: bool,
        #[arg(long = "json")]
        json_out: bool,
        #[command(flatten)]
        filters: RepoFilterArgs,
    },
    /// 克隆到本地
    Clone {
        target: Option<String>,
        #[arg(short = 'D', long = "dir", default_value = "")]
        dest: String,
        #[arg(short = 'd', long, default_value_t = 0)]
        depth: i64,
        #[command(flatten)]
        filters: RepoFilterArgs,
    },
    /// 新建仓库
    Create {
        name: String,
        #[arg(short = 'd', long, default_value = "")]
        description: String,
        #[arg(short = 'H', long, default_value = "")]
        homepage: String,
        #[arg(long, default_value = "")]
        visibility: String,
        #[arg(long)]
        readme: bool,
        #[arg(short = 'g', long, default_value = "")]
        gitignore: String,
        #[arg(long, default_value = "")]
        license: String,
        #[arg(short = 'p', long, default_value = "")]
        template: String,
        #[arg(short = 's', long, default_value = "")]
        source: String,
        #[arg(long)]
        push: bool,
        #[arg(short = 'c', long)]
        clone: bool,
        #[arg(long)]
        no_issues: bool,
        #[arg(long)]
        no_wiki: bool,
        #[arg(long, default_value = "")]
        team: String,
    },
    /// 复刻到自己的账号
    Fork {
        target: Option<String>,
        #[arg(short = 'c', long)]
        clone: bool,
        #[arg(long)]
        remote: bool,
        #[arg(long, default_value = "")]
        org: String,
        #[arg(long, default_value = "")]
        fork_name: String,
        #[arg(long)]
        default_branch_only: bool,
        #[command(flatten)]
        filters: RepoFilterArgs,
    },
    /// 改仓库名
    Rename {
        target: Option<String>,
        new_name: Option<String>,
        #[command(flatten)]
        filters: RepoFilterArgs,
    },
    /// 归档仓库
    Archive {
        target: Option<String>,
        #[command(flatten)]
        filters: RepoFilterArgs,
    },
    /// 取消归档
    Unarchive {
        target: Option<String>,
        #[command(flatten)]
        filters: RepoFilterArgs,
    },
    /// 与上游 / 源仓库对齐
    Sync {
        target: Option<String>,
        #[arg(short = 's', long, default_value = "")]
        source: String,
        #[arg(short = 'b', long, default_value = "")]
        branch: String,
        #[arg(long)]
        force: bool,
        #[command(flatten)]
        filters: RepoFilterArgs,
    },
    /// 浏览收藏
    Starred {
        #[arg(short = 'n', long, default_value_t = 10)]
        limit: i64,
        #[arg(short = 'o', long = "owner", default_value = "")]
        owner: String,
        #[arg(long, default_value = "created")]
        sort: String,
        #[arg(long, default_value = "desc")]
        order: String,
        #[arg(short = 'l', long = "list")]
        list: bool,
        #[arg(short = 'a', long = "all")]
        all: bool,
        #[arg(long = "json")]
        json_out: bool,
        #[arg(long = "fresh")]
        fresh: bool,
    },
    /// 收藏仓库
    Star {
        target: Option<String>,
        #[command(flatten)]
        filters: RepoFilterArgs,
    },
    /// 取消收藏
    Unstar {
        target: Option<String>,
        #[command(flatten)]
        filters: RepoFilterArgs,
    },
    /// 设为当前目录的默认仓库
    SetDefault {
        target: Option<String>,
        #[command(flatten)]
        filters: RepoFilterArgs,
    },
    /// 删除仓库
    Delete {
        target: Option<String>,
        #[arg(short = 'y', long)]
        yes: bool,
        #[command(flatten)]
        filters: RepoFilterArgs,
    },
}