# 飞猫助手 (FlyCat / feishu_docs_sync)

> **仓库主入口**：[README.md](./README.md)。本文档提供简体中文集中说明，与 `README.md` 保持一致。

飞猫助手（FlyCat）是一款将飞书知识库文档与表格离线同步到本地的**双宿工作台应用**：同一套纯 Rust 业务核心与暖纸浮卡 React 界面，同时交付 **Tauri v2 无边框桌面端** 与 **Antigravity SEP-1865 MCP App 插件**，并附带纯 Rust 无头 CLI。

## 核心亮点

- **纯 Rust 核心与三端解耦**：根包 `feishu-docs-sync` 不依赖任何 `tauri::*`，完整封装飞书 OAuth 授权与本地回环回调监听、OpenAPI 分页与 `99991400` 限频指数退避、Docx 转 Markdown 与 `_assets/` 图片本地化、电子表格/多维表格 `.xlsx` 导出、SQLite 新鲜度缓存、回收站安全删除及 SEP-1865 MCP 服务端；桌面壳 `src-tauri/` 仅做薄转发与原生窗口控制。
- **双宿共享数据与无痛升级**：桌面端与 Antigravity 插件默认共享 `%LOCALAPPDATA%\feishu-docs-sync\`；首次启动自动从旧版 `%APPDATA%\com.feishu-docs-sync\` 非破坏复制既有配置与登录态；业务同步目录仅保存 `.feishu-sync-manifest.json`、`.freshness-metadata.db` 与导出的 Markdown/表格/图片。
- **暖纸浮卡三主题（告别 Ant Design）**：默认暖纸浅色 `light`，配 `dark` 深色与 `warm_beige` 米黄羊皮纸，严格隔离在 `.fds-root` 命名空间内；内嵌离线拉丁可变字体（`Inter Variable` + `JetBrains Mono Variable`）与系统中文回退链；AGY 单文件产物 `dist/agy-app.html` 约 700 KiB。
- **高密度桌面工作台体验**：
  - 保留 `gou.md` 脱钩三态复选框（勾选仅表达同步范围，不联动已同步标记也不意外展开/预览）；
  - 左侧透明扁平贴纸空间栏 + 目录树搜索与状态筛选 + 右侧双宿图文 Markdown 预览 + 任务队列与飞书缺权限一键引导；
  - 精简无边框自定义标题栏、独立双栏设置中心（`Ctrl+,`）、`Ctrl+K` 全局搜索、原生缩放（`Ctrl+=/-/0`）、同步中关窗守护与全覆盖暖纸自定义右键菜单。
- **安全边界**：MCP 与前端引导接口绝不回传明文 `appSecret` 或原始 OAuth token；文档与无引用图片删除统一走系统回收站；外部资源管理器与终端进程一律做路径校验并切断 stdio 继承（`Stdio::null()`）。

## 快速上手

### 1. 飞书 OAuth 回调地址

在飞书开放平台应用「安全设置 -> 重定向 URL」中配置：

- `http://localhost:3000/callback` ～ `http://localhost:3010/callback`

### 2. 开发与浏览器预览

```bash
npm install

# 仅前端预览（127.0.0.1:1430，自动使用内置演示数据，零弹窗调试 UI）
npm run dev

# 启动 Tauri v2 无边框桌面开发版
npm run tauri:dev
```

### 3. 全量验证命令

```bash
# Rust 工作区单测 + 真实 MCP stdio 子进程集成测试 + Tauri 权限/CSP 检查
cargo test --workspace

# 前端类型检查与 Vitest 测试
npm run typecheck
npm run test

# 无头 CLI 自检与摘要
cargo run --bin feishu-docs-sync-mcp -- --self-check
cargo run --bin feishu-docs-sync-mcp -- summary --json
```

### 4. 增量发布与接入 Antigravity 插件

```bash
# 按 ui -> agy -> mcp -> desktop 顺序做 SHA-256 指纹增量构建（自动同卷改名避让运行中的 .exe）
pwsh -NoProfile -File scripts/build-release.ps1

# 增量构建插件产物并幂等注册到 ~/.gemini/config/plugins.json
pwsh -NoProfile -File scripts/link-agy-plugin.ps1
```

> 重编插件产物后，若 Antigravity 中此前已打开过旧面板，请关闭并重新打开面板以加载新版 `feishu-docs-sync-mcp.exe` 与 `dist/agy-app.html`。

## 目录结构

```text
feishu_docs_sync/
├── Cargo.toml / src/           # 纯 Rust 核心库与 feishu-docs-sync-mcp 二进制
├── src-tauri/                  # Tauri v2 无边框极薄桌面外壳
├── ui/                         # 暖纸三主题双宿 React 前端与 Vitest 测试
├── tests/mcp_stdio.rs          # MCP 真实进程 stdio 集成测试
├── scripts/                    # build-release.ps1 & link-agy-plugin.ps1
├── plugin.json / mcp_config.json / skills/ / assets/
├── AGENTS.md                   # 开发架构红线与验收命令
└── .agents/steps/              # agy-steps/v1 路线图与分步验收正本（历史 openspec/.claude/TODO.md/DONE.md 原样保留）
```

## 许可证

MIT License
