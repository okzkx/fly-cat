# feishu_docs_sync（飞猫助手 FlyCat）开发约束

## 双宿分层与架构红线

- **纯 Rust 核心零 `tauri::*` 依赖**：根包 `feishu-docs-sync`（`Cargo.toml` + `src/`）承载全部飞书 OpenAPI、纯 Rust 本地 OAuth 回调、Docx→Markdown 渲染、表格导出、同步引擎、manifest/SQLite 新鲜度、路径安全/回收站删除与 SEP-1865 MCP 服务端；严禁在根包引入任何 `tauri` 依赖。
- **Tauri 薄壳零业务逻辑**：`src-tauri/`（`feishu-docs-sync-desktop`）只负责极薄命令转发、无边框窗口几何持久化、启动无闪烁原生缩放（`set_ui_zoom`）、强关兜底（`force_close_window`）、原生目录选择（`tauri-plugin-dialog`）与服务事件桥接。
- **前端跨端边界严守**：
  - 仅 `ui/src/transport/tauriTransport.ts` 与 `ui/src/host/tauriHostBridge.ts` 允许导入 `@tauri-apps/*`；
  - 仅 `ui/src/transport/mcpAppTransport.ts`、`ui/src/host/agyHostBridge.ts` 与 `ui/src/agy-main.tsx` 允许导入 `@modelcontextprotocol/ext-apps`；
  - 业务组件全部通过 `{ transport, hostBridge }` 协作，零宿主分支耦合。
- **双宿共享原生数据目录**：独立桌面端与 AGY MCP App 默认共享 `%LOCALAPPDATA%\feishu-docs-sync\`；`--data-dir` / `--data_dir` / `--state-dir` 传入空串（如 `${PLUGIN_DATA}`）自动回落原生共享目录；仅在自动化测试或显式沙箱时指定独立目录。严禁向用户的业务同步目录写入工具私有偏好或日志（同步目录仅保留 `.feishu-sync-manifest.json`、`.freshness-metadata.db` 与输出文档/图片）。
- **凭据安全与回收站删除**：严禁经 MCP 工具或引导接口回传明文 `appSecret` 或原始 OAuth token；删除用户本地已同步文档一律走系统回收站（`trash` crate），系统打开命令（资源管理器/终端/默认应用）必须先做路径校验并设置 `Stdio::null()` 防止继承 MCP 管道。

## UI 视觉与构建规范

- **暖纸浮卡三主题（对齐 `projects-mgr`）**：默认暖纸浅色 `light`（`#f8f4d8` 画布 / `#fcfcf3` 浮卡 / `#f2eccd` 顶栏 / `#1b568e` 深墨蓝），配 `dark` 与 `warm_beige`；所有样式严格收口在 `.fds-root` 命名空间内；`--bg-topbar` 与 `--bg-rail` 采用 `color-mix()` 防漂白派生；零 Ant Design 依赖。
- **精简无边框顶栏 + 独立双栏设置中心 + 暖纸右键菜单**：顶栏严禁堆砌主题三段开关、缩放胶囊或实心深蓝主按钮；设置项统一收口至双栏设置中心（`Ctrl+,`）；全应用禁用 WebView 默认浏览器右键菜单（放行原生输入框）。
- **单文件体积门禁**：`npm run build:agy` 产出的 `dist/agy-app.html` 必须远小于 10 MiB（仅打包拉丁可变字体子集 `*-latin-wght-normal.woff2`，中文字体回退链写在 `var()` 外侧）。

## 常用验收命令

- 后端全量测试：`cargo test --workspace`
- 前端类型检查与单测：`npm run typecheck`、`npm run test`
- 双宿前端构建：`npm run build`、`npm run build:agy`
- 增量发布构建：`pwsh -NoProfile -File scripts/build-release.ps1`
- 开发步骤文档正本位于 `.agents/steps/`（严格单路径，`schema: agy-steps/v1`）；历史旧文档（`openspec/`、`.claude/`、`TODO.md`、`DONE.md`）按规保留供查阅。
