---
schema: agy-steps/v1
kind: step
id: 2
title: 纯Rust双宿架构与暖纸工作台完全重构
milestone: M2
status: completed
status_label: 全段收官
summary: 按 projects-mgr 双宿标杆彻底重写飞猫助手：纯 Rust 业务内核、SEP-1865 MCP App 服务端、Tauri v2 无边框薄壳、暖纸三主题无 Ant Design 工作台，并清零 7 项已知缺陷
updated_at: "2026-12-25"
docs:
  plans:
    - title: 施工计划：纯Rust双宿架构与暖纸工作台完全重构
      path: 施工计划：纯Rust双宿架构与暖纸工作台完全重构.md
---

# 步骤 2：纯Rust双宿架构与暖纸工作台完全重构

> 状态：**✅ 全段收官**（2026-12-25 `2.1`–`2.6` 全部收官并 `--no-ff` 合回 `master`）｜ 对应[执行路线图](../学习目标实现步骤.md)

本步骤把飞猫助手（FlyCat）从早期的「单体重耦合 Tauri 原型 + 纯白 Ant Design 后台风」彻底重构为与 `projects-mgr` 一脉相承的**纯 Rust 核心 + Tauri v2 桌面端 / Antigravity MCP App 双宿暖纸工作台**，在不丢任何既有飞书同步能力的前提下，一并清零实盘查出的 7 项真实缺陷。

## 计划

### 为什么要做这一步

1. **架构债过重**：旧版 `src-tauri/src/commands.rs` 膨胀到 164KB 且强耦合 `tauri::*`，无法直接复用到 MCP 服务端或无头 CLI；为浏览器调试硬塞的 `local_agent.rs` HTTP 服务还缺写鉴权、前端残留大量已废弃的 `src/services/*`。
2. **缺少 AGY MCP App 双宿形态**：无法作为原生 SEP-1865 插件在 Antigravity 侧栏或全屏直接打开并共享同一套 Rust 内核与本地数据目录。
3. **视觉与桌面质感差距大**：旧版采用 Ant Design 6 纯白后台风 + 系统原生白标题栏，打包单文件超 1.1 MB，缺少你习惯的暖纸三主题、无边框自定义标题栏、原生 WebView 缩放、双栏设置中心与暖纸浮卡自定义右键菜单。
4. **存在 7 项实盘缺陷**：含表格在线链接页面不存在（原 `TODO.md`）、多空间整库同步被误拒、本地打开表格拼错 `.md`、嵌套文档漏删 `_assets/`、导出轮询缺超时、跳过文档进度不到 100%、非 Tauri 预览看不了本地图片。

### 总体打算怎么干

按「先后端内核 → 再双宿外衣（MCP + Tauri）→ 再前端底座与壳层 → 再业务工作台 → 最后构建与全链路验收」拆为 6 个可独立验收交付的中步骤（`2.1`–`2.6`），全部在两级分支 `master → step/2 → step/2.M` 上逐小步验收留痕。

### 明确不碰什么（红线）

- **不删历史文档**：原样保留 `openspec/`、`.claude/`、`.cursor/`、`TODO.md`、`DONE.md`、`CLAUDE.md` 供复核。
- **不破坏用户已有同步数据**：保持同步目录内的 `.feishu-sync-manifest.json`、`.freshness-metadata.db` 与 `<Space>/<Folder>/<Title>.md/.xlsx` 目录规范 100% 兼容，并对旧版 `%APPDATA%\com.feishu-docs-sync\` 的配置与登录态做自动无痛迁移（只复制不删除旧文件）。
- **不经 MCP 泄露凭据**：任何 MCP 工具返回值均严禁返回明文 `appSecret` 或原始 OAuth token。
- **不塞远期功能**：定时后台巡检、多账号档案、在线 Diff 等均留在[外置拓展需求](../外置拓展需求/外置拓展需求.md)，本步严禁夹带。

## 结果

步骤 2（`2.1`–`2.6` 共 6 个分段）已全部交付并通过全链路双宿验收，正式将飞猫助手重构为与 `projects-mgr` 同标杆的纯 Rust + Tauri v2 + Antigravity MCP App 双宿暖纸工作台：

- **纯 Rust 核心与无头 MCP/CLI**：根包 `feishu-docs-sync`（零 `tauri::*` 依赖）统一封装飞书 OAuth + 纯 Rust 本地回环回调（`3000–3010`）、OpenAPI 分页与 `99991400` 限频退避、Docx→Markdown 与图片本地化、表格/多维表 `.xlsx` 导出、SQLite 新鲜度、系统回收站安全删除与外部进程 `Stdio::null()` 隔离；产出纯 Rust 二进制 `feishu-docs-sync-mcp.exe`（5.11 MiB，支持 SEP-1865 39 项工具、`aux_pane`+`global` 双入口、`--help`/`--self-check`/`summary|tasks|spaces --json`，严禁泄露明文密钥或令牌）；双宿默认共享 `%LOCALAPPDATA%\feishu-docs-sync\` 并自动无损复制迁移旧版数据。
- **Tauri v2 无边框薄壳与暖纸三主题工作台**：`src-tauri/` 瘦身为纯转发薄壳（`feishu-docs-sync.exe` 14.13 MiB，净减 15k+ 耦合代码，移除无鉴权 `local_agent.rs`）；前端彻底移除 `antd`，以 `.fds-root` 严格隔离暖纸三主题（`light`/`dark`/`warm_beige`）与离线拉丁可变字体，单文件插件 `dist/agy-app.html` 仅 715.41 KiB（远低于 10 MiB）；完整保留 `gou.md` 脱钩三态选择，交付扁平贴纸空间栏、双行防挤压知识库树、双宿图文预览、任务队列、双栏设置中心（`Ctrl+,`）、`Ctrl+K` 全局搜索、桌面原生缩放与全覆盖暖纸自定义右键菜单。
- **缺陷清零与全链路实测证据**：[待修复清单](../待修复清单/待修复清单.md) 中 `F-01`–`F-07` 全部核销；`cargo test --workspace` 97/97 全绿、`npm run typecheck` 通过、`npm run test` 16/16 全绿；内置浏览器二轮走查（含三主题与 `720×800` 零横向溢出）全过；`scripts/build-release.ps1` 首编与二次 0.23 秒增量跳过均通过；Release 版 CLI/MCP stdio 端到端通过；真机 `feishu-docs-sync.exe` `PrintWindow` `1668×1034` 审图通过且 `WM_CLOSE` 60 ms 干净退出（`ExitCode=0`）。历史旧文档（`openspec/`、`.claude/`、`TODO.md`、`DONE.md`、`CLAUDE.md`）全部原样保留。

## 施工顺序

| 段 | 文件夹 | 计划做什么 | 实际结果 | 状态 |
| :---: | :--- | :--- | :--- | :---: |
| **2.1** | [2.1-纯Rust业务核心与Workspace拆解](2.1-纯Rust业务核心与Workspace拆解/README.md) | 改造 Cargo Workspace、抽离零 `tauri::*` 纯 Rust 核心库、统一数据目录与旧数据迁移、内置纯 Rust OAuth 回调与系统打开安全层、根治后端 6 项缺陷 | 已落地纯 Rust 核心库并清零 F-01..F-06 后端缺陷（92/92 测试通过） | ✅ 收官 |
| **2.2** | [2.2-纯Rust-MCP服务端与插件封装](2.2-纯Rust-MCP服务端与插件封装/README.md) | 实现 SEP-1865 纯 Rust stdio MCP 服务端（`feishu-docs-sync-mcp.exe`）与 `plugin.json` / `mcp_config.json` / `SKILL.md` / `AGENTS.md` | 已交付无头 MCP 二进制与插件封装（39 项工具 + 真实进程集成测试通过） | ✅ 收官 |
| **2.3** | [2.3-Tauri无边框桌面薄壳与权限体系](2.3-Tauri无边框桌面薄壳与权限体系/README.md) | 重写 `src-tauri/` 极薄桌面壳，启用无边框阴影窗口、完整 `capabilities`、启动无闪烁原生缩放与窗口几何记忆，移除 `local_agent.rs` | 已完成薄壳瘦身与权限不变量验收（Workspace 96/96 通过，净减 15k+ 耦合代码） | ✅ 收官 |
| **2.4** | [2.4-双宿前端传输层与暖纸桌面壳层](2.4-双宿前端传输层与暖纸桌面壳层/README.md) | 重建 `ui/` 目录，移除 `antd`，落地双宿 `Transport` + `HostBridge`、暖纸三主题、离线可变字体、无边框顶栏、右键菜单、状态栏与双栏设置中心 | 已完成去 Ant Design 暖纸双宿壳层（13/13 单测过，AGY 单文件 596.7 KB） | ✅ 收官 |
| **2.5** | [2.5-知识库同步工作台与任务队列重写](2.5-知识库同步工作台与任务队列重写/README.md) | 完整重写空间扁平侧栏、脱钩三态知识库树、搜索筛选、双宿图文 Markdown 预览、任务队列与全局快捷键/关窗拦截 | 已完整重写暖纸业务工作台与任务队列，Vitest 16/16 全绿，AGY 单文件 713.8 KiB | ✅ 收官 |
| **2.6** | [2.6-增量构建脚本与全链路双宿验收](2.6-增量构建脚本与全链路双宿验收/README.md) | 落地 `build-release.ps1` / `link-agy-plugin.ps1`，执行浏览器三主题走查、真机 `.exe` 截屏与 `WM_CLOSE` 3 秒退出、真实 MCP stdio 端到端实测 | 已完成增量构建、浏览器二轮走查、真机截屏/60ms 退出与 MCP 实测，核销全部 7 项缺陷 | ✅ 收官 |

## 详细材料

- [总施工计划：纯Rust双宿架构与暖纸工作台完全重构](施工计划：纯Rust双宿架构与暖纸工作台完全重构.md)
- [待修复清单](../待修复清单/待修复清单.md)
- [外置拓展需求](../外置拓展需求/外置拓展需求.md)
