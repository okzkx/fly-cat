//! 极薄 Tauri 命令转发层：全部业务逻辑委托纯 Rust 核心 `feishu_docs_sync::service::FeishuSyncService`，
//! 阻塞 I/O 与网络请求一律放入 `spawn_blocking`，绝不阻塞主线程或持锁跨 `.await`。

use crate::AppState;
use feishu_docs_sync::model::{
    AppBootstrap, AppPreferences, ConnectionCheckResult, CreateSyncTaskRequest,
    DocumentFreshnessResult, DocumentSyncStatusEntry, KnowledgeBaseNode, OAuthFlowStartResult,
    OAuthFlowStatus, PublicAppSettings, RemoveSyncedDocumentsRequest, RuntimeInfo,
    SaveAppSettingsRequest, SyncTask, SyncedMarkdownPreview, clamp_ui_zoom,
};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchOptionsPayload {
    pub open_settings: Option<String>,
}

async fn run_blocking<T, F>(f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| format!("后台任务异常退出：{e}"))?
}

// === 桌面宿主专属命令 ===

#[tauri::command]
pub fn set_ui_zoom(app: AppHandle, zoom: f64) -> Result<f64, String> {
    let clamped = clamp_ui_zoom(zoom);
    if let Some(win) = app.get_webview_window("main") {
        win.set_zoom(clamped)
            .map_err(|e| format!("设置原生界面缩放失败：{e}"))?;
    }
    Ok(clamped)
}

#[tauri::command]
pub fn force_close_window(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        win.destroy()
            .map_err(|e| format!("强制关闭窗口失败：{e}"))?;
    }
    Ok(())
}

#[tauri::command]
pub fn get_launch_options(state: State<'_, AppState>) -> LaunchOptionsPayload {
    LaunchOptionsPayload {
        open_settings: state.open_settings.clone(),
    }
}

// === 薄转发命令（与 MCP `fds_*` 工具 1:1 对齐） ===

#[tauri::command]
pub fn get_runtime_info(state: State<'_, AppState>) -> RuntimeInfo {
    state.service.get_runtime_info("tauri")
}

#[tauri::command]
pub fn get_state_revision(state: State<'_, AppState>) -> u64 {
    state.service.state_revision()
}

#[tauri::command]
pub fn get_preferences(state: State<'_, AppState>) -> AppPreferences {
    state.service.get_preferences()
}

#[tauri::command]
pub fn save_preferences(
    state: State<'_, AppState>,
    preferences: AppPreferences,
) -> Result<AppPreferences, String> {
    state.service.save_preferences(&preferences)
}

#[tauri::command]
pub async fn get_app_bootstrap(state: State<'_, AppState>) -> Result<AppBootstrap, String> {
    let svc = Arc::clone(&state.service);
    run_blocking(move || svc.get_app_bootstrap()).await
}

#[tauri::command]
pub fn save_app_settings(
    state: State<'_, AppState>,
    settings: SaveAppSettingsRequest,
) -> Result<PublicAppSettings, String> {
    state.service.save_app_settings(settings)
}

#[tauri::command]
pub fn start_interactive_oauth(state: State<'_, AppState>) -> Result<OAuthFlowStartResult, String> {
    state.service.start_interactive_oauth()
}

#[tauri::command]
pub fn get_oauth_status(state: State<'_, AppState>) -> OAuthFlowStatus {
    state.service.get_oauth_status()
}

#[tauri::command]
pub fn cancel_interactive_oauth(state: State<'_, AppState>) {
    state.service.cancel_interactive_oauth();
}

#[tauri::command]
pub fn begin_user_authorization(
    state: State<'_, AppState>,
    redirect_uri: String,
) -> Result<String, String> {
    state.service.begin_user_authorization(&redirect_uri)
}

#[tauri::command]
pub async fn complete_user_authorization(
    state: State<'_, AppState>,
    code: String,
    redirect_uri: String,
) -> Result<ConnectionCheckResult, String> {
    let svc = Arc::clone(&state.service);
    run_blocking(move || svc.complete_user_authorization(&code, &redirect_uri)).await
}

#[tauri::command]
pub async fn validate_feishu_connection(
    state: State<'_, AppState>,
) -> Result<ConnectionCheckResult, String> {
    let svc = Arc::clone(&state.service);
    run_blocking(move || svc.validate_feishu_connection()).await
}

#[tauri::command]
pub fn logout_user(state: State<'_, AppState>) -> Result<(), String> {
    state.service.logout_user()
}

#[tauri::command]
pub async fn list_space_source_tree(
    state: State<'_, AppState>,
    space_id: String,
    parent_node_token: Option<String>,
    sync_root: Option<String>,
) -> Result<Vec<KnowledgeBaseNode>, String> {
    let svc = Arc::clone(&state.service);
    run_blocking(move || {
        svc.list_space_source_tree(&space_id, parent_node_token.as_deref(), sync_root.as_deref())
    })
    .await
}

#[tauri::command]
pub fn get_synced_document_ids(state: State<'_, AppState>, sync_root: String) -> Vec<String> {
    state.service.get_synced_document_ids(&sync_root)
}

#[tauri::command]
pub fn get_document_sync_statuses(
    state: State<'_, AppState>,
    sync_root: String,
) -> HashMap<String, DocumentSyncStatusEntry> {
    state.service.get_document_sync_statuses(&sync_root)
}

#[tauri::command]
pub async fn read_synced_markdown_preview(
    state: State<'_, AppState>,
    sync_root: String,
    document_id: String,
) -> Result<SyncedMarkdownPreview, String> {
    let svc = Arc::clone(&state.service);
    run_blocking(move || svc.read_synced_markdown_preview(&sync_root, &document_id)).await
}

#[tauri::command]
pub fn list_sync_tasks(state: State<'_, AppState>) -> Result<Vec<SyncTask>, String> {
    state.service.list_sync_tasks()
}

#[tauri::command]
pub async fn create_sync_task(
    state: State<'_, AppState>,
    request: CreateSyncTaskRequest,
) -> Result<SyncTask, String> {
    let svc = Arc::clone(&state.service);
    run_blocking(move || svc.create_sync_task(request)).await
}

#[tauri::command]
pub fn start_sync_task(state: State<'_, AppState>, task_id: String) -> Result<(), String> {
    state.service.start_sync_task(&task_id)
}

#[tauri::command]
pub fn retry_sync_task(state: State<'_, AppState>, task_id: String) -> Result<(), String> {
    state.service.retry_sync_task(&task_id)
}

#[tauri::command]
pub fn resume_sync_tasks(state: State<'_, AppState>) -> Result<Vec<SyncTask>, String> {
    state.service.resume_sync_tasks()
}

#[tauri::command]
pub fn delete_sync_task(state: State<'_, AppState>, task_id: String) -> Result<(), String> {
    state.service.delete_sync_task(&task_id)
}

#[tauri::command]
pub fn clear_all_sync_tasks(state: State<'_, AppState>) -> Result<(), String> {
    state.service.clear_all_sync_tasks()
}

#[tauri::command]
pub async fn remove_synced_documents(
    state: State<'_, AppState>,
    request: RemoveSyncedDocumentsRequest,
) -> Result<u32, String> {
    let svc = Arc::clone(&state.service);
    run_blocking(move || svc.remove_synced_documents(&request)).await
}

#[tauri::command]
pub async fn prepare_force_repulled_documents(
    state: State<'_, AppState>,
    request: RemoveSyncedDocumentsRequest,
) -> Result<u32, String> {
    let svc = Arc::clone(&state.service);
    run_blocking(move || svc.prepare_force_repulled_documents(&request)).await
}

#[tauri::command]
pub async fn check_document_freshness(
    state: State<'_, AppState>,
    document_ids: Vec<String>,
    sync_root: String,
) -> Result<HashMap<String, DocumentFreshnessResult>, String> {
    let svc = Arc::clone(&state.service);
    run_blocking(move || svc.check_document_freshness(&document_ids, &sync_root)).await
}

#[tauri::command]
pub async fn load_freshness_metadata(
    state: State<'_, AppState>,
    sync_root: String,
) -> Result<HashMap<String, DocumentFreshnessResult>, String> {
    let svc = Arc::clone(&state.service);
    run_blocking(move || svc.load_freshness_metadata(&sync_root)).await
}

#[tauri::command]
pub async fn save_freshness_metadata(
    state: State<'_, AppState>,
    sync_root: String,
    metadata: HashMap<String, DocumentFreshnessResult>,
) -> Result<(), String> {
    let svc = Arc::clone(&state.service);
    run_blocking(move || svc.save_freshness_metadata(&sync_root, &metadata)).await
}

#[tauri::command]
pub async fn align_document_sync_versions(
    state: State<'_, AppState>,
    sync_root: String,
    metadata: HashMap<String, DocumentFreshnessResult>,
    force: bool,
) -> Result<HashMap<String, DocumentFreshnessResult>, String> {
    let svc = Arc::clone(&state.service);
    run_blocking(move || svc.align_document_sync_versions(&sync_root, &metadata, force)).await
}

#[tauri::command]
pub async fn clear_freshness_metadata(
    state: State<'_, AppState>,
    sync_root: String,
    document_ids: Vec<String>,
) -> Result<(), String> {
    let svc = Arc::clone(&state.service);
    run_blocking(move || svc.clear_freshness_metadata(&sync_root, &document_ids)).await
}

#[tauri::command]
pub async fn open_workspace_folder(
    state: State<'_, AppState>,
    path: String,
) -> Result<(), String> {
    let svc = Arc::clone(&state.service);
    run_blocking(move || svc.open_workspace_folder(&path)).await
}

#[tauri::command]
pub async fn open_in_explorer(state: State<'_, AppState>, path: String) -> Result<(), String> {
    let svc = Arc::clone(&state.service);
    run_blocking(move || svc.open_in_explorer(&path)).await
}

#[tauri::command]
pub async fn reveal_in_explorer(state: State<'_, AppState>, path: String) -> Result<(), String> {
    let svc = Arc::clone(&state.service);
    run_blocking(move || svc.reveal_in_explorer(&path)).await
}

#[tauri::command]
pub async fn open_in_terminal(state: State<'_, AppState>, path: String) -> Result<(), String> {
    let svc = Arc::clone(&state.service);
    run_blocking(move || svc.open_in_terminal(&path)).await
}

#[tauri::command]
pub async fn open_external_url(state: State<'_, AppState>, url: String) -> Result<(), String> {
    let svc = Arc::clone(&state.service);
    run_blocking(move || svc.open_external_url(&url)).await
}
