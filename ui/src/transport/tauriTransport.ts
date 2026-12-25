import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  AppBootstrap,
  AppPreferences,
  ConnectionCheckResult,
  DocumentFreshnessResult,
  DocumentSyncStatus,
  KnowledgeBaseNode,
  LaunchOptions,
  OAuthFlowStartResult,
  OAuthFlowStatus,
  PublicAppSettings,
  RuntimeInfo,
  SaveAppSettingsRequest,
  SyncScope,
  SyncTask,
  SyncedMarkdownPreview
} from "@/types/models";
import type { Transport } from "@/transport/types";

export class TauriTransport implements Transport {
  getRuntimeInfo(): Promise<RuntimeInfo> {
    return invoke<RuntimeInfo>("get_runtime_info");
  }

  getLaunchOptions(): Promise<LaunchOptions> {
    return invoke<LaunchOptions>("get_launch_options");
  }

  getPreferences(): Promise<AppPreferences> {
    return invoke<AppPreferences>("get_preferences");
  }

  savePreferences(preferences: AppPreferences): Promise<AppPreferences> {
    return invoke<AppPreferences>("save_preferences", { preferences });
  }

  getAppBootstrap(): Promise<AppBootstrap> {
    return invoke<AppBootstrap>("get_app_bootstrap");
  }

  saveAppSettings(settings: SaveAppSettingsRequest): Promise<PublicAppSettings> {
    return invoke<PublicAppSettings>("save_app_settings", { settings });
  }

  startInteractiveOAuth(): Promise<OAuthFlowStartResult> {
    return invoke<OAuthFlowStartResult>("start_interactive_oauth");
  }

  getOAuthStatus(): Promise<OAuthFlowStatus> {
    return invoke<OAuthFlowStatus>("get_oauth_status");
  }

  cancelInteractiveOAuth(): Promise<void> {
    return invoke<void>("cancel_interactive_oauth");
  }

  validateFeishuConnection(): Promise<ConnectionCheckResult> {
    return invoke<ConnectionCheckResult>("validate_feishu_connection");
  }

  logoutUser(): Promise<void> {
    return invoke<void>("logout_user");
  }

  listSpaceSourceTree(
    spaceId: string,
    parentNodeToken?: string,
    syncRoot?: string
  ): Promise<KnowledgeBaseNode[]> {
    return invoke<KnowledgeBaseNode[]>("list_space_source_tree", {
      spaceId,
      parentNodeToken: parentNodeToken ?? null,
      syncRoot: syncRoot ?? null
    });
  }

  getSyncedDocumentIds(syncRoot: string): Promise<string[]> {
    return invoke<string[]>("get_synced_document_ids", { syncRoot });
  }

  getDocumentSyncStatuses(syncRoot: string): Promise<Record<string, DocumentSyncStatus>> {
    return invoke<Record<string, DocumentSyncStatus>>("get_document_sync_statuses", { syncRoot });
  }

  readSyncedMarkdownPreview(syncRoot: string, documentId: string): Promise<SyncedMarkdownPreview> {
    return invoke<SyncedMarkdownPreview>("read_synced_markdown_preview", { syncRoot, documentId });
  }

  listSyncTasks(): Promise<SyncTask[]> {
    return invoke<SyncTask[]>("list_sync_tasks");
  }

  createSyncTask(selectedSources: SyncScope[], outputPath: string): Promise<SyncTask> {
    return invoke<SyncTask>("create_sync_task", {
      request: { selectedSources, outputPath }
    });
  }

  startSyncTask(taskId: string): Promise<void> {
    return invoke<void>("start_sync_task", { taskId });
  }

  retrySyncTask(taskId: string): Promise<void> {
    return invoke<void>("retry_sync_task", { taskId });
  }

  resumeSyncTasks(): Promise<SyncTask[]> {
    return invoke<SyncTask[]>("resume_sync_tasks");
  }

  deleteSyncTask(taskId: string): Promise<void> {
    return invoke<void>("delete_sync_task", { taskId });
  }

  clearAllSyncTasks(): Promise<void> {
    return invoke<void>("clear_all_sync_tasks");
  }

  removeSyncedDocuments(syncRoot: string, documentIds: string[]): Promise<number> {
    return invoke<number>("remove_synced_documents", {
      request: { syncRoot, documentIds }
    });
  }

  prepareForceRepulledDocuments(syncRoot: string, documentIds: string[]): Promise<number> {
    return invoke<number>("prepare_force_repulled_documents", {
      request: { syncRoot, documentIds }
    });
  }

  checkDocumentFreshness(
    documentIds: string[],
    syncRoot: string
  ): Promise<Record<string, DocumentFreshnessResult>> {
    return invoke<Record<string, DocumentFreshnessResult>>("check_document_freshness", {
      documentIds,
      syncRoot
    });
  }

  loadFreshnessMetadata(syncRoot: string): Promise<Record<string, DocumentFreshnessResult>> {
    return invoke<Record<string, DocumentFreshnessResult>>("load_freshness_metadata", {
      syncRoot
    });
  }

  saveFreshnessMetadata(
    syncRoot: string,
    metadata: Record<string, DocumentFreshnessResult>
  ): Promise<void> {
    return invoke<void>("save_freshness_metadata", { syncRoot, metadata });
  }

  alignDocumentSyncVersions(
    syncRoot: string,
    metadata: Record<string, DocumentFreshnessResult>,
    force: boolean
  ): Promise<Record<string, DocumentFreshnessResult>> {
    return invoke<Record<string, DocumentFreshnessResult>>("align_document_sync_versions", {
      syncRoot,
      metadata,
      force
    });
  }

  clearFreshnessMetadata(syncRoot: string, documentIds: string[]): Promise<void> {
    return invoke<void>("clear_freshness_metadata", { syncRoot, documentIds });
  }

  openWorkspaceFolder(path: string): Promise<void> {
    return invoke<void>("open_workspace_folder", { path });
  }

  openInExplorer(path: string): Promise<void> {
    return invoke<void>("open_in_explorer", { path });
  }

  revealInExplorer(path: string): Promise<void> {
    return invoke<void>("reveal_in_explorer", { path });
  }

  openInTerminal(path: string): Promise<void> {
    return invoke<void>("open_in_terminal", { path });
  }

  openExternalUrl(url: string): Promise<void> {
    return invoke<void>("open_external_url", { url });
  }

  subscribeTaskEvents(cb: (eventName: string, task: SyncTask) => void): () => void {
    let disposed = false;
    const unlisteners: Array<() => void> = [];
    const names = [
      "sync-status-changed",
      "sync-progress",
      "sync-task-completed",
      "sync-task-failed"
    ];

    for (const name of names) {
      void listen<SyncTask>(name, (ev) => {
        if (!disposed) {
          cb(name, ev.payload);
        }
      }).then((unlisten) => {
        if (disposed) {
          unlisten();
        } else {
          unlisteners.push(unlisten);
        }
      });
    }

    return () => {
      disposed = true;
      for (const fn of unlisteners) {
        fn();
      }
      unlisteners.length = 0;
    };
  }

  subscribeOAuthEvents(cb: (status: OAuthFlowStatus) => void): () => void {
    let disposed = false;
    let unlisten: (() => void) | null = null;

    void listen<OAuthFlowStatus>("oauth-status-changed", (ev) => {
      if (!disposed) {
        cb(ev.payload);
      }
    }).then((fn) => {
      if (disposed) {
        fn();
      } else {
        unlisten = fn;
      }
    });

    return () => {
      disposed = true;
      unlisten?.();
    };
  }
}
