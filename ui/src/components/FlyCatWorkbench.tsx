import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { HostBridge } from "@/host/types";
import type { Transport } from "@/transport/types";
import {
  DEFAULT_PREFERENCES,
  type AppBootstrap,
  type AppPreferences,
  type DocumentFreshnessResult,
  type DocumentSyncStatus,
  type KnowledgeBaseNode,
  type KnowledgeBaseSpace,
  type LaunchOptions,
  type OAuthFlowStatus,
  type SaveAppSettingsRequest,
  type SettingsTabId,
  type SyncScope,
  type SyncTask,
  type SyncedMarkdownPreview,
  type WorkbenchTopic
} from "@/types/models";
import { ContextMenuProvider, type ContextMenuEntry } from "@/components/ContextMenu";
import {
  IconCloud,
  IconDoc,
  IconFolder,
  IconRefresh,
  IconSearch,
  IconSettings,
  IconTerminal,
  IconWinClose
} from "@/components/Icons";
import { KnowledgeWorkspace } from "@/components/KnowledgeWorkspace";
import { MarkdownPreviewPane } from "@/components/MarkdownPreviewPane";
import { SettingsModal } from "@/components/SettingsModal";
import { SpaceSidebar } from "@/components/SpaceSidebar";
import { StatusBar } from "@/components/StatusBar";
import { TaskQueueView } from "@/components/TaskQueueView";
import { TopBar } from "@/components/TopBar";
import { buildAllKnowledgeSpaceScopes, scopeKey } from "@/utils/syncSelection";
import {
  attachLoadedChildren,
  buildScopeFromNode,
  collectDocumentScopes,
  sourceCoversDescendant,
  toggleSourceSelection,
  trySubtractCoveredDescendant
} from "@/utils/treeSelection";

export interface WorkbenchProps {
  transport: Transport;
  hostBridge: HostBridge;
  initialLaunchOptions?: LaunchOptions;
}

interface ToastItem {
  id: number;
  message: string;
  level: "info" | "ok" | "warn" | "error";
}

interface ConfirmDialogState {
  title: string;
  description: string;
  confirmLabel: string;
  danger?: boolean;
  onConfirm: () => void | Promise<void>;
}

interface NavHistoryEntry {
  topic: WorkbenchTopic;
  spaceId: string | null;
}

export const FlyCatWorkbench: React.FC<WorkbenchProps> = ({
  transport,
  hostBridge,
  initialLaunchOptions
}) => {
  const [prefs, setPrefs] = useState<AppPreferences>(DEFAULT_PREFERENCES);
  const [prefsLoaded, setPrefsLoaded] = useState(false);
  const [bootstrap, setBootstrap] = useState<AppBootstrap | null>(null);
  const [activeSpaceId, setActiveSpaceId] = useState<string | null>(
    initialLaunchOptions?.initialSpaceId ?? null
  );
  const [loadedSpaceTrees, setLoadedSpaceTrees] = useState<Record<string, KnowledgeBaseNode[]>>({});
  const [expandedKeys, setExpandedKeys] = useState<Set<string>>(() => new Set());
  const [loadingKeys, setLoadingKeys] = useState<Set<string>>(() => new Set());
  const [selectedSources, setSelectedSources] = useState<SyncScope[]>([]);
  const [previewScope, setPreviewScope] = useState<SyncScope | null>(null);
  const [previewData, setPreviewData] = useState<SyncedMarkdownPreview | null>(null);
  const [previewLoading, setPreviewLoading] = useState(false);
  const [previewError, setPreviewError] = useState<string | null>(null);

  const [documentSyncStatuses, setDocumentSyncStatuses] = useState<
    Record<string, DocumentSyncStatus>
  >({});
  const [freshnessMap, setFreshnessMap] = useState<Record<string, DocumentFreshnessResult>>({});
  const [checkingFreshnessIds, setCheckingFreshnessIds] = useState<Set<string>>(() => new Set());
  const [tasks, setTasks] = useState<SyncTask[]>([]);
  const [oauthStatus, setOAuthStatus] = useState<OAuthFlowStatus>({ state: "idle" });

  const [settingsOpen, setSettingsOpen] = useState(Boolean(initialLaunchOptions?.openSettings));
  const [settingsTab, setSettingsTab] = useState<SettingsTabId>(
    initialLaunchOptions?.openSettings ?? "appearance"
  );
  const [searchOpen, setSearchOpen] = useState(false);
  const [searchText, setSearchText] = useState("");
  const [shortcutsOpen, setShortcutsOpen] = useState(false);
  const [confirmDialog, setConfirmDialog] = useState<ConfirmDialogState | null>(null);
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const [windowMaximized, setWindowMaximized] = useState(false);
  const [narrowViewport, setNarrowViewport] = useState(
    () => typeof window !== "undefined" && window.innerWidth <= 820
  );
  const [narrowSidebarOpen, setNarrowSidebarOpen] = useState(false);
  const [refreshingAll, setRefreshingAll] = useState(false);
  const [busyAction, setBusyAction] = useState<string | null>(null);

  const navHistoryRef = useRef<NavHistoryEntry[]>([]);
  const navIndexRef = useRef<number>(-1);
  const toastSeqRef = useRef(1);
  const activeSyncRef = useRef(false);

  const notify = useCallback(
    (message: string, level: "info" | "ok" | "warn" | "error" = "info") => {
      const id = toastSeqRef.current++;
      setToasts((prev) => [...prev.slice(-3), { id, message, level }]);
      window.setTimeout(() => {
        setToasts((prev) => prev.filter((item) => item.id !== id));
      }, 3400);
    },
    []
  );

  const syncRoot = bootstrap?.resolvedSyncRoot ?? null;
  const spaces = bootstrap?.spaces ?? [];
  const activeSpace = useMemo<KnowledgeBaseSpace | null>(
    () => spaces.find((s) => s.id === activeSpaceId) ?? spaces[0] ?? null,
    [spaces, activeSpaceId]
  );

  const activeSyncTask = useMemo(
    () => tasks.find((t) => t.status === "syncing" || t.status === "pending") ?? null,
    [tasks]
  );

  const activeTasksCount = useMemo(
    () => tasks.filter((t) => t.status === "syncing" || t.status === "pending").length,
    [tasks]
  );

  useEffect(() => {
    activeSyncRef.current = tasks.some((t) => t.status === "syncing");
  }, [tasks]);

  useEffect(() => {
    const onResize = () => {
      const nextNarrow = window.innerWidth <= 820;
      setNarrowViewport(nextNarrow);
      if (!nextNarrow) {
        setNarrowSidebarOpen(false);
      }
    };
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);

  const reloadStatusesAndFreshness = useCallback(
    async (root: string | null) => {
      if (!root) {
        setDocumentSyncStatuses({});
        setFreshnessMap({});
        return;
      }
      const [statuses, cachedFreshness] = await Promise.all([
        transport.getDocumentSyncStatuses(root).catch(() => ({})),
        transport.loadFreshnessMetadata(root).catch(() => ({}))
      ]);
      setDocumentSyncStatuses(statuses);
      setFreshnessMap((prev) => ({ ...cachedFreshness, ...prev }));
    },
    [transport]
  );

  const loadSpaceRootTree = useCallback(
    async (spaceId: string, root: string | null) => {
      const loadKey = `space:${spaceId}`;
      setLoadingKeys((prev) => new Set(prev).add(loadKey));
      try {
        const nodes = await transport.listSpaceSourceTree(spaceId, undefined, root ?? undefined);
        setLoadedSpaceTrees((prev) => ({ ...prev, [spaceId]: nodes }));
      } catch (err) {
        notify(
          `加载知识空间目录失败：${err instanceof Error ? err.message : String(err)}`,
          "error"
        );
      } finally {
        setLoadingKeys((prev) => {
          const next = new Set(prev);
          next.delete(loadKey);
          return next;
        });
      }
    },
    [transport, notify]
  );

  const refreshBootstrap = useCallback(async () => {
    setRefreshingAll(true);
    try {
      const [boot, taskList] = await Promise.all([
        transport.getAppBootstrap(),
        transport.listSyncTasks().catch(() => [])
      ]);
      setBootstrap(boot);
      setTasks(taskList);
      await reloadStatusesAndFreshness(boot.resolvedSyncRoot);

      const firstSpaceId = boot.spaces[0]?.id ?? null;
      setActiveSpaceId((prev) => {
        if (prev && boot.spaces.some((s) => s.id === prev)) return prev;
        return firstSpaceId;
      });
      if (firstSpaceId) {
        void loadSpaceRootTree(
          activeSpaceId && boot.spaces.some((s) => s.id === activeSpaceId)
            ? activeSpaceId
            : firstSpaceId,
          boot.resolvedSyncRoot
        );
      }
    } catch (err) {
      notify(`加载应用引导信息失败：${err instanceof Error ? err.message : String(err)}`, "error");
    } finally {
      setRefreshingAll(false);
    }
  }, [transport, reloadStatusesAndFreshness, loadSpaceRootTree, activeSpaceId, notify]);

  // 启动初始化（先读偏好、引导与任务，严禁覆盖 AGY 宿主主题）
  useEffect(() => {
    let active = true;
    void Promise.all([
      transport.getPreferences().catch(() => DEFAULT_PREFERENCES),
      transport.getAppBootstrap().catch(() => null),
      transport.getLaunchOptions().catch((): LaunchOptions => ({})),
      transport.listSyncTasks().catch(() => [])
    ]).then(([loadedPrefs, boot, launch, taskList]) => {
      if (!active) return;
      const hostTheme = hostBridge.getHostThemeMode?.() ?? null;
      const mergedTheme = !hostBridge.canToggleTheme && hostTheme ? hostTheme : loadedPrefs.theme;
      const mergedTopic =
        initialLaunchOptions?.initialTopic ?? launch.initialTopic ?? loadedPrefs.activeTopic ?? "knowledge";

      setPrefs({
        ...DEFAULT_PREFERENCES,
        ...loadedPrefs,
        theme: mergedTheme,
        activeTopic: mergedTopic
      });
      setPrefsLoaded(true);
      setBootstrap(boot);
      setTasks(taskList);

      const openSettingsTab = initialLaunchOptions?.openSettings ?? launch.openSettings ?? null;
      if (openSettingsTab) {
        setSettingsTab(openSettingsTab);
        setSettingsOpen(true);
      } else if (boot && !boot.settings) {
        setSettingsTab("feishu");
        setSettingsOpen(true);
      }

      const targetSpace =
        initialLaunchOptions?.initialSpaceId ??
        launch.initialSpaceId ??
        boot?.spaces[0]?.id ??
        null;
      setActiveSpaceId(targetSpace);
      navHistoryRef.current = [{ topic: mergedTopic, spaceId: targetSpace }];
      navIndexRef.current = 0;

      if (boot?.resolvedSyncRoot) {
        void reloadStatusesAndFreshness(boot.resolvedSyncRoot);
      }
      if (targetSpace && boot?.spaces.some((s) => s.id === targetSpace)) {
        void loadSpaceRootTree(targetSpace, boot.resolvedSyncRoot);
      }
    });

    return () => {
      active = false;
    };
  }, [transport, hostBridge, initialLaunchOptions, reloadStatusesAndFreshness, loadSpaceRootTree]);

  // 同步文档 color-scheme 与标题
  useEffect(() => {
    document.documentElement.style.colorScheme = prefs.theme === "dark" ? "dark" : "light";
  }, [prefs.theme]);

  useEffect(() => {
    const title = activeSpace ? `飞猫助手 · ${activeSpace.name}` : "飞猫助手 · FlyCat";
    void hostBridge.setWindowTitle(title);
  }, [activeSpace, hostBridge]);

  // 原生 WebView 缩放（严格门控在 prefsLoaded && canZoomUi 防启动闪烁）
  useEffect(() => {
    if (!prefsLoaded || !hostBridge.canZoomUi) return;
    void hostBridge.setUiZoom?.(prefs.uiZoom);
  }, [prefsLoaded, prefs.uiZoom, hostBridge]);

  // 订阅桌面窗口最大化、关窗保护、AGY 宿主主题、任务事件与 OAuth 状态
  useEffect(() => {
    const unsubMax = hostBridge.subscribeWindowMaximized?.(setWindowMaximized);
    const unsubClose = hostBridge.subscribeWindowCloseGuard?.(
      () => activeSyncRef.current,
      () => {
        setConfirmDialog({
          title: "当前有同步任务正在进行",
          description: "立即关闭窗口可能中断正在下载的飞书文档。确认要强制退出吗？",
          confirmLabel: "强制退出",
          danger: true,
          onConfirm: () => void hostBridge.forceCloseWindow?.()
        });
      }
    );
    const unsubTheme = hostBridge.subscribeHostThemeMode?.((mode) => {
      setPrefs((prev) => ({ ...prev, theme: mode }));
    });
    const unsubTask = transport.subscribeTaskEvents((eventName, task) => {
      setTasks((prev) => {
        const exists = prev.some((t) => t.id === task.id);
        return exists ? prev.map((t) => (t.id === task.id ? task : t)) : [task, ...prev];
      });
      if (
        (eventName === "sync-task-completed" || eventName === "sync-task-failed") &&
        bootstrap?.resolvedSyncRoot
      ) {
        void reloadStatusesAndFreshness(bootstrap.resolvedSyncRoot);
      }
    });
    const unsubOAuth = transport.subscribeOAuthEvents((status) => {
      setOAuthStatus(status);
      if (status.state === "completed") {
        notify("飞书账号授权成功，正在刷新知识空间…", "ok");
        void refreshBootstrap();
      } else if (status.state === "failed" && status.message) {
        notify(status.message, "error");
      }
    });

    return () => {
      unsubMax?.();
      unsubClose?.();
      unsubTheme?.();
      unsubTask();
      unsubOAuth();
    };
  }, [hostBridge, transport, bootstrap?.resolvedSyncRoot, reloadStatusesAndFreshness, refreshBootstrap, notify]);

  const updatePreferences = useCallback(
    (patch: Partial<AppPreferences>) => {
      setPrefs((prev) => {
        const next = { ...prev, ...patch };
        void transport.savePreferences(next);
        return next;
      });
    },
    [transport]
  );

  const pushNavHistory = useCallback((entry: NavHistoryEntry) => {
    const cur = navHistoryRef.current[navIndexRef.current];
    if (cur && cur.topic === entry.topic && cur.spaceId === entry.spaceId) return;
    navHistoryRef.current = navHistoryRef.current.slice(0, navIndexRef.current + 1);
    navHistoryRef.current.push(entry);
    navIndexRef.current = navHistoryRef.current.length - 1;
  }, []);

  const handleSelectTopic = useCallback(
    (topic: WorkbenchTopic) => {
      updatePreferences({ activeTopic: topic });
      pushNavHistory({ topic, spaceId: activeSpaceId });
    },
    [updatePreferences, pushNavHistory, activeSpaceId]
  );

  const handleSelectSpace = useCallback(
    (spaceId: string) => {
      setActiveSpaceId(spaceId);
      if (prefs.activeTopic !== "knowledge") {
        updatePreferences({ activeTopic: "knowledge" });
      }
      pushNavHistory({ topic: "knowledge", spaceId });
      if (!loadedSpaceTrees[spaceId]) {
        void loadSpaceRootTree(spaceId, syncRoot);
      }
    },
    [prefs.activeTopic, updatePreferences, pushNavHistory, loadedSpaceTrees, loadSpaceRootTree, syncRoot]
  );

  const handleNavigateHistory = useCallback(
    (delta: -1 | 1) => {
      const nextIdx = navIndexRef.current + delta;
      if (nextIdx < 0 || nextIdx >= navHistoryRef.current.length) return;
      navIndexRef.current = nextIdx;
      const entry = navHistoryRef.current[nextIdx];
      updatePreferences({ activeTopic: entry.topic });
      if (entry.spaceId) {
        setActiveSpaceId(entry.spaceId);
      }
    },
    [updatePreferences]
  );

  // 全局快捷键与 Ctrl+滚轮 原生缩放
  useEffect(() => {
    const isFull = hostBridge.shortcutProfile === "desktop_full";
    const adjustZoom = (delta: number) => {
      if (!hostBridge.canZoomUi) return;
      setPrefs((prev) => {
        const nextZoom = Math.min(1.5, Math.max(0.8, Math.round((prev.uiZoom + delta) * 100) / 100));
        const next = { ...prev, uiZoom: nextZoom };
        void transport.savePreferences(next);
        return next;
      });
    };

    const onKeyDown = (ev: KeyboardEvent) => {
      const mod = ev.ctrlKey || ev.metaKey;
      if (ev.altKey && ev.key === "ArrowLeft") {
        ev.preventDefault();
        handleNavigateHistory(-1);
        return;
      }
      if (ev.altKey && ev.key === "ArrowRight") {
        ev.preventDefault();
        handleNavigateHistory(1);
        return;
      }
      if (mod && ev.key.toLowerCase() === "k") {
        ev.preventDefault();
        setSearchOpen((v) => !v);
        setSearchText("");
        return;
      }
      if (mod && ev.key === "/") {
        ev.preventDefault();
        setShortcutsOpen((v) => !v);
        return;
      }
      if (!isFull) return;

      if (mod && ev.key === ",") {
        ev.preventDefault();
        setSettingsOpen((v) => !v);
      } else if (mod && ev.key.toLowerCase() === "b") {
        ev.preventDefault();
        updatePreferences({ sidebarCollapsed: !prefs.sidebarCollapsed });
      } else if (mod && ev.key.toLowerCase() === "r") {
        ev.preventDefault();
        void refreshBootstrap();
      } else if (mod && ev.key === "1") {
        ev.preventDefault();
        handleSelectTopic("knowledge");
      } else if (mod && ev.key === "2") {
        ev.preventDefault();
        handleSelectTopic("tasks");
      } else if (mod && (ev.key === "=" || ev.key === "+" || ev.code === "NumpadAdd")) {
        ev.preventDefault();
        adjustZoom(0.1);
      } else if (mod && (ev.key === "-" || ev.code === "NumpadSubtract")) {
        ev.preventDefault();
        adjustZoom(-0.1);
      } else if (mod && (ev.key === "0" || ev.code === "Numpad0")) {
        ev.preventDefault();
        if (hostBridge.canZoomUi) updatePreferences({ uiZoom: 1.0 });
      }
    };

    const onWheel = (ev: WheelEvent) => {
      if (!hostBridge.canZoomUi || !(ev.ctrlKey || ev.metaKey)) return;
      const target = ev.target as HTMLElement | null;
      if (target?.closest(".fds-md-body")) return;
      ev.preventDefault();
      adjustZoom(ev.deltaY < 0 ? 0.1 : -0.1);
    };

    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("wheel", onWheel, { passive: false });
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("wheel", onWheel);
    };
  }, [
    hostBridge,
    transport,
    prefs.sidebarCollapsed,
    updatePreferences,
    refreshBootstrap,
    handleSelectTopic,
    handleNavigateHistory
  ]);

  // 树展开与懒加载子节点
  const handleToggleExpand = useCallback(
    async (node: KnowledgeBaseNode) => {
      const willExpand = !expandedKeys.has(node.key);
      setExpandedKeys((prev) => {
        const next = new Set(prev);
        if (willExpand) next.add(node.key);
        else next.delete(node.key);
        return next;
      });

      if (willExpand && node.isExpandable && (!node.children || node.children.length === 0)) {
        setLoadingKeys((prev) => new Set(prev).add(node.key));
        try {
          const children = await transport.listSpaceSourceTree(
            node.spaceId,
            node.nodeToken,
            syncRoot ?? undefined
          );
          setLoadedSpaceTrees((prev) => ({
            ...prev,
            [node.spaceId]: attachLoadedChildren(prev[node.spaceId] ?? [], node.nodeToken, children)
          }));
        } catch (err) {
          notify(`展开子节点失败：${err instanceof Error ? err.message : String(err)}`, "error");
        } finally {
          setLoadingKeys((prev) => {
            const next = new Set(prev);
            next.delete(node.key);
            return next;
          });
        }
      }
    },
    [expandedKeys, transport, syncRoot, notify]
  );

  // gou.md 脱钩三态复选框切换
  const handleToggleCheck = useCallback(
    (node: KnowledgeBaseNode, visualState: "checked" | "indeterminate" | "unchecked") => {
      const scope = buildScopeFromNode(node);
      if (visualState === "checked") {
        const subtracted = trySubtractCoveredDescendant(
          selectedSources,
          scope,
          node.key,
          loadedSpaceTrees
        );
        if (subtracted) {
          setSelectedSources(subtracted.sources);
          return;
        }
        const { sources } = toggleSourceSelection(selectedSources, scope, false);
        setSelectedSources(sources);
        return;
      }

      const { replacedCrossSpaceSelection, sources } = toggleSourceSelection(
        selectedSources,
        scope,
        true
      );
      setSelectedSources(sources);
      if (replacedCrossSpaceSelection) {
        notify("一次只能在同一知识库内组合选择目录或文档，已切换至当前知识库。", "warn");
      }
    },
    [selectedSources, loadedSpaceTrees, notify]
  );

  // 点击文档标题：只加载右侧只读预览，绝不触碰复选框
  const handleSelectPreview = useCallback(
    async (node: KnowledgeBaseNode) => {
      const scope = buildScopeFromNode(node);
      setPreviewScope(scope);
      if (!prefs.splitPreview) {
        updatePreferences({ splitPreview: true });
      }
      if (node.kind !== "document" || !node.documentId || !syncRoot) {
        setPreviewData(null);
        setPreviewError(null);
        return;
      }

      setPreviewLoading(true);
      setPreviewError(null);
      try {
        const data = await transport.readSyncedMarkdownPreview(syncRoot, node.documentId);
        setPreviewData(data);
      } catch (err) {
        setPreviewData(null);
        setPreviewError(err instanceof Error ? err.message : String(err));
      } finally {
        setPreviewLoading(false);
      }
    },
    [prefs.splitPreview, updatePreferences, syncRoot, transport]
  );

  // 收集当前勾选覆盖的已同步文档 ID
  const collectCheckedSyncedIds = useCallback((): string[] => {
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

  // 1. 开始同步（无勾选默认同步全部知识空间 — F-02 已修复）
  const runSyncForSources = useCallback(
    async (sources: SyncScope[]) => {
      if (!syncRoot) {
        notify("请先在设置中心配置本地同步目录", "warn");
        setSettingsTab("workspace");
        setSettingsOpen(true);
        return;
      }
      setBusyAction("sync");
      try {
        const task = await transport.createSyncTask(sources, syncRoot);
        setTasks((prev) => [task, ...prev.filter((t) => t.id !== task.id)]);
        await transport.startSyncTask(task.id);
        notify("已创建并自动启动同步任务", "ok");
      } catch (err) {
        notify(`启动同步失败：${err instanceof Error ? err.message : String(err)}`, "error");
      } finally {
        setBusyAction(null);
      }
    },
    [syncRoot, transport, notify]
  );

  const handleStartSync = useCallback(() => {
    const sources =
      selectedSources.length > 0 ? selectedSources : buildAllKnowledgeSpaceScopes(spaces);
    if (sources.length === 0) {
      notify("暂无可同步的知识空间", "warn");
      return;
    }
    void runSyncForSources(sources);
  }, [selectedSources, spaces, runSyncForSources, notify]);

  // 2. 全部刷新（刷新版本并强制对齐远端版本号，不删文件也不启同步）
  const handleRefreshVersions = useCallback(async () => {
    if (!syncRoot) return;
    const checkedSynced = collectCheckedSyncedIds();
    const targetIds =
      checkedSynced.length > 0
        ? checkedSynced
        : Object.entries(documentSyncStatuses)
            .filter(([, st]) => st.status === "synced")
            .map(([id]) => id);

    if (targetIds.length === 0) {
      notify("暂无本地已同步文档可刷新版本", "info");
      return;
    }

    setBusyAction("refresh");
    setCheckingFreshnessIds(new Set(targetIds));
    try {
      const checked = await transport.checkDocumentFreshness(targetIds, syncRoot);
      const aligned = await transport.alignDocumentSyncVersions(syncRoot, checked, true);
      await transport.saveFreshnessMetadata(syncRoot, aligned);
      setFreshnessMap((prev) => ({ ...prev, ...aligned }));
      await reloadStatusesAndFreshness(syncRoot);
      notify(`已完成 ${targetIds.length} 篇文档的版本刷新与对齐`, "ok");
    } catch (err) {
      notify(`刷新版本失败：${err instanceof Error ? err.message : String(err)}`, "error");
    } finally {
      setCheckingFreshnessIds(new Set());
      setBusyAction(null);
    }
  }, [syncRoot, collectCheckedSyncedIds, documentSyncStatuses, transport, reloadStatusesAndFreshness, notify]);

  // 3. 强制更新（旧副本移入回收站 -> 立即置回未同步 -> 自动创建并启动重拉任务）
  const runForceUpdateFor = useCallback(
    async (docIds: string[], sources: SyncScope[]) => {
      if (!syncRoot || docIds.length === 0) return;
      setBusyAction("force");
      try {
        await transport.prepareForceRepulledDocuments(syncRoot, docIds);
        await transport.clearFreshnessMetadata(syncRoot, docIds);
        await reloadStatusesAndFreshness(syncRoot);
        const task = await transport.createSyncTask(sources, syncRoot);
        setTasks((prev) => [task, ...prev.filter((t) => t.id !== task.id)]);
        await transport.startSyncTask(task.id);
        notify(`已将 ${docIds.length} 篇旧副本移入回收站并自动开始强制重拉`, "ok");
      } catch (err) {
        notify(`强制更新失败：${err instanceof Error ? err.message : String(err)}`, "error");
      } finally {
        setBusyAction(null);
      }
    },
    [syncRoot, transport, reloadStatusesAndFreshness, notify]
  );

  const handleForceUpdate = useCallback(() => {
    const ids = collectCheckedSyncedIds();
    if (ids.length === 0) {
      notify("请先勾选至少一篇已同步文档", "warn");
      return;
    }
    void runForceUpdateFor(ids, selectedSources);
  }, [collectCheckedSyncedIds, selectedSources, runForceUpdateFor, notify]);

  // 4. 批量删除（移入系统回收站）
  const confirmDeleteDocs = useCallback(
    (docIds: string[], label: string) => {
      if (!syncRoot || docIds.length === 0) return;
      setConfirmDialog({
        title: "移入系统回收站",
        description: `确定将「${label}」对应的 ${docIds.length} 份本地已同步文件移入系统回收站吗？云端飞书文档不受影响，且可随时在回收站还原或重新同步。`,
        confirmLabel: "移入回收站",
        danger: true,
        onConfirm: async () => {
          setConfirmDialog(null);
          try {
            const count = await transport.removeSyncedDocuments(syncRoot, docIds);
            await transport.clearFreshnessMetadata(syncRoot, docIds);
            setSelectedSources([]);
            await reloadStatusesAndFreshness(syncRoot);
            if (previewScope?.documentId && docIds.includes(previewScope.documentId)) {
              setPreviewData(null);
              setPreviewError("本地副本已移入回收站，请重新同步后再预览。");
            }
            notify(`已将 ${count} 份本地文件移入回收站`, "ok");
          } catch (err) {
            notify(`删除失败：${err instanceof Error ? err.message : String(err)}`, "error");
          }
        }
      });
    },
    [syncRoot, transport, reloadStatusesAndFreshness, previewScope, notify]
  );

  // 全局搜索结果（跨空间与已加载文档）
  const searchResults = useMemo(() => {
    const q = searchText.trim().toLowerCase();
    const items: Array<{ id: string; kind: string; title: string; sub: string; onPick: () => void }> = [];
    for (const sp of spaces) {
      if (!q || sp.name.toLowerCase().includes(q)) {
        items.push({
          id: `sp:${sp.id}`,
          kind: "空间",
          title: sp.name,
          sub: sp.id,
          onPick: () => {
            handleSelectSpace(sp.id);
            setSearchOpen(false);
          }
        });
      }
    }
    const allNodes: KnowledgeBaseNode[] = [];
    const walk = (list: KnowledgeBaseNode[]) => {
      for (const n of list) {
        allNodes.push(n);
        if (n.children?.length) walk(n.children);
      }
    };
    Object.values(loadedSpaceTrees).forEach(walk);
    for (const node of allNodes) {
      if (!q || node.title.toLowerCase().includes(q) || node.displayPath.toLowerCase().includes(q)) {
        items.push({
          id: node.key,
          kind: node.kind === "folder" ? "目录" : node.kind === "bitable" ? "表格" : "文档",
          title: node.title,
          sub: node.displayPath,
          onPick: () => {
            handleSelectSpace(node.spaceId);
            void handleSelectPreview(node);
            setSearchOpen(false);
          }
        });
      }
    }
    return items.slice(0, 40);
  }, [searchText, spaces, loadedSpaceTrees, handleSelectSpace, handleSelectPreview]);

  const syncedCount = useMemo(
    () => Object.values(documentSyncStatuses).filter((s) => s.status === "synced").length,
    [documentSyncStatuses]
  );

  const updatedCount = useMemo(
    () => Object.values(freshnessMap).filter((f) => f.status === "updated").length,
    [freshnessMap]
  );

  const buildFallbackContextMenu = useCallback((): ContextMenuEntry[] => {
    return [
      { type: "header", title: "飞猫助手 · 工作台" },
      ...(syncRoot
        ? [
            {
              type: "item" as const,
              id: "fb-explorer",
              label: "在资源管理器打开同步目录",
              icon: <IconFolder size={13} />,
              onSelect: () => void transport.openInExplorer(syncRoot)
            },
            {
              type: "item" as const,
              id: "fb-terminal",
              label: "在同步目录打开终端",
              icon: <IconTerminal size={13} />,
              onSelect: () => void transport.openInTerminal(syncRoot)
            },
            { type: "separator" as const }
          ]
        : []),
      {
        type: "item",
        id: "fb-refresh",
        label: "刷新连接与目录",
        icon: <IconRefresh size={13} />,
        shortcut: "Ctrl+R",
        onSelect: () => void refreshBootstrap()
      },
      {
        type: "item",
        id: "fb-settings",
        label: "打开设置中心",
        icon: <IconSettings size={13} />,
        shortcut: "Ctrl+,",
        onSelect: () => {
          setSettingsTab("appearance");
          setSettingsOpen(true);
        }
      }
    ];
  }, [syncRoot, transport, refreshBootstrap]);

  const effectiveSidebarVisible = narrowViewport ? narrowSidebarOpen : !prefs.sidebarCollapsed;

  return (
    <div className="fds-root" data-theme={prefs.theme}>
      <ContextMenuProvider buildFallbackItems={buildFallbackContextMenu}>
        <TopBar
          hostBridge={hostBridge}
          activeTopic={prefs.activeTopic}
          sidebarCollapsed={!effectiveSidebarVisible}
          activeTasksCount={activeTasksCount}
          user={bootstrap?.user ?? null}
          connected={Boolean(bootstrap?.connectionValidation?.usable)}
          windowMaximized={windowMaximized}
          refreshing={refreshingAll}
          onToggleSidebar={() => {
            if (narrowViewport) {
              setNarrowSidebarOpen((v) => !v);
            } else {
              updatePreferences({ sidebarCollapsed: !prefs.sidebarCollapsed });
            }
          }}
          onSelectTopic={handleSelectTopic}
          onOpenSearch={() => {
            setSearchOpen(true);
            setSearchText("");
          }}
          onRefreshAll={() => void refreshBootstrap()}
          onOpenSettings={(tab = "appearance") => {
            setSettingsTab(tab);
            setSettingsOpen(true);
          }}
        />

        <div className="fds-body">
          {effectiveSidebarVisible && (
            <SpaceSidebar
              width={prefs.sidebarWidth}
              spaces={spaces}
              activeSpaceId={activeSpace?.id ?? null}
              loadedSpaceTrees={loadedSpaceTrees}
              documentSyncStatuses={documentSyncStatuses}
              freshnessMap={freshnessMap}
              syncRoot={syncRoot}
              connectionValidation={bootstrap?.connectionValidation ?? null}
              onSelectSpace={(spaceId) => {
                handleSelectSpace(spaceId);
                if (narrowViewport) setNarrowSidebarOpen(false);
              }}
              onSyncSingleSpace={(space) =>
                void runSyncForSources([
                  {
                    kind: "space",
                    spaceId: space.id,
                    spaceName: space.name,
                    title: space.name,
                    displayPath: space.name,
                    pathSegments: [],
                    includesDescendants: true
                  }
                ])
              }
              onResizeWidth={(w) => updatePreferences({ sidebarWidth: w })}
              onOpenSettings={(tab) => {
                setSettingsTab(tab);
                setSettingsOpen(true);
              }}
              onOpenInExplorer={(p) =>
                void transport
                  .openInExplorer(p)
                  .catch((e) => notify(`打开目录失败：${String(e)}`, "error"))
              }
              onOpenInTerminal={(p) =>
                void transport
                  .openInTerminal(p)
                  .catch((e) => notify(`打开终端失败：${String(e)}`, "error"))
              }
              onNotify={notify}
            />
          )}

          {prefs.activeTopic === "knowledge" ? (
            <KnowledgeWorkspace
              spaces={spaces}
              activeSpace={activeSpace}
              loadedSpaceTrees={loadedSpaceTrees}
              loadingKeys={loadingKeys}
              expandedKeys={expandedKeys}
              selectedSources={selectedSources}
              previewScope={previewScope}
              syncRoot={syncRoot}
              documentSyncStatuses={documentSyncStatuses}
              freshnessMap={freshnessMap}
              checkingFreshnessIds={checkingFreshnessIds}
              activeSyncTask={activeSyncTask}
              splitPreview={prefs.splitPreview}
              busyAction={busyAction}
              onToggleExpand={(node) => void handleToggleExpand(node)}
              onToggleCheck={handleToggleCheck}
              onClearSelection={() => setSelectedSources([])}
              onSelectPreview={(node) => void handleSelectPreview(node)}
              onToggleSplitPreview={() => updatePreferences({ splitPreview: !prefs.splitPreview })}
              onStartSync={handleStartSync}
              onRefreshVersions={() => void handleRefreshVersions()}
              onForceUpdate={handleForceUpdate}
              onBatchDelete={() => {
                const ids = collectCheckedSyncedIds();
                confirmDeleteDocs(ids, `已勾选文档`);
              }}
              onResyncSingle={(node) => void runSyncForSources([buildScopeFromNode(node)])}
              onForceSingle={(node) => {
                if (node.documentId) {
                  void runForceUpdateFor([node.documentId], [buildScopeFromNode(node)]);
                }
              }}
              onDeleteSingle={(node) => {
                if (node.documentId) {
                  confirmDeleteDocs([node.documentId], node.title);
                }
              }}
              onOpenLocalDefault={(p) =>
                void transport
                  .openWorkspaceFolder(p)
                  .catch((e) => notify(`打开本地文件失败：${String(e)}`, "error"))
              }
              onOpenInExplorer={(p) =>
                void transport
                  .openInExplorer(p)
                  .catch((e) => notify(`打开资源管理器失败：${String(e)}`, "error"))
              }
              onRevealInExplorer={(p) =>
                void transport
                  .revealInExplorer(p)
                  .catch((e) => notify(`定位文件失败：${String(e)}`, "error"))
              }
              onOpenInTerminal={(p) =>
                void transport
                  .openInTerminal(p)
                  .catch((e) => notify(`打开终端失败：${String(e)}`, "error"))
              }
              onOpenExternalUrl={(u) =>
                void transport
                  .openExternalUrl(u)
                  .catch((e) => notify(`打开链接失败：${String(e)}`, "error"))
              }
              onNotify={notify}
              previewPane={
                <MarkdownPreviewPane
                  hostBridge={hostBridge}
                  previewScope={previewScope}
                  syncRoot={syncRoot}
                  syncStatus={
                    previewScope?.documentId
                      ? documentSyncStatuses[previewScope.documentId] ?? null
                      : null
                  }
                  preview={previewData}
                  loading={previewLoading}
                  error={previewError}
                  onCloseSplit={() => updatePreferences({ splitPreview: false })}
                  onSyncScopeNow={(scope) => void runSyncForSources([scope])}
                  onOpenLocalDefault={(p) =>
                    void transport
                      .openWorkspaceFolder(p)
                      .catch((e) => notify(`打开本地文件失败：${String(e)}`, "error"))
                  }
                  onRevealInExplorer={(p) =>
                    void transport
                      .revealInExplorer(p)
                      .catch((e) => notify(`定位文件失败：${String(e)}`, "error"))
                  }
                  onOpenExternalUrl={(u) =>
                    void transport
                      .openExternalUrl(u)
                      .catch((e) => notify(`打开链接失败：${String(e)}`, "error"))
                  }
                  onNotify={notify}
                />
              }
            />
          ) : (
            <TaskQueueView
              tasks={tasks}
              onStartTask={(id) =>
                void transport
                  .startSyncTask(id)
                  .catch((e) => notify(`启动任务失败：${String(e)}`, "error"))
              }
              onRetryTask={(id) =>
                void transport
                  .retrySyncTask(id)
                  .catch((e) => notify(`重试任务失败：${String(e)}`, "error"))
              }
              onResumePending={() =>
                void transport
                  .resumeSyncTasks()
                  .then((list) => notify(`已恢复 ${list.length} 个等待任务`, "ok"))
                  .catch((e) => notify(`恢复任务失败：${String(e)}`, "error"))
              }
              onDeleteTask={(id) =>
                void transport
                  .deleteSyncTask(id)
                  .then(() => setTasks((prev) => prev.filter((t) => t.id !== id)))
              }
              onClearAllTasks={() =>
                setConfirmDialog({
                  title: "清空所有任务记录",
                  description: "仅清理历史同步任务列表，不会删除任何已同步到本地的飞书文档。",
                  confirmLabel: "确认清空",
                  danger: true,
                  onConfirm: async () => {
                    setConfirmDialog(null);
                    await transport.clearAllSyncTasks();
                    setTasks([]);
                    notify("已清空全部任务记录", "ok");
                  }
                })
              }
              onBackToKnowledge={() => handleSelectTopic("knowledge")}
              onOpenExternalUrl={(u) => void transport.openExternalUrl(u)}
            />
          )}
        </div>

        <StatusBar
          hostBridge={hostBridge}
          syncRoot={syncRoot}
          syncedCount={syncedCount}
          updatedCount={updatedCount}
          theme={prefs.theme}
          uiZoom={prefs.uiZoom}
          onOpenSettings={(tab) => {
            setSettingsTab(tab);
            setSettingsOpen(true);
          }}
          onOpenShortcuts={() => setShortcutsOpen(true)}
          onOpenInExplorer={(p) =>
            void transport
              .openInExplorer(p)
              .catch((e) => notify(`打开目录失败：${String(e)}`, "error"))
          }
          onOpenInTerminal={(p) =>
            void transport
              .openInTerminal(p)
              .catch((e) => notify(`打开终端失败：${String(e)}`, "error"))
          }
          onNotify={notify}
        />

        <SettingsModal
          open={settingsOpen}
          initialTab={settingsTab}
          hostBridge={hostBridge}
          bootstrap={bootstrap}
          preferences={prefs}
          oauthStatus={oauthStatus}
          onClose={() => setSettingsOpen(false)}
          onUpdatePreferences={updatePreferences}
          onSaveAppSettings={async (req: SaveAppSettingsRequest) => {
            await transport.saveAppSettings(req);
            await refreshBootstrap();
          }}
          onStartOAuth={async () => {
            try {
              const started = await transport.startInteractiveOAuth();
              notify(
                started.browserOpened
                  ? `已打开浏览器进行飞书授权（回调端口 ${started.port}）`
                  : `请手动在浏览器打开授权链接（端口 ${started.port}）`,
                "info"
              );
            } catch (err) {
              notify(`启动授权失败：${err instanceof Error ? err.message : String(err)}`, "error");
            }
          }}
          onCancelOAuth={() => transport.cancelInteractiveOAuth()}
          onValidateConnection={async () => {
            const res = await transport.validateFeishuConnection();
            await refreshBootstrap();
            notify(res.validation.message, res.validation.usable ? "ok" : "warn");
          }}
          onLogout={async () => {
            await transport.logoutUser();
            setLoadedSpaceTrees({});
            setSelectedSources([]);
            await refreshBootstrap();
            notify("已退出飞书账号登录", "info");
          }}
          onOpenInExplorer={(p) => void transport.openInExplorer(p)}
          onOpenShortcuts={() => {
            setSettingsOpen(false);
            setShortcutsOpen(true);
          }}
          onNotify={notify}
        />

        {/* 全局搜索面板 (Ctrl+K) */}
        {searchOpen && (
          <div
            className="fds-backdrop"
            role="dialog"
            aria-modal="true"
            aria-label="全局快速搜索"
            onMouseDown={(e) => {
              if (e.target === e.currentTarget) setSearchOpen(false);
            }}
          >
            <div className="fds-modal-sm" style={{ width: "min(560px, 92vw)" }}>
              <div className="fds-dialog-head">
                <div className="fds-search-wrap" style={{ flex: 1 }}>
                  <IconSearch size={14} className="fds-search-ico" />
                  <input
                    autoFocus
                    className="fds-sidebar-search"
                    style={{ height: 32, fontSize: 13 }}
                    placeholder="搜索知识空间与已加载文档标题 / 路径…"
                    value={searchText}
                    onChange={(e) => setSearchText(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Escape") setSearchOpen(false);
                    }}
                  />
                </div>
                <button
                  type="button"
                  className="fds-icon-btn"
                  style={{ marginLeft: 8 }}
                  onClick={() => setSearchOpen(false)}
                >
                  <IconWinClose />
                </button>
              </div>
              <div className="fds-scroll-col" style={{ maxHeight: 360, padding: 8, gap: 3 }}>
                {searchResults.length === 0 ? (
                  <div className="fds-empty" style={{ padding: 24 }}>
                    没有找到匹配的知识空间或已加载文档。
                  </div>
                ) : (
                  searchResults.map((item) => (
                    <button
                      key={item.id}
                      type="button"
                      className="fds-space-item"
                      onClick={item.onPick}
                    >
                      <div className="fds-space-row">
                        <span className="fds-space-name" style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
                          {item.kind === "空间" ? <IconCloud size={13} /> : <IconDoc size={13} />}
                          {item.title}
                        </span>
                        <span className="fds-badge fds-badge-muted">{item.kind}</span>
                      </div>
                      <div className="fds-space-meta mono">{item.sub}</div>
                    </button>
                  ))
                )}
              </div>
            </div>
          </div>
        )}

        {/* 快捷键速查表 (Ctrl+/) */}
        {shortcutsOpen && (
          <div
            className="fds-backdrop"
            role="dialog"
            aria-modal="true"
            aria-label="快捷键速查表"
            onMouseDown={(e) => {
              if (e.target === e.currentTarget) setShortcutsOpen(false);
            }}
          >
            <div className="fds-modal-sm">
              <div className="fds-dialog-head">
                <span className="fds-dialog-title">快捷键速查（{hostBridge.shortcutProfile}）</span>
                <button
                  type="button"
                  className="fds-icon-btn"
                  onClick={() => setShortcutsOpen(false)}
                >
                  <IconWinClose />
                </button>
              </div>
              <div className="fds-modal-body">
                <div className="fds-kv-grid">
                  <div className="fds-kv-key mono">Ctrl + K</div>
                  <div className="fds-kv-val">全局快速搜索空间与文档</div>
                  <div className="fds-kv-key mono">Ctrl + /</div>
                  <div className="fds-kv-val">打开 / 关闭本快捷键速查表</div>
                  <div className="fds-kv-key mono">Alt + ← / →</div>
                  <div className="fds-kv-val">在访问历史间后退 / 前进</div>
                  {hostBridge.shortcutProfile === "desktop_full" && (
                    <>
                      <div className="fds-kv-key mono">Ctrl + ,</div>
                      <div className="fds-kv-val">打开 / 关闭双栏设置中心</div>
                      <div className="fds-kv-key mono">Ctrl + B</div>
                      <div className="fds-kv-val">展开 / 折叠左侧知识空间栏</div>
                      <div className="fds-kv-key mono">Ctrl + 1 / 2</div>
                      <div className="fds-kv-val">切换「知识库同步」/「任务队列」</div>
                      <div className="fds-kv-key mono">Ctrl + R</div>
                      <div className="fds-kv-val">刷新连接与目录树</div>
                      <div className="fds-kv-key mono">Ctrl + = / - / 0</div>
                      <div className="fds-kv-val">桌面原生缩放放大 / 缩小 / 重置 100%</div>
                    </>
                  )}
                </div>
              </div>
              <div className="fds-modal-foot">
                <button type="button" className="fds-btn" onClick={() => setShortcutsOpen(false)}>
                  知道了
                </button>
              </div>
            </div>
          </div>
        )}

        {/* 暖纸确认弹窗 */}
        {confirmDialog && (
          <div
            className="fds-backdrop"
            role="dialog"
            aria-modal="true"
            aria-label={confirmDialog.title}
            onMouseDown={(e) => {
              if (e.target === e.currentTarget) setConfirmDialog(null);
            }}
          >
            <div className="fds-modal-sm">
              <div className="fds-dialog-head">
                <span className="fds-dialog-title">{confirmDialog.title}</span>
              </div>
              <div className="fds-modal-body">{confirmDialog.description}</div>
              <div className="fds-modal-foot">
                <button type="button" className="fds-btn" onClick={() => setConfirmDialog(null)}>
                  取消
                </button>
                <button
                  type="button"
                  className={`fds-btn ${confirmDialog.danger ? "fds-btn-danger" : "fds-btn-primary"}`}
                  onClick={() => void confirmDialog.onConfirm()}
                >
                  {confirmDialog.confirmLabel}
                </button>
              </div>
            </div>
          </div>
        )}

        {/* Toast 轻提示栈 */}
        {toasts.length > 0 && (
          <div className="fds-toast-stack" role="status" aria-live="polite">
            {toasts.map((t) => (
              <div key={t.id} className={`fds-toast is-${t.level}`}>
                <span>{t.message}</span>
              </div>
            ))}
          </div>
        )}
      </ContextMenuProvider>
    </div>
  );
};
