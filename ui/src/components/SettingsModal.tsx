import React, { useEffect, useState } from "react";
import type { HostBridge } from "@/host/types";
import type {
  AppBootstrap,
  AppPreferences,
  OAuthFlowStatus,
  SaveAppSettingsRequest,
  SettingsTabId,
  ThemeMode
} from "@/types/models";
import { IconCopy, IconExternal, IconFolder, IconRefresh, IconWinClose } from "@/components/Icons";
import { copyTextToClipboard } from "@/utils/clipboard";
import { getConnectionAlert } from "@/utils/connectionValidation";

const ZOOM_PRESETS = [80, 90, 100, 110, 120, 125, 130, 140, 150];

const THEME_CARDS: Array<{
  mode: ThemeMode;
  label: string;
  desc: string;
  top: string;
  canvas: string;
  rail: string;
  card: string;
  accent: string;
}> = [
  {
    mode: "light",
    label: "暖纸浅色",
    desc: "默认推荐 · 低反光暖纸与象牙浮卡",
    top: "#f2eccd",
    canvas: "#f8f4d8",
    rail: "#f3edd0",
    card: "#fcfcf3",
    accent: "#1b568e"
  },
  {
    mode: "dark",
    label: "深色模式",
    desc: "低眩光深炭画布配柔和冷蓝主色",
    top: "#16191f",
    canvas: "#121418",
    rail: "#181b21",
    card: "#1d2129",
    accent: "#6ea0ff"
  },
  {
    mode: "warm_beige",
    label: "米黄羊皮纸",
    desc: "更轻盈明亮的羊皮纸阅读色调",
    top: "#f2ead6",
    canvas: "#fbf8ee",
    rail: "#f5efe0",
    card: "#fdf9ed",
    accent: "#1e6a9e"
  }
];

interface SettingsModalProps {
  open: boolean;
  initialTab: SettingsTabId;
  hostBridge: HostBridge;
  bootstrap: AppBootstrap | null;
  preferences: AppPreferences;
  oauthStatus: OAuthFlowStatus;
  onClose: () => void;
  onUpdatePreferences: (patch: Partial<AppPreferences>) => void;
  onSaveAppSettings: (req: SaveAppSettingsRequest) => Promise<void>;
  onStartOAuth: () => Promise<void>;
  onCancelOAuth: () => Promise<void>;
  onValidateConnection: () => Promise<void>;
  onLogout: () => Promise<void>;
  onOpenInExplorer: (path: string) => void;
  onOpenShortcuts: () => void;
  onNotify: (msg: string, level?: "info" | "ok" | "warn" | "error") => void;
}

export const SettingsModal: React.FC<SettingsModalProps> = ({
  open,
  initialTab,
  hostBridge,
  bootstrap,
  preferences,
  oauthStatus,
  onClose,
  onUpdatePreferences,
  onSaveAppSettings,
  onStartOAuth,
  onCancelOAuth,
  onValidateConnection,
  onLogout,
  onOpenInExplorer,
  onOpenShortcuts,
  onNotify
}) => {
  const [activeTab, setActiveTab] = useState<SettingsTabId>(initialTab);
  const [appId, setAppId] = useState("");
  const [appSecret, setAppSecret] = useState("");
  const [endpoint, setEndpoint] = useState("https://open.feishu.cn/open-apis");
  const [syncRoot, setSyncRoot] = useState("./synced-docs");
  const [imageDirName, setImageDirName] = useState("_assets");
  const [wikiSpaceIds, setWikiSpaceIds] = useState("");
  const [saving, setSaving] = useState(false);
  const [showOAuthHelp, setShowOAuthHelp] = useState(false);

  useEffect(() => {
    if (open) {
      setActiveTab(initialTab);
    }
  }, [open, initialTab]);

  useEffect(() => {
    const s = bootstrap?.settings;
    if (!s) return;
    setAppId(s.appId || "");
    setAppSecret("");
    setEndpoint(s.endpoint || "https://open.feishu.cn/open-apis");
    setSyncRoot(s.syncRoot || "./synced-docs");
    setImageDirName(s.imageDirName || "_assets");
    setWikiSpaceIds(s.wikiSpaceIds ?? "");
  }, [bootstrap?.settings, open]);

  useEffect(() => {
    if (!open) return;
    const onKey = (ev: KeyboardEvent) => {
      if (ev.key === "Escape") {
        ev.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  if (!open) return null;

  const hasSavedSecret = Boolean(bootstrap?.settings?.hasAppSecret);
  const zoomPercent = Math.round(preferences.uiZoom * 100);
  const alert = getConnectionAlert(bootstrap?.connectionValidation ?? null);

  const handleSaveSettings = async (e?: React.FormEvent) => {
    e?.preventDefault();
    if (!appId.trim()) {
      onNotify("请先填写飞书 App ID", "warn");
      return;
    }
    if (!appSecret.trim() && !hasSavedSecret) {
      onNotify("请填写飞书 App Secret", "warn");
      return;
    }
    setSaving(true);
    try {
      await onSaveAppSettings({
        appId: appId.trim(),
        appSecret: appSecret.trim(),
        keepExistingSecret: !appSecret.trim() && hasSavedSecret,
        endpoint: endpoint.trim() || "https://open.feishu.cn/open-apis",
        syncRoot: syncRoot.trim() || "./synced-docs",
        mcpServerName: bootstrap?.settings?.mcpServerName || "user-feishu-mcp",
        imageDirName: imageDirName.trim() || "_assets",
        wikiSpaceIds: wikiSpaceIds.trim() || null
      });
      setAppSecret("");
      onNotify("应用配置已保存", "ok");
    } catch (err) {
      onNotify(`保存配置失败：${err instanceof Error ? err.message : String(err)}`, "error");
    } finally {
      setSaving(false);
    }
  };

  const handlePickDirectory = async () => {
    const picked = await hostBridge.pickDirectory(
      "选择飞书文档本地同步目录",
      bootstrap?.resolvedSyncRoot ?? undefined
    );
    if (picked) {
      setSyncRoot(picked);
    }
  };

  const setZoomPercent = (pct: number) => {
    const clamped = Math.min(150, Math.max(80, Math.round(pct))) / 100;
    onUpdatePreferences({ uiZoom: Number(clamped.toFixed(2)) });
  };

  return (
    <div
      className="fds-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="设置中心"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="fds-settings-dialog">
        <div className="fds-dialog-head">
          <div className="fds-dialog-title">设置中心</div>
          <button
            type="button"
            className="fds-icon-btn"
            aria-label="关闭设置中心"
            title="关闭 (Esc)"
            onClick={onClose}
          >
            <IconWinClose />
          </button>
        </div>

        <div className="fds-settings-body">
          <aside className="fds-settings-nav" aria-label="设置分类">
            <div>
              <div className="fds-settings-group-label">通用偏好</div>
              <button
                type="button"
                className={`fds-settings-nav-btn${activeTab === "appearance" ? " is-active" : ""}`}
                onClick={() => setActiveTab("appearance")}
              >
                外观与显示
              </button>
              <button
                type="button"
                className={`fds-settings-nav-btn${activeTab === "workspace" ? " is-active" : ""}`}
                onClick={() => setActiveTab("workspace")}
              >
                同步目录与工作台
              </button>
            </div>

            <div>
              <div className="fds-settings-group-label">飞书与平台</div>
              <button
                type="button"
                className={`fds-settings-nav-btn${activeTab === "feishu" ? " is-active" : ""}`}
                onClick={() => setActiveTab("feishu")}
              >
                飞书配置与授权
              </button>
              <button
                type="button"
                className={`fds-settings-nav-btn${activeTab === "platform" ? " is-active" : ""}`}
                onClick={() => setActiveTab("platform")}
              >
                宿主与插件信息
              </button>
            </div>
          </aside>

          <section className="fds-settings-content">
            {activeTab === "appearance" && (
              <>
                <div className="fds-section-card">
                  <h3 className="fds-section-title">主题配色</h3>
                  <p className="fds-section-desc">
                    与 projects-mgr 同源的三套暖纸浮卡色板，首次启动默认「暖纸浅色」。
                  </p>
                  {hostBridge.canToggleTheme ? (
                    <div className="fds-theme-grid" role="radiogroup" aria-label="主题配色">
                      {THEME_CARDS.map((card) => {
                        const active = preferences.theme === card.mode;
                        return (
                          <button
                            key={card.mode}
                            type="button"
                            role="radio"
                            aria-checked={active}
                            className={`fds-theme-card${active ? " is-active" : ""}`}
                            onClick={() => onUpdatePreferences({ theme: card.mode })}
                          >
                            <div
                              className="fds-theme-preview"
                              style={{ background: card.canvas }}
                            >
                              <div
                                className="fds-theme-preview-top"
                                style={{ background: card.top }}
                              >
                                <span
                                  style={{
                                    width: 6,
                                    height: 6,
                                    borderRadius: "50%",
                                    background: card.accent
                                  }}
                                />
                                <span
                                  style={{
                                    width: 24,
                                    height: 4,
                                    borderRadius: 2,
                                    background: card.accent,
                                    opacity: 0.35
                                  }}
                                />
                              </div>
                              <div className="fds-theme-preview-body">
                                <div
                                  style={{
                                    width: "30%",
                                    borderRadius: 3,
                                    background: card.rail
                                  }}
                                />
                                <div
                                  style={{
                                    flex: 1,
                                    borderRadius: 4,
                                    background: card.card,
                                    border: "1px solid rgba(0,0,0,0.08)"
                                  }}
                                />
                              </div>
                            </div>
                            <div style={{ fontWeight: 600, fontSize: 12.5 }}>{card.label}</div>
                            <div style={{ fontSize: 11, lineHeight: 1.45, color: "var(--fg-muted)" }}>
                              {card.desc}
                            </div>
                          </button>
                        );
                      })}
                    </div>
                  ) : (
                    <div className="fds-notice is-dashed">
                      当前运行在嵌入式插件宿主（{hostBridge.hostKind}）中，主题配色由宿主自动注入并实时同步，已自动隐藏本地切换以避免色板冲突。
                    </div>
                  )}
                </div>

                <div className="fds-section-card">
                  <h3 className="fds-section-title">原生界面缩放（80% – 150%）</h3>
                  <p className="fds-section-desc">
                    使用桌面 WebView 原生光栅缩放，放大后文字与线条依然锐利；支持快捷键{" "}
                    <span className="mono">Ctrl+=</span> / <span className="mono">Ctrl+-</span> /{" "}
                    <span className="mono">Ctrl+0</span> 与 <span className="mono">Ctrl+滚轮</span>。
                  </p>
                  {hostBridge.canZoomUi ? (
                    <>
                      <div className="fds-input-row" style={{ justifyContent: "space-between" }}>
                        <span className="mono" style={{ fontSize: 20, fontWeight: 650 }}>
                          {zoomPercent}%
                        </span>
                        <div className="fds-input-row">
                          <button
                            type="button"
                            className="fds-btn"
                            disabled={zoomPercent <= 80}
                            onClick={() => setZoomPercent(zoomPercent - 10)}
                          >
                            − 缩小
                          </button>
                          <button
                            type="button"
                            className="fds-btn"
                            disabled={zoomPercent === 100}
                            onClick={() => setZoomPercent(100)}
                          >
                            重置 100%
                          </button>
                          <button
                            type="button"
                            className="fds-btn"
                            disabled={zoomPercent >= 150}
                            onClick={() => setZoomPercent(zoomPercent + 10)}
                          >
                            + 放大
                          </button>
                        </div>
                      </div>
                      <input
                        type="range"
                        aria-label="界面缩放滑块"
                        min={80}
                        max={150}
                        step={5}
                        value={zoomPercent}
                        onChange={(e) => setZoomPercent(Number(e.target.value))}
                        style={{ width: "100%", accentColor: "var(--accent)" }}
                      />
                      <div className="fds-zoom-grid">
                        {ZOOM_PRESETS.map((pct) => (
                          <button
                            key={pct}
                            type="button"
                            className={`fds-zoom-preset${zoomPercent === pct ? " is-active" : ""}`}
                            onClick={() => setZoomPercent(pct)}
                          >
                            {pct}%
                          </button>
                        ))}
                      </div>
                    </>
                  ) : (
                    <div className="fds-notice is-dashed">
                      当前宿主（{hostBridge.hostKind}）由宿主统一控制视图缩放，仅独立桌面端支持原生 WebView 缩放调节。
                    </div>
                  )}
                </div>
              </>
            )}

            {activeTab === "feishu" && (
              <>
                <div className="fds-section-card">
                  <h3 className="fds-section-title">飞书账号授权状态</h3>
                  {alert && (
                    <div
                      className={`fds-notice ${
                        alert.type === "success"
                          ? "is-ok"
                          : alert.type === "error"
                            ? "is-danger"
                            : alert.type === "warning"
                              ? "is-warn"
                              : ""
                      }`}
                    >
                      <div style={{ fontWeight: 600, marginBottom: 3 }}>{alert.title}</div>
                      <div>{alert.description}</div>
                    </div>
                  )}

                  {oauthStatus.state === "waiting" && (
                    <div className="fds-notice is-warn">
                      <div>{oauthStatus.message || "正在等待浏览器完成飞书授权回调…"}</div>
                      <div style={{ marginTop: 8 }}>
                        <button
                          type="button"
                          className="fds-btn"
                          onClick={() => void onCancelOAuth()}
                        >
                          取消等待
                        </button>
                      </div>
                    </div>
                  )}

                  <div className="fds-input-row" style={{ flexWrap: "wrap" }}>
                    <button
                      type="button"
                      className="fds-btn fds-btn-primary"
                      disabled={oauthStatus.state === "waiting"}
                      onClick={() => void onStartOAuth()}
                    >
                      <IconExternal size={13} />
                      <span>
                        {bootstrap?.user ? "重新授权飞书账号" : "使用飞书账号登录授权"}
                      </span>
                    </button>

                    <button
                      type="button"
                      className="fds-btn"
                      onClick={() => void onValidateConnection()}
                    >
                      <IconRefresh size={13} />
                      <span>校验连接与空间</span>
                    </button>

                    {bootstrap?.user && (
                      <button
                        type="button"
                        className="fds-btn fds-btn-danger"
                        onClick={() => void onLogout()}
                      >
                        退出登录（{bootstrap.user.name}）
                      </button>
                    )}
                  </div>
                </div>

                <form className="fds-section-card" onSubmit={(e) => void handleSaveSettings(e)}>
                  <h3 className="fds-section-title">飞书开放平台应用凭据</h3>
                  <p className="fds-section-desc">
                    凭据仅落盘于本机共享原生目录，任何 MCP 工具与引导接口均绝不回传明文 App Secret。
                  </p>

                  <div className="fds-field">
                    <label className="fds-label" htmlFor="fds-app-id">
                      App ID
                    </label>
                    <input
                      id="fds-app-id"
                      className="fds-input mono"
                      value={appId}
                      onChange={(e) => setAppId(e.target.value)}
                      placeholder="cli_xxxxxxxxxxxxxxxx"
                    />
                  </div>

                  <div className="fds-field">
                    <label className="fds-label" htmlFor="fds-app-secret">
                      App Secret
                    </label>
                    <input
                      id="fds-app-secret"
                      type="password"
                      className="fds-input mono"
                      value={appSecret}
                      onChange={(e) => setAppSecret(e.target.value)}
                      placeholder={
                        hasSavedSecret
                          ? "已安全保存密钥（留空则沿用原密钥，填写新值将覆盖）"
                          : "请输入飞书应用 App Secret"
                      }
                    />
                  </div>

                  <div className="fds-field">
                    <label className="fds-label" htmlFor="fds-endpoint">
                      OpenAPI Endpoint
                    </label>
                    <input
                      id="fds-endpoint"
                      className="fds-input mono"
                      value={endpoint}
                      onChange={(e) => setEndpoint(e.target.value)}
                    />
                  </div>

                  <div className="fds-field">
                    <label className="fds-label" htmlFor="fds-space-ids">
                      限定 Wiki Space IDs（可选，英文逗号分隔）
                    </label>
                    <input
                      id="fds-space-ids"
                      className="fds-input mono"
                      value={wikiSpaceIds}
                      onChange={(e) => setWikiSpaceIds(e.target.value)}
                      placeholder="留空则自动发现当前账号可访问的全部知识空间"
                    />
                  </div>

                  <div className="fds-input-row" style={{ justifyContent: "space-between" }}>
                    <button
                      type="button"
                      className="fds-btn"
                      onClick={() => setShowOAuthHelp((v) => !v)}
                    >
                      {showOAuthHelp ? "收起回调地址说明" : "查看 OAuth 回调地址配置"}
                    </button>
                    <button
                      type="submit"
                      className="fds-btn fds-btn-primary"
                      disabled={saving}
                    >
                      {saving ? "保存中…" : "保存飞书配置"}
                    </button>
                  </div>

                  {showOAuthHelp && (
                    <div className="fds-notice mono" style={{ fontSize: 11.5 }}>
                      请在飞书开放平台 → 安全设置 → 重定向 URL 中预先配置以下本地回调地址：
                      <br />
                      http://localhost:3000/callback ～ http://localhost:3010/callback
                    </div>
                  )}
                </form>
              </>
            )}

            {activeTab === "workspace" && (
              <>
                <form className="fds-section-card" onSubmit={(e) => void handleSaveSettings(e)}>
                  <h3 className="fds-section-title">本地同步输出目录</h3>
                  <p className="fds-section-desc">
                    支持相对路径（默认相对系统「文档」目录）或绝对路径；同步目录仅写入 Markdown/Excel、图片目录与同步清册，绝不污染其他私有偏好文件。
                  </p>

                  <div className="fds-field">
                    <label className="fds-label" htmlFor="fds-sync-root">
                      同步根目录
                    </label>
                    <div className="fds-input-row">
                      <input
                        id="fds-sync-root"
                        className="fds-input mono"
                        value={syncRoot}
                        onChange={(e) => setSyncRoot(e.target.value)}
                      />
                      {hostBridge.canPickDirectory && (
                        <button
                          type="button"
                          className="fds-btn"
                          onClick={() => void handlePickDirectory()}
                        >
                          <IconFolder size={13} />
                          <span>选择目录</span>
                        </button>
                      )}
                    </div>
                  </div>

                  {bootstrap?.resolvedSyncRoot && (
                    <div className="fds-notice mono" style={{ fontSize: 11.5 }}>
                      当前生效路径：{bootstrap.resolvedSyncRoot}
                    </div>
                  )}

                  <div className="fds-field">
                    <label className="fds-label" htmlFor="fds-img-dir">
                      本地图片资源目录名
                    </label>
                    <input
                      id="fds-img-dir"
                      className="fds-input mono"
                      value={imageDirName}
                      onChange={(e) => setImageDirName(e.target.value)}
                    />
                  </div>

                  <div className="fds-input-row" style={{ justifyContent: "flex-end" }}>
                    <button type="submit" className="fds-btn fds-btn-primary" disabled={saving}>
                      {saving ? "保存中…" : "保存目录配置"}
                    </button>
                  </div>
                </form>

                <div className="fds-section-card">
                  <h3 className="fds-section-title">工作台布局偏好</h3>
                  <div className="fds-field">
                    <label className="fds-label">
                      左侧知识空间栏宽度：{preferences.sidebarWidth}px
                    </label>
                    <input
                      type="range"
                      min={220}
                      max={420}
                      step={4}
                      value={preferences.sidebarWidth}
                      onChange={(e) =>
                        onUpdatePreferences({ sidebarWidth: Number(e.target.value) })
                      }
                      style={{ width: "100%", accentColor: "var(--accent)" }}
                    />
                  </div>

                  <label
                    style={{
                      display: "inline-flex",
                      alignItems: "center",
                      gap: 8,
                      cursor: "pointer",
                      fontSize: 12.5
                    }}
                  >
                    <input
                      type="checkbox"
                      checked={preferences.splitPreview}
                      onChange={(e) => onUpdatePreferences({ splitPreview: e.target.checked })}
                    />
                    <span>默认在知识库工作区右侧开启分屏 Markdown 预览</span>
                  </label>
                </div>
              </>
            )}

            {activeTab === "platform" && (
              <div className="fds-section-card">
                <h3 className="fds-section-title">运行宿主与共享数据目录</h3>
                <p className="fds-section-desc">
                  Tauri 独立桌面端与 Antigravity MCP App 插件默认共享同一套纯 Rust 内核与原生数据目录，双宿无缝一致。
                </p>

                <div className="fds-kv-grid">
                  <div className="fds-kv-key">应用名称</div>
                  <div className="fds-kv-val">飞猫助手 · FlyCat（feishu-docs-sync）</div>

                  <div className="fds-kv-key">版本号</div>
                  <div className="fds-kv-val mono">{bootstrap?.version ?? "0.2.0"}</div>

                  <div className="fds-kv-key">当前运行宿主</div>
                  <div className="fds-kv-val mono">{hostBridge.hostKind}</div>

                  <div className="fds-kv-key">快捷键档位</div>
                  <div className="fds-kv-val mono">{hostBridge.shortcutProfile}</div>

                  <div className="fds-kv-key">共享原生数据目录</div>
                  <div className="fds-kv-val mono">
                    {bootstrap?.dataDir ?? "%LOCALAPPDATA%/feishu-docs-sync"}
                  </div>

                  <div className="fds-kv-key">宿主能力矩阵</div>
                  <div className="fds-kv-val" style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                    <span
                      className={`fds-badge ${
                        hostBridge.canControlWindow ? "fds-badge-ok" : "fds-badge-muted"
                      }`}
                    >
                      无边框窗口控制：{hostBridge.canControlWindow ? "支持" : "宿主接管"}
                    </span>
                    <span
                      className={`fds-badge ${
                        hostBridge.canZoomUi ? "fds-badge-ok" : "fds-badge-muted"
                      }`}
                    >
                      原生缩放：{hostBridge.canZoomUi ? "支持" : "宿主接管"}
                    </span>
                    <span
                      className={`fds-badge ${
                        hostBridge.canPickDirectory ? "fds-badge-ok" : "fds-badge-muted"
                      }`}
                    >
                      原生目录选择器：{hostBridge.canPickDirectory ? "支持" : "手动路径"}
                    </span>
                  </div>
                </div>

                <div className="fds-input-row" style={{ marginTop: 6, flexWrap: "wrap" }}>
                  {bootstrap?.dataDir && (
                    <>
                      <button
                        type="button"
                        className="fds-btn"
                        onClick={() => onOpenInExplorer(bootstrap.dataDir)}
                      >
                        <IconFolder size={13} />
                        <span>打开共享数据目录</span>
                      </button>
                      <button
                        type="button"
                        className="fds-btn"
                        onClick={async () => {
                          await copyTextToClipboard(bootstrap.dataDir);
                          onNotify("已复制数据目录路径", "ok");
                        }}
                      >
                        <IconCopy size={13} />
                        <span>复制数据目录路径</span>
                      </button>
                    </>
                  )}
                  <button type="button" className="fds-btn" onClick={onOpenShortcuts}>
                    查看全部快捷键 (Ctrl+/)
                  </button>
                </div>
              </div>
            )}
          </section>
        </div>
      </div>
    </div>
  );
};
