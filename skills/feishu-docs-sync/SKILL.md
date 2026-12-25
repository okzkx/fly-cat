---
name: feishu-docs-sync
description: 打开飞猫助手（FlyCat）飞书知识库本地同步可视化工作台（Antigravity MCP App 侧栏/全屏视图），或只读查询当前飞书知识空间与本地同步概览。当用户要求打开飞猫助手、同步飞书知识库到本地 Markdown/Excel、查看飞书文档版本新鲜度或同步任务队列时使用。
---

# 飞猫助手（feishu-docs-sync）MCP App

本插件与独立 Tauri v2 桌面端共用同一套纯 Rust 核心库与共享原生数据目录（`%LOCALAPPDATA%\feishu-docs-sync\`）。

## 工具路由

- **打开可视化工作台**：调用 `open_feishu_docs_sync`，支持可选参数：
  - `topic`：`"knowledge"`（默认，知识库同步与预览）或 `"tasks"`（同步任务队列）；
  - `spaceId`：聚焦指定飞书知识空间；
  - `openSettings`：`"appearance" | "feishu" | "workspace" | "platform"`，直达设置中心对应分区。
- **只读查看同步状态**：无需打开界面时，可调用 `get_feishu_sync_summary` 获取配置态、登录用户、本地目录、已同步/待更新/失败文档计数与活跃任务数，或调用 `list_feishu_spaces` 列出当前账号可访问的飞书知识空间。

## 安全红线

- 任何 MCP 工具均严禁返回明文 `appSecret` 或原始 OAuth 令牌。
- 所有本地删除动作统一移入系统回收站，绝不静默硬删用户文件。
