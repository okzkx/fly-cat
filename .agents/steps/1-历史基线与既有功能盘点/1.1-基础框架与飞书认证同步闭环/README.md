---
schema: agy-steps/v1
kind: segment
id: "1.1"
step: 1
title: 基础框架与飞书认证同步闭环
status: completed
status_label: 收官
summary: 核实旧版 Tauri 2 + React + Rust 骨架、飞书 OAuth 授权刷新、OpenAPI 限频重试、Docx 转 Markdown 与表格导出 .xlsx 已落地
---

# 1.1 基础框架与飞书认证同步闭环

> 状态：**✅ 收官**（历史已落地，2026-12-25 实盘核实）｜ 上级：[步骤 1：历史基线与既有功能盘点](../README.md)

## 计划

盘点并确认飞猫助手重构前已落地的基础运行框架与核心同步闭环，确保后续纯 Rust 内核抽离时不丢失任何协议细节与边界兼容。

- **明确不碰什么**：不改旧代码，仅基于 Git 提交与现有源码核验。

## 结果

已通过源码与测试逐项核实以下能力在 `master@cf4712f` 真实落地：

- **飞书 OAuth 授权与自动刷新**：支持通过 `passport.feishu.cn` 发起 8 项只读/导出权限授权、本地回调 `localhost:3000–3010` 换取令牌、有效期不足 300 秒自动刷新以及过期提示重新授权（出处：`src-tauri/src/mcp.rs`、`src-tauri/src/commands.rs`）。
- **OpenAPI 数据拉取与限频保护**：支持知识库列表分页、节点树懒加载、文档摘要与块树递归拉取，遇到 `99991400` 限频自动执行最多 6 次指数退避重试（出处：`src-tauri/src/mcp.rs`）。
- **Docx 转 Markdown 与图片本地化**：支持标题、段落、加粗/斜体/删除线/超链接（含二次编码 URL 还原）、多级嵌套有序/无序列表、代码块、引用、待办、分割线、表格渲染，图片按 FNV-1a 64 位哈希落盘到 `_assets/` 并生成相对引用（出处：`src-tauri/src/render.rs`、`src-tauri/src/sync.rs`）。
- **表格与多维表格导出**：`sheet` / `bitable` 经 Drive Export Task 接口异步导出为 `.xlsx`，存入知识库对应目录（出处：`src-tauri/src/sync.rs`）。
- **持久化清单与基线测试**：`.feishu-sync-manifest.json` 读写与版本对齐逻辑有完整单测保护（Rust `cargo test` 92/92 通过）。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
| :---: | :--- | :--- | :--- |
| `1.1.1` | 核实 Tauri 骨架与飞书 OAuth 认证刷新链路 | 已实盘核实可用 | 历史提交 `d912bb5`..`ac1aee9` |
| `1.1.2` | 核实 OpenAPI 同步引擎、Docx 渲染与表格导出 | 已实盘核实，92 项 Rust 单测全绿 | 历史提交至 `4f506b6` |

## 详细材料

- [步骤 1 说明](../README.md)
- [历史完成日志 DONE.md](../../../../DONE.md)
