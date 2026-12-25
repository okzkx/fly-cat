---
schema: agy-steps/v1
kind: segment
id: "2.2"
step: 2
title: 纯Rust-MCP服务端与插件封装
status: completed
status_label: 收官
summary: 已落地零 Tauri 依赖的 feishu-docs-sync-mcp SEP-1865 stdio 服务端及全套插件声明清单、技能入口与真实子进程协议集成测试
---

# 2.2 纯Rust-MCP服务端与插件封装

> 状态：**✅ 收官**（2026-12-25）｜ 上级：[步骤 2：纯Rust双宿架构与暖纸工作台完全重构](../README.md)

## 计划

把 `2.1` 抽离好的纯 Rust 核心直接套上一层极薄的 SEP-1865 MCP stdio 服务端，让飞猫助手既可独立运行又能作为 Antigravity 原生 MCP App 插件在侧栏或全屏打开，共享同一套本地数据目录且零 Node 常驻进程。

- **明确不碰什么**：不修改用户全局 `~/.gemini/config/config.json`，不在本段实现前端 HTML 内容。

## 结果

- **纯 Rust SEP-1865 MCP 服务端落地**：新增 `src/mcp/{mod.rs,protocol.rs,tools.rs,server.rs}` 与 `src/bin/feishu-docs-sync-mcp.rs`，完整实现 JSON-RPC 2.0 握手、通知零回包、`resources/list` 与 `resources/read`（`ui://feishu-docs-sync/app.html`，`text/html;profile=mcp-app`，严格校验 `<= 10 MiB`）。
- **全量工具与凭据安全红线**：注册 `open_feishu_docs_sync`（支持 AGY `aux_pane` 与 `global` 双入口）、模型可见只读工具 `list_feishu_spaces` / `get_feishu_sync_summary` 与 36 项 app-only `fds_*` 业务工具；所有响应严禁返回明文 `appSecret` 或原始 OAuth token。
- **插件封装完备**：新增 `plugin.json`、`mcp_config.json`（直连 `./target/release/feishu-docs-sync-mcp.exe` 并传 `--data_dir=${PLUGIN_DATA}`）、`assets/logo.svg`、`skills/feishu-docs-sync/SKILL.md` 与 `AGENTS.md`。
- **验证结果**：`cargo test -p feishu-docs-sync` 全量通过（94 项单元测试 + `tests/mcp_stdio.rs` 真实子进程 MCP stdio 集成测试，零告警），`--self-check --data_dir=` 确认 39 项工具且空串正确回落 `%LOCALAPPDATA%\feishu-docs-sync`。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
| :---: | :--- | :--- | :--- |
| `2.2.1` | 实现纯 Rust SEP-1865 JSON-RPC stdio 协议、工具注册与脱敏派发及 `feishu-docs-sync-mcp` 二进制入口 | 已落地并通过 94 项核心单测与 `--self-check` | `8da0dc4` |
| `2.2.2` | 补齐 `plugin.json`、`mcp_config.json`、`assets/logo.svg`、`skills/feishu-docs-sync/SKILL.md`、`AGENTS.md` 与无头 MCP 集成测试 | 已落地并通过真实子进程 MCP stdio 端到端测试 | `085feee` |

## 详细材料

- [总施工计划](../施工计划：纯Rust双宿架构与暖纸工作台完全重构.md)
- [步骤 2 说明](../README.md)
