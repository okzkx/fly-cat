import React from "react";
import type { HostBridge } from "@/host/types";
import type { UserInfo, WorkbenchTopic } from "@/types/models";
import {
  IconCloud,
  IconRefresh,
  IconSearch,
  IconSettings,
  IconSidebar,
  IconTasks,
  IconWinClose,
  IconWinMaximize,
  IconWinMinimize,
  IconWinRestore
} from "@/components/Icons";

interface TopBarProps {
  hostBridge: HostBridge;
  activeTopic: WorkbenchTopic;
  sidebarCollapsed: boolean;
  activeTasksCount: number;
  user: UserInfo | null;
  connected: boolean;
  windowMaximized: boolean;
  refreshing: boolean;
  onToggleSidebar: () => void;
  onSelectTopic: (topic: WorkbenchTopic) => void;
  onOpenSearch: () => void;
  onRefreshAll: () => void;
  onOpenSettings: (tab?: "appearance" | "feishu" | "workspace" | "platform") => void;
}

export const TopBar: React.FC<TopBarProps> = ({
  hostBridge,
  activeTopic,
  sidebarCollapsed,
  activeTasksCount,
  user,
  connected,
  windowMaximized,
  refreshing,
  onToggleSidebar,
  onSelectTopic,
  onOpenSearch,
  onRefreshAll,
  onOpenSettings
}) => {
  const showWindowControls = hostBridge.canControlWindow;
  const dragProps = showWindowControls ? { "data-tauri-drag-region": "deep" } : {};
  const noDragProps = showWindowControls ? { "data-tauri-drag-region": "false" } : {};

  return (
    <header
      className={`fds-topbar${showWindowControls ? " has-win-controls" : ""}`}
      {...dragProps}
    >
      <div className="fds-topbar-left">
        <button
          type="button"
          className={`fds-icon-btn${!sidebarCollapsed ? " is-active" : ""}`}
          title="切换知识空间侧栏 (Ctrl+B)"
          aria-label="切换知识空间侧栏"
          onClick={onToggleSidebar}
        >
          <IconSidebar />
        </button>

        <div className="fds-brand">
          <span className="fds-brand-dot" />
          <span>飞猫助手</span>
          <span className="fds-brand-sub">FlyCat</span>
        </div>

        <nav
          className="fds-topic-tabs"
          role="tablist"
          aria-label="主专题切换"
          {...noDragProps}
        >
          <button
            type="button"
            role="tab"
            aria-selected={activeTopic === "knowledge"}
            className={`fds-topic-tab${activeTopic === "knowledge" ? " is-active" : ""}`}
            onClick={() => onSelectTopic("knowledge")}
          >
            <IconCloud size={14} />
            <span>知识库同步</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeTopic === "tasks"}
            className={`fds-topic-tab${activeTopic === "tasks" ? " is-active" : ""}`}
            onClick={() => onSelectTopic("tasks")}
          >
            <IconTasks size={14} />
            <span>任务队列</span>
            {activeTasksCount > 0 && <span className="fds-tab-badge">{activeTasksCount}</span>}
          </button>
        </nav>
      </div>

      <div className="fds-topbar-right" {...noDragProps}>
        <button
          type="button"
          className="fds-topbar-btn"
          title="全局搜索空间与文档 (Ctrl+K)"
          onClick={onOpenSearch}
        >
          <IconSearch size={13} />
          <span>搜索</span>
          <span className="kbd-hint">Ctrl+K</span>
        </button>

        <button
          type="button"
          className="fds-icon-btn"
          title="重新校验连接与刷新列表 (Ctrl+R)"
          aria-label="刷新"
          disabled={refreshing}
          onClick={onRefreshAll}
        >
          <IconRefresh size={14} />
        </button>

        <button
          type="button"
          className="fds-user-chip"
          title={user ? `已登录：${user.name}（点击管理飞书账号与授权）` : "尚未登录飞书账号，点击配置或授权"}
          onClick={() => onOpenSettings("feishu")}
        >
          <span className={`fds-user-dot${connected ? "" : " is-warn"}`} />
          <span className="fds-user-name">{user ? user.name : "未登录飞书"}</span>
        </button>

        <button
          type="button"
          className="fds-topbar-btn"
          title="打开设置中心 (Ctrl+,)"
          aria-label="设置"
          onClick={() => onOpenSettings("appearance")}
        >
          <IconSettings size={14} />
          <span>设置</span>
        </button>

        {showWindowControls && (
          <div className="fds-win-controls" {...noDragProps}>
            <button
              type="button"
              className="fds-win-btn"
              title="最小化"
              aria-label="最小化"
              onClick={() => void hostBridge.minimizeWindow?.()}
            >
              <IconWinMinimize />
            </button>
            <button
              type="button"
              className="fds-win-btn"
              title={windowMaximized ? "向下还原" : "最大化"}
              aria-label={windowMaximized ? "向下还原" : "最大化"}
              onClick={() => void hostBridge.toggleMaximizeWindow?.()}
            >
              {windowMaximized ? <IconWinRestore /> : <IconWinMaximize />}
            </button>
            <button
              type="button"
              className="fds-win-btn is-close"
              title="关闭窗口"
              aria-label="关闭窗口"
              onClick={() => void hostBridge.closeWindow?.()}
            >
              <IconWinClose />
            </button>
          </div>
        )}
      </div>
    </header>
  );
};
