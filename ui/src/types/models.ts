export type ThemeMode = "light" | "dark" | "warm_beige";
export type WorkbenchTopic = "knowledge" | "tasks";
export type SettingsTabId = "appearance" | "feishu" | "workspace" | "platform";

export type SyncLifecycleState =
  | "idle"
  | "preparing"
  | "discovering"
  | "syncing"
  | "partial-failed"
  | "completed";

export type SyncTaskStatus =
  | "pending"
  | "syncing"
  | "completed"
  | "partial-failed"
  | "paused";

export type KnowledgeBaseNodeKind = "space" | "folder" | "document" | "bitable";
export type SyncScopeKind = KnowledgeBaseNodeKind;
export type SyncSelectionSummaryKind = SyncScopeKind | "multi-document" | "multi-source";

export interface KnowledgeBaseSpace {
  id: string;
  name: string;
  selected: boolean;
}

export interface SyncScope {
  kind: SyncScopeKind;
  spaceId: string;
  spaceName: string;
  title: string;
  displayPath: string;
  nodeToken?: string;
  documentId?: string;
  pathSegments: string[];
  includesDescendants?: boolean;
  objType?: string;
}

export interface SyncSelectionSummary {
  kind: SyncSelectionSummaryKind;
  spaceId: string;
  spaceName: string;
  title: string;
  displayPath: string;
  documentCount: number;
  previewPaths: string[];
  includesDescendants?: boolean;
  rootCount?: number;
}

export interface KnowledgeBaseNode {
  key: string;
  kind: Exclude<KnowledgeBaseNodeKind, "space">;
  spaceId: string;
  spaceName: string;
  title: string;
  displayPath: string;
  nodeToken: string;
  documentId?: string;
  pathSegments: string[];
  wikiListVersion?: string;
  hasChildren: boolean;
  isExpandable: boolean;
  objType?: string;
  localOnlyNotOnRemote?: boolean;
  children?: KnowledgeBaseNode[];
}

export interface SyncCounters {
  total: number;
  processed: number;
  succeeded: number;
  skipped: number;
  failed: number;
}

export interface SyncRunError {
  documentId: string;
  title: string;
  category: string;
  message: string;
}

export interface SyncFailureSummary {
  category: string;
  message: string;
  count: number;
}

export interface SyncTask {
  id: string;
  name: string;
  selectedSpaces: string[];
  selectedSources?: SyncScope[];
  selectionSummary?: SyncSelectionSummary | null;
  selectedScope?: SyncScope | null;
  outputPath: string;
  status: SyncTaskStatus;
  progress: number;
  counters: SyncCounters;
  discoveredDocumentIds?: string[];
  lifecycleState: SyncLifecycleState;
  errors: SyncRunError[];
  failureSummary?: SyncFailureSummary | null;
  createdAt: string;
  updatedAt: string;
}

export interface UserInfo {
  name: string;
  avatar?: string;
  email?: string;
  userId?: string;
}

export type ConnectionValidationStatus =
  | "not-configured"
  | "not-signed-in"
  | "session-expired"
  | "reauthorization-required"
  | "connected-with-spaces"
  | "connected-no-spaces"
  | "permission-denied"
  | "request-failed"
  | "unexpected-response";

export interface ConnectionValidation {
  status: ConnectionValidationStatus;
  usable: boolean;
  message: string;
  diagnostics?: string;
  spacesLoaded: boolean;
}

export interface PublicAppSettings {
  appId: string;
  hasAppSecret: boolean;
  endpoint: string;
  syncRoot: string;
  mcpServerName: string;
  imageDirName: string;
  wikiSpaceIds?: string | null;
}

export interface SaveAppSettingsRequest {
  appId: string;
  appSecret: string;
  keepExistingSecret: boolean;
  endpoint: string;
  syncRoot: string;
  mcpServerName: string;
  imageDirName: string;
  wikiSpaceIds?: string | null;
}

export interface AppBootstrap {
  settings: PublicAppSettings | null;
  resolvedSyncRoot: string | null;
  user: UserInfo | null;
  spaces: KnowledgeBaseSpace[];
  connectionValidation: ConnectionValidation | null;
  dataDir: string;
  version: string;
}

export interface ConnectionCheckResult {
  user: UserInfo | null;
  spaces: KnowledgeBaseSpace[];
  validation: ConnectionValidation;
}

export interface DocumentSyncStatus {
  status: "synced" | "failed";
  lastSyncedAt: string;
  localFeishuVersion?: string;
  outputPath?: string;
  objType?: string;
}

export interface SyncedMarkdownPreview {
  markdown: string;
  outputPath: string;
  title: string;
  inlineImages?: Record<string, string>;
}

export interface DocumentFreshnessResult {
  status: "current" | "updated" | "new" | "error";
  localVersion: string;
  remoteVersion: string;
  localUpdateTime: string;
  remoteUpdateTime: string;
  error?: string | null;
}

export interface WindowBounds {
  x: number;
  y: number;
  width: number;
  height: number;
  maximized: boolean;
}

export interface AppPreferences {
  theme: ThemeMode;
  uiZoom: number;
  sidebarWidth: number;
  sidebarCollapsed: boolean;
  splitPreview: boolean;
  activeTopic: WorkbenchTopic;
  windowBounds?: WindowBounds | null;
}

export interface RuntimeInfo {
  runtime: string;
  version: string;
  dataDir: string;
}

export interface OAuthFlowStartResult {
  authorizeUrl: string;
  redirectUri: string;
  port: number;
  browserOpened: boolean;
}

export interface OAuthFlowStatus {
  state: "idle" | "waiting" | "completed" | "failed" | "cancelled";
  message?: string | null;
  result?: ConnectionCheckResult | null;
}

export interface LaunchOptions {
  openSettings?: SettingsTabId | null;
  initialTopic?: WorkbenchTopic | null;
  initialSpaceId?: string | null;
}

export const DEFAULT_PREFERENCES: AppPreferences = {
  theme: "light",
  uiZoom: 1.0,
  sidebarWidth: 268,
  sidebarCollapsed: false,
  splitPreview: true,
  activeTopic: "knowledge",
  windowBounds: null
};
