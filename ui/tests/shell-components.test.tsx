import React from "react";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  ContextMenuProvider,
  isNativeEditableTarget,
  normalizeMenuEntries,
  useContextMenu
} from "@/components/ContextMenu";
import { SettingsModal } from "@/components/SettingsModal";
import { TopBar } from "@/components/TopBar";
import type { HostBridge } from "@/host/types";
import { DEFAULT_PREFERENCES } from "@/types/models";

afterEach(() => {
  cleanup();
});

const desktopHost: HostBridge = {
  hostKind: "tauri",
  shortcutProfile: "desktop_full",
  canPickDirectory: true,
  canControlWindow: true,
  canToggleTheme: true,
  canZoomUi: true,
  pickDirectory: vi.fn().mockResolvedValue("D:/PickedDocs"),
  setWindowTitle: vi.fn().mockResolvedValue(undefined),
  minimizeWindow: vi.fn().mockResolvedValue(undefined),
  toggleMaximizeWindow: vi.fn().mockResolvedValue(true),
  closeWindow: vi.fn().mockResolvedValue(undefined)
};

const agyHost: HostBridge = {
  hostKind: "agy",
  shortcutProfile: "embedded_safe",
  canPickDirectory: false,
  canControlWindow: false,
  canToggleTheme: false,
  canZoomUi: false,
  pickDirectory: vi.fn().mockResolvedValue(null),
  setWindowTitle: vi.fn().mockResolvedValue(undefined)
};

describe("TopBar 无边框标题栏双宿适配", () => {
  it("桌面端展示拖拽属性与最小化/最大化/关闭三键，AGY 端自动隐藏", () => {
    const { rerender } = render(
      <TopBar
        hostBridge={desktopHost}
        activeTopic="knowledge"
        sidebarCollapsed={false}
        activeTasksCount={2}
        user={{ name: "测试用户" }}
        connected={true}
        windowMaximized={false}
        refreshing={false}
        onToggleSidebar={() => {}}
        onSelectTopic={() => {}}
        onOpenSearch={() => {}}
        onRefreshAll={() => {}}
        onOpenSettings={() => {}}
      />
    );

    expect(screen.getByLabelText("最小化")).toBeTruthy();
    expect(screen.getByLabelText("最大化")).toBeTruthy();
    expect(screen.getByLabelText("关闭窗口")).toBeTruthy();

    rerender(
      <TopBar
        hostBridge={agyHost}
        activeTopic="knowledge"
        sidebarCollapsed={false}
        activeTasksCount={0}
        user={null}
        connected={false}
        windowMaximized={false}
        refreshing={false}
        onToggleSidebar={() => {}}
        onSelectTopic={() => {}}
        onOpenSearch={() => {}}
        onRefreshAll={() => {}}
        onOpenSettings={() => {}}
      />
    );

    expect(screen.queryByLabelText("最小化")).toBeNull();
    expect(screen.queryByLabelText("关闭窗口")).toBeNull();
  });
});

describe("ContextMenuProvider 暖纸右键菜单规范", () => {
  it("自动折叠首尾与连续重复分隔线，并正确识别原生输入框", () => {
    const normalized = normalizeMenuEntries([
      { type: "separator" },
      { type: "header", title: "测试" },
      { type: "separator" },
      { type: "item", id: "a", label: "打开", onSelect: () => {} },
      { type: "separator" },
      { type: "separator" },
      { type: "item", id: "b", label: "复制", onSelect: () => {} },
      { type: "separator" }
    ]);
    expect(normalized.map((e) => e.type)).toEqual(["header", "item", "separator", "item"]);

    const input = document.createElement("input");
    input.type = "text";
    expect(isNativeEditableTarget(input)).toBe(true);
    const btn = document.createElement("button");
    expect(isNativeEditableTarget(btn)).toBe(false);
  });

  it("右键触发菜单项点击并自动关闭", () => {
    const onRun = vi.fn();
    const Demo: React.FC = () => {
      const { openContextMenu } = useContextMenu();
      return (
        <div
          data-testid="node"
          onContextMenu={(e) =>
            openContextMenu(e, [{ type: "item", id: "x", label: "在资源管理器中打开", onSelect: onRun }])
          }
        >
          节点
        </div>
      );
    };

    render(
      <div className="fds-root">
        <ContextMenuProvider>
          <Demo />
        </ContextMenuProvider>
      </div>
    );

    fireEvent.contextMenu(screen.getByTestId("node"));
    const item = screen.getByRole("menuitem", { name: /在资源管理器中打开/ });
    fireEvent.click(item);
    expect(onRun).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("menu")).toBeNull();
  });
});

describe("SettingsModal 双栏设置中心与凭据脱敏保存", () => {
  it("桌面端可切换三套主题与原生缩放，AGY 端自动降级为宿主接管提示", () => {
    const onUpdatePrefs = vi.fn();
    const { rerender } = render(
      <div className="fds-root">
        <SettingsModal
          open={true}
          initialTab="appearance"
          hostBridge={desktopHost}
          bootstrap={null}
          preferences={DEFAULT_PREFERENCES}
          oauthStatus={{ state: "idle" }}
          onClose={() => {}}
          onUpdatePreferences={onUpdatePrefs}
          onSaveAppSettings={vi.fn().mockResolvedValue(undefined)}
          onStartOAuth={vi.fn().mockResolvedValue(undefined)}
          onCancelOAuth={vi.fn().mockResolvedValue(undefined)}
          onValidateConnection={vi.fn().mockResolvedValue(undefined)}
          onLogout={vi.fn().mockResolvedValue(undefined)}
          onOpenInExplorer={() => {}}
          onOpenShortcuts={() => {}}
          onNotify={() => {}}
        />
      </div>
    );

    fireEvent.click(screen.getByRole("radio", { name: /深色模式/ }));
    expect(onUpdatePrefs).toHaveBeenCalledWith({ theme: "dark" });

    fireEvent.click(screen.getByRole("button", { name: "125%" }));
    expect(onUpdatePrefs).toHaveBeenCalledWith({ uiZoom: 1.25 });

    rerender(
      <div className="fds-root">
        <SettingsModal
          open={true}
          initialTab="appearance"
          hostBridge={agyHost}
          bootstrap={null}
          preferences={DEFAULT_PREFERENCES}
          oauthStatus={{ state: "idle" }}
          onClose={() => {}}
          onUpdatePreferences={onUpdatePrefs}
          onSaveAppSettings={vi.fn().mockResolvedValue(undefined)}
          onStartOAuth={vi.fn().mockResolvedValue(undefined)}
          onCancelOAuth={vi.fn().mockResolvedValue(undefined)}
          onValidateConnection={vi.fn().mockResolvedValue(undefined)}
          onLogout={vi.fn().mockResolvedValue(undefined)}
          onOpenInExplorer={() => {}}
          onOpenShortcuts={() => {}}
          onNotify={() => {}}
        />
      </div>
    );

    expect(screen.getByText(/主题配色由宿主自动注入/)).toBeTruthy();
    expect(screen.getByText(/由宿主统一控制视图缩放/)).toBeTruthy();
  });

  it("已有密钥时留空保存会传递 keepExistingSecret: true", async () => {
    const onSave = vi.fn().mockResolvedValue(undefined);
    render(
      <div className="fds-root">
        <SettingsModal
          open={true}
          initialTab="feishu"
          hostBridge={desktopHost}
          bootstrap={{
            settings: {
              appId: "cli_keep",
              hasAppSecret: true,
              endpoint: "https://open.feishu.cn/open-apis",
              syncRoot: "./synced-docs",
              mcpServerName: "user-feishu-mcp",
              imageDirName: "_assets",
              wikiSpaceIds: null
            },
            resolvedSyncRoot: "C:/Docs/synced-docs",
            user: null,
            spaces: [],
            connectionValidation: null,
            dataDir: "C:/Local/feishu-docs-sync",
            version: "0.2.0"
          }}
          preferences={DEFAULT_PREFERENCES}
          oauthStatus={{ state: "idle" }}
          onClose={() => {}}
          onUpdatePreferences={() => {}}
          onSaveAppSettings={onSave}
          onStartOAuth={vi.fn().mockResolvedValue(undefined)}
          onCancelOAuth={vi.fn().mockResolvedValue(undefined)}
          onValidateConnection={vi.fn().mockResolvedValue(undefined)}
          onLogout={vi.fn().mockResolvedValue(undefined)}
          onOpenInExplorer={() => {}}
          onOpenShortcuts={() => {}}
          onNotify={() => {}}
        />
      </div>
    );

    fireEvent.click(screen.getByRole("button", { name: "保存飞书配置" }));
    await waitFor(() => expect(onSave).toHaveBeenCalledTimes(1));
    expect(onSave.mock.calls[0][0].keepExistingSecret).toBe(true);
    expect(onSave.mock.calls[0][0].appSecret).toBe("");
  });
});
