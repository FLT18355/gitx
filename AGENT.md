# gitx Rust 重写 — 进度与说明

目标：在 `rust/` 目录用 Rust 重写 Python 版 gitx。纯 CLI，不引入任何 TUI 库（无 ratatui / crossterm / dialoguer 等），交互只用 stdin/stdout 普通问答。每完成一组大功能提交一次。

## 当前状态

- [x] Cargo 工程、clap 命令树、中文帮助
- [x] 配置层：`~/.config/gitx/config.toml`，带注释、类型校验、旧 JSON 迁移
- [x] 加速层：v6 / v4 / gh-proxy / 自定义 URL、`GITX_PROXY`、Release 独立加速、insteadOf 安装/卸载、测速
- [x] 网络层：GitHub API（token / 缓存 / 限流提示）、断点续传下载
- [x] git 层：状态 / 分支 / 领先落后 / pull / push / fetch / 标签 / 子模组 / 仓库维护
- [x] 下载：整仓库 / 稀疏子目录 / 单文件 / 源码包 + 解压
- [x] Release：列表 / 交互挑选 / 附件下载 / 源码包 / 续传
- [x] 日常：push / pull / sync / fetch
- [x] 仓库：init / info / undo / graph / tidy / url / commit / diff / discard / clean
- [x] 分支：branch（list/new/rename/delete/upstream）/ switch / merge / rebase
- [x] 暂存、标签、远程、子模组、PR
- [x] 工作区 ws：多空间、克隆、登记、移除、列表、status、sync/fetch、each、find、root、use、move、spaces、drop、prune
- [x] 探索：search / stat / web / ignore 模板
- [x] gh 写操作：publish / actions / auth / repos / api / repo 编辑
- [x] 配置命令：config list/get/set/reset/path/edit/zh
- [x] 缓存命令：cache info/list/prune/clear
- [x] 自检：doctor / doctor --fix
- [x] 自更新：upgrade（查 Release、下载二进制、替换自身）
- [x] GitHub Actions 发布工作流：linux x86_64 / linux arm64 / windows x86 / macOS arm64

## 与 Python 版的差异

1. **daemon**：Rust 启动本身没有 Python 导入开销，`daemon status/start/stop/restart` 保留为无副作用兼容命令；`daemon bench` 仍可实测本机启动耗时。
2. **交互挑选**：不做方向键 / 全屏滚动，改为编号 + 关键词筛选的普通终端问答，符合“纯 CLI、不引 TUI 库”。
3. **upgrade**：按当前平台选择 Release 附件并替换当前可执行文件；找不到匹配二进制时打印下载地址，不强行安装 Python wheel。
4. **缓存**：`repos` 的 gh 列表/详情当前每次回源（暂无 `--fresh` 的实际作用），API 只读请求仍缓存 5 分钟。

## 目录结构

```
rust/
├── Cargo.toml
└── src/
    ├── main.rs          入口 / git 透传 / 下载简写 / 欢迎页
    ├── cli/             clap 命令树
    ├── handlers/        命令分发与参数组装
    ├── config.rs        TOML 配置 + 加速源解析
    ├── git.rs           git 命令封装
    ├── github.rs        URL / owner-repo 解析
    ├── net.rs           HTTP / API / 断点续传
    ├── cache.rs         ~/.cache/gitx 键值缓存
    ├── download.rs      仓库 / 文件夹 / 文件 / 源码包
    ├── release.rs       Release 列表与附件
    ├── repo.rs          仓库级命令
    ├── branch.rs        分支命令
    ├── stash.rs         暂存
    ├── tag.rs           标签
    ├── remote.rs        远程
    ├── submodule.rs     子模组
    ├── workspace/       工作区
    ├── hub.rs           search / stat / web / ignore
    ├── pr.rs            PR
    ├── actions.rs       Actions
    ├── publish.rs       发行版
    ├── auth.rs          账号
    ├── repos/           我的仓库
    ├── proxy.rs         加速管理
    ├── settings.rs      config / doctor / daemon
    └── upgrade.rs       自更新
```

## 构建与检查

```bash
cd rust
cargo build
cargo clippy --all-targets
cargo build --release
```

发布：推送 `v*` 标签触发 `.github/workflows/release.yml`，产出：

| 平台 | 文件 |
| --- | --- |
| Linux x86_64 | `gitx-linux-amd64.tar.gz` |
| Linux arm64 | `gitx-linux-arm64.tar.gz` |
| Windows x86 | `gitx-windows-x86.zip` |
| macOS arm64 | `gitx-macos-arm64.tar.gz` |

## 待办

- [ ] 端到端冒烟：下载 / Release / repos / actions（受镜像可用性影响）
- [ ] 为解析与配置补少量单元测试
- [ ] 清理 dead code 警告
- [ ] 如需与 Python 版逐项对齐，补齐 repos 缓存与 `--fresh`

## 约定

- 代码只放 `rust/`。
- 输出用 Catppuccin Mocha 紫系配色；表格为普通终端表格。
- 注释只写代码看不出的原因，保持简洁。