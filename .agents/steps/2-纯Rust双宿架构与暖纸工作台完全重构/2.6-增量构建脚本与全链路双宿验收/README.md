---
schema: agy-steps/v1
kind: segment
id: "2.6"
step: 2
title: 增量构建脚本与全链路双宿验收
status: planned
status_label: 待开工
summary: 补齐 projects-mgr 同款增量构建与无痛换壳脚本，更新项目说明，并完成内置浏览器三主题走查、真机桌面截屏/WM_CLOSE 与真实 MCP stdio 全链路验收
---

# 2.6 增量构建脚本与全链路双宿验收

> 状态：**⬜ 待开工**（2026-12-25 已立案）｜ 上级：[步骤 2：纯Rust双宿架构与暖纸工作台完全重构](../README.md)

## 计划

打通从开发迭代到双宿正式交付的最后一公里：落地 SHA-256 指纹增量构建与 Windows 运行中 `.exe` 无痛改名避让脚本、更新双语文档，并按分层验证矩阵完成从无头测试、内置浏览器三主题视觉巡检到真机 `.exe` 与真实 MCP stdio 的全链路闭环验收。

- **打算怎么做**：
  1. 落地 `scripts/build-release.ps1`（`ui -> agy -> mcp -> desktop` 四目标指纹增量缓存 + 同卷改名避让）与 `scripts/link-agy-plugin.ps1`；清理仓库遗留的 2.7 MB 冗余 `meta.json` 并同步更新 `README.md`、`README.zh-CN.md`（保留全部历史旧文档不动）；
  2. 执行静态与无头门禁：`cargo test --workspace`、`npm run typecheck`、`npm run test`、`npm run build`、`npm run build:agy`（核对 `dist/agy-app.html` 体积远低于 10 MiB）；
  3. 启动本地 Vite 服务并用 Harness 内置浏览器（`browser`）逐项核验暖纸浅色 / 深色 / 米黄羊皮纸三主题、双栏设置中心、暖纸自定义右键菜单、知识库树与分屏预览、任务队列与窄屏响应式排版，发现任何视觉或交互细节瑕疵就地修通；
  4. 执行一次 Release 构建，对 `feishu-docs-sync.exe` 做 `SetProcessDPIAware()` + `EnumWindows` `PrintWindow` 截屏（落 `%TEMP%` 并读图逐张复核）与 `WM_CLOSE` 3 秒内干净退出实测，并对 `feishu-docs-sync-mcp.exe` 跑真实 stdio 端到端链路实测，验完立即清理临时进程与截图并核销[待修复清单](../../待修复清单/待修复清单.md) `F-01`..`F-07`。
- **明确不碰什么**：绝不将 `%TEMP%` 截图或临时状态目录提交进仓库，绝不删改历史旧文档目录。

## 结果

尚未开工（2026-12-25 已立案）。

## 任务与记录

| 编号 | 打算做什么 | 结果 | 记录 |
| :---: | :--- | :--- | :--- |
| `2.6.1` | 落地 `build-release.ps1` / `link-agy-plugin.ps1`、清理冗余 `meta.json` 并同步 `README.md` / `README.zh-CN.md` | 尚未开工 | — |
| `2.6.2` | 执行内置浏览器三主题视觉走查与就地打磨，完成真机 `.exe` 截屏/`WM_CLOSE` 与真实 MCP stdio 全链路验收并核销缺陷台账 | 尚未开工 | — |

## 详细材料

- [总施工计划](../施工计划：纯Rust双宿架构与暖纸工作台完全重构.md)
- [待修复清单](../../待修复清单/待修复清单.md)
