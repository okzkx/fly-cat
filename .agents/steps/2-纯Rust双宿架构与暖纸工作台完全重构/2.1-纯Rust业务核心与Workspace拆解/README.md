---
schema: agy-steps/v1
kind: segment
id: "2.1"
step: 2
title: 纯Rust业务核心与Workspace拆解
status: planned
status_label: 待开工
summary: 搭建根 Cargo Workspace 与零 tauri 依赖的纯 Rust 业务核心库，统一双宿数据目录与旧数据迁移，并根治 F-01 至 F-06 六项后端缺陷
---

# 2.1 纯Rust业务核心与Workspace拆解

> 状态：**⬜ 待开工**（2026-12-25 已立案）｜ 上级：[步骤 2：纯Rust双宿架构与暖纸工作台完全重构](../README.md)

## 计划

把旧版耦合在 `src-tauri/src/commands.rs`（164KB）和 `mcp.rs`（84KB）里的全部飞书业务抽离成独立、可无头测试的纯 Rust 核心库 `feishu-docs-sync`，为后续 `2.2`（MCP 服务端）与 `2.3`（Tauri 薄壳）提供 100% 共享的底座，同时根治 `F-01`–`F-06` 六项后端缺陷。

- **打算怎么做**：
  1. 在仓库根目录建立 Cargo Workspace（`Cargo.toml` 含 `members = [".", "src-tauri"]`，`edition = "2024"`），定义纯 Rust 核心库与 `cli.rs` / `logging.rs`；
  2. 拆分 `src/model/`、`src/security/`（路径规范化、资源管理器直开/定位、终端无注入启动与 `Stdio::null()` 隔离、`trash` 回收站安全删）与 `src/storage/`（默认 `%LOCALAPPDATA%\feishu-docs-sync\`、支持 `--data-dir`/`--data_dir`/`--state-dir`、自动迁移旧版 `%APPDATA%\com.feishu-docs-sync\` 配置与会话、新增 `AppPreferences`、兼容 manifest 与 SQLite 新鲜度库）；
  3. 拆分 `src/feishu/`（OpenAPI 客户端、纯 Rust 本地 OAuth 回调监听器 `localhost:3000–3010`、自动刷新令牌、限频 6 次指数退避、60s 导出超时）、`src/render/`（Docx→Markdown + 预览内联图片映射）与 `src/sync/` + `src/service/`（统一 `FeishuSyncService` 状态与事件广播，保留 `obj_type` 与真实 `output_path`，修复多空间整库校验、嵌套 `_assets/` 清理与进度计算）；
  4. 将原 92 项 Rust 单元测试迁移到核心库并补齐针对 `F-01`..`F-07` 与路径/回收站安全的回归单测。
- **明确不碰什么**：本段暂不实现 MCP JSON-RPC 协议层，也不重写前端 UI。

## 结果

尚未开工（2026-12-25 已立案）。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
| :---: | :--- | :--- | :--- |
| `2.1.1` | 搭建根 Cargo Workspace、纯 Rust 模块骨架、安全路径/系统打开/回收站层与统一偏好/旧数据迁移存储 | 尚未开工 | — |
| `2.1.2` | 抽离飞书 OpenAPI 客户端、纯 Rust 本地 OAuth 回调监听器与 Docx→Markdown 渲染及内联图预览层 | 尚未开工 | — |
| `2.1.3` | 抽离同步引擎与 `FeishuSyncService` 统一服务层，清零 `F-01`..`F-06` 后端缺陷并跑通全量 Rust 单测 | 尚未开工 | — |

## 详细材料

- [总施工计划](../施工计划：纯Rust双宿架构与暖纸工作台完全重构.md)
- [待修复清单](../../待修复清单/待修复清单.md)
