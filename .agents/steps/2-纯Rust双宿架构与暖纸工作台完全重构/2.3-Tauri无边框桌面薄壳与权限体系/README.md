---
schema: agy-steps/v1
kind: segment
id: "2.3"
step: 2
title: Tauri无边框桌面薄壳与权限体系
status: planned
status_label: 待开工
summary: 将 src-tauri 瘦身为零业务逻辑的 Tauri v2 无边框桌面薄壳，配齐全部窗口/缩放/对话框权限与无闪烁启动，移除旧 local_agent HTTP 服务
---

# 2.3 Tauri无边框桌面薄壳与权限体系

> 状态：**⬜ 待开工**（2026-12-25 已立案）｜ 上级：[步骤 2：纯Rust双宿架构与暖纸工作台完全重构](../README.md)

## 计划

把 `src-tauri/` 彻底改造成对标 `projects-mgr` 的极薄 Tauri v2 外壳：所有命令只做薄转发到 `feishu-docs-sync` 核心库，彻底移除旧 `local_agent.rs` 与冗余依赖，同时配齐无边框阴影窗口、必配 `capabilities` 与启动无闪烁原生缩放。

- **打算怎么做**：
  1. 重写 `src-tauri/Cargo.toml`，仅保留 `feishu-docs-sync = { path = ".." }`、`serde`/`serde_json`、`tauri`、`tauri-plugin-dialog` 与 `custom-protocol` feature，移除 `axum`、`tower-http`、`tauri-plugin-oauth`、`tauri-plugin-opener`；
  2. 更新 `src-tauri/tauri.conf.json`（固定端口 `http://127.0.0.1:1430`、`visible: false`、`decorations: false`、`shadow: true`、含 `font-src 'self' data:;` 与 `img-src ... asset:` 的安全 CSP）与 `src-tauri/capabilities/default.json`（显式声明拖拽/最小化/最大化/关窗/强毁/原生缩放/设置尺寸位置标题/目录选择权限）；
  3. 重写 `src-tauri/src/main.rs`（支持 `--mcp`/`--version`/`--self-check`/`--state-dir` 与 Windows `AttachConsole`）、`src-tauri/src/lib.rs`（多屏安全窗口几何恢复、启动先 `set_zoom` 再 `show()`、窗口事件持久化、服务事件桥接）与 `src-tauri/src/commands.rs`（薄转发 + `set_ui_zoom` + `force_close_window`），删除 `src-tauri/src/local_agent.rs` 等旧文件。
- **明确不碰什么**：不在 `src-tauri/` 新增任何业务状态或磁盘解析代码，不在此阶段编译最终 Release 弹窗打扰桌面。

## 结果

尚未开工（2026-12-25 已立案）。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
| :---: | :--- | :--- | :--- |
| `2.3.1` | 瘦身 `src-tauri/Cargo.toml`、`tauri.conf.json` 与 `capabilities/default.json` 权限清单 | 尚未开工 | — |
| `2.3.2` | 重写 `src-tauri/src/{main,lib,commands}.rs` 薄壳与窗口缩放/几何守护，移除旧 `local_agent.rs` 并验证全 Workspace 编译测试 | 尚未开工 | — |

## 详细材料

- [总施工计划](../施工计划：纯Rust双宿架构与暖纸工作台完全重构.md)
- [步骤 2 说明](../README.md)
