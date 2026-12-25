use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// 单个带样式的行内文本片段。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct RichSegment {
    pub content: String,
    #[serde(default)]
    pub bold: bool,
    #[serde(default)]
    pub italic: bool,
    #[serde(default)]
    pub strikethrough: bool,
    #[serde(default)]
    pub link: Option<String>,
}

/// 由多个行内片段组成的富文本。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct RichText {
    pub segments: Vec<RichSegment>,
}

impl RichText {
    pub fn plain(content: impl Into<String>) -> Self {
        Self {
            segments: vec![RichSegment {
                content: content.into(),
                bold: false,
                italic: false,
                strikethrough: false,
                link: None,
            }],
        }
    }

    pub fn to_plain_text(&self) -> String {
        self.segments.iter().map(|s| s.content.as_str()).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.segments.iter().all(|s| s.content.is_empty())
    }
}

impl From<&str> for RichText {
    fn from(value: &str) -> Self {
        RichText::plain(value)
    }
}

impl From<String> for RichText {
    fn from(value: String) -> Self {
        RichText::plain(value)
    }
}

/// 有序或无序列表单项，记录嵌套缩进深度。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ListItem {
    #[serde(default)]
    pub indent: u8,
    pub text: RichText,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct SyncSourceDocument {
    pub document_id: String,
    pub space_id: String,
    #[serde(default)]
    pub space_name: String,
    #[serde(default)]
    pub node_token: String,
    pub title: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub update_time: String,
    #[serde(default)]
    pub path_segments: Vec<String>,
    #[serde(default)]
    pub source_path: String,
    #[serde(default)]
    pub obj_type: String,
    /// 为 true 时仅执行本地孤儿文件与清单记录清理（远端节点已不存在）。
    #[serde(default)]
    pub cleanup_local_only: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CanonicalDocument {
    pub document_id: String,
    pub space_id: String,
    pub title: String,
    pub blocks: Vec<CanonicalBlock>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum CanonicalBlock {
    Heading { level: u8, text: RichText },
    Paragraph { text: RichText },
    Image { media_id: String, alt: String },
    OrderedList { items: Vec<ListItem> },
    BulletList { items: Vec<ListItem> },
    CodeBlock { language: String, code: String },
    Quote { text: RichText },
    Table { rows: Vec<Vec<RichText>> },
    Divider,
    Todo { items: Vec<(bool, RichText)> },
    Unknown { raw_type: String },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ManifestRecord {
    pub document_id: String,
    pub space_id: String,
    #[serde(default)]
    pub space_name: String,
    #[serde(default)]
    pub node_token: String,
    pub title: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub update_time: String,
    #[serde(default)]
    pub source_path: String,
    #[serde(default)]
    pub path_segments: Vec<String>,
    pub output_path: String,
    pub content_hash: String,
    pub source_signature: String,
    pub status: String,
    pub image_assets: Vec<String>,
    pub last_synced_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct SyncManifest {
    pub records: Vec<ManifestRecord>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DocumentSyncStatusEntry {
    pub status: String,
    pub last_synced_at: String,
    #[serde(default)]
    pub local_feishu_version: String,
    /// 实际落盘路径（`.md` 或 `.xlsx`），供前端直接打开本地文件，根治 F-03。
    #[serde(default)]
    pub output_path: String,
    /// 推断或记录的飞书对象类型（`docx` / `sheet` / `bitable`）。
    #[serde(default)]
    pub obj_type: String,
}

/// 知识库右侧只读 Markdown 预览载荷（含双宿通用的内联本地图片映射，根治 F-07）。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncedMarkdownPreview {
    pub markdown: String,
    pub output_path: String,
    pub title: String,
    /// 相对路径 -> data URI（供 AGY MCP App / 浏览器等非 asset:// 宿主直接渲染本地图片）。
    #[serde(default)]
    pub inline_images: HashMap<String, String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DocumentFreshnessResult {
    pub status: String,
    pub local_version: String,
    pub remote_version: String,
    pub local_update_time: String,
    pub remote_update_time: String,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct SyncCounters {
    pub total: u32,
    pub processed: u32,
    pub succeeded: u32,
    pub skipped: u32,
    pub failed: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncRunError {
    pub document_id: String,
    pub title: String,
    pub category: String,
    pub message: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncFailureSummary {
    pub category: String,
    pub message: String,
    pub count: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncTask {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub selected_spaces: Vec<String>,
    #[serde(default)]
    pub selected_sources: Vec<SelectedSyncScope>,
    #[serde(default)]
    pub selection_summary: Option<SyncSelectionSummary>,
    #[serde(default)]
    pub selected_scope: Option<SelectedSyncScope>,
    pub output_path: String,
    pub status: String,
    pub progress: u32,
    pub counters: SyncCounters,
    pub lifecycle_state: String,
    #[serde(default)]
    pub discovered_document_ids: Vec<String>,
    pub errors: Vec<SyncRunError>,
    pub failure_summary: Option<SyncFailureSummary>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UserInfo {
    pub name: String,
    pub avatar: Option<String>,
    pub email: Option<String>,
    pub user_id: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StoredUserSession {
    pub access_token: String,
    pub refresh_token: String,
    pub access_token_expires_at: i64,
    pub refresh_token_expires_at: i64,
    pub scope: Option<String>,
    pub user: UserInfo,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub app_id: String,
    pub app_secret: String,
    pub endpoint: String,
    pub sync_root: String,
    #[serde(default = "default_mcp_server_name")]
    pub mcp_server_name: String,
    #[serde(default = "default_image_dir_name")]
    pub image_dir_name: String,
    pub wiki_space_ids: Option<String>,
}

fn default_mcp_server_name() -> String {
    "user-feishu-mcp".into()
}

fn default_image_dir_name() -> String {
    "_assets".into()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            app_id: String::new(),
            app_secret: String::new(),
            endpoint: "https://open.feishu.cn/open-apis".into(),
            sync_root: "./synced-docs".into(),
            mcp_server_name: default_mcp_server_name(),
            image_dir_name: default_image_dir_name(),
            wiki_space_ids: None,
        }
    }
}

/// 脱敏版配置摘要（用于 MCP 工具与只读界面，严禁外泄明文 `appSecret`）。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PublicAppSettings {
    pub app_id: String,
    pub has_app_secret: bool,
    pub endpoint: String,
    pub sync_root: String,
    pub mcp_server_name: String,
    pub image_dir_name: String,
    pub wiki_space_ids: Option<String>,
}

impl From<&AppSettings> for PublicAppSettings {
    fn from(value: &AppSettings) -> Self {
        Self {
            app_id: value.app_id.clone(),
            has_app_secret: !value.app_secret.trim().is_empty(),
            endpoint: value.endpoint.clone(),
            sync_root: value.sync_root.clone(),
            mcp_server_name: value.mcp_server_name.clone(),
            image_dir_name: value.image_dir_name.clone(),
            wiki_space_ids: value.wiki_space_ids.clone(),
        }
    }
}

/// 保存配置时的更新载荷：留空 `appSecret` 且 `keepExistingSecret=true` 时沿用已存密钥。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SaveAppSettingsRequest {
    pub app_id: String,
    #[serde(default)]
    pub app_secret: String,
    #[serde(default)]
    pub keep_existing_secret: bool,
    pub endpoint: String,
    pub sync_root: String,
    #[serde(default = "default_mcp_server_name")]
    pub mcp_server_name: String,
    #[serde(default = "default_image_dir_name")]
    pub image_dir_name: String,
    pub wiki_space_ids: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KnowledgeBaseSpace {
    pub id: String,
    pub name: String,
    pub selected: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct SelectedSyncScope {
    pub kind: String,
    pub space_id: String,
    pub space_name: String,
    pub title: String,
    pub display_path: String,
    pub node_token: Option<String>,
    pub document_id: Option<String>,
    #[serde(default)]
    pub path_segments: Vec<String>,
    #[serde(default)]
    pub includes_descendants: bool,
    /// 飞书原始对象类型（`docx` / `sheet` / `bitable` / `wiki` / `folder`），根治 F-01。
    #[serde(default)]
    pub obj_type: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SyncSelectionSummary {
    pub kind: String,
    pub space_id: String,
    pub space_name: String,
    pub title: String,
    pub display_path: String,
    pub document_count: u32,
    #[serde(default)]
    pub preview_paths: Vec<String>,
    #[serde(default)]
    pub includes_descendants: bool,
    #[serde(default)]
    pub root_count: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct KnowledgeBaseNode {
    pub key: String,
    pub kind: String,
    pub space_id: String,
    pub space_name: String,
    pub title: String,
    pub display_path: String,
    pub node_token: String,
    pub document_id: Option<String>,
    #[serde(default)]
    pub path_segments: Vec<String>,
    #[serde(default)]
    pub wiki_list_version: String,
    pub has_children: bool,
    pub is_expandable: bool,
    /// 保留飞书真实 `obj_type`（`docx` / `sheet` / `bitable` / `wiki` / `folder`），根治 F-01。
    #[serde(default)]
    pub obj_type: String,
    #[serde(default)]
    pub local_only_not_on_remote: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<KnowledgeBaseNode>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionValidation {
    pub status: String,
    pub usable: bool,
    pub message: String,
    pub diagnostics: Option<String>,
    pub spaces_loaded: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionCheckResult {
    pub user: Option<UserInfo>,
    pub spaces: Vec<KnowledgeBaseSpace>,
    pub validation: ConnectionValidation,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AppBootstrap {
    /// 对外统一脱敏（不直接回传明文 `appSecret`）。
    pub settings: Option<PublicAppSettings>,
    pub resolved_sync_root: Option<String>,
    pub user: Option<UserInfo>,
    pub spaces: Vec<KnowledgeBaseSpace>,
    pub connection_validation: Option<ConnectionValidation>,
    pub data_dir: String,
    pub version: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CreateSyncTaskRequest {
    #[serde(default)]
    pub selected_sources: Vec<SelectedSyncScope>,
    pub output_path: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RemoveSyncedDocumentsRequest {
    pub sync_root: String,
    pub document_ids: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeInfo {
    pub runtime: String,
    pub version: String,
    pub data_dir: String,
}

/// 三套同源主题（默认 `light` 暖纸浅色，对齐 `projects-mgr`）。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    #[default]
    Light,
    Dark,
    WarmBeige,
}

impl ThemeMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
            ThemeMode::WarmBeige => "warm_beige",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WindowBounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub maximized: bool,
}

/// 桌面与工作台用户偏好（持久化于共享原生目录 `preferences.json`）。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppPreferences {
    pub theme: ThemeMode,
    pub ui_zoom: f64,
    pub sidebar_width: u32,
    pub sidebar_collapsed: bool,
    pub split_preview: bool,
    pub active_topic: String,
    pub window_bounds: Option<WindowBounds>,
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Light,
            ui_zoom: 1.0,
            sidebar_width: 268,
            sidebar_collapsed: false,
            split_preview: true,
            active_topic: "knowledge".into(),
            window_bounds: None,
        }
    }
}

/// 钳位桌面原生 WebView 缩放比例到 `[0.8, 1.5]` 并保留两位小数。
pub fn clamp_ui_zoom(zoom: f64) -> f64 {
    if !zoom.is_finite() {
        return 1.0;
    }
    ((zoom.clamp(0.8, 1.5)) * 100.0).round() / 100.0
}

/// OAuth 交互授权启动结果（纯 Rust 本地回调监听器）。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OAuthFlowStartResult {
    pub authorize_url: String,
    pub redirect_uri: String,
    pub port: u16,
    pub browser_opened: bool,
}

/// OAuth 本地回调状态查询结果。
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OAuthFlowStatus {
    /// `idle` | `waiting` | `completed` | `failed` | `cancelled`
    pub state: String,
    pub message: Option<String>,
    pub result: Option<ConnectionCheckResult>,
}
