---
schema: agy-steps/v1
kind: segment
id: "2.2"
step: 2
title: 纯Rust-MCP服务端与插件封装
status: planned
status_label: 待开工
summary: 基于纯 Rust 核心交付零 Tauri 依赖的 SEP-1865 MCP App stdio 服务端二进制及 plugin.json / mcp_config.json / SKILL.md / AGENTS.md 规范文件
---

# 2.2 纯Rust-MCP服务端与插件封装

> 状态：**⬜ 待开工**（2026-12-25 已立案）｜ 上级：[步骤 2：纯Rust双宿架构与暖纸工作台完全重构](../README.md)

## 计划

把 `2.1` 抽离好的纯 Rust 核心直接套上一层极薄的 SEP-1865 MCP stdio 服务端，让飞猫助手既可独立运行又能作为 Antigravity 原生 MCP App 插件在侧栏或全屏打开，共享同一套本地数据目录且零 Node 常驻进程。

- **打算怎么做**：
  1. 实现 `src/mcp/{mod.rs, protocol.rs, server.rs, tools.rs}` 与无头二进制 `src/bin/feishu-docs-sync-mcp.rs`（支持 `--mcp`、`--version`、`--self-check`、`--plugin-root`、`--data-dir`/`--data_dir`/`--state-dir`、`--app-html`）；
  2. 实现完整 SEP-1865 协议：`initialize`、`ping`、`resources/list`、`resources/read`（`ui://feishu-docs-sync/app.html`，`text/html;profile=mcp-app`，严格校验非空 UTF-8 且 `<= 10 MiB`）、`tools/list`（含 `open_feishu_docs_sync` 入口支持 `aux_pane` 与 `global`、模型可见只读工具 `list_feishu_spaces` / `get_feishu_sync_summary`、以及全套 `fds_*` app-only 业务工具，严禁泄露明文 `appSecret` 与 raw token）；
  3. 新增插件配套文件：`plugin.json`、`mcp_config.json`、`assets/logo.svg`、`skills/feishu-docs-sync/SKILL.md` 与项目 `AGENTS.md`；
  4. 编写无头 stdio 集成测试，验证协议往返、通知零回包、资源校验、工具派发、凭据脱敏与 `${PLUGIN_DATA}` 空值自动回落原生目录。
- **明确不碰什么**：不修改用户全局 `~/.gemini/config/config.json`，不在本段实现前端 HTML 内容（前端将在 `2.4`/`2.5` 产出并由 `2.6` 实测联调）。

## 结果

尚未开工（2026-12-25 已立案）。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
| :---: | :--- | :--- | :--- |
| `2.2.1` | 实现纯 Rust SEP-1865 JSON-RPC stdio 协议、工具注册与脱敏派发及 `feishu-docs-sync-mcp` 二进制入口 | 尚未开工 | — |
| `2.2.2` | 补齐 `plugin.json`、`mcp_config.json`、`assets/logo.svg`、`skills/feishu-docs-sync/SKILL.md`、`AGENTS.md` 与无头 MCP 集成测试 | 尚未开工 | — |

## 详细材料

- [总施工计划](../施工计划：纯Rust双宿架构与暖纸工作台完全重构.md)
- [步骤 2 说明](../README.md)
