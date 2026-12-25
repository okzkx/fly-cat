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

export interface Transport {
  getRuntimeInfo(): Promise<RuntimeInfo>;
  getLaunchOptions(): Promise<LaunchOptions>;
  getPreferences(): Promise<AppPreferences>;
  savePreferences(preferences: AppPreferences): Promise<AppPreferences>;
  getAppBootstrap(): Promise<AppBootstrap>;
  saveAppSettings(settings: SaveAppSettingsRequest): Promise<PublicAppSettings>;

  startInteractiveOAuth(): Promise<OAuthFlowStartResult>;
  getOAuthStatus(): Promise<OAuthFlowStatus>;
  cancelInteractiveOAuth(): Promise<void>;
  validateFeishuConnection(): Promise<ConnectionCheckResult>;
  logoutUser(): Promise<void>;

  listSpaceSourceTree(
    spaceId: string,
    parentNodeToken?: string,
    syncRoot?: string
  ): Promise<KnowledgeBaseNode[]>;

  getSyncedDocumentIds(syncRoot: string): Promise<string[]>;
  getDocumentSyncStatuses(syncRoot: string): Promise<Record<string, DocumentSyncStatus>>;
  readSyncedMarkdownPreview(syncRoot: string, documentId: string): Promise<SyncedMarkdownPreview>;

  listSyncTasks(): Promise<SyncTask[]>;
  createSyncTask(selectedSources: SyncScope[], outputPath: string): Promise<SyncTask>;
  startSyncTask(taskId: string): Promise<void>;
  retrySyncTask(taskId: string): Promise<void>;
  resumeSyncTasks(): Promise<SyncTask[]>;
  deleteSyncTask(taskId: string): Promise<void>;
  clearAllSyncTasks(): Promise<void>;

  removeSyncedDocuments(syncRoot: string, documentIds: string[]): Promise<number>;
  prepareForceRepulledDocuments(syncRoot: string, documentIds: string[]): Promise<number>;

  checkDocumentFreshness(
    documentIds: string[],
    syncRoot: string
  ): Promise<Record<string, DocumentFreshnessResult>>;
  loadFreshnessMetadata(syncRoot: string): Promise<Record<string, DocumentFreshnessResult>>;
  saveFreshnessMetadata(
    syncRoot: string,
    metadata: Record<string, DocumentFreshnessResult>
  ): Promise<void>;
  alignDocumentSyncVersions(
    syncRoot: string,
    metadata: Record<string, DocumentFreshnessResult>,
    force: boolean
  ): Promise<Record<string, DocumentFreshnessResult>>;
  clearFreshnessMetadata(syncRoot: string, documentIds: string[]): Promise<void>;

  openWorkspaceFolder(path: string): Promise<void>;
  openInExplorer(path: string): Promise<void>;
  revealInExplorer(path: string): Promise<void>;
  openInTerminal(path: string): Promise<void>;
  openExternalUrl(url: string): Promise<void>;

  subscribeTaskEvents(cb: (eventName: string, task: SyncTask) => void): () => void;
  subscribeOAuthEvents(cb: (status: OAuthFlowStatus) => void): () => void;
}
