import React, { useMemo, useState } from "react";
import type {
  DocumentFreshnessResult,
  DocumentSyncStatus,
  KnowledgeBaseNode,
  KnowledgeBaseSpace,
  SyncScope,
  SyncTask
} from "@/types/models";
import { useContextMenu } from "@/components/ContextMenu";
import {
  IconCheck,
  IconChevronDown,
  IconChevronRight,
  IconCopy,
  IconDoc,
  IconExternal,
  IconFolder,
  IconMinus,
  IconRefresh,
  IconSearch,
  IconSplit,
  IconSync,
  IconTable,
  IconTerminal,
  IconTrash
} from "@/components/Icons";
import { copyTextToClipboard } from "@/utils/clipboard";
import { buildFeishuBrowserUrl } from "@/utils/feishuBrowserUrl";
import { resolveLocalPathForScope } from "@/utils/pathMapper";
import { buildSelectionSummary, scopeKey } from "@/utils/syncSelection";
import {
  buildScopeFromNode,
  collectDocumentScopes,
  getNodeCheckVisualState,
  sourceCoversDescendant
} from "@/utils/treeSelection";

type NodeFilterMode = "all" | "unsynced" | "synced" | "updated" | "local-only";

interface KnowledgeWorkspaceProps {
  spaces: KnowledgeBaseSpace[];
  activeSpace: KnowledgeBaseSpace | null;
  loadedSpaceTrees: Record<string, KnowledgeBaseNode[]>;
  loadingKeys: Set<string>;
  expandedKeys: Set<string>;
  selectedSources: SyncScope[];
  previewScope: SyncScope | null;
  syncRoot: string | null;
  documentSyncStatuses: Record<string, DocumentSyncStatus>;
  freshnessMap: Record<string, DocumentFreshnessResult>;
  checkingFreshnessIds: Set<string>;
  activeSyncTask: SyncTask | null;
  splitPreview: boolean;
  busyAction: string | null;
  onToggleExpand: (node: KnowledgeBaseNode) => void;
  onToggleCheck: (node: KnowledgeBaseNode, visualState: "checked" | "indeterminate" | "unchecked") => void;
  onClearSelection: () => void;
  onSelectPreview: (node: KnowledgeBaseNode) => void;
  onToggleSplitPreview: () => void;
  onStartSync: () => void;
  onRefreshVersions: () => void;
  onForceUpdate: () => void;
  onBatchDelete: () => void;
  onResyncSingle: (node: KnowledgeBaseNode) => void;
  onForceSingle: (node: KnowledgeBaseNode) => void;
  onDeleteSingle: (node: KnowledgeBaseNode) => void;
  onOpenLocalDefault: (path: string) => void;
  onOpenInExplorer: (path: string) => void;
  onRevealInExplorer: (path: string) => void;
  onOpenInTerminal: (path: string) => void;
  onOpenExternalUrl: (url: string) => void;
  onNotify: (msg: string, level?: "info" | "ok" | "warn" | "error") => void;
  previewPane: React.ReactNode;
}

function formatShortTime(iso?: string): string {
  if (!iso) return "";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  const mm = String(d.getMonth() + 1).padStart(2, "0");
  const dd = String(d.getDate()).padStart(2, "0");
  const hh = String(d.getHours()).padStart(2, "0");
  const mi = String(d.getMinutes()).padStart(2, "0");
  return `${mm}-${dd} ${hh}:${mi}`;
}

function nodeMatchesFilter(
  node: KnowledgeBaseNode,
  query: string,
  filter: NodeFilterMode,
  statuses: Record<string, DocumentSyncStatus>,
  freshness: Record<string, DocumentFreshnessResult>
): boolean {
  const q = query.trim().toLowerCase();
  const selfTextOk =
    !q ||
    node.title.toLowerCase().includes(q) ||
    node.displayPath.toLowerCase().includes(q);

  const docId = node.documentId;
  const st = docId ? statuses[docId] : undefined;
  const fr = docId ? freshness[docId] : undefined;

  let selfFilterOk = true;
  if (filter === "synced") {
    selfFilterOk = st?.status === "synced";
  } else if (filter === "unsynced") {
    selfFilterOk = Boolean(docId) && st?.status !== "synced";
  } else if (filter === "updated") {
    selfFilterOk = fr?.status === "updated";
  } else if (filter === "local-only") {
    selfFilterOk = Boolean(node.localOnlyNotOnRemote);
  }

  if (selfTextOk && selfFilterOk) return true;
  if (node.children?.length) {
    return node.children.some((c) => nodeMatchesFilter(c, query, filter, statuses, freshness));
  }
  return false;
}

function summarizeSubtreeSync(
  node: KnowledgeBaseNode,
  statuses: Record<string, DocumentSyncStatus>
): { total: number; synced: number } {
  if (!node.children?.length) return { total: 0, synced: 0 };
  const docs = collectDocumentScopes(node.children);
  const synced = docs.filter((d) => d.documentId && statuses[d.documentId]?.status === "synced").length;
  return { total: docs.length, synced };
}

export const KnowledgeWorkspace: React.FC<KnowledgeWorkspaceProps> = ({
  spaces,
  activeSpace,
  loadedSpaceTrees,
  loadingKeys,
  expandedKeys,
  selectedSources,
  previewScope,
  syncRoot,
  documentSyncStatuses,
  freshnessMap,
  checkingFreshnessIds,
  activeSyncTask,
  splitPreview,
  busyAction,
  onToggleExpand,
  onToggleCheck,
  onClearSelection,
  onSelectPreview,
  onToggleSplitPreview,
  onStartSync,
  onRefreshVersions,
  onForceUpdate,
  onBatchDelete,
  onResyncSingle,
  onForceSingle,
  onDeleteSingle,
  onOpenLocalDefault,
  onOpenInExplorer,
  onRevealInExplorer,
  onOpenInTerminal,
  onOpenExternalUrl,
  onNotify,
  previewPane
}) => {
  const [searchQuery, setSearchQuery] = useState("");
  const [filterMode, setFilterMode] = useState<NodeFilterMode>("all");
  const { openContextMenu } = useContextMenu();

  const currentNodes = activeSpace ? loadedSpaceTrees[activeSpace.id] ?? [] : [];
  const spaceLoading = activeSpace ? loadingKeys.has(`space:${activeSpace.id}`) : false;

  // 统计当前已勾选覆盖的已同步文档（供「强制更新」「批量删除」按钮启用判断）
  const checkedSyncedDocIds = useMemo(() => {
    if (selectedSources.length === 0) return [];
    const allLoadedDocs = Object.values(loadedSpaceTrees).flatMap((roots) =>
      collectDocumentScopes(roots)
    );
    const ids = new Set<string>();
    for (const src of selectedSources) {
      if (src.documentId && documentSyncStatuses[src.documentId]?.status === "synced") {
        ids.add(src.documentId);
      }
    }
    for (const doc of allLoadedDocs) {
      if (!doc.documentId || documentSyncStatuses[doc.documentId]?.status !== "synced") continue;
      if (
        selectedSources.some(
          (src) => scopeKey(src) === scopeKey(doc) || sourceCoversDescendant(src, doc)
        )
      ) {
        ids.add(doc.documentId);
      }
    }
    return Array.from(ids);
  }, [selectedSources, loadedSpaceTrees, documentSyncStatuses]);

  const selectionSummary = useMemo(
    () => buildSelectionSummary(selectedSources, null),
    [selectedSources]
  );

  const visibleRoots = useMemo(
    () =>
      currentNodes.filter((node) =>
        nodeMatchesFilter(node, searchQuery, filterMode, documentSyncStatuses, freshnessMap)
      ),
    [currentNodes, searchQuery, filterMode, documentSyncStatuses, freshnessMap]
  );

  const queuedDocIds = useMemo(
    () => new Set(activeSyncTask?.discoveredDocumentIds ?? []),
    [activeSyncTask]
  );

  const openNodeOnline = (node: KnowledgeBaseNode) => {
    const res = buildFeishuBrowserUrl({
      kind: node.kind,
      objType: node.objType,
      documentId: node.documentId,
      nodeToken: node.nodeToken
    });
    if (res.url) {
      onOpenExternalUrl(res.url);
    } else {
      onNotify(res.error ?? "无法构造飞书在线链接", "warn");
    }
  };

  const getLocalPath = (node: KnowledgeBaseNode): string | null => {
    if (!syncRoot) return null;
    const scope = buildScopeFromNode(node);
    const st = node.documentId ? documentSyncStatuses[node.documentId] : undefined;
    return resolveLocalPathForScope(syncRoot, scope, st);
  };

  const handleNodeContextMenu = (e: React.MouseEvent, node: KnowledgeBaseNode) => {
    const localPath = getLocalPath(node);
    const st = node.documentId ? documentSyncStatuses[node.documentId] : undefined;
    const isSynced = st?.status === "synced";
    const online = buildFeishuBrowserUrl({
      kind: node.kind,
      objType: node.objType,
      documentId: node.documentId,
      nodeToken: node.nodeToken
    });

    openContextMenu(e, [
      { type: "header", title: node.title, subtitle: node.displayPath },
      ...(node.kind === "document"
        ? [
            {
              type: "item" as const,
              id: "ctx-preview",
              label: "在右侧预览 Markdown",
              icon: <IconDoc size={13} />,
              onSelect: () => onSelectPreview(node)
            }
          ]
        : []),
      {
        type: "item",
        id: "ctx-feishu-online",
        label: "在飞书网页中打开",
        icon: <IconExternal size={13} />,
        disabled: !online.url,
        onSelect: () => {
          if (online.url) onOpenExternalUrl(online.url);
        }
      },
      { type: "separator" },
      {
        type: "item",
        id: "ctx-open-local",
        label: node.kind === "folder" ? "打开本地文件夹" : "用默认应用打开本地文件",
        icon: <IconFolder size={13} />,
        disabled: !localPath || (node.kind !== "folder" && !isSynced),
        onSelect: () => {
          if (localPath) onOpenLocalDefault(localPath);
        }
      },
      {
        type: "item",
        id: "ctx-reveal",
        label: node.kind === "folder" ? "在资源管理器中打开" : "在资源管理器中定位",
        icon: <IconFolder size={13} />,
        disabled: !localPath || (node.kind !== "folder" && !isSynced),
        onSelect: () => {
          if (!localPath) return;
          if (node.kind === "folder") onOpenInExplorer(localPath);
          else onRevealInExplorer(localPath);
        }
      },
      {
        type: "item",
        id: "ctx-terminal",
        label: "在所在目录打开终端",
        icon: <IconTerminal size={13} />,
        disabled: !localPath,
        onSelect: () => {
          if (localPath) onOpenInTerminal(localPath);
        }
      },
      {
        type: "item",
        id: "ctx-copy-path",
        label: "复制本地路径",
        icon: <IconCopy size={13} />,
        disabled: !localPath,
        onSelect: async () => {
          if (!localPath) return;
          await copyTextToClipboard(localPath);
          onNotify("已复制本地路径", "ok");
        }
      },
      ...(online.url
        ? [
            {
              type: "item" as const,
              id: "ctx-copy-url",
              label: "复制飞书链接",
              icon: <IconCopy size={13} />,
              onSelect: async () => {
                if (!online.url) return;
                await copyTextToClipboard(online.url);
                onNotify("已复制飞书在线链接", "ok");
              }
            }
          ]
        : []),
      { type: "separator" },
      {
        type: "item",
        id: "ctx-resync",
        label: "立即同步此条目",
        icon: <IconSync size={13} />,
        onSelect: () => onResyncSingle(node)
      },
      ...(isSynced
        ? [
            {
              type: "item" as const,
              id: "ctx-force",
              label: "强制重新拉取",
              icon: <IconRefresh size={13} />,
              onSelect: () => onForceSingle(node)
            },
            {
              type: "item" as const,
              id: "ctx-delete",
              label: "移入回收站（删除本地副本）",
              icon: <IconTrash size={13} />,
              danger: true,
              onSelect: () => onDeleteSingle(node)
            }
          ]
        : [])
    ]);
  };

  const renderNodeRow = (node: KnowledgeBaseNode, depth: number): React.ReactNode => {
    const isExpanded = expandedKeys.has(node.key);
    const isLoadingChildren = loadingKeys.has(node.key);
    const checkState = getNodeCheckVisualState(node, selectedSources);
    const st = node.documentId ? documentSyncStatuses[node.documentId] : undefined;
    const fr = node.documentId ? freshnessMap[node.documentId] : undefined;
    const isChecking = Boolean(node.documentId && checkingFreshnessIds.has(node.documentId));
    const isSynced = st?.status === "synced";
    const isSelectedPreview = Boolean(
      previewScope && scopeKey(previewScope) === scopeKey(buildScopeFromNode(node))
    );
    const inActiveSync = Boolean(
      activeSyncTask &&
        (activeSyncTask.status === "syncing" || activeSyncTask.status === "pending") &&
        node.documentId &&
        queuedDocIds.has(node.documentId) &&
        !isSynced
    );

    const subtreeStats = node.children?.length
      ? summarizeSubtreeSync(node, documentSyncStatuses)
      : null;

    const remoteVer = fr?.remoteVersion || node.wikiListVersion || "";
    const localVer = st?.localFeishuVersion || fr?.localVersion || "";

    const iconColor =
      node.kind === "folder"
        ? "var(--tree-folder)"
        : node.objType === "sheet"
          ? "var(--tree-sheet)"
          : node.kind === "bitable"
            ? "var(--tree-bitable)"
            : "var(--tree-doc)";

    const filteredChildren =
      isExpanded && node.children?.length
        ? node.children.filter((c) =>
            nodeMatchesFilter(c, searchQuery, filterMode, documentSyncStatuses, freshnessMap)
          )
        : [];

    return (
      <React.Fragment key={node.key}>
        <div
          className={`fds-tree-row${isSelectedPreview ? " is-selected" : ""}`}
          style={{ paddingLeft: `${8 + depth * 20}px` }}
          onClick={() => onSelectPreview(node)}
          onContextMenu={(e) => handleNodeContextMenu(e, node)}
        >
          <button
            type="button"
            className={`fds-tree-expand${node.isExpandable ? "" : " is-leaf"}`}
            aria-label={isExpanded ? `收起 ${node.title}` : `展开 ${node.title}`}
            onClick={(e) => {
              e.stopPropagation();
              if (node.isExpandable) onToggleExpand(node);
            }}
          >
            {isLoadingChildren ? (
              <span className="mono" style={{ fontSize: 10 }}>
                …
              </span>
            ) : isExpanded ? (
              <IconChevronDown />
            ) : (
              <IconChevronRight />
            )}
          </button>

          <button
            type="button"
            role="checkbox"
            aria-checked={
              checkState === "checked" ? true : checkState === "indeterminate" ? "mixed" : false
            }
            aria-label={`选择 ${node.title}`}
            disabled={inActiveSync}
            className={`fds-checkbox${
              checkState === "checked"
                ? " is-checked"
                : checkState === "indeterminate"
                  ? " is-indeterminate"
                  : ""
            }`}
            onClick={(e) => {
              e.stopPropagation();
              onToggleCheck(node, checkState);
            }}
          >
            {checkState === "checked" ? (
              <IconCheck />
            ) : checkState === "indeterminate" ? (
              <IconMinus />
            ) : null}
          </button>

          <span style={{ color: iconColor, display: "inline-flex", flexShrink: 0 }}>
            {node.kind === "folder" ? (
              <IconFolder />
            ) : node.kind === "bitable" ? (
              <IconTable />
            ) : (
              <IconDoc />
            )}
          </span>

          <div className="fds-tree-label">
            <div className="fds-tree-primary">
              <span className="fds-tree-title" title={node.displayPath}>
                {node.title}
              </span>

              {node.localOnlyNotOnRemote && (
                <span
                  className="fds-badge fds-badge-warn"
                  title="本地保留已同步文件，但远端知识库已移除；选中同步将自动移入回收站清理"
                >
                  远端无
                </span>
              )}

              {node.objType === "sheet" && (
                <span className="fds-badge fds-badge-ok" style={{ height: 18 }}>
                  表格
                </span>
              )}
              {node.objType === "bitable" && (
                <span className="fds-badge fds-badge-info" style={{ height: 18 }}>
                  多维表
                </span>
              )}

              {inActiveSync && <span className="fds-badge fds-badge-info">同步中</span>}
              {!inActiveSync && st?.status === "failed" && (
                <span className="fds-badge fds-badge-danger">同步失败</span>
              )}
              {!inActiveSync &&
                st?.status !== "synced" &&
                st?.status !== "failed" &&
                subtreeStats &&
                subtreeStats.total > 0 && (
                  <span
                    className={`fds-badge ${
                      subtreeStats.synced === subtreeStats.total
                        ? "fds-badge-ok"
                        : "fds-badge-muted"
                    }`}
                  >
                    {subtreeStats.synced}/{subtreeStats.total} 已同步
                  </span>
                )}
              {isSynced && !isChecking && fr?.status === "updated" && (
                <span
                  className="fds-badge fds-badge-warn"
                  title={`远端已更新至版本 ${fr.remoteVersion}`}
                >
                  有更新
                </span>
              )}
            </div>

            {node.kind !== "folder" &&
              (localVer ||
                remoteVer ||
                st?.status === "synced" ||
                (isSynced && isChecking) ||
                (isSynced && !isChecking && fr?.status === "error")) && (
                <div className="fds-tree-meta">
                  {(localVer || remoteVer) && (
                    <span
                      className="fds-tree-ver mono"
                      title="本地已同步飞书版本 / 远端最新版本"
                    >
                      本地 {localVer || "—"} / 远端 {remoteVer || "—"}
                    </span>
                  )}

                  {!inActiveSync && st?.status === "synced" && (
                    <span className="fds-badge fds-badge-ok fds-badge-xs">
                      已同步 {formatShortTime(st.lastSyncedAt)}
                    </span>
                  )}

                  {isSynced && isChecking && (
                    <span className="fds-badge fds-badge-muted fds-badge-xs">检测中…</span>
                  )}
                  {isSynced && !isChecking && fr?.status === "error" && (
                    <span
                      className="fds-badge fds-badge-danger fds-badge-xs"
                      title={fr.error ?? "新鲜度检测失败"}
                    >
                      检测异常
                    </span>
                  )}
                </div>
              )}
          </div>

          <div className="fds-tree-actions" onClick={(e) => e.stopPropagation()}>
            <button
              type="button"
              className="fds-icon-btn"
              style={{ height: 24, minWidth: 24, padding: 0 }}
              title="重新同步此条目"
              aria-label={`重新同步 ${node.title}`}
              onClick={() => onResyncSingle(node)}
            >
              <IconRefresh size={13} />
            </button>
            <button
              type="button"
              className="fds-icon-btn"
              style={{ height: 24, minWidth: 24, padding: 0 }}
              title="在飞书网页中打开"
              aria-label={`飞书在线打开 ${node.title}`}
              onClick={() => openNodeOnline(node)}
            >
              <IconExternal size={13} />
            </button>
            {(node.kind === "folder" || isSynced) && (
              <button
                type="button"
                className="fds-icon-btn"
                style={{ height: 24, minWidth: 24, padding: 0 }}
                title="用默认应用打开本地文件或目录"
                aria-label={`本地打开 ${node.title}`}
                onClick={() => {
                  const p = getLocalPath(node);
                  if (p) onOpenLocalDefault(p);
                }}
              >
                <IconFolder size={13} />
              </button>
            )}
          </div>
        </div>

        {filteredChildren.map((child) => renderNodeRow(child, depth + 1))}
      </React.Fragment>
    );
  };

  return (
    <div className="fds-main">
      {/* 通透暖纸二级控制条 */}
      <div className="fds-subbar">
        <div className="fds-subbar-group">
          <span style={{ fontWeight: 650, fontSize: 13 }}>
            {activeSpace ? activeSpace.name : "知识库目录"}
          </span>

          {selectionSummary ? (
            <>
              <span
                className="fds-badge fds-badge-info fds-selection-badge"
                title={selectionSummary.displayPath}
              >
                已选：{selectionSummary.displayPath}
              </span>
              <button type="button" className="fds-chip" onClick={onClearSelection}>
                清空勾选
              </button>
            </>
          ) : (
            <span className="fds-badge fds-badge-muted fds-selection-badge">
              未勾选（默认覆盖全部 {spaces.length} 个空间）
            </span>
          )}
        </div>

        <div className="fds-subbar-group">
          <button
            type="button"
            className="fds-btn"
            disabled={Boolean(busyAction) || spaces.length === 0}
            title="校验远端飞书版本并将本地清单版本号与远端对齐（无勾选时检测全部已同步文档）"
            onClick={onRefreshVersions}
          >
            <IconRefresh size={13} />
            <span>{busyAction === "refresh" ? "刷新中…" : "全部刷新"}</span>
          </button>

          <button
            type="button"
            className="fds-btn"
            disabled={Boolean(busyAction) || checkedSyncedDocIds.length === 0}
            title="将勾选的已同步文档旧副本移入回收站并自动启动重新下载"
            onClick={onForceUpdate}
          >
            <IconSync size={13} />
            <span>{busyAction === "force" ? "准备中…" : "强制更新"}</span>
          </button>

          <button
            type="button"
            className="fds-btn fds-btn-danger"
            disabled={Boolean(busyAction) || checkedSyncedDocIds.length === 0}
            title="将勾选的已同步本地文件移入系统回收站并置回未同步状态"
            onClick={onBatchDelete}
          >
            <IconTrash size={13} />
            <span>批量删除</span>
          </button>

          <button
            type="button"
            className="fds-btn fds-btn-primary"
            disabled={Boolean(busyAction) || spaces.length === 0}
            title="只下载未同步或本地缺失的文档，跳过已存在文件（无勾选时默认同步全部知识空间）"
            onClick={onStartSync}
          >
            <IconSync size={13} />
            <span>{busyAction === "sync" ? "创建任务…" : "开始同步"}</span>
          </button>

          <button
            type="button"
            className={`fds-icon-btn${splitPreview ? " is-active" : ""}`}
            title={splitPreview ? "收起右侧 Markdown 预览" : "展开右侧 Markdown 预览"}
            aria-label="切换右侧预览分屏"
            onClick={onToggleSplitPreview}
          >
            <IconSplit size={14} />
          </button>
        </div>
      </div>

      {/* 树 + 右侧预览双浮卡工作区 */}
      <div className="fds-split">
        <section className="fds-card fds-tree-pane" aria-label="知识库文档目录树">
          <div className="fds-card-head">
            <div className="fds-search-wrap" style={{ flex: 1, maxWidth: 260 }}>
              <IconSearch size={12} className="fds-search-ico" />
              <input
                type="search"
                className="fds-sidebar-search"
                placeholder="筛选当前空间已加载节点…"
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
              />
            </div>

            <div className="fds-subbar-group" style={{ gap: 3 }}>
              {(
                [
                  ["all", "全部"],
                  ["unsynced", "未同步"],
                  ["synced", "已同步"],
                  ["updated", "有更新"],
                  ["local-only", "仅本地"]
                ] as const
              ).map(([mode, label]) => (
                <button
                  key={mode}
                  type="button"
                  className={`fds-chip${filterMode === mode ? " is-active" : ""}`}
                  onClick={() => setFilterMode(mode)}
                >
                  {label}
                </button>
              ))}
            </div>
          </div>

          <div className="fds-scroll-col fds-tree-list">
            {!activeSpace ? (
              <div className="fds-empty">
                <div>请在左侧选择一个飞书知识空间，或在设置中心完成飞书授权。</div>
              </div>
            ) : spaceLoading && currentNodes.length === 0 ? (
              <div className="fds-empty">
                <div>正在加载「{activeSpace.name}」目录树…</div>
              </div>
            ) : visibleRoots.length === 0 ? (
              <div className="fds-empty">
                <div>
                  {currentNodes.length === 0
                    ? "当前知识空间暂无文档节点。"
                    : "没有符合当前搜索或筛选条件的节点。"}
                </div>
              </div>
            ) : (
              visibleRoots.map((node) => renderNodeRow(node, 0))
            )}
          </div>
        </section>

        {splitPreview && previewPane}
      </div>
    </div>
  );
};
