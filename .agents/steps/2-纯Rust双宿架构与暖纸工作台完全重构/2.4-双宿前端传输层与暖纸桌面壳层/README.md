---
schema: agy-steps/v1
kind: segment
id: "2.4"
step: 2
title: 双宿前端传输层与暖纸桌面壳层
status: planned
status_label: 待开工
summary: 重建 ui/ 双入口前端，移除 Ant Design，落地 Transport/HostBridge 解耦、暖纸三主题、离线可变字体、无边框顶栏、右键菜单、状态栏与双栏设置中心
---

# 2.4 双宿前端传输层与暖纸桌面壳层

> 状态：**⬜ 待开工**（2026-12-25 已立案）｜ 上级：[步骤 2：纯Rust双宿架构与暖纸工作台完全重构](../README.md)

## 计划

彻底移除 Ant Design 与历史废弃前端代码，搭建与 `projects-mgr` 同源的 `ui/` 双入口 React 19 前端骨架，完成双宿通信桥接、暖纸三主题视觉体系与全部通用桌面壳层组件，为 `2.5` 业务工作台铺好零退化的底座。

- **打算怎么做**：
  1. 更新 `package.json`、`tsconfig.json`、`vite.config.ts`（固定 `127.0.0.1:1430` + `strictPort`）与 `vite.agy.config.ts`（`vite-plugin-singlefile` 输出 `dist/agy-app.html`），移除 `antd`、`@ant-design/icons` 及旧 `src/` 废弃代码，安装 `@fontsource-variable/inter`、`@fontsource-variable/jetbrains-mono`、`@modelcontextprotocol/ext-apps`、`@tauri-apps/plugin-dialog`、`zod`、`@testing-library/react`、`jsdom`；
  2. 实现严格解耦的双宿层：`ui/src/transport/{types,tauriTransport,mcpAppTransport,previewTransport}.ts`、`ui/src/host/{types,tauriHostBridge,agyHostBridge,previewHostBridge}.ts`，以及 `ui/index.html` → `ui/src/main.tsx` 和 `ui/agy-app.html` → `ui/src/agy-main.tsx`（严格先注册 SEP-1865 回调再 `connect()`，防护 AGY 主题不被本地偏好覆盖）；
  3. 编写 `.fds-root` 命名空间样式：`fonts.css`（仅拉丁可变子集、中文回退链写 `var()` 外侧）、`theme.css`（暖纸 `light` 默认 / `dark` / `warm_beige` 三主题 + 防漂白 `color-mix` 顶栏与侧栏 + 去鼠标点击粗黑框）、`shell.css`、`desktop-host.css`；
  4. 实现核心壳层组件：`TopBar`（40px 无边框拖拽区、零实心深蓝大块、专题切换、紧凑 `⚙ 设置` 与贴边三键）、`StatusBar`（26px、路径右键与非 100% 缩放直达）、单实例 `ContextMenuProvider`（智能翻转防缩放裁切、放行原生输入框、全应用禁用浏览器默认右键菜单）与双栏 `SettingsModal`（外观与显示 / 飞书开放平台与账号授权 / 同步目录与工作台 / 宿主与插件信息）。
- **明确不碰什么**：不在业务组件中直接 import `@tauri-apps/*` 或 `@modelcontextprotocol/ext-apps`，不在顶栏塞主题三段开关或缩放胶囊。

## 结果

尚未开工（2026-12-25 已立案）。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
| :---: | :--- | :--- | :--- |
| `2.4.1` | 清理旧 `antd` 依赖与废弃目录，配置 `ui/` 双入口 Vite/TS 与双宿 `Transport` + `HostBridge` | 尚未开工 | — |
| `2.4.2` | 落地 `.fds-root` 暖纸三主题、离线可变字体与 `TopBar` / `StatusBar` / `ContextMenuProvider` 壳层 | 尚未开工 | — |
| `2.4.3` | 实现双栏 `SettingsModal`（外观缩放 + 飞书配置/OAuth 授权 + 同步目录/工作台 + 宿主信息）并跑通双宿构建与单测 | 尚未开工 | — |

## 详细材料

- [总施工计划](../施工计划：纯Rust双宿架构与暖纸工作台完全重构.md)
- [步骤 2 说明](../README.md)
