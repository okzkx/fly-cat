import React from "react";
import type { HostBridge } from "@/host/types";
import type { SettingsTabId, ThemeMode } from "@/types/models";
import { useContextMenu } from "@/components/ContextMenu";
import { IconCopy, IconFolder, IconTerminal } from "@/components/Icons";
import { copyTextToClipboard } from "@/utils/clipboard";

const THEME_LABELS: Record<ThemeMode, string> = {
  light: "暖纸浅色",
  dark: "深色模式",
  warm_beige: "米黄羊皮纸"
};

interface StatusBarProps {
  hostBridge: HostBridge;
  syncRoot: string | null;
  syncedCount: number;
  updatedCount: number;
  theme: ThemeMode;
  uiZoom: number;
  onOpenSettings: (tab: SettingsTabId) => void;
  onOpenShortcuts: () => void;
  onOpenInExplorer: (path: string) => void;
  onOpenInTerminal: (path: string) => void;
  onNotify: (msg: string, level?: "info" | "ok" | "warn" | "error") => void;
}

export const StatusBar: React.FC<StatusBarProps> = ({
  hostBridge,
  syncRoot,
  syncedCount,
  updatedCount,
  theme,
  uiZoom,
  onOpenSettings,
  onOpenShortcuts,
  onOpenInExplorer,
  onOpenInTerminal,
  onNotify
}) => {
  const { openContextMenu } = useContextMenu();
  const zoomPercent = Math.round(uiZoom * 100);

  const handlePathContextMenu = (e: React.MouseEvent) => {
    if (!syncRoot) return;
    openContextMenu(e, [
      { type: "header", title: "本地同步根目录", subtitle: syncRoot },
      {
        type: "item",
        id: "sb-explorer",
        label: "在资源管理器中打开",
        icon: <IconFolder size={13} />,
        onSelect: () => onOpenInExplorer(syncRoot)
      },
      {
        type: "item",
        id: "sb-terminal",
        label: "在终端中打开",
        icon: <IconTerminal size={13} />,
        onSelect: () => onOpenInTerminal(syncRoot)
      },
      { type: "separator" },
      {
        type: "item",
        id: "sb-copy",
        label: "复制同步目录路径",
        icon: <IconCopy size={13} />,
        onSelect: async () => {
          await copyTextToClipboard(syncRoot);
          onNotify("已复制同步目录路径", "ok");
        }
      }
    ]);
  };

  return (
    <footer className="fds-statusbar">
      <div className="fds-status-left">
        {syncRoot ? (
          <button
            type="button"
            className="fds-status-btn fds-status-path mono"
            title={`本地同步目录（左键打开资源管理器，右键更多操作）：${syncRoot}`}
            onClick={() => onOpenInExplorer(syncRoot)}
            onContextMenu={handlePathContextMenu}
          >
            <IconFolder size={12} />
            <span>{syncRoot}</span>
          </button>
        ) : (
          <button
            type="button"
            className="fds-status-btn"
            onClick={() => onOpenSettings("workspace")}
          >
            未配置同步目录（点击设置）
          </button>
        )}

        <span className="mono">已同步 {syncedCount} 篇</span>
        {updatedCount > 0 && (
          <span className="fds-badge fds-badge-warn" style={{ height: 18 }}>
            远端有更新 {updatedCount}
          </span>
        )}
      </div>

      <div className="fds-status-right">
        <button
          type="button"
          className="fds-status-btn"
          title="查看快捷键速查表 (Ctrl+/)"
          onClick={onOpenShortcuts}
        >
          快捷键 Ctrl+/
        </button>

        {hostBridge.canZoomUi && zoomPercent !== 100 && (
          <button
            type="button"
            className="fds-status-btn mono"
            title="当前桌面原生缩放比例，点击前往外观设置调整"
            onClick={() => onOpenSettings("appearance")}
          >
            缩放: {zoomPercent}%
          </button>
        )}

        <button
          type="button"
          className="fds-status-btn"
          title="点击切换外观主题"
          onClick={() => onOpenSettings("appearance")}
        >
          主题: {THEME_LABELS[theme]}
        </button>

        <span className="mono" title="当前运行宿主形态">
          宿主: {hostBridge.hostKind}
        </span>
      </div>
    </footer>
  );
};
