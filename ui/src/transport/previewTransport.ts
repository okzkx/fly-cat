import {
  DEFAULT_PREFERENCES,
  type AppBootstrap,
  type AppPreferences,
  type ConnectionCheckResult,
  type DocumentFreshnessResult,
  type DocumentSyncStatus,
  type KnowledgeBaseNode,
  type KnowledgeBaseSpace,
  type LaunchOptions,
  type OAuthFlowStartResult,
  type OAuthFlowStatus,
  type PublicAppSettings,
  type RuntimeInfo,
  type SaveAppSettingsRequest,
  type SyncScope,
  type SyncTask,
  type SyncedMarkdownPreview
} from "@/types/models";
import type { Transport } from "@/transport/types";

const PREFS_STORAGE_KEY = "fds-preview-preferences";

const SAMPLE_SPACES: KnowledgeBaseSpace[] = [
  { id: "kb-eng", name: "研发知识库", selected: true },
  { id: "kb-product", name: "产品知识库", selected: false },
  { id: "kb-ops", name: "运维知识库", selected: false }
];

const SAMPLE_TREE_BY_SPACE: Record<string, KnowledgeBaseNode[]> = {
  "kb-eng": [
    {
      key: "folder:kb-eng:eng-guides",
      kind: "folder",
      spaceId: "kb-eng",
      spaceName: "研发知识库",
      title: "研发规范",
      displayPath: "研发知识库 / 研发规范",
      nodeToken: "eng-guides",
      pathSegments: ["研发规范"],
      hasChildren: true,
      isExpandable: true,
      objType: "folder",
      children: [
        {
          key: "document:kb-eng:doc-eng-api",
          kind: "document",
          spaceId: "kb-eng",
          spaceName: "研发知识库",
          title: "研发 API 概览",
          displayPath: "研发知识库 / 研发规范 / 研发 API 概览",
          nodeToken: "wikcnEngApi001",
          documentId: "doc-eng-api",
          pathSegments: ["研发规范", "研发 API 概览"],
          wikiListVersion: "14",
          hasChildren: false,
          isExpandable: false,
          objType: "docx"
        },
        {
          key: "document:kb-eng:doc-eng-arch",
          kind: "document",
          spaceId: "kb-eng",
          spaceName: "研发知识库",
          title: "双宿纯 Rust 架构设计",
          displayPath: "研发知识库 / 研发规范 / 双宿纯 Rust 架构设计",
          nodeToken: "wikcnEngArch002",
          documentId: "doc-eng-arch",
          pathSegments: ["研发规范", "双宿纯 Rust 架构设计"],
          wikiListVersion: "9",
          hasChildren: false,
          isExpandable: false,
          objType: "docx"
        },
        {
          key: "document:kb-eng:doc-eng-orphan",
          kind: "document",
          spaceId: "kb-eng",
          spaceName: "研发知识库",
          title: "旧版接口迁移记录（仅本地）",
          displayPath: "研发知识库 / 研发规范 / 旧版接口迁移记录",
          nodeToken: "wikcnOrphan003",
          documentId: "doc-eng-orphan",
          pathSegments: ["研发规范", "旧版接口迁移记录"],
          wikiListVersion: "",
          hasChildren: false,
          isExpandable: false,
          objType: "docx",
          localOnlyNotOnRemote: true
        }
      ]
    }
  ],
  "kb-product": [
    {
      key: "folder:kb-product:product-lib",
      kind: "folder",
      spaceId: "kb-product",
      spaceName: "产品知识库",
      title: "方案库",
      displayPath: "产品知识库 / 方案库",
      nodeToken: "product-lib",
      pathSegments: ["方案库"],
      hasChildren: true,
      isExpandable: true,
      objType: "folder",
      children: [
        {
          key: "document:kb-product:doc-prod-roadmap",
          kind: "document",
          spaceId: "kb-product",
          spaceName: "产品知识库",
          title: "产品方案总览",
          displayPath: "产品知识库 / 方案库 / 产品方案总览",
          nodeToken: "wikcnProdRoad001",
          documentId: "doc-prod-roadmap",
          pathSegments: ["方案库", "产品方案总览"],
          wikiListVersion: "6",
          hasChildren: true,
          isExpandable: true,
          objType: "docx",
          children: [
            {
              key: "bitable:kb-product:wikcnDemandPool01",
              kind: "bitable",
              spaceId: "kb-product",
              spaceName: "产品知识库",
              title: "需求池排期表",
              displayPath: "产品知识库 / 方案库 / 产品方案总览 / 需求池排期表",
              nodeToken: "wikcnDemandPool01",
              documentId: "bitable-demand-pool",
              pathSegments: ["方案库", "产品方案总览", "需求池排期表"],
              wikiListVersion: "3",
              hasChildren: false,
              isExpandable: false,
              objType: "bitable"
            }
          ]
        }
      ]
    }
  ],
  "kb-ops": [
    {
      key: "bitable:kb-ops:wikcnOpsRoster01",
      kind: "bitable",
      spaceId: "kb-ops",
      spaceName: "运维知识库",
      title: "值班排班总表",
      displayPath: "运维知识库 / 值班排班总表",
      nodeToken: "wikcnOpsRoster01",
      documentId: "sheet-ops-roster",
      pathSegments: ["值班排班总表"],
      wikiListVersion: "11",
      hasChildren: false,
      isExpandable: false,
      objType: "sheet"
    }
  ]
};

const SAMPLE_INLINE_SVG =
  "data:image/svg+xml;base64," +
  btoa(
    unescape(
      encodeURIComponent(
        `<svg xmlns="http://www.w3.org/2000/svg" width="460" height="120" viewBox="0 0 460 120">
          <rect width="460" height="120" rx="10" fill="#f8f4d8" stroke="#ddd6b8"/>
          <rect x="18" y="34" width="116" height="52" rx="8" fill="#fcfcf3" stroke="#1b568e" stroke-width="1.5"/>
          <text x="76" y="65" text-anchor="middle" font-family="sans-serif" font-size="13" fill="#2c2a24">Tauri 桌面壳</text>
          <rect x="172" y="34" width="116" height="52" rx="8" fill="#fcfcf3" stroke="#16794f" stroke-width="1.5"/>
          <text x="230" y="65" text-anchor="middle" font-family="sans-serif" font-size="13" fill="#2c2a24">纯 Rust 核心</text>
          <rect x="326" y="34" width="116" height="52" rx="8" fill="#fcfcf3" stroke="#a6520a" stroke-width="1.5"/>
          <text x="384" y="65" text-anchor="middle" font-family="sans-serif" font-size="13" fill="#2c2a24">AGY MCP App</text>
          <path d="M134 60 H172 M288 60 H326" stroke="#1b568e" stroke-width="1.5"/>
        </svg>`
      )
    )
  );

function stripChildren(nodes: KnowledgeBaseNode[]): KnowledgeBaseNode[] {
  return nodes.map(({ children: _c, ...rest }) => ({ ...rest }));
}

function findNode(nodes: KnowledgeBaseNode[], token: string): KnowledgeBaseNode | null {
  for (const n of nodes) {
    if (n.nodeToken === token) return n;
    if (n.children?.length) {
      const f = findNode(n.children, token);
      if (f) return f;
    }
  }
  return null;
}

/**
 * 浏览器本地预览传输层（专供 `npm run dev` + Harness 内置浏览器 UI 走查，严禁用于生产 Tauri/MCP）。
 */
export class PreviewTransport implements Transport {
  private settings: PublicAppSettings = {
    appId: "cli_preview_flycat",
    hasAppSecret: true,
    endpoint: "https://open.feishu.cn/open-apis",
    syncRoot: "C:/Users/demo/Documents/synced-docs",
    mcpServerName: "user-feishu-mcp",
    imageDirName: "_assets",
    wikiSpaceIds: null
  };

  private statuses: Record<string, DocumentSyncStatus> = {
    "doc-eng-api": {
      status: "synced",
      lastSyncedAt: "2026-12-25T10:15:00Z",
      localFeishuVersion: "12",
      outputPath: "C:/Users/demo/Documents/synced-docs/研发知识库/研发规范/研发 API 概览.md",
      objType: "docx"
    },
    "doc-eng-arch": {
      status: "synced",
      lastSyncedAt: "2026-12-25T09:40:00Z",
      localFeishuVersion: "9",
      outputPath: "C:/Users/demo/Documents/synced-docs/研发知识库/研发规范/双宿纯 Rust 架构设计.md",
      objType: "docx"
    },
    "doc-eng-orphan": {
      status: "synced",
      lastSyncedAt: "2026-12-10T08:00:00Z",
      localFeishuVersion: "4",
      outputPath: "C:/Users/demo/Documents/synced-docs/研发知识库/研发规范/旧版接口迁移记录.md",
      objType: "docx"
    },
    "bitable-demand-pool": {
      status: "synced",
      lastSyncedAt: "2026-12-24T16:20:00Z",
      localFeishuVersion: "3",
      outputPath: "C:/Users/demo/Documents/synced-docs/产品知识库/方案库/产品方案总览/需求池排期表.xlsx",
      objType: "bitable"
    }
  };

  private freshness: Record<string, DocumentFreshnessResult> = {
    "doc-eng-api": {
      status: "updated",
      localVersion: "12",
      remoteVersion: "14",
      localUpdateTime: "2026-12-24T10:00:00Z",
      remoteUpdateTime: "2026-12-25T13:30:00Z",
      error: null
    },
    "doc-eng-arch": {
      status: "current",
      localVersion: "9",
      remoteVersion: "9",
      localUpdateTime: "2026-12-25T09:40:00Z",
      remoteUpdateTime: "2026-12-25T09:40:00Z",
      error: null
    }
  };

  private tasks: SyncTask[] = [
    {
      id: "task-preview-1",
      name: "同步任务 - 2026-12-25 10:15:00",
      selectedSpaces: ["kb-eng"],
      outputPath: "C:/Users/demo/Documents/synced-docs",
      status: "completed",
      progress: 100,
      counters: { total: 4, processed: 4, succeeded: 3, skipped: 1, failed: 0 },
      lifecycleState: "completed",
      errors: [],
      failureSummary: null,
      createdAt: "2026-12-25T10:15:00Z",
      updatedAt: "2026-12-25T10:15:18Z"
    }
  ];

  private taskListeners = new Set<(eventName: string, task: SyncTask) => void>();
  private oauthListeners = new Set<(status: OAuthFlowStatus) => void>();
  private signedIn = true;

  async getRuntimeInfo(): Promise<RuntimeInfo> {
    return {
      runtime: "preview",
      version: "0.2.0",
      dataDir: "C:/Users/demo/AppData/Local/feishu-docs-sync"
    };
  }

  async getLaunchOptions(): Promise<LaunchOptions> {
    const params = new URLSearchParams(window.location.search);
    const openSettings = params.get("openSettings") as LaunchOptions["openSettings"];
    const initialTopic = params.get("topic") as LaunchOptions["initialTopic"];
    return {
      openSettings: openSettings ?? null,
      initialTopic: initialTopic ?? null
    };
  }

  async getPreferences(): Promise<AppPreferences> {
    try {
      const raw = window.localStorage.getItem(PREFS_STORAGE_KEY);
      if (raw) {
        return { ...DEFAULT_PREFERENCES, ...JSON.parse(raw) };
      }
    } catch {
      // ignore storage failure
    }
    return { ...DEFAULT_PREFERENCES };
  }

  async savePreferences(preferences: AppPreferences): Promise<AppPreferences> {
    try {
      window.localStorage.setItem(PREFS_STORAGE_KEY, JSON.stringify(preferences));
    } catch {
      // ignore
    }
    return preferences;
  }

  async getAppBootstrap(): Promise<AppBootstrap> {
    return {
      settings: this.settings,
      resolvedSyncRoot: this.settings.syncRoot,
      user: this.signedIn ? { name: "飞猫测试账号", email: "demo@flycat.local" } : null,
      spaces: this.signedIn ? SAMPLE_SPACES : [],
      connectionValidation: this.signedIn
        ? {
            status: "connected-with-spaces",
            usable: true,
            message: "登录校验成功，已发现 3 个当前账号可访问的知识空间。",
            spacesLoaded: true
          }
        : {
            status: "not-signed-in",
            usable: false,
            message: "当前尚未登录飞书账号，请在设置中心完成授权。",
            spacesLoaded: false
          },
      dataDir: "C:/Users/demo/AppData/Local/feishu-docs-sync",
      version: "0.2.0"
    };
  }

  async saveAppSettings(req: SaveAppSettingsRequest): Promise<PublicAppSettings> {
    this.settings = {
      appId: req.appId,
      hasAppSecret: req.keepExistingSecret ? this.settings.hasAppSecret : Boolean(req.appSecret),
      endpoint: req.endpoint,
      syncRoot: req.syncRoot,
      mcpServerName: req.mcpServerName,
      imageDirName: req.imageDirName,
      wikiSpaceIds: req.wikiSpaceIds ?? null
    };
    return this.settings;
  }

  async startInteractiveOAuth(): Promise<OAuthFlowStartResult> {
    this.signedIn = true;
    const status: OAuthFlowStatus = {
      state: "completed",
      message: "预览模式已模拟完成飞书授权",
      result: await this.validateFeishuConnection()
    };
    for (const cb of this.oauthListeners) cb(status);
    return {
      authorizeUrl: "https://passport.feishu.cn/suite/passport/oauth/authorize?preview=1",
      redirectUri: "http://localhost:3000/callback",
      port: 3000,
      browserOpened: true
    };
  }

  async getOAuthStatus(): Promise<OAuthFlowStatus> {
    return { state: "idle", message: null, result: null };
  }

  async cancelInteractiveOAuth(): Promise<void> {}

  async validateFeishuConnection(): Promise<ConnectionCheckResult> {
    const boot = await this.getAppBootstrap();
    return {
      user: boot.user,
      spaces: boot.spaces,
      validation: boot.connectionValidation!
    };
  }

  async logoutUser(): Promise<void> {
    this.signedIn = false;
  }

  async listSpaceSourceTree(spaceId: string, parentNodeToken?: string): Promise<KnowledgeBaseNode[]> {
    const roots = SAMPLE_TREE_BY_SPACE[spaceId] ?? [];
    if (!parentNodeToken) {
      return stripChildren(roots);
    }
    const found = findNode(roots, parentNodeToken);
    return found?.children ? stripChildren(found.children) : [];
  }

  async getSyncedDocumentIds(): Promise<string[]> {
    return Object.entries(this.statuses)
      .filter(([, s]) => s.status === "synced")
      .map(([id]) => id);
  }

  async getDocumentSyncStatuses(): Promise<Record<string, DocumentSyncStatus>> {
    return { ...this.statuses };
  }

  async readSyncedMarkdownPreview(_syncRoot: string, documentId: string): Promise<SyncedMarkdownPreview> {
    const st = this.statuses[documentId];
    if (!st) {
      throw new Error("本地 Markdown 文件不存在，请先完成同步");
    }
    if (st.outputPath?.endsWith(".xlsx")) {
      throw new Error("该条目为已导出的 Excel 表格（.xlsx），请右键或点击按钮用默认应用打开查看。");
    }
    const markdown = [
      `# ${documentId === "doc-eng-api" ? "研发 API 概览" : "双宿纯 Rust 架构设计"}`,
      "",
      "这是一份已经同步到本地的飞书知识库文档预览，展示暖纸浮卡排版、代码段、表格与双宿内联图片渲染效果。",
      "",
      "![双宿架构示意](../../_assets/arch-preview.svg)",
      "",
      "## 核心约定",
      "",
      "- **零耦合纯 Rust 内核**：桌面薄壳与 MCP 服务端 100% 共享同一套逻辑与数据目录。",
      "- **脱钩三态复选框**：勾选仅服务于批量操作，同步状态与版本新鲜度独立呈现。",
      "- 外部文档参考：[飞书开放平台](https://open.feishu.cn/document)",
      "",
      "| 宿主形态 | 通信协议 | 主题与缩放 |",
      "| --- | --- | --- |",
      "| Tauri v2 桌面端 | IPC + 原生事件 | 三主题 + 80%–150% 原生缩放 |",
      "| Antigravity MCP App | SEP-1865 stdio | 自动跟随宿主色板与字体 |",
      "",
      "```rust",
      "pub fn resolve_app_data_dir(override_dir: Option<&Path>) -> Result<PathBuf, String> {",
      "    // 默认共享 %LOCALAPPDATA%\\feishu-docs-sync\\",
      "    Ok(default_local_dir().join(\"feishu-docs-sync\"))",
      "}",
      "```"
    ].join("\n");

    return {
      markdown,
      outputPath: st.outputPath ?? "",
      title: documentId === "doc-eng-api" ? "研发 API 概览" : "双宿纯 Rust 架构设计",
      inlineImages: {
        "../../_assets/arch-preview.svg": SAMPLE_INLINE_SVG
      }
    };
  }

  async listSyncTasks(): Promise<SyncTask[]> {
    return [...this.tasks];
  }

  async createSyncTask(selectedSources: SyncScope[], outputPath: string): Promise<SyncTask> {
    const now = new Date().toISOString();
    const task: SyncTask = {
      id: `task-preview-${Date.now()}`,
      name: `同步任务 - ${now.slice(0, 19).replace("T", " ")}`,
      selectedSpaces: Array.from(new Set(selectedSources.map((s) => s.spaceId))),
      selectedSources,
      selectionSummary: {
        kind: selectedSources.length === 1 ? selectedSources[0].kind : "multi-source",
        spaceId: selectedSources[0]?.spaceId ?? "kb-eng",
        spaceName: selectedSources[0]?.spaceName ?? "全部知识库",
        title: selectedSources[0]?.title ?? "批量同步",
        displayPath: selectedSources.map((s) => s.displayPath).join("；"),
        documentCount: selectedSources.length,
        previewPaths: selectedSources.slice(0, 3).map((s) => s.displayPath),
        rootCount: selectedSources.length
      },
      outputPath,
      status: "pending",
      progress: 0,
      counters: { total: selectedSources.length, processed: 0, succeeded: 0, skipped: 0, failed: 0 },
      lifecycleState: "idle",
      errors: [],
      failureSummary: null,
      createdAt: now,
      updatedAt: now
    };
    this.tasks = [task, ...this.tasks];
    return task;
  }

  async startSyncTask(taskId: string): Promise<void> {
    const task = this.tasks.find((t) => t.id === taskId);
    if (!task) return;
    task.status = "completed";
    task.lifecycleState = "completed";
    task.progress = 100;
    task.counters.processed = Math.max(1, task.counters.total);
    task.counters.succeeded = task.counters.processed;
    task.updatedAt = new Date().toISOString();
    for (const cb of this.taskListeners) {
      cb("sync-task-completed", { ...task });
    }
  }

  async retrySyncTask(taskId: string): Promise<void> {
    await this.startSyncTask(taskId);
  }

  async resumeSyncTasks(): Promise<SyncTask[]> {
    const pending = this.tasks.filter((t) => t.status === "pending");
    for (const t of pending) {
      await this.startSyncTask(t.id);
    }
    return pending;
  }

  async deleteSyncTask(taskId: string): Promise<void> {
    this.tasks = this.tasks.filter((t) => t.id !== taskId);
  }

  async clearAllSyncTasks(): Promise<void> {
    this.tasks = [];
  }

  async removeSyncedDocuments(_syncRoot: string, documentIds: string[]): Promise<number> {
    let count = 0;
    for (const id of documentIds) {
      if (this.statuses[id]) {
        delete this.statuses[id];
        count += 1;
      }
    }
    return count;
  }

  async prepareForceRepulledDocuments(_syncRoot: string, documentIds: string[]): Promise<number> {
    return this.removeSyncedDocuments("", documentIds);
  }

  async checkDocumentFreshness(
    documentIds: string[]
  ): Promise<Record<string, DocumentFreshnessResult>> {
    const out: Record<string, DocumentFreshnessResult> = {};
    for (const id of documentIds) {
      out[id] = this.freshness[id] ?? {
        status: "current",
        localVersion: this.statuses[id]?.localFeishuVersion ?? "1",
        remoteVersion: this.statuses[id]?.localFeishuVersion ?? "1",
        localUpdateTime: "2026-12-25T10:00:00Z",
        remoteUpdateTime: "2026-12-25T10:00:00Z",
        error: null
      };
    }
    return out;
  }

  async loadFreshnessMetadata(): Promise<Record<string, DocumentFreshnessResult>> {
    return { ...this.freshness };
  }

  async saveFreshnessMetadata(
    _syncRoot: string,
    metadata: Record<string, DocumentFreshnessResult>
  ): Promise<void> {
    this.freshness = { ...this.freshness, ...metadata };
  }

  async alignDocumentSyncVersions(
    _syncRoot: string,
    metadata: Record<string, DocumentFreshnessResult>
  ): Promise<Record<string, DocumentFreshnessResult>> {
    const out: Record<string, DocumentFreshnessResult> = {};
    for (const [id, item] of Object.entries(metadata)) {
      out[id] = {
        ...item,
        status: "current",
        localVersion: item.remoteVersion,
        localUpdateTime: item.remoteUpdateTime
      };
      if (this.statuses[id]) {
        this.statuses[id] = {
          ...this.statuses[id],
          localFeishuVersion: item.remoteVersion
        };
      }
    }
    this.freshness = { ...this.freshness, ...out };
    return out;
  }

  async clearFreshnessMetadata(_syncRoot: string, documentIds: string[]): Promise<void> {
    for (const id of documentIds) delete this.freshness[id];
  }

  async openWorkspaceFolder(): Promise<void> {}
  async openInExplorer(): Promise<void> {}
  async revealInExplorer(): Promise<void> {}
  async openInTerminal(): Promise<void> {}
  async openExternalUrl(url: string): Promise<void> {
    window.open(url, "_blank", "noopener,noreferrer");
  }

  subscribeTaskEvents(cb: (eventName: string, task: SyncTask) => void): () => void {
    this.taskListeners.add(cb);
    return () => this.taskListeners.delete(cb);
  }

  subscribeOAuthEvents(cb: (status: OAuthFlowStatus) => void): () => void {
    this.oauthListeners.add(cb);
    return () => this.oauthListeners.delete(cb);
  }
}
