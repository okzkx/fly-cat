import React, { useMemo, useRef, useState } from "react";
import type {
  ConnectionValidation,
  DocumentFreshnessResult,
  DocumentSyncStatus,
  KnowledgeBaseNode,
  KnowledgeBaseSpace
} from "@/types/models";
import { useContextMenu } from "@/components/ContextMenu";
import {
  IconCloud,
  IconCopy,
  IconFolder,
  IconSearch,
  IconSettings,
  IconSync,
  IconTerminal
} from "@/components/Icons";
import { copyTextToClipboard } from "@/utils/clipboard";
import { resolveLocalPathForScope } from "@/utils/pathMapper";

interface SpaceSidebarProps {
  width: number;
  spaces: KnowledgeBaseSpace[];
  activeSpaceId: string | null;
  loadedSpaceTrees: Record<string, KnowledgeBaseNode[]>;
  documentSyncStatuses: Record<string, DocumentSyncStatus>;
  freshnessMap: Record<string, DocumentFreshnessResult>;
  syncRoot: string | null;
  connectionValidation: ConnectionValidation | null;
  onSelectSpace: (spaceId: string) => void;
  onSyncSingleSpace: (space: KnowledgeBaseSpace) => void;
  onResizeWidth: (width: number) => void;
  onOpenSettings: (tab: "feishu" | "workspace") => void;
  onOpenInExplorer: (path: string) => void;
  onOpenInTerminal: (path: string) => void;
  onNotify: (msg: string, level?: "info" | "ok" | "warn" | "error") => void;
}

function collectLoadedDocIds(nodes: KnowledgeBaseNode[] | undefined): string[] {
  if (!nodes?.length) return [];
  const ids: string[] = [];
  const walk = (list: KnowledgeBaseNode[]) => {
    for (const n of list) {
      if (n.documentId) ids.push(n.documentId);
      if (n.children?.length) walk(n.children);
    }
  };
  walk(nodes);
  return ids;
}

export const SpaceSidebar: React.FC<SpaceSidebarProps> = ({
  width,
  spaces,
  activeSpaceId,
  loadedSpaceTrees,
  documentSyncStatuses,
  freshnessMap,
  syncRoot,
  connectionValidation,
  onSelectSpace,
  onSyncSingleSpace,
  onResizeWidth,
  onOpenSettings,
  onOpenInExplorer,
  onOpenInTerminal,
  onNotify
}) => {
  const [query, setQuery] = useState("");
  const [dragging, setDragging] = useState(false);
  const dragStartRef = useRef<{ x: number; w: number } | null>(null);
  const { openContextMenu } = useContextMenu();

  const filteredSpaces = useMemo(() => {
    const q = query.trim().toLowerCase();
    if (!q) return spaces;
    return spaces.filter(
      (s) => s.name.toLowerCase().includes(q) || s.id.toLowerCase().includes(q)
    );
  }, [spaces, query]);

  const startResize = (e: React.MouseEvent) => {
    e.preventDefault();
    dragStartRef.current = { x: e.clientX, w: width };
    setDragging(true);

    const onMove = (ev: MouseEvent) => {
      if (!dragStartRef.current) return;
      const next = Math.min(420, Math.max(220, dragStartRef.current.w + (ev.clientX - dragStartRef.current.x)));
      onResizeWidth(next);
    };
    const onUp = () => {
      dragStartRef.current = null;
      setDragging(false);
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
    };
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  };

  const handleSpaceContextMenu = (e: React.MouseEvent, space: KnowledgeBaseSpace) => {
    const localDir = syncRoot
      ? resolveLocalPathForScope(syncRoot, {
          kind: "space",
          spaceId: space.id,
          spaceName: space.name,
          title: space.name,
          displayPath: space.name,
          pathSegments: []
        })
      : null;

    openContextMenu(e, [
      { type: "header", title: space.name, subtitle: localDir ?? space.id },
      {
        type: "item",
        id: "sync-space",
        label: "立即同步此知识空间",
        icon: <IconSync size={13} />,
        onSelect: () => onSyncSingleSpace(space)
      },
      { type: "separator" },
      {
        type: "item",
        id: "open-space-explorer",
        label: "在资源管理器中打开",
        icon: <IconFolder size={13} />,
        disabled: !localDir,
        onSelect: () => {
          if (localDir) onOpenInExplorer(localDir);
        }
      },
      {
        type: "item",
        id: "open-space-terminal",
        label: "在终端中打开",
        icon: <IconTerminal size={13} />,
        disabled: !localDir,
        onSelect: () => {
          if (localDir) onOpenInTerminal(localDir);
        }
      },
      {
        type: "item",
        id: "copy-space-path",
        label: "复制本地空间路径",
        icon: <IconCopy size={13} />,
        disabled: !localDir,
        onSelect: async () => {
          if (!localDir) return;
          await copyTextToClipboard(localDir);
          onNotify("已复制知识空间本地路径", "ok");
        }
      }
    ]);
  };

  return (
    <aside className="fds-sidebar" style={{ width: `${width}px` }} aria-label="飞书知识空间列表">
      <div className="fds-sidebar-head">
        <span className="fds-sidebar-title">飞书知识空间（{spaces.length}）</span>
        <button
          type="button"
          className="fds-icon-btn"
          style={{ height: 24, minWidth: 24 }}
          title="配置飞书凭据与空间筛选"
          onClick={() => onOpenSettings("feishu")}
        >
          <IconSettings size={13} />
        </button>
      </div>

      <div className="fds-sidebar-tools">
        <div className="fds-search-wrap">
          <IconSearch size={12} className="fds-search-ico" />
          <input
            type="search"
            className="fds-sidebar-search"
            placeholder="筛选知识空间…"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
        </div>
      </div>

      <div className="fds-sidebar-list">
        {filteredSpaces.length === 0 ? (
          <div className="fds-empty" style={{ padding: "20px 12px" }}>
            <IconCloud size={22} />
            <div style={{ fontSize: 12.5, color: "var(--fg-secondary)" }}>
              {spaces.length === 0
                ? connectionValidation?.message || "尚未连接飞书知识空间"
                : "没有匹配的知识空间"}
            </div>
            {spaces.length === 0 && (
              <button
                type="button"
                className="fds-btn fds-btn-soft"
                onClick={() => onOpenSettings("feishu")}
              >
                前往配置与授权
              </button>
            )}
          </div>
        ) : (
          filteredSpaces.map((space) => {
            const active = space.id === activeSpaceId;
            const docIds = collectLoadedDocIds(loadedSpaceTrees[space.id]);
            const synced = docIds.filter((id) => documentSyncStatuses[id]?.status === "synced").length;
            const updated = docIds.filter((id) => freshnessMap[id]?.status === "updated").length;
            const allSynced = docIds.length > 0 && synced === docIds.length;

            return (
              <button
                key={space.id}
                type="button"
                className={`fds-space-item${active ? " is-active" : ""}${
                  allSynced ? " is-synced" : ""
                }`}
                onClick={() => onSelectSpace(space.id)}
                onContextMenu={(e) => handleSpaceContextMenu(e, space)}
              >
                <div className="fds-space-row">
                  <span className="fds-space-name">{space.name}</span>
                  {updated > 0 ? (
                    <span className="fds-badge fds-badge-warn" style={{ height: 17 }}>
                      {updated} 更新
                    </span>
                  ) : allSynced ? (
                    <span className="fds-badge fds-badge-ok" style={{ height: 17 }}>
                      已同步
                    </span>
                  ) : null}
                </div>
                <div className="fds-space-meta mono">
                  <span>
                    {docIds.length > 0 ? `${synced}/${docIds.length} 篇已加载` : "点击展开目录"}
                  </span>
                </div>
              </button>
            );
          })
        )}
      </div>

      <div className="fds-sidebar-foot">
        <span>{spaces.length} 个空间</span>
        <button
          type="button"
          className="fds-status-btn"
          onClick={() => onOpenSettings("workspace")}
        >
          目录设置
        </button>
      </div>

      <div
        className={`fds-sidebar-resizer${dragging ? " is-dragging" : ""}`}
        onMouseDown={startResize}
        role="separator"
        aria-orientation="vertical"
        aria-label="调整侧栏宽度"
      />
    </aside>
  );
};
