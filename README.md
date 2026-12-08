# gitx

给中国人用的 GitHub 加速与同步工具。纯 Rust CLI，拉取走加速镜像，推送直连 GitHub。

- 纯 CLI：不引入任何 TUI 库
- 加速：克隆 / 源码包 / 单文件 / Release 附件 / API 默认走加速
- 推送：直连 GitHub，避免镜像改写出错
- 配色：Catppuccin Mocha 紫系
- 无守护进程：Rust 启动本身够快

## 安装

从 [Releases](https://github.com/FLT18355/gitx/releases) 下载对应平台的压缩包，解压后把 `gitx` 放到 `PATH` 即可。

| 平台 | 文件 |
| --- | --- |
| Linux x86_64 | `gitx-linux-amd64.tar.gz` |
| Linux arm64 | `gitx-linux-arm64.tar.gz` |
| Windows x86 | `gitx-windows-x86.zip` |
| macOS arm64 | `gitx-macos-arm64.tar.gz` |

也可以从源码构建：

```bash
git clone https://github.com/FLT18355/gitx.git
cd gitx/rust
cargo build --release
# 产物: target/release/gitx
```

## 快速开始

```bash
# 加速克隆（默认带完整历史）
gitx https://github.com/user/repo
gitx user/repo

# 只下源码包
gitx user/repo -x

# 下单个文件 / 子目录
gitx user/repo/blob/main/README.md
gitx user/repo/tree/main/src

# 下载 Release 附件
gitx release user/repo --asset linux
```

## 常用命令

| 命令 | 说明 |
| --- | --- |
| `gitx <链接>` / `gitx owner/repo` | 下载仓库（也可 `-x` 源码包、`-X` 解压） |
| `gitx release <repo>` | Release 列表 / 附件下载 / 源码包 |
| `gitx push` / `pull` / `sync` | 提交推送 / 拉取 / 一步同步 |
| `gitx branch` / `switch` / `merge` / `rebase` | 分支操作 |
| `gitx stash` / `tag` / `remote` / `submodule` | 日常 git 操作 |
| `gitx info` / `graph` / `undo` / `tidy` | 仓库概览 / 历史 / 撤销 / 瘦身 |
| `gitx ws` | 多仓库工作区：克隆、登记、批量同步 |
| `gitx search` / `stat` / `web` / `ignore` | 搜索 / 仓库概览 / 打开网页 / gitignore 模板 |
| `gitx pr` / `actions` / `publish` | PR / 工作流 / 发行版 |
| `gitx repos` / `auth` / `api` | 我的仓库 / 账号 / 直通 gh api |
| `gitx proxy` | 加速源：状态 / 开关 / 测速 / Release 独立加速 |
| `gitx config` / `cache` | 配置 / 缓存 |
| `gitx upgrade` / `doctor` | 自更新 / 环境自检 |

完整参数用 `gitx <命令> --help`；也可以把 git 命令直接透传：`gitx status`。

## 加速策略

默认加速源为 `https://v6.gh-proxy.org`。可用 `gitx proxy` 查看或切换：

```bash
gitx proxy status
gitx proxy on v4
gitx proxy auto
gitx proxy off
gitx proxy release on v4   # 只让 Release 走加速
```

指定加速源失败时，按 `v6 → v4 → gh-proxy` 依次重试；只有显式 `--no-proxy` 才直连。

## 构建检查

```bash
cd rust
cargo build
cargo build --release
```

CI：推送任意新 tag 自动构建 Linux x86_64 / Linux arm64 / Windows x86 / macOS arm64，并创建 GitHub Release。

## 许可

MIT，版权归 `FLT18355`。
