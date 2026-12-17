---
name: lyco_dev
description: "Production-grade Rust & full-stack engineering workflow (/dev) built on six parallel pillars: stability, maintainability, modularity, ROI, security, ecosystem reuse. Enforces zero-trust typed APIs, graceful fallback, the Rule of 4, TOML-externalized config/i18n, backend-no-UI, lib.rs/no_std-first reuse. Trigger with /dev, lyco_dev, or when architecting, coding, or reviewing Rust/full-stack software."
---

# lyco_dev (`/dev`) — 商业级稳健软件工程规范

## Scheduling

### Goal
以 **稳定性 · 可维护性 · 模块化 · ROI · 安全性 · 生态复用**（六大维度**并列同等重要**，而非前后次序关系）为最高准则，约束从架构设计、选型、编码到提交的每一步，打造**零信任类型安全、商业版权干净、极易维护、充分复用成熟生态、可快速迭代 MVP** 的生产级软件（核心优先 Rust + 现代组件化前端）。

> **起源教训**：曾因依赖外部 AGPL-3.0 协议且存在上游漏洞的中转项目（如 `new-api`），遭遇批量注册刷号与 Token 窃取及不可闭源商用的风险。自此确立：**核心商业系统必须自主可控、零信任强类型边界、可商用授权、最小攻击面**。

### Intent signature
- 用户输入 `/dev` 或提及 `lyco_dev`
- "按我们的工程规范开发 / 重构 / 评审 XXX"
- 搭建新的商业 Rust 后端 + 现代前端（shadcn/ui 等）项目
- 代码审查：检查类型安全、四原则复杂度、配置外置、防刷安全与异常处理

### When to use
- 需求与方向已确认（前置预研可先走 `/lyco`），正式进入**架构设计、脚手架搭建、编码实现、代码审查与重构**阶段。
- 构建商业级后端服务、AI 网关、支付/账本系统、跨端应用或桌面工具。

### When NOT to use
- 需求尚未澄清、还没决定是否自研 -> 先用 `/lyco` 做预研与 build-vs-buy 决策。
- 一次性 20 行临时脚本 -> 不必强制拆多 crate，但仍遵守不吞错与零信任输入。

---

## Six Pillars (六大工程铁律 — 严格执行)

### 1. 稳定性（Stability & Zero-Trust Type Safety）
- **零信任用户输入**：后端从开发第一天起**只接受明确强类型 DTO**（`newtype` / `enum` / 校验结构体），前端必须按后端 API 契约传入精确类型。
- **禁止类型擦除**：严禁在核心业务边界滥用 `serde_json::Value`、`HashMap<String, String>` 或 TypeScript `any` 来绕过类型检查；**用编译期类型验证挡住非法状态**，不靠运行时“猜字段”。
- **异常 Fallback 与结构化报错**：
  - 针对 **服务器断电**（WAL / 事务原子性 / 幂等恢复）、**用户断网**（SSE 断连按已用额度精确核销 / 断点续传）、**上游超时与限流**（熔断切换 / 失败回滚），必须提供明确 Fallback。
  - 所有错误使用结构化错误类型（如 `thiserror`），抛出**清晰错误码 + 上下文原因 + 修复提示**，严禁生产代码出现 `.unwrap()` / `.expect()` / `panic!()` 或吞错返回含糊信息。

### 2. 可维护性（Maintainability — 「四原则」+ 配置外置 + 文档提交）
严格执行 **「四原则（Rule of 4）」**（详见 `resources/rule-of-four.md`）：
- **类型 ≤ 4 成员变量（领域类型默认）**：领域模型 `struct` 默认不超过 **4 个字段**，超出时拆分为语义清晰的子值对象组合；DTO / 配置 / FFI / serde 镜像类型可例外，但须一行注释说明理由，**禁止为凑数字硬拆**。
- **函数 ≤ 4 参数**：单个函数参数不超过 **4 个**；超出时封装为强类型 `Input` / `Context` 结构体。
- **逻辑 ≤ 4 层嵌套**：函数内控制流嵌套不超过 **4 层**；用 early return / `?` 卫语句展平。
- **禁止随意跳转分支**：除错误处理（`?` / 卫语句提前返回）外，禁止复杂多出口跳转与隐式控制流。
- **目录 ≤ 4×4**：单个文件夹下不超过 **4 个子文件夹**，目录总嵌套深度不超过 **4 层**；按多维视角（**前端 `web/`、后端 `server/`、数据库 `db/`、代理网关 `gateway/`**）清晰划分边界。
- **配置与文案彻底外置（TOML）**：业务参数、费率、限流阈值、**i18n 多语言词条** 必须抽离至 `.toml` 配置文件，**严禁写死在代码常量中**，确保外部维护者无需改代码即可运维与本地化。
- **及时 `git commit` + 原理文档**：每个原子功能/修复完成后及时提交，并在 Commit Message 与 `docs/` 中写明 **本次代码目标（Goal）** 与 **实现原理（Design & Why）**。

### 3. 模块化（Modularity & Hard Boundaries）
- **前后端职责硬隔离（无头 OpenAPI 3.1 REST + 独立现代前端）**：
  - **后端**：只负责数据处理、业务规则、持久化与强类型 API；**绝不在后端拼接或绘制 UI**，也**禁止用 CLI 表单式 GUI 强行承载多步骤/实时监控类复杂应用**。后端统一通过无头 REST 服务（如 `axum` + `utoipa` + `tower-http` CORS + `with_graceful_shutdown()`）暴露标准 **OpenAPI 3.1**（`GET /openapi.json`）。
  - **前端**：只负责数据展示、交互与基础输入消毒；按后端 OpenAPI 3.1 契约生成强类型客户端（如 `openapi-typescript`），自由组合 React/`shadcn/ui`、Vue、Tauri 或移动端壳，严禁向后端随意传非约定类型。
- **Cargo Workspace 细粒度拆分 + 多二进制独立部署（防单点重启）**：
  - 将纯领域核心（`*-core`）、协议适配、存储层、上游客户端与薄 HTTP 路由层分离，隔离重依赖，确保日常增量编译控制在 **2–5 秒**。
  - **多二进制职责隔离**：生产级系统禁止把所有业务揉成单一巨石二进制；按变更频率与故障域拆分为多个独立可执行文件（如 `relay-gateway` 转发数据面、`relay-admin` 管理/同步控制面、`relay-billing` 计费账本、`relay-worker` 异步巡检/生图/浏览器任务），通过本地反向代理（如 Pingap）按路径路由、各自独立 systemd 进程 + `with_graceful_shutdown()` 优雅摘流，**改一个模块只编译并重启对应二进制，绝不导致全站中断或全量慢编译**。
- **前端组件化与成熟宿主优先**：
  - **优先参考并复用商业化成熟方案实现，拒绝闭门造车手搓简陋 MVP**：动工前先对标同领域成熟商业产品的布局、信息架构、权限体系（如访客 / 普通用户 / VIP / 管理员分级）与完整交互体验，严禁用残缺的“玩具 Demo”或假交互（如非真流式、无引导页面）充当可用版本。
  - **成熟 UI 宿主与 `@lyco-team/lilyco-ui` 视觉动效规范**：AI / Agent 工作台优先接入成熟开源 UI 宿主（如经 MCP 接入），独立 Web/桌面前端**默认遵循 `@lyco-team/lilyco-ui` 设计规范**（搭配 Tailwind + `shadcn/ui` 等，选型见 `resources/frontend-ecosystem.md`），杜绝从零手搓粗糙布局；团队专用模板/宿主见 `resources/lilyco-stack.md`（可选，存在时优先使用）。
  - **`lilyco-ui` 高级感三准则 & 全量 OpenUI 组件库**：
    1. **高效信息展示**：清晰视觉层次与高信噪比，核心状态、指标与高频操作一屏直达，拒绝无效留白与杂乱堆砌；
    2. **动态动效变化提升加载体验**：异步请求、资产加载与数据切换必须配合流畅的动态加载动效（骨架流光 / `DotMatrixLoader` / `Skeleton` / 渐进揭示 / 进度反馈），显著降低用户等待感知延迟；
    3. **组件信息动效变化连贯**：Tab 切换、状态更新、数值跳动、面板展开收起与交互反馈之间保持连续的物理缓动与视觉锚点衔接，杜绝生硬闪跳或割裂感；
    4. **优先复用 `@lyco-team/lilyco-ui/openui` 全量组件（75+ MIT OpenUI 组件 + Lilyco 动效组件）**：参考本地克隆源码 `~/work/openui`（`https://github.com/thesysdev/openui`），直接从 `@lyco-team/lilyco-ui/openui`（及 `@lyco-team/lilyco-ui/openui.css`）复用 `ThemeProvider`、`BarChart`/`LineChart`/`AreaChart`/`PieChart`/`RadarChart`/`ScatterChart`、`EditableTable`/`Table`、`Card`/`CompositeCardBlock`/`OverviewCardBlock`/`SnippetCardBlock`、`Form`/`Input`/`Select`/`DatePicker`/`Slider`/`OptionCards`/`Chips`、`Tabs`/`Accordion`/`Steps`/`Carousel`/`Modal`、`Callout`/`CodeBlock`/`MarkDownRenderer`、`DotMatrixLoader`/`Skeleton`、`ToolCall`/`OpenUIChat`/`AgentInterface` 与 `lilycoOpenUILibrary`，严禁重复手搓基础图表/表格/表单/卡片。

### 4. ROI（Commercial-First Decision Order）
每次技术/产品决策按以下顺序权衡收益（详见 `resources/roi-and-security.md`）：
1. **商业价值（第一优先）**：直接服务营收闭环、防资金漏洞、商业协议干净（拒绝 AGPL/GPL 传染风险）。
2. **社会效益与贡献（第二优先）**：沉淀可复用开源组件/Skill/文档，形成长期复利。
3. **开发敏捷度（第三优先）**：**优先参考并复用商业化成熟方案实现**，直接对齐成熟产品的完整可用体验与工程水准，**不要自己从零闷头写残缺的简陋 MVP**。

### 5. 安全性（Security & Anti-Abuse）
- **最小攻击面**：后端仅接受强类型白名单输入，拒绝未声明字段（`#[serde(deny_unknown_fields)]`）。
- **防刷与账本风控**：高价值/不可复制资源（AI 算力、代理专线、VIP 订阅）实行**双钱包硬隔离**（实付余额 vs 赠送/签到积分），严防批量注册与免费积分套利；裂变返佣仅在实付订单结算后触发并支持退款冲正。

### 6. 生态复用（Ecosystem Reuse — 与稳定/安全并列的一等原则，`lib.rs` & `no_std` 优先）
- **禁止重造已有成熟轮子，优先对标成熟开源实现**：动工前先调研同领域高星开源项目架构与 **`https://lib.rs` / npm 头部成熟生态库**（如 `tower` / `tower_governor` / `tower-http`、标准流式解析与可视化组件库等），直接借鉴并复用成熟工程范式，杜绝手写简陋替代品。
- **选型标准**：综合 **下载量 + 维护活跃度 + 需求匹配度 + 许可证（MIT/Apache-2.0 优先）** 最小化引入；**优先选择 `no_std` 友好、零重依赖的 crate**。

### 7. 跨平台运维、跨端交付 7 条硬线与测试铁律（Cross-Platform Ops, Delivery & Testing Integrity）
- **跨平台全端构建规范**（详见 `resources/cross-platform-and-testing.md`）：
  - **纯 Rust TLS & 零 C 依赖**：跨平台网络层默认使用 **`rustls-tls`**（禁止默认链接系统 OpenSSL），保证 Linux musl / Windows / macOS / Android / OHOS 零痛交叉编译。
  - **本地交叉编译与去重型 IDE**：桌面/服务端优先 **`zig` + `cargo-zigbuild`**；Android / OHOS 优先 **纯 CLI 工具链（`gradle` + `adb` + `cargo-ndk` / Tauri 2.0 Mobile）**，共享同一份 `*-core` Rust 内核，禁止多语言重复封装 API。
  - 跨平台脚本优先评估 **Nushell** 或 **Brush**。新建结构化流程优先考虑 Nushell，复用 Bash 脚本时优先评估 Brush，并在目标宿主验证兼容性和耗时。
  - **CI 全平台矩阵与 `cargo binstall` 分发**：使用 **GitHub Actions** 自动化构建 **Windows / Linux / macOS / Android / iOS / HarmonyOS / Web (WASM) / `no_std` MCU**；CLI 工具必须配置 `[package.metadata.binstall]` 且 Release 资产命名严格匹配 `{ name }-{ target }{ binary-ext }`。
  - **`.cargo/config.toml` 目标门控**：平台专属链接参数（如 MSVC `/DEBUG:NONE`）必须放在 `[target.'cfg(...)']` 下，严禁污染全局 `[build]`。
- **Web / 移动端 / WebView 跨端交付 7 条硬性规范**：
  1. **禁止隐式横向滚动导航**：严禁依赖隐式横向滚动导航（尤其禁止父级 `overflow: hidden` 吞掉触摸滚动）；移动端一律用网格/换行或底部 TabBar，确保全部入口一屏可见。
  2. **移动端核心入口保留**：移动端隐藏桌面侧栏时，侧栏内的核心表单/授权/操作项必须在主视图保留可见入口。
  3. **移动端触控与安全区**：移动端输入框字号 `≥ 16px`、触控热区 `≥ 44px`（`min-h-11`）、底部留出 `env(safe-area-inset-bottom)` 安全区。
  4. **多语言跟随与状态保留**：支持多语言的界面默认跟随宿主语言，提供显式选择与恢复跟随入口，切换时保留当前输入与结果；业务命令与参数标签必须经外置 `.toml` 提供完整双语，禁止英文模式残留中文。
  5. **WebView 壳兜底铁律**：Android / 桌面 WebView 壳必须实现 `onReceivedError` 中文重试/兜底页、`onShowFileChooser` 文件上传与禁用误触缩放。
  6. **四断点零横向溢出验收**：任何 Web UI 改动必须通过 **`320px / 390px / 768px / 1440px`** 真实浏览器零横向溢出（`scrollWidth <= innerWidth`）与明暗主题验收。
  7. **后端零 UI + OpenAPI 3.1 契约解耦**：复杂交互应用一律采用「无头 Axum REST (`GET /openapi.json` + CORS) + 独立现代前端」，禁止把业务交互硬塞进 CLI 参数表单。
- **测试铁律（绝不造假过测）**：
  - 先评估并确定需求与预期效果，再写充分覆盖正常与异常边界的测试。
  - **严禁通过修改测试、削弱断言来绕过失败**；仅在**确认需求变更**后才允许同步修改测试。
  - 上线前**先备份真实环境数据**，尽量在贴近生产的真实环境中完成端到端实测验证，不停留在纯 Mock。

---

## Structural Flow (开发执行闭环)

1. **SCOPE & ROI**：用一句话确认本次 MVP 目标，按「商业 > 社会 > 敏捷」核对 ROI；检查是否已有 `lib.rs` / 前端生态组件可直接复用。
2. **ARCHITECT**：按「前端 / 后端 / 数据库 / 代理端」视角设计 ≤4×4 目录结构与 TOML 外部配置 Schema；在 `core` 层先定义强类型 API 契约。
3. **IMPLEMENT**：严格遵守四原则（≤4 字段/参数/嵌套）与零信任类型校验；后端不画 UI；为断电/断网/上游异常编写显式 Fallback 与结构化报错。
4. **VERIFY**：跑通强类型单元测试、异常边界测试（含断连/非法输入/防刷）与最小可运行 Demo。
5. **COMMIT & DOC**：及时 `git commit`，同步更新 `docs/` 说明本次代码目标与实现原理。
6. **PUSH → CI/CD → MERGE TO MAIN（交付闭环硬要求）**：
   - 所有任务在 `feat/*`（或 `fix/*` / `chore/*`）分支完成并本地验证后，**必须立即 `git push -u origin <branch>` 并创建指向 `main` 的 PR**；
   - **等待 GitHub Actions CI/CD 全部通过（全绿）**；
   - **CI/CD 通过后立即合并（merge）到 `main` 并删除已合并的短生命周期分支**。不得把已完成工作遗留在本地未 push，也不得绕过 CI/CD 直接推 `main`。

---

## 跨平台应用交付规范

- **Rust CLI / TUI 可以使用 `cargo-binstall` 作为正式部署渠道**，无需为纯终端程序额外封装 GUI 安装包。提供 `cargo binstall` 一行命令、支持的 target、系统依赖和升级方式。未发布到 crates.io 时明确使用 `--git` 或 `--manifest-path`，不要声称裸包名可用。
- `Cargo.toml` 中的 `[package.metadata.binstall]` 必须匹配真实 Release 的标签、文件名和格式，按目标提供预编译资产与 SHA-256。部署验收在空目录使用 `--strategies crate-meta-data` 禁止回退源码编译，运行 `--version` 或最小冒烟测试；未发布或未实测的目标单独标明。GUI 应用仍执行下列原生安装包规范。

- 桌面应用的 Windows 主发布产物使用 MSI，提供开始菜单入口、升级和卸载。Linux 主发布产物使用可执行 AppImage，包含 AppRun、桌面入口、图标与运行资源，列出系统依赖。macOS 使用含 .app 的 DMG。ZIP、tar.gz 只作补充。
- Android 提供 APK，商店渠道按需提供 AAB。iOS 按签名与分发渠道提供 IPA 或 TestFlight。缺少正式签名、公证或平台验证时，明确标注测试状态。
- 产物名包含应用名、版本、平台与架构。Release 附 SHA-256、安装说明、依赖和签名状态。签名密钥仅通过受限凭据提供。
- CI 校验安装包结构，在目标平台验证安装、启动与资源加载。GUI 必须实际启动窗口，覆盖端口冲突和资源路径，不能只测无头模式。未验证项在交付时说明。

## Branch & Release Policy（分支与发布策略）

**标准交付流（强制执行）**：
`切出 feat/* 分支` → `实现 + 本地测试` → **`git push -u origin feat/*`** → **`提 PR 到 main`** → **`等 CI/CD 全绿通过`** → **`merge 到 main` 并删除 `feat/*`**。

长期分支**总数 ≤ 4**，默认只有以下角色；没有实际需求不要建空分支：

| 分支 | 角色 | 规则 |
|---|---|---|
| `main` | 生产 / 稳定 | **只接受通过 CI/CD 的 PR 合并**；禁止直接推送或跳过 CI 强合 |
| `dev` | 集成分支 | 可选集成基线；无多线集成需求时直接 `feat/*` → PR → CI/CD → `main` |
| `release` | 发布线 | 按版本切出；发布后合回 `main` 并删除 |
| `ci-cd` | 流水线 / 自动化 | 仅当流水线需要独立分支时存在；优先用 workflow 文件 |

- `feat/*`、`fix/*`、`chore/*` 是**短生命周期分支**：一个任务一支，工作完成后必须 **push → 提 PR → CI/CD 全绿 → merge 到 `main`**，并在合并后 **立即（最迟 24 小时内）删除**。
- 合并或迁移完成后立即删除远端分支；不得把实验、worktree、stash 当成长期分支，也不得把已完成代码长期滞留在未合并的 `feat/*` 分支上。
- 远端分支超过 4 个视为流程违规：先给待删分支打 `archive/<name>-YYYYMMDD` tag，再删除分支。
- 发布用 tag（`vX.Y.Z`）固化版本，不要长期保留 release 分支。

---

## Guardrails
1. **零容忍 `.unwrap()` / `any`**：核心链路禁止未受控 panic 与类型擦除。
2. **超 4 即审**：发现结构体 >4 字段、函数 >4 参数或 >4 层嵌套、目录 >4 子目录，默认重构拆分；属于 DTO/配置/FFI 等合理例外时必须写明理由，不得机械拆分。
3. **配置零硬编码**：发现写死在代码中的业务阈值、密钥或 i18n 文案，立即抽离到 `.toml`。
4. **后端零 UI**：严禁在 Rust 后端代码中硬拼大段 HTML/CSS 页面作为长期方案（前后端必须解耦）。
5. **许可证红线**：商业闭源项目引入任何 crate 或上游组件前必须核验协议，拒绝 AGPL/GPL 传染。
6. **测试零妥协**：严禁修改测试来绕过失败（除非需求经明确确认变更）；发布前必须备份真实数据并在真实/准生产环境实测。
7. **分支与 CI 闭环（≤ 4 长期分支）**：工作完成后必须 **push `feat/*` → 提 PR → 等 CI/CD 全绿 → merge 到 `main` → 立即删分支**；禁止跳过 CI 直推 `main`，禁止堆积未合并/过期分支。
8. **跨端交付 7 条硬线**：严格执行「禁隐式横滑、保留核心入口、≥16px/≥44px/安全区、双语零残留、WebView 兜底、四断点零溢出、OpenAPI 3.1 前后端解耦」，任何一项不达标不得宣称前端/移动端交付完成。
9. **Rust 本地开发零优化 + Release 交由 GitHub Actions**：本地开发一律保持 `opt-level = 0`（禁用 LLVM 优化）+ `debug = "line-tables-only"`/`0` + `mold`/`wild` + `sccache` + 限并发防 Swap 抖动（`jobs = 6`、`nice -n 10 ionice -c 3`）；所有重型 `--release` / LTO / 跨平台 `musl` / `cargo-binstall` 构建一律交给 **GitHub Actions** 云端编完分发，本机直接拉取成品，不烧开发机 CPU/内存。

## References
- 四原则与目录/配置/Git 检查清单：`resources/rule-of-four.md`
- `lib.rs` 与 `no_std` 生态选型及 Cargo 极速编译指南：`resources/rust-ecosystem-reuse.md`
- 前端开发指南与成熟生态选型（`@base-ui/react`、`@lobehub/icons`、`@tanstack/react-table`、`cmdk`）：`resources/frontend-ecosystem.md`
- 可选：lilyco 生态专用栈（`lilyco-template/web`、DSH、`lilyco-dylib`、`kuake` 缓存，存在时优先使用）：`resources/lilyco-stack.md`
- ROI 评估矩阵、零信任边界与异常 Fallback 规范：`resources/roi-and-security.md`
- 跨平台 `zig`/`cargo-zigbuild`、GitHub Actions 全平台矩阵与测试铁律：`resources/cross-platform-and-testing.md`
- Cloudflare Pages / Workers + Modern Web 5 层极致性能与 3D 动画避坑规范：`resources/cloudflare-edge-perf.md`
- 背景与设计哲学：`docs/principles.md`
