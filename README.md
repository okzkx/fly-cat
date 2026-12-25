# 飞猫助手 (FlyCat / feishu_docs_sync)

将飞书知识库文档与表格离线同步到本地的**双宿工作台应用**：同一套纯 Rust 核心库与暖纸浮卡 React 界面，同时交付 **Tauri v2 无边框桌面端** 与 **Antigravity SEP-1865 MCP App 插件**，并附带无头纯 Rust CLI。

**简体中文详细说明**：[README.zh-CN.md](./README.zh-CN.md)

## 核心特性

- **纯 Rust 双宿架构**：根包 `feishu-docs-sync`（零 `tauri::*` 依赖）统一承载飞书 OAuth 授权与纯 Rust 本地回调监听、OpenAPI 分页与 `99991400` 限频退避、Docx→Markdown 与图片本地化、电子表格/多维表格 `.xlsx` 导出、SQLite 版本新鲜度检测、系统回收站安全删除与 SEP-1865 MCP 服务端；`src-tauri/` 仅保留无边框窗口、原生缩放与命令转发薄壳。
- **桌面端 + AGY 插件共享数据目录**：桌面端与 Antigravity 插件默认共享 `%LOCALAPPDATA%\feishu-docs-sync\`，首次升级自动无损复制迁移旧版 `%APPDATA%\com.feishu-docs-sync\` 的配置与登录态；严禁向用户同步目录写入应用私有配置或日志（仅保留兼容的 `.feishu-sync-manifest.json`、`.freshness-metadata.db` 与输出文档/图片）。
- **暖纸浮卡三主题（零 Ant Design）**：默认暖纸浅色 `light`（`#f8f4d8` 画布 / `#fcfcf3` 浮卡 / `#f2eccd` 顶栏 / `#1b568e` 深墨蓝），配 `dark` 与 `warm_beige`；离线拉丁可变字体（`Inter Variable` + `JetBrains Mono Variable`）；AGY 宿主单文件产物 `dist/agy-app.html` 体积约 700 KiB（远低于 10 MiB 门禁）。
- **脱钩三态选择与全套工作台体验**：严格保持 `gou.md` 复选框脱钩语义（勾选仅表达同步范围，不联动已同步状态或触发预览）；内置扁平贴纸空间侧栏、目录树搜索与同步状态筛选、双宿图文 Markdown 预览、任务队列与飞书缺权限一键引导、双栏设置中心（`Ctrl+,`）、全局命令搜索（`Ctrl+K`）、桌面原生缩放（`Ctrl+=/-/0`）与全覆盖暖纸自定义右键菜单。
- **凭据安全与回收站删除**：MCP 工具与前端引导接口绝不回传明文 `appSecret` 或原始 OAuth token；删除已同步文档与无引用 `_assets/` 一律移入系统回收站（`trash` crate）。

## 技术栈

| 层级 | 技术 | 说明 |
| :--- | :--- | :--- |
| 纯 Rust 核心 & MCP/CLI | Rust (Edition 2024) + `rusqlite` + `ureq` + `trash` | 零 `tauri::*` 依赖，产出库与 `feishu-docs-sync-mcp.exe` |
| 桌面原生壳 | Tauri v2 (`src-tauri`) + `tauri-plugin-dialog` | 无边框阴影窗口、启动无闪烁原生缩放、多屏几何记忆、`WM_CLOSE` 守护 |
| 双宿前端 | React 19 + TypeScript 5 + Vite 7 + `vite-plugin-singlefile` | 零 Ant Design，双宿统一 `{ transport, hostBridge }` |
| 插件协议 | SEP-1865 (`@modelcontextprotocol/ext-apps`) | 支持 Antigravity 右侧 Aux Pane 与全屏 Global 模式 |

## 快速开始与开发命令

### 环境要求

- Node.js 18+ 与 npm
- Rust 工具链（支持 Edition 2024）
- Windows PowerShell 7（`pwsh`，用于增量构建与插件注册脚本）

### 安装与日常开发

```bash
# 安装前端依赖
npm install

# 启动本地 Vite 预览（127.0.0.1:1430，自带完整演示数据，便于浏览器可视化调试）
npm run dev

# 启动 Tauri v2 桌面端开发模式
npm run tauri:dev
```

### 飞书 OAuth 回调地址配置

在飞书开放平台应用后台的「安全设置 -> 重定向 URL」中预先配置以下本地回环地址：

- `http://localhost:3000/callback` ～ `http://localhost:3010/callback`

### 测试与检查

```bash
# 纯 Rust 核心、MCP stdio 真实子进程集成测试与桌面权限/CSP 测试
cargo test --workspace

# 前端 TypeScript 类型检查与 Vitest 单测 / 工作台集成测试
npm run typecheck
npm run test

# 无头 CLI 自检与同步摘要（支持 --json）
cargo run --bin feishu-docs-sync-mcp -- --self-check
cargo run --bin feishu-docs-sync-mcp -- summary --json
```

### 增量发布构建与 Antigravity 插件注册

```bash
# SHA-256 指纹增量构建全部四目标：ui -> agy -> mcp -> desktop
# 自动避让运行中的 .exe 并校验 dist/agy-app.html < 10 MiB
pwsh -NoProfile -File scripts/build-release.ps1

# 仅检查哪些目标需要重编 / 强制全量重编
pwsh -NoProfile -File scripts/build-release.ps1 -CheckOnly
pwsh -NoProfile -File scripts/build-release.ps1 -Force

# 构建 AGY 插件产物并幂等写入 ~/.gemini/config/plugins.json
pwsh -NoProfile -File scripts/link-agy-plugin.ps1
```

## 项目结构

```text
feishu_docs_sync/
├── Cargo.toml                  # Rust Workspace 根包（纯业务核心 + feishu-docs-sync-mcp）
├── src/                        # 纯 Rust 核心（零 tauri 依赖）
│   ├── feishu/                 # 飞书 OpenAPI 客户端与纯 Rust OAuth 回调监听
│   ├── mcp/                    # SEP-1865 stdio MCP 服务端与工具派发
│   ├── model/ render/ security/ service/ storage/ sync/
│   └── bin/feishu-docs-sync-mcp.rs
├── src-tauri/                  # Tauri v2 无边框极薄桌面外壳（feishu-docs-sync.exe）
├── ui/                         # 双宿 React 前端（Tauri 桌面 + AGY 单文件插件）
│   ├── src/transport/          # TauriTransport / McpAppTransport / PreviewTransport
│   ├── src/host/               # TauriHostBridge / AgyHostBridge / PreviewHostBridge
│   ├── src/styles/             # 暖纸三主题（.fds-root 严格隔离）与离线可变字体
│   ├── src/components/         # TopBar / SpaceSidebar / KnowledgeWorkspace / Preview / TaskQueue / SettingsModal / ContextMenu
│   └── tests/                  # Vitest 领域工具、壳层与完整工作台集成测试
├── tests/mcp_stdio.rs          # 真实 MCP 子进程 stdio 集成测试
├── scripts/                    # build-release.ps1 增量构建 & link-agy-plugin.ps1 插件注册
├── plugin.json / mcp_config.json / skills/ / assets/   # Antigravity 插件清单与资源
├── AGENTS.md                   # 工程架构红线与验收命令
└── .agents/steps/              # agy-steps/v1 开发路线图与分段验收正本（历史旧文档均原样保留）
```

## 许可证

MIT License
