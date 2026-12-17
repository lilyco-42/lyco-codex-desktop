# lyco-codex 0.2.0 · Linux / Android Termux

原生 Rust CLI、Ratatui TUI，共用同一份任务记录。**这是驱动本机 Codex CLI 或 Claude Code 的工作台，不是模型服务，也不是把 Electron 搬进 Android。** 上游 [Claude Desktop Extra](https://github.com/patrickjaja/claude-desktop-extra) 的 Linux 启动器新增 `--lyco` 分派；原桌面功能和原 pacman 频道不变。仅安装终端版不需要桌面。

## 在线安装与升级

[Release](https://github.com/lilyco-42/lyco-codex-desktop/releases/tag/lyco-v0.2.0) 支持 Linux GNU 和 Android Termux（x86_64、aarch64），并附带离线像素 Logo 编辑器 `logo-studio.html`。使用普通用户运行。脚本从同一版本下载 SHA256SUMS 和当前平台的资产，校验后再安装，不修改 shell 配置。SHA-256 能发现下载损坏，不能替代签名；如需先审阅，下载并检查仓库根目录的 `install.sh` 后再执行。

```bash
curl -fsSL https://raw.githubusercontent.com/lilyco-42/lyco-codex-desktop/main/install.sh | bash
```

Linux 默认安装到 `~/.local/bin`，可设置 `LYCO_BIN_DIR`；Git、tmux、gh、chsrc、Mihomo 和编程引擎使用系统安装。Termux 默认安装到 `$PREFIX/bin` 并按下文安装依赖，`bash -s -- --minimal` 可仅安装主程序。升级用 `curl -fsSL https://raw.githubusercontent.com/lilyco-42/lyco-codex-desktop/main/install.sh | bash -s -- --upgrade`，可另加 `--version 0.2.0` 指定版本。下载依赖仅继承已有代理环境，不会先启动 Clash。

已有 [cargo-binstall](https://github.com/cargo-bins/cargo-binstall) 时，可以用 GitHub 清单直接部署（未上架 crates.io；`--git` 可能拉取较大的上游仓库，网络慢建议用脚本）：

```bash
cargo binstall --git https://github.com/lilyco-42/lyco-codex-desktop --strategies crate-meta-data lyco-codex
```

已克隆仓库时，在仓库根目录运行 `cargo binstall --manifest-path Cargo.toml --strategies crate-meta-data lyco-codex`。版本升级重新运行相同命令。该方式仅安装主程序，不读取安装脚本的 SHA256SUMS，工具依赖需自行安装；如需严格校验，选择脚本。终端运行 `lyco-codex --version` 和 `lyco-codex doctor` 验收，卸载时用对应包管理器或移除安装目录里的 `lyco-codex`，任务记录保留。

## Android 手机：先看这里

Android 9+、64 位 Termux。主推 ARM64。已 root 的手机也用 Termux 普通用户，不要在 `su` 下跑引擎或执行安装器。此程序不申请 root，不管理系统 VPN，不附带节点。**不要在共享存储直接运行二进制**。如下载目录不可读，先在 Termux 运行 `termux-setup-storage` 并授权，或把压缩包复制到 `$HOME`。

1. 在 Termux 同步滚动发行版依赖。先阅读升级清单再确认；老版 APK 自带的 OpenSSL 3 加载不了当前的 Git/Codex。若源不可达，先用 `termux-change-repo` 选择可达的官方镜像。

```bash
pkg upgrade
```

2. 把下载包解压到 Termux 家目录，在新目录中安装。安装器校验随包二进制，使用 Termux 签名仓库安装缺少的 `git gh tmux codex`，按固定 SHA-256 获取 [chsrc v0.2.7](https://github.com/RubyMetric/chsrc/releases/tag/v0.2.7) 和 [Mihomo v1.19.35](https://github.com/MetaCubeX/mihomo/releases/tag/v1.19.35)，已有工具优先。首次安装需联网。上游没有 x86_64 Android 版 chsrc，该架构用 `termux-change-repo` 管理 Termux 源。不会自动换源、启动代理或覆盖已有的 lyco-codex；升级时用 `bash install-termux.sh --upgrade`。

```bash
tar -xzf ~/storage/downloads/lyco-codex-0.2.0-termux.tar.gz -C "$HOME"
```

```bash
cd ~/lyco-codex-0.2.0-termux && bash install-termux.sh
```

3. 沿用自己的登录。首次用 Codex 可运行 `codex login --device-auth`；GitHub 检索需 `gh auth login`。不要把账号、令牌、订阅地址写进任务、验收命令、配置或日志。模型请求由本机引擎按其账号、服务条款和配额结算。建议在 `$HOME` 下可信的 Git 工作区启动。

```bash
lyco-codex doctor
```

```bash
lyco-codex tui
```

## Arch / CachyOS

本地测试包未签名，请先比对 SHA-256。`pacman` 安装 Git、GitHub CLI 和 tmux；Claude Code 或 Codex CLI 至少一个需自行安装并登录。chsrc、Mihomo 使用系统已有命令，按需要从各自上游或受信软件仓库安装。只运行程序不自动提权、换源、改 Git 配置或安装系统软件。

```bash
sudo pacman -U ./lyco-codex-0.2.0-1-x86_64.pkg.tar.zst
```

源码构建（Rust ≥1.98，在 `lyco/` 目录执行）：

```bash
cargo build --locked -j6
```

```bash
./target/debug/lyco-codex tui
```

从本 fork 的桌面启动器进入：将 lyco-codex 加入 PATH 后执行 `../scripts/claude-desktop-launcher.sh --profile=work --lyco tui`。`--lyco` 后的参数原样交给终端版，不启动 Electron。反向入口 `lyco-codex desktop` 需要已安装 `claude-desktop`。未修改的上游安装包没有 `--lyco`。

## 自定义像素 Logo

用浏览器直接打开 `logo-studio.html`（单文件离线，无需联网或安装依赖；也可从 GitHub Release 资产下载）。画布支持 16×8、24×12、32×16，画完可对照「终端预览」的 `▀` 半块字符效果，再点「导出 Logo」保存 `lyco-logo.json`。

```bash
LYCO_LOGO=./lyco-logo.json ./target/debug/lyco-codex tui
```

JSON 为行数组，每格是 `#RRGGBB` 或 `null`，文件不超过 8 KiB；终端高度或宽度不足时 Logo 自动隐藏，任务区照常使用。`LYCO_LOGO` 从 0.2.0 起随仓库版和 Release 二进制提供；crates.io 上的 0.1.0 不包含该功能。

## 第一项任务

`n` 新建，`s` 用 3–5 个英文分号分隔的公开关键词检索 GitHub，`r` 用引擎预研，`d` 录入决策，`x` 开发或续跑，`b` 后台，`a` 接回，`i` 交接，`l` 切换日志，`[` / `]` 翻页，`v` 验收，`p` 设置代理，`q` 退出。窄屏自动上下分栏。需要引擎时会提示输入 yes，CLI 则直接执行。以下是等价 CLI 示例，在同一个 shell 和可信的 Git 项目内使用，来源、结论、验收命令必须替换成你的实际内容：

```bash
id=$(lyco-codex new '为终端任务增加恢复功能' --accept '中断后能按原会话继续，回归测试通过' --engine codex)
```

```bash
lyco-codex scan "$id" 'terminal multiplexer' 'tmux session' 'terminal resume'
```

```bash
lyco-codex research "$id"
```

```bash
lyco-codex decide "$id" adopt https://github.com/tmux/tmux https://github.com/zellij-org/zellij '使用系统已有 tmux，减少自建进程托管成本'
```

```bash
lyco-codex run "$id" --bg
```

```bash
lyco-codex logs "$id"
```

```bash
lyco-codex verify "$id" -- cargo test --locked
```

- `new` 只记录目标、验收、工作目录和引擎（Android 优先 Codex，Linux 优先 Claude）。`scan` 只将显式检索词交给 gh，去重记录仓库、许可、推送时间和星数；推送时间不是实质维护日期。`research` 将内置 lyco-skill、任务内容和候选发送给你选择的引擎。Claude 用 plan + 只读工具清单；Codex 请求 read-only 沙箱。宿主信任、MCP 和沙箱能力仍以实际引擎为准。
- 允许线下预研。`decide` 硬性校验两个去重 HTTPS 来源、策略和成本收益理由，不替人核实证据真伪。`run` 在原目录加载 lyco_dev、验收、决策和交接记录，Claude 使用 acceptEdits，Codex 请求 workspace-write；不传跳过审批参数。只对受信项目运行。规范中的发布流程不等于本工具有发布授权，工具本身不自动 commit、push 或合并。`rules lyco-skill` / `rules lyco-dev` 输出内置主文件快照，不依赖手机安装技能；引用的扩展资源、专家技能不随包分发。
- `Review` 表示模型正常结束，不等于通过。`verify` 直接执行你提供的程序和参数，不经 shell；只有退出码 0 才记 `Verified`，其含义仅为该次检查通过。再次运行引擎会清空旧凭据。命令本身要能验证你的目标，测试充分性、代码规范和外部 CI 仍需审查。
- `list` 查 ID，`show ID` 看 JSON。`attach ID` 只接回仍在运行的 tmux；按 `Ctrl-b` 再按 `d` 离开。退出后 `note ID '已完成的部分和下一步'` 再 `resume ID`，使用记录的精确 UUID，不取项目最近一次会话。若未收到 ID 会新开会话；只有确定原历史丢失才用 `run ID --fresh`。断网或被系统杀死后手动恢复，不盲目重试、不恢复机器内存。Termux 可手动 `termux-wake-lock`，结束后 `termux-wake-unlock`，Doze、强停和重启仍可能中断进程。

## 国内工具和隐私边界

- `lyco-codex gh auth status`、`lyco-codex chsrc list`、`lyco-codex clash -v` 直接调用独立工具。按需使用 `lyco-codex clash -f "$HOME/.config/mihomo/config.yaml"` 在另一个终端启动你自己的配置。已有 Clash 客户端时无需启动第二个内核。`chsrc set` 会改变相应工具配置，仅在你明确执行时生效。
- `lyco-codex proxy 7897` 固定为本机 HTTP/mixed 端口；`proxy auto` 按列表挑第一个监听端口，**不验证服务身份**，仅在信任本机监听服务时启用；没有监听则报错。`proxy off` 清除子进程代理变量，`proxy inherit` 恢复默认继承。不会更改系统代理；外部程序自行配置的网络策略不受环境变量保证。
- `$LYCO_HOME/<profile>` 默认 `~/.local/state/lyco-codex/default`，配置为 `config.toml`，可参照 `defaults.toml`；language 取 auto/zh/en，engine 取 auto/claude/codex。`CLAUDE_PROFILE` 隔离任务和默认 Claude 配置目录，Codex 账号由自身管理。目录 0700，任务文件 0600，同任务文件锁防重入，写临时文件、刷盘后原子替换。状态与日志为本地明文，可能包含模型输出和命令参数，不要提交。不同任务操作同一目录不互斥，建议独立 worktree。

## 构建和验证

`cargo test --locked`、`cargo clippy --all-targets --locked -- -D warnings`，构建后运行 `python3 -I tests/flows.py`（需 Python 3、tmux）。测试使用离线引擎协议夹具，不消费模型配额。Android 需 NDK、cargo-ndk 及两个 Android Rust target：`cargo ndk -t arm64-v8a -t x86_64 -p 28 build --locked -j6`。`bash package.sh` 在独立临时目录打包；Arch 需要 makepkg。发行优化构建交由 CI。本次本地为未签名 debug 构建，不是正式 Release。

设计依据：[上游打包项目](https://github.com/patrickjaja/claude-desktop-extra)、[Termux Codex](https://github.com/termux/termux-packages/tree/master/packages/codex)、[Termux gh](https://github.com/termux/termux-packages/tree/master/packages/gh)、[tmux 与精确恢复的区别](https://www.reddit.com/r/ClaudeWorkflows/comments/1uy88ix/workflow_persistent_claude_code_sessions_per/)。两份技能主文件来自本机已安装版本，保留各自 MIT 许可，个人路径改为 `~`。chsrc、Mihomo 和其他外部工具独立安装，遵循各自许可。