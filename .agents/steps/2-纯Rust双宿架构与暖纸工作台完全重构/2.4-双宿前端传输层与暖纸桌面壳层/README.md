---
schema: agy-steps/v1
kind: segment
id: "2.4"
step: 2
title: 双宿前端传输层与暖纸桌面壳层
status: completed
status_label: 收官
summary: 已移除 Ant Design 与旧废弃前端，搭建严格跨端解耦的 ui/ 双宿底座、暖纸三主题、离线可变字体、无边框顶栏、暖纸右键菜单与双栏设置中心（dist/agy-app.html 仅 596 KB）
---

# 2.4 双宿前端传输层与暖纸桌面壳层

> 状态：**✅ 收官**（2026-12-25）｜ 上级：[步骤 2：纯Rust双宿架构与暖纸工作台完全重构](../README.md)

## 计划

彻底移除 Ant Design 与历史废弃前端代码，搭建与 `projects-mgr` 同源的 `ui/` 双入口 React 19 前端骨架，完成双宿通信桥接、暖纸三主题视觉体系与全部通用桌面壳层组件，为 `2.5` 业务工作台铺好零退化的底座。

- **明确不碰什么**：不在业务组件中直接 import `@tauri-apps/*` 或 `@modelcontextprotocol/ext-apps`，不在顶栏塞主题三段开关或缩放胶囊。

## 结果

- **彻底去 Ant Design 并建立双宿边界**：删除旧 `antd`、`@ant-design/icons` 及废弃 `src/` 前端代码（净删 9,310 行）；建立 `ui/src/transport/{types,tauriTransport,mcpAppTransport,previewTransport}.ts` 与 `ui/src/host/{types,tauriHostBridge,agyHostBridge,previewHostBridge}.ts`，并落地双入口 `ui/index.html` → `main.tsx` 与 `ui/agy-app.html` → `agy-main.tsx`（严格在 `app.connect()` 前注册全部 SEP-1865 回调）。
- **暖纸三主题与离线可变字体落地**：`.fds-root` 严格收口 `light`（暖纸浅色默认）/ `dark` / `warm_beige` 三套色板、`color-mix()` 防漂白顶栏与侧栏派生、中文回退外置与去点击粗黑框；仅打包 `Inter Variable` + `JetBrains Mono Variable` 拉丁可变子集（合计 88.8 KB）。
- **通用壳层组件齐备**：落地 40px 无边框一体化 `TopBar`（零实心深蓝大块 + 桌面贴边窗口三键）、26px `StatusBar`、单实例智能翻转 `ContextMenuProvider`（放行原生输入框，全局拦截 WebView 浏览器右键菜单）与双栏 `SettingsModal`（外观主题缩略卡 + 80%–150% 原生缩放 + 飞书配置脱敏留存密钥/OAuth 授权 + 宿主能力矩阵）。
- **验证结果**：`npm run typecheck` 零错误、`npm run test` 13/13 通过、`npm run build` 桌面 JS 仅 259 KB、`npm run build:agy` 产出 `dist/agy-app.html` 仅 596.71 KB（远低于 10 MiB 门禁）。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
| :---: | :--- | :--- | :--- |
| `2.4.1` | 清理旧 `antd` 依赖与废弃目录，配置 `ui/` 双入口 Vite/TS 与双宿 `Transport` + `HostBridge` | 已落地并通过类型检查与 8 项领域工具回归 | `14d0d5a` |
| `2.4.2` | 落地 `.fds-root` 暖纸三主题、离线可变字体与 `TopBar` / `StatusBar` / `ContextMenuProvider` 壳层 | 已落地并通过类型检查 | `864dbd7` |
| `2.4.3` | 实现双栏 `SettingsModal`（外观缩放 + 飞书配置/OAuth 授权 + 同步目录/工作台 + 宿主信息）并跑通双宿构建与单测 | 已落地并通过 13/13 Vitest 与双宿构建（AGY 单文件 596.71 KB） | `b685ce4` |

## 详细材料

- [总施工计划](../施工计划：纯Rust双宿架构与暖纸工作台完全重构.md)
- [步骤 2 说明](../README.md)
