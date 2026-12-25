import type { App as McpApp } from "@modelcontextprotocol/ext-apps";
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

const POLL_INTERVAL_MS = 2200;

interface ToolCallRawResult {
  isError?: boolean;
  structuredContent?: {
    data?: unknown;
    error?: string;
  };
  content?: Array<{ type?: string; text?: string }>;
}

export class McpAppTransport implements Transport {
  private readonly app: McpApp;
  private readonly launchOptions: LaunchOptions;
  private lastRevision = 0;

  constructor(app: McpApp, launchOptions: LaunchOptions = {}) {
    this.app = app;
    this.launchOptions = launchOptions;
  }

  private async callTool<T>(name: string, args: Record<string, unknown> = {}): Promise<T> {
    const raw = (await this.app.callServerTool({
      name,
      arguments: args
    })) as unknown as ToolCallRawResult;

    if (raw?.isError) {
      const msg =
        raw.structuredContent?.error ??
        raw.content?.[0]?.text ??
        `MCP 工具调用失败：${name}`;
      throw new Error(msg);
    }

    if (raw?.structuredContent && "data" in raw.structuredContent) {
      return raw.structuredContent.data as T;
    }

    const text = raw?.content?.[0]?.text;
    if (typeof text === "string" && text.trim().length > 0) {
      try {
        return JSON.parse(text) as T;
      } catch {
        return text as unknown as T;
      }
    }

    return undefined as unknown as T;
  }

  getRuntimeInfo(): Promise<RuntimeInfo> {
    return this.callTool<RuntimeInfo>("fds_get_runtime_info");
  }

  async getLaunchOptions(): Promise<LaunchOptions> {
    return this.launchOptions;
  }

  getPreferences(): Promise<AppPreferences> {
    return this.callTool<AppPreferences>("fds_get_preferences");
  }

  savePreferences(preferences: AppPreferences): Promise<AppPreferences> {
    return this.callTool<AppPreferences>("fds_save_preferences", { preferences });
  }

  getAppBootstrap(): Promise<AppBootstrap> {
    return this.callTool<AppBootstrap>("fds_get_app_bootstrap");
  }

  saveAppSettings(settings: SaveAppSettingsRequest): Promise<PublicAppSettings> {
    return this.callTool<PublicAppSettings>("fds_save_app_settings", { settings });
  }

  startInteractiveOAuth(): Promise<OAuthFlowStartResult> {
    return this.callTool<OAuthFlowStartResult>("fds_start_interactive_oauth");
  }

  getOAuthStatus(): Promise<OAuthFlowStatus> {
    return this.callTool<OAuthFlowStatus>("fds_get_oauth_status");
  }

  async cancelInteractiveOAuth(): Promise<void> {
    await this.callTool("fds_cancel_interactive_oauth");
  }

  validateFeishuConnection(): Promise<ConnectionCheckResult> {
    return this.callTool<ConnectionCheckResult>("fds_validate_feishu_connection");
  }

  async logoutUser(): Promise<void> {
    await this.callTool("fds_logout_user");
  }

  listSpaceSourceTree(
    spaceId: string,
    parentNodeToken?: string,
    syncRoot?: string
  ): Promise<KnowledgeBaseNode[]> {
    return this.callTool<KnowledgeBaseNode[]>("fds_list_space_source_tree", {
      spaceId,
      parentNodeToken: parentNodeToken ?? null,
      syncRoot: syncRoot ?? null
    });
  }

  getSyncedDocumentIds(syncRoot: string): Promise<string[]> {
    return this.callTool<string[]>("fds_get_synced_document_ids", { syncRoot });
  }

  getDocumentSyncStatuses(syncRoot: string): Promise<Record<string, DocumentSyncStatus>> {
    return this.callTool<Record<string, DocumentSyncStatus>>("fds_get_document_sync_statuses", {
      syncRoot
    });
  }

  readSyncedMarkdownPreview(syncRoot: string, documentId: string): Promise<SyncedMarkdownPreview> {
    return this.callTool<SyncedMarkdownPreview>("fds_read_synced_markdown_preview", {
      syncRoot,
      documentId
    });
  }

  listSyncTasks(): Promise<SyncTask[]> {
    return this.callTool<SyncTask[]>("fds_list_sync_tasks");
  }

  createSyncTask(selectedSources: SyncScope[], outputPath: string): Promise<SyncTask> {
    return this.callTool<SyncTask>("fds_create_sync_task", {
      request: { selectedSources, outputPath }
    });
  }

  async startSyncTask(taskId: string): Promise<void> {
    await this.callTool("fds_start_sync_task", { taskId });
  }

  async retrySyncTask(taskId: string): Promise<void> {
    await this.callTool("fds_retry_sync_task", { taskId });
  }

  resumeSyncTasks(): Promise<SyncTask[]> {
    return this.callTool<SyncTask[]>("fds_resume_sync_tasks");
  }

  async deleteSyncTask(taskId: string): Promise<void> {
    await this.callTool("fds_delete_sync_task", { taskId });
  }

  async clearAllSyncTasks(): Promise<void> {
    await this.callTool("fds_clear_all_sync_tasks");
  }

  removeSyncedDocuments(syncRoot: string, documentIds: string[]): Promise<number> {
    return this.callTool<number>("fds_remove_synced_documents", {
      request: { syncRoot, documentIds }
    });
  }

  prepareForceRepulledDocuments(syncRoot: string, documentIds: string[]): Promise<number> {
    return this.callTool<number>("fds_prepare_force_repulled_documents", {
      request: { syncRoot, documentIds }
    });
  }

  checkDocumentFreshness(
    documentIds: string[],
    syncRoot: string
  ): Promise<Record<string, DocumentFreshnessResult>> {
    return this.callTool<Record<string, DocumentFreshnessResult>>("fds_check_document_freshness", {
      documentIds,
      syncRoot
    });
  }

  loadFreshnessMetadata(syncRoot: string): Promise<Record<string, DocumentFreshnessResult>> {
    return this.callTool<Record<string, DocumentFreshnessResult>>("fds_load_freshness_metadata", {
      syncRoot
    });
  }

  async saveFreshnessMetadata(
    syncRoot: string,
    metadata: Record<string, DocumentFreshnessResult>
  ): Promise<void> {
    await this.callTool("fds_save_freshness_metadata", { syncRoot, metadata });
  }

  alignDocumentSyncVersions(
    syncRoot: string,
    metadata: Record<string, DocumentFreshnessResult>,
    force: boolean
  ): Promise<Record<string, DocumentFreshnessResult>> {
    return this.callTool<Record<string, DocumentFreshnessResult>>(
      "fds_align_document_sync_versions",
      { syncRoot, metadata, force }
    );
  }

  async clearFreshnessMetadata(syncRoot: string, documentIds: string[]): Promise<void> {
    await this.callTool("fds_clear_freshness_metadata", { syncRoot, documentIds });
  }

  async openWorkspaceFolder(path: string): Promise<void> {
    await this.callTool("fds_open_workspace_folder", { path });
  }

  async openInExplorer(path: string): Promise<void> {
    await this.callTool("fds_open_in_explorer", { path });
  }

  async revealInExplorer(path: string): Promise<void> {
    await this.callTool("fds_reveal_in_explorer", { path });
  }

  async openInTerminal(path: string): Promise<void> {
    await this.callTool("fds_open_in_terminal", { path });
  }

  async openExternalUrl(url: string): Promise<void> {
    await this.callTool("fds_open_external_url", { url });
  }

  subscribeTaskEvents(cb: (eventName: string, task: SyncTask) => void): () => void {
    let disposed = false;
    let inFlight = false;
    const prevSnapshot = new Map<string, string>();

    const tick = async () => {
      if (disposed || inFlight || document.hidden) return;
      inFlight = true;
      try {
        const revObj = await this.callTool<{ revision: number }>("fds_get_state_revision");
        const rev = revObj?.revision ?? 0;
        if (rev === this.lastRevision && prevSnapshot.size > 0) {
          return;
        }
        this.lastRevision = rev;
        const tasks = await this.listSyncTasks();
        for (const task of tasks) {
          const sig = `${task.status}|${task.progress}|${task.counters.processed}|${task.updatedAt}`;
          if (prevSnapshot.get(task.id) !== sig) {
            prevSnapshot.set(task.id, sig);
            const evName =
              task.status === "completed"
                ? "sync-task-completed"
                : task.status === "partial-failed"
                  ? "sync-task-failed"
                  : "sync-progress";
            cb(evName, task);
          }
        }
      } catch {
        // 静默跳过单次轮询波动
      } finally {
        inFlight = false;
      }
    };

    const timer = window.setInterval(() => void tick(), POLL_INTERVAL_MS);
    return () => {
      disposed = true;
      window.clearInterval(timer);
    };
  }

  subscribeOAuthEvents(cb: (status: OAuthFlowStatus) => void): () => void {
    let disposed = false;
    let inFlight = false;
    let lastState = "";

    const tick = async () => {
      if (disposed || inFlight || document.hidden) return;
      inFlight = true;
      try {
        const status = await this.getOAuthStatus();
        const sig = `${status.state}|${status.message ?? ""}`;
        if (sig !== lastState) {
          lastState = sig;
          cb(status);
        }
      } catch {
        // ignore transient poll errors
      } finally {
        inFlight = false;
      }
    };

    const timer = window.setInterval(() => void tick(), 1500);
    return () => {
      disposed = true;
      window.clearInterval(timer);
    };
  }
}
