---
schema: agy-steps/v1
kind: segment
id: "2.3"
step: 2
title: Tauri无边框桌面薄壳与权限体系
status: completed
status_label: 收官
summary: 已将 src-tauri 彻底瘦身为零业务逻辑的 Tauri v2 无边框薄壳，补齐全部窗口/缩放/对话框权限与无闪烁启动，移除旧 local_agent 与重复模块（Workspace 96/96 测试通过）
---

# 2.3 Tauri无边框桌面薄壳与权限体系

> 状态：**✅ 收官**（2026-12-25）｜ 上级：[步骤 2：纯Rust双宿架构与暖纸工作台完全重构](../README.md)

## 计划

把 `src-tauri/` 彻底改造成对标 `projects-mgr` 的极薄 Tauri v2 外壳：所有命令只做薄转发到 `feishu-docs-sync` 核心库，彻底移除旧 `local_agent.rs` 与冗余依赖，同时配齐无边框阴影窗口、必配 `capabilities` 与启动无闪烁原生缩放。

- **明确不碰什么**：不在 `src-tauri/` 新增任何业务状态或磁盘解析代码，不在此阶段编译最终 Release 弹窗打扰桌面。

## 结果

- **`src-tauri/` 极致瘦身**：净减 15,776 行重复与耦合代码，移除 `local_agent.rs`、`axum`、`tower-http`、`tauri-plugin-oauth`、`tauri-plugin-opener` 与旧 `src-tauri/Cargo.lock`，仅依赖 `feishu-docs-sync`、`tauri` 与 `tauri-plugin-dialog`。
- **无边框窗口与全量权限齐备**：`tauri.conf.json` 固定开发端口 `127.0.0.1:1430`、启用 `visible: false` + `decorations: false` + `shadow: true` 与含 `font-src 'self' data:;`、`asset.localhost` 的安全 CSP；`capabilities/default.json` 显式声明拖拽、最小化、最大化、关窗、强毁、原生缩放、尺寸位置与 `dialog:allow-open`。
- **启动无闪烁与事件桥接**：实现多屏安全窗口边界恢复与持久化、启动先 `set_zoom` 再 `show()`、`set_ui_zoom` / `force_close_window` 兜底与 `ServiceEvent` 实时事件转发，并保留 `--mcp` / `--version` / `--self-check` 无窗口模式。
- **验证结果**：`cargo test --workspace` 全量 96/96 通过（含新增桌面配置与权限静态不变量测试），零告警。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
| :---: | :--- | :--- | :--- |
| `2.3.1` | 瘦身 `src-tauri/Cargo.toml`、`tauri.conf.json` 与 `capabilities/default.json`，重写薄壳 `{main,lib,commands}.rs` 并移除旧 `local_agent.rs` 与重复模块 | 已落地并通过全 Workspace 96/96 测试（因 `tauri-build` 权限与插件强耦合，与 `2.3.2` 合并为一笔自洽可编译提交） | `d2550cb` |
| `2.3.2` | 窗口几何恢复、启动无闪烁缩放与权限静态不变量回归 | 已并入 `d2550cb` 一并验收通过 | `d2550cb` |

## 详细材料

- [总施工计划](../施工计划：纯Rust双宿架构与暖纸工作台完全重构.md)
- [步骤 2 说明](../README.md)
