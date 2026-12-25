---
schema: agy-steps/v1
kind: segment
id: "2.1"
step: 2
title: 纯Rust业务核心与Workspace拆解
status: completed
status_label: 收官
summary: 已搭建根 Cargo Workspace 与零 tauri 依赖纯 Rust 业务核心库，统一共享原生数据目录与旧数据迁移，并根治 F-01 至 F-06 后端缺陷（92 项核心单测全绿）
---

# 2.1 纯Rust业务核心与Workspace拆解

> 状态：**✅ 收官**（2026-12-25）｜ 上级：[步骤 2：纯Rust双宿架构与暖纸工作台完全重构](../README.md)

## 计划

把旧版耦合在 `src-tauri/src/commands.rs`（164KB）和 `mcp.rs`（84KB）里的全部飞书业务抽离成独立、可无头测试的纯 Rust 核心库 `feishu-docs-sync`，为后续 `2.2`（MCP 服务端）与 `2.3`（Tauri 薄壳）提供 100% 共享底座，同时根治 `F-01`–`F-06` 六项后端缺陷。

- **明确不碰什么**：本段不实现 MCP JSON-RPC 协议层，也不重写前端 UI。

## 结果

- **根 Cargo Workspace 与纯 Rust 核心库落地**：根 `Cargo.toml`（`edition = "2024"`、`members = [".", "src-tauri"]`）零 `tauri` 依赖，模块清晰拆分为 `cli`、`logging`、`model`、`security`、`storage`、`feishu`、`render`、`sync`、`service`。
- **双宿共享数据目录与旧版无缝迁移**：默认数据目录对齐 `%LOCALAPPDATA%\feishu-docs-sync\`，支持 `--data-dir`/`--data_dir`/`--state-dir` 覆盖且空串自动回落；首次启动自动从旧版 `%APPDATA%\com.feishu-docs-sync\` 无损复制配置、登录态与任务记录（不删旧文件）；新增 `AppPreferences` 与脱敏 `PublicAppSettings`。
- **纯 Rust 本地 OAuth 回调与安全系统层**：内置 `127.0.0.1:3000–3010` 本地回调监听器（桌面与 MCP 共用，去除 `tauri-plugin-oauth` 耦合）；所有本地删除移入系统回收站（`trash` crate），资源管理器打开/定位、终端与默认程序打开均做路径越界拦截与 `Stdio::null()` 管道隔离。
- **后端缺陷清零**：保留 `obj_type` 与 Wiki 优先在线 URL（`F-01`）、允许全部 `space` 级多空间整库同步（`F-02`）、状态透传真实 `.xlsx`/`.md` 落盘路径（`F-03`）、清理嵌套文档 `sync_root/_assets/` 并保护共享图片（`F-04`）、表格导出轮询加 60 次超时上限（`F-05`）、进度计算纳入跳过文档归位 100%（`F-06`），并为 `F-07` 提供受控内联图片映射 `collect_preview_inline_images`。
- **验证结果**：`cargo test -p feishu-docs-sync --lib` 92/92 全部通过，零告警。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
| :---: | :--- | :--- | :--- |
| `2.1.1` | 搭建根 Cargo Workspace、纯 Rust 模块骨架、安全路径/系统打开/回收站层与统一偏好/旧数据迁移存储 | 已落地并通过 14 项底座单测 | `862aa9b` |
| `2.1.2` | 抽离飞书 OpenAPI 客户端、纯 Rust 本地 OAuth 回调监听器与 Docx→Markdown 渲染及内联图预览层 | 已落地并通过 71 项核心单测 | `bffb57f` |
| `2.1.3` | 抽离同步引擎与 `FeishuSyncService` 统一服务层，清零 `F-01`..`F-06` 后端缺陷并跑通全量 Rust 单测 | 已落地并通过 92/92 全量核心单测 | `7886987` |

## 详细材料

- [总施工计划](../施工计划：纯Rust双宿架构与暖纸工作台完全重构.md)
- [待修复清单](../../待修复清单/待修复清单.md)
