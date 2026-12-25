# 施工计划：纯Rust双宿架构与暖纸工作台完全重构

按 `projects-mgr` 标杆架构与暖纸浮卡视觉体系，把飞猫助手彻底重写为「纯 Rust 核心库 + Tauri v2 无边框桌面端 + Antigravity MCP App 单文件插件」双宿工作台，保留全部飞书知识库同步业务并清零 7 项已知缺陷，不碰定时后台巡检、多账号切换和在线 Diff。

> 状态：**⬜ 已立案待开工**（2026-12-25）｜ 归属：[步骤 2：纯Rust双宿架构与暖纸工作台完全重构](README.md) ｜ 编号：`2.1`–`2.6`

## 一、当前现状核实

以下均为 2026-12-25 直接查阅 `F:\okzkx\feishu_docs_sync` 与参考标杆 `F:\okzkx\projects-mgr` 源码并实跑测试后的核实结论：

1. **后端重耦合且缺少纯 Rust 核心** — 属实（出处：`src-tauri/Cargo.toml`、`src-tauri/src/commands.rs` 164KB、`src-tauri/src/lib.rs`）：
   - 全部 26 个命令与业务编排、OAuth 会话读写、同步任务线程都直接绑死在 `tauri::AppHandle` 上；`mcp.rs`（84KB）实际是飞书 OpenAPI 客户端而非对外的 MCP App 服务端。
   - `local_agent.rs`（15KB）拉起了一个无写鉴权的 `axum` 本地 HTTP 服务，仅用于旧版浏览器调试，引入了多余的 `axum` / `tower-http` 依赖。
2. **前端体量臃肿且偏离桌面视觉规范** — 属实（出处：`package.json`、`src/components/HomePage.tsx` 52KB、`.claude/docs/show.png`）：
   - 前端依赖 `antd` 6 与 `@ant-design/icons` 6，整体为纯白 `#ffffff` + 高饱和亮蓝按钮 + 系统白标题栏；同时残留大量仅单测引用或完全废弃的 `src/services/*.ts` 与 `src/core/*.ts`。
   - 缺少 `ui/index.html` + `ui/agy-app.html` 双宿构建、`Transport` / `HostBridge` 解耦、离线可变字体、原生 WebView 缩放、无边框标题栏、双栏设置中心与暖纸自定义右键菜单。
3. **既有业务扎实且测试基线全绿** — 属实（出处：2026-12-25 实跑结果）：
   - `cargo test` 92/92 通过，`npm run test` 92/92 通过，`npm run typecheck` 通过。
   - 已有能力覆盖：飞书 OAuth 授权与自动刷新、OpenAPI 分页与 `99991400` 6 次指数退避限频重试、Docx 完整块转 Markdown 与图片 FNV-1a 本地化、Sheet/Bitable 导出 `.xlsx`、`gou.md` 脱钩三态复选框、串行 400ms 新鲜度检测与 SQLite 缓存、本地独有节点清理、右侧只读 Markdown 预览与任务队列。
4. **实盘查出 7 项具体缺陷** — 属实（出处：已逐条登记至[待修复清单](../待修复清单/待修复清单.md) `F-01`..`F-07`）：
   - 包含原 `TODO.md` 的表格在线打开页面不存在（`F-01`）、无勾选多空间整库同步被后端校验误拒（`F-02`）、本地打开表格拼 `.md` 导致打不开 `.xlsx`（`F-03`）、嵌套文档删除/强更漏删 `_assets/`（`F-04`）、表格导出状态轮询死循环缺超时（`F-05`）、含跳过文档的任务进度条走不到 100%（`F-06`）、非 Tauri 环境预览看不了本地图片（`F-07`）。
5. **参考标杆形态已核实** — 属实（出处：`F:\okzkx\projects-mgr`、`C:\Users\zengkaixiang\.agents\rules\tauri-desktop-standards.md`）：
   - 根 `Cargo.toml` 为 Workspace（`members = [".", "src-tauri"]`，`edition = "2024"`），纯 Rust 核心库与 `src/bin/<app>-mcp.rs` 在根包，`src-tauri/` 仅做桌面薄壳；双宿共享 `%LOCALAPPDATA%\<app>\` 原生数据目录，`${PLUGIN_DATA}` 为空时自动回落原生目录。

## 二、分段拆解与验收标准

### 2.1 纯 Rust 业务核心与 Workspace 拆解

- **一句话目标**：建立根 Workspace 与零 `tauri::*` 依赖的纯 Rust 核心库 `feishu-docs-sync`，承接全部飞书同步业务、新偏好存储与旧数据无缝迁移，并一次修清 `F-01`..`F-06` 后端缺陷。
- **交付内容**：
  - 根 `Cargo.toml`（Workspace + `feishu-docs-sync` lib）与清晰模块：`model`、`security`（路径规范化/越界拦截、系统资源管理器打开/定位、终端无注入启动、`Stdio::null()` 管道隔离、`trash` 回收站安全删）、`storage`（共享 `%LOCALAPPDATA%\feishu-docs-sync\`、`--data-dir`/`--data_dir`/`--state-dir` 覆盖、首次自动从旧 `%APPDATA%\com.feishu-docs-sync\` 复制配置与会话、原子 UTF-8 写入、`AppPreferences` 含 `theme`/`uiZoom`/`sidebarWidth`/`splitPreview`、manifest + SQLite 新鲜度库）、`feishu`（OpenAPI + 纯 Rust 本地 OAuth 回调监听器 `localhost:3000–3010` + 限频退避 + 导出 60s 超时）、`render`（Docx→Markdown + 预览内联图片映射 `F-07` 后端支撑）、`sync`（引擎 + 修复 `F-02`/`F-04`/`F-05`/`F-06`）、`service`（统一 `FeishuSyncService` + 事件广播）、`cli.rs`、`logging.rs`。
  - 数据模型保留 `obj_type`（区分 `docx` / `sheet` / `bitable` / `wiki` / `folder`）与 `output_path`（供前端直接打开正确 `.md` 或 `.xlsx`，修清 `F-01`/`F-03`）。
- **过关判定线**：`cargo test --lib` 全量通过（涵盖迁移过来的全部 92+ 项测试 + 新缺陷回归与安全路径测试），且根包 `Cargo.toml` 零 `tauri` 依赖。
- **明确不碰什么**：本段暂不重写前端页面，也不急于打包最终桌面安装程序。

### 2.2 纯 Rust MCP 服务端与插件封装

- **一句话目标**：基于纯 Rust 核心交付零 Tauri 依赖的 `feishu-docs-sync-mcp.exe` SEP-1865 stdio 服务端及全套 AGY 插件声明文件。
- **交付内容**：
  - `src/mcp/{mod.rs, protocol.rs, server.rs, tools.rs}` 与 `src/bin/feishu-docs-sync-mcp.rs`（同时支持 `--mcp`、`--version`、`--self-check`、`--data-dir` / `--data_dir` / `--state-dir` / `--plugin-root` / `--app-html`）。
  - 实现 `initialize`、`ping`、`resources/list`、`resources/read`（`ui://feishu-docs-sync/app.html`，`text/html;profile=mcp-app`，硬校验 `<= 10 MiB`）、`tools/list`（含入口 `open_feishu_docs_sync` 支持 `aux_pane` + `global`，模型可见只读工具 `list_feishu_spaces` / `get_feishu_sync_summary`，以及全部 `fds_*` 业务工具，严禁返回明文 `appSecret` 或 raw token）。
  - 新增 `plugin.json`、`mcp_config.json`、`assets/logo.svg`、`skills/feishu-docs-sync/SKILL.md`、`AGENTS.md`。
- **过关判定线**：无头 MCP stdio 集成测试全绿（握手、通知不回包、资源读取与大小校验、工具 1:1 派发、凭据脱敏、`--data_dir=` 空串自动回落原生目录）。
- **明确不碰什么**：不改用户的 `~/.gemini/config/config.json`，不自动往全局注册表写入未确认配置。

### 2.3 Tauri v2 无边框桌面薄壳与权限体系

- **一句话目标**：将 `src-tauri/` 瘦身为纯薄壳（`feishu-docs-sync-desktop`），配置无边框阴影窗口、全量必需 `capabilities` 与启动无闪烁原生缩放。
- **交付内容**：
  - 重写 `src-tauri/Cargo.toml`、`src-tauri/src/main.rs`、`src-tauri/src/lib.rs`、`src-tauri/src/commands.rs`，移除旧 `local_agent.rs`、`axum`、`tower-http`、`tauri-plugin-oauth`、`tauri-plugin-opener`，改为仅依赖 `feishu-docs-sync` + `tauri` + `tauri-plugin-dialog`。
  - 更新 `src-tauri/tauri.conf.json`（固定开发端口 `127.0.0.1:1430`、`visible: false`、`decorations: false`、`shadow: true`、含 `font-src 'self' data:;` 的 CSP）与 `src-tauri/capabilities/default.json`（显式声明拖拽/最小化/最大化/关窗/强毁/原生缩放/目录选择全套权限）。
  - 实现多屏安全窗口尺寸/位置恢复、`setup()` 内 `win.set_zoom(clamped)` 先于 `win.show()`、桌面专属 `set_ui_zoom` / `force_close_window` 与服务事件桥接。
- **过关判定线**：`cargo test --workspace` 与 `cargo check --workspace` 全绿，静态检查确认 `capabilities/default.json` 与 `tauri.conf.json` 所有必配权限与 CSP 齐备。
- **明确不碰什么**：不在 `src-tauri/` 里写任何同步/渲染/解析业务逻辑。

### 2.4 双宿前端传输层与暖纸桌面壳层

- **一句话目标**：彻底告别 Ant Design，以 `ui/` 双入口架构落地完全对标 `projects-mgr` 的暖纸三主题视觉基底与无边框桌面壳层。
- **交付内容**：
  - 清理 `antd`、`@ant-design/icons` 及旧版死代码（`src/services/*`、`localAgentRuntime.ts` 等），安装 `@fontsource-variable/inter`、`@fontsource-variable/jetbrains-mono`、`@modelcontextprotocol/ext-apps`、`@tauri-apps/plugin-dialog`、`zod`、`vite-plugin-singlefile`、`@testing-library/react`、`jsdom`。
  - 落地 `ui/index.html` + `ui/src/main.tsx`（桌面与浏览器预览）及 `ui/agy-app.html` + `ui/src/agy-main.tsx`（严格先注册 SEP-1865 回调再 `app.connect()`）；严守跨端边界 `ui/src/transport/*` 与 `ui/src/host/*`。
  - 落地 `.fds-root` 命名空间样式：`fonts.css`（仅拉丁可变子集、中文回退链写 `var()` 外侧）、`theme.css`（暖纸 `light` 默认 / `dark` / `warm_beige` 三主题 + 防漂白 `color-mix` 顶栏/侧栏 + 去鼠标点击粗黑框）、`shell.css`、`desktop-host.css`。
  - 实现 `TopBar`（40px 无边框拖拽、零实心深蓝大块、专题切换、紧凑 `⚙ 设置` 与贴边三键）、`StatusBar`（26px、路径右键与非 100% 缩放直达）、全局单实例 `ContextMenuProvider`（智能翻转、放行原生输入框、全应用拦截浏览器原生右键菜单）与双栏 `SettingsModal`（外观与显示 / 飞书开放平台与账号授权 / 同步目录与工作台 / 宿主与插件信息）。
- **过关判定线**：`npm run typecheck`、`npm run test`、`npm run build` 与 `npm run build:agy` 全部通过；样式静态核验无裸全局污染选择器。
- **明确不碰什么**：不引入任何第三方重型 UI 组件库，不在顶栏堆砌主题三段开关或缩放胶囊。

### 2.5 知识库同步工作台与任务队列重写

- **一句话目标**：在暖纸双宿壳层中完整重写飞书知识库同步、文档预览与任务队列三大业务视图，100% 保留并升级所有核心交互。
- **交付内容**：
  - **左侧空间监控栏（`SpaceSidebar`）**：严格采用 `projects-mgr` 同款透明扁平贴纸行（未选中无边框无白卡砖墙、仅选中轻浮高亮 + 内缩状态竖条）、空间搜索筛选、账号连接态微标与一键 OAuth 授权入口、可拖拽宽度手柄。
  - **知识库树与操作区（`KnowledgeWorkspace`）**：完整保留 `gou.md` 脱钩三态复选框、新增树关键词搜索与状态筛选芯片、清晰版本标签（`本地 vX / 远端 vY`）、新鲜度状态图标、父节点聚合进度、仅本地远端无标签、行内悬停快捷动作、全功能暖纸右键菜单（资源管理器打开/定位、终端打开、复制路径、预览、飞书在线打开、单篇重拉、强制更新、移入回收站），以及轻盈通透的二级工具栏（开始同步 / 全部刷新 / 强制更新 / 批量删除，无勾选默认整库同步与全量刷新）。
  - **右侧分屏 Markdown 预览（`MarkdownPreviewPane`）**：暖纸浮卡阅读排版（`14px / 1.78`），Tauri 与 MCP 双宿均能正常显示本地相对图片（修清 `F-07`），安全外链浏览器打开。
  - **任务队列视图（`TaskQueueView`）**：暖纸浮卡任务列表、实时进度条（修清 `F-06`）、可展开错误列表与飞书缺失权限一键申请提示、开始/重试/删除/清空/恢复队列。
  - **全局快捷键与关窗守护**：`Ctrl+K` 全局检索、`Ctrl+,` 设置中心、`Ctrl+=/-/0` & `Ctrl+滚轮` 原生缩放、`Alt+←/→` 历史导航、`Ctrl+B` 侧栏折叠、`Ctrl+/` 快捷键速查、进行中同步关窗二次确认。
- **过关判定线**：Vitest 全量测试通过（迁移并覆盖三态复选框、`gou.md`、飞书表格在线链接 `F-01`、预览外链与本地图片、设置中心、右键菜单、双宿工作台交互），`package.json` 与源码零 `antd` 残留。
- **明确不碰什么**：不强改用户本地已同步的 Markdown 文件结构，不静默硬删用户本地文件（删除一律走回收站）。

### 2.6 增量构建脚本与全链路双宿验收

- **一句话目标**：补齐 `projects-mgr` 同款增量发布脚本，并通过内置浏览器 + 真机桌面 `.exe` + 真实 MCP stdio 三层实测完成封口交付。
- **交付内容**：
  - 落地 `scripts/build-release.ps1`（SHA-256 指纹缓存 + Windows 运行中 `.exe` 同卷改名避让）与 `scripts/link-agy-plugin.ps1`。
  - 清理仓库冗余垃圾（如 2.7 MB 未使用的 `meta.json`，同时严格保留历史旧文档）并更新 `README.md` / `README.zh-CN.md` 反映最新双宿结构与用法。
  - 分层实测验收：
    1. `cargo test --workspace` + `npm run typecheck` + `npm run test` 全绿；
    2. `npm run build` + `npm run build:agy`，核对 `dist/agy-app.html` 体积远低于 10 MiB；
    3. 启动本地 Vite 预览服务，用 Harness 内置浏览器（`browser`）实际检查暖纸浅色 / 深色 / 米黄羊皮纸三主题、双栏设置中心、右键菜单、知识库树与预览分屏、任务队列及窄屏响应式；
    4. 执行一次 Release 构建，对 `feishu-docs-sync.exe` 做 `SetProcessDPIAware()` + `EnumWindows` `PrintWindow` 截屏（落 `%TEMP%` 并读图复核）与 `WM_CLOSE` 3 秒退出实测，同时对 `feishu-docs-sync-mcp.exe` 做真实 stdio 协议实测，验完立即清理临时进程与截图。
- **过关判定线**：全部自动化测试、单文件体积、三主题视觉复核、真机截屏 + `WM_CLOSE` 与真实 MCP stdio 链路全部通过，[待修复清单](../待修复清单/待修复清单.md) `F-01`..`F-07` 全部核销闭环。
- **明确不碰什么**：不在迭代过程频繁弹出 `.exe` 窗口打扰桌面，严禁将任何临时截图或测试数据目录留入 Git 仓库。
