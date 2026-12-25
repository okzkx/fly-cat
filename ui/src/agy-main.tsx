import React from "react";
import ReactDOM from "react-dom/client";
import { App as McpApp, type McpUiHostContext } from "@modelcontextprotocol/ext-apps";
import "@/styles/fonts.css";
import "@/styles/theme.css";
import "@/styles/shell.css";
import { McpAppTransport } from "@/transport/mcpAppTransport";
import { AgyHostBridge } from "@/host/agyHostBridge";
import { FlyCatWorkbench } from "@/components/FlyCatWorkbench";
import type { LaunchOptions, SettingsTabId, WorkbenchTopic } from "@/types/models";

const rootEl = document.getElementById("root")!;
const root = ReactDOM.createRoot(rootEl);

async function bootstrapAgyApp(): Promise<void> {
  const hostBridge = new AgyHostBridge();
  const app = new McpApp({ name: "feishu-docs-sync", version: "0.2.0" }, {});

  let pendingLaunch: LaunchOptions = {};
  let pendingCtx: McpUiHostContext | undefined;

  // 严格遵守 SEP-1865 握手顺序：在 app.connect() 之前注册全部回调，避免漏接初始参数与宿主主题
  app.ontoolinput = (params) => {
    const args = (params?.arguments ?? {}) as Record<string, unknown>;
    if (args.topic === "knowledge" || args.topic === "tasks") {
      pendingLaunch.initialTopic = args.topic as WorkbenchTopic;
    }
    if (typeof args.spaceId === "string" && args.spaceId.trim()) {
      pendingLaunch.initialSpaceId = args.spaceId.trim();
    }
    if (
      args.openSettings === "appearance" ||
      args.openSettings === "feishu" ||
      args.openSettings === "workspace" ||
      args.openSettings === "platform"
    ) {
      pendingLaunch.openSettings = args.openSettings as SettingsTabId;
    }
  };

  app.ontoolresult = (params) => {
    const sc = (params as { structuredContent?: Record<string, unknown> })?.structuredContent;
    if (!sc) return;
    if (sc.initialTopic === "knowledge" || sc.initialTopic === "tasks") {
      pendingLaunch.initialTopic = sc.initialTopic as WorkbenchTopic;
    }
    if (typeof sc.initialSpaceId === "string" && sc.initialSpaceId.trim()) {
      pendingLaunch.initialSpaceId = sc.initialSpaceId.trim();
    }
    if (
      sc.openSettings === "appearance" ||
      sc.openSettings === "feishu" ||
      sc.openSettings === "workspace" ||
      sc.openSettings === "platform"
    ) {
      pendingLaunch.openSettings = sc.openSettings as SettingsTabId;
    }
  };

  app.onhostcontextchanged = (ctx) => {
    pendingCtx = ctx;
    hostBridge.applyHostContext(ctx);
  };

  const connectTimeout = new Promise<never>((_, reject) => {
    window.setTimeout(() => reject(new Error("connect-timeout")), 2500);
  });

  try {
    await Promise.race([app.connect(), connectTimeout]);
    const initialCtx = app.getHostContext() ?? pendingCtx;
    if (initialCtx) {
      hostBridge.applyHostContext(initialCtx);
    }
    const transport = new McpAppTransport(app, pendingLaunch);
    root.render(
      <React.StrictMode>
        <div style={{ width: "100%", height: "100vh", overflow: "hidden" }}>
          <FlyCatWorkbench
            transport={transport}
            hostBridge={hostBridge}
            initialLaunchOptions={pendingLaunch}
          />
        </div>
      </React.StrictMode>
    );
  } catch {
    root.render(
      <div
        className="fds-root"
        data-theme="light"
        style={{ width: "100%", height: "100vh", alignItems: "center", justifyContent: "center" }}
      >
        <div className="fds-section-card" style={{ maxWidth: 420 }}>
          <h3 className="fds-section-title">飞猫助手 · Antigravity MCP App</h3>
          <p className="fds-section-desc">
            此单文件页面用于嵌入 Antigravity 插件宿主（SEP-1865）运行；独立使用时请直接打开桌面版{" "}
            <span className="mono">feishu-docs-sync.exe</span>。
          </p>
        </div>
      </div>
    );
  }
}

void bootstrapAgyApp();
