pub mod fixtures;
pub mod tree;

use crate::feishu::{
    FeishuOAuthTokenInfo, FeishuOpenApiClient, FeishuOpenApiConfig, McpError,
    OAUTH_CALLBACK_PORT_END, OAUTH_CALLBACK_PORT_START, OAUTH_CALLBACK_TIMEOUT_SECS,
    OAuthCallbackOutcome, bind_oauth_callback_listener, exchange_user_access_token,
    fetch_user_info, refresh_user_access_token, wait_for_oauth_callback,
};
use crate::logging;
use crate::model::{
    AppBootstrap, AppPreferences, AppSettings, ConnectionCheckResult, ConnectionValidation,
    CreateSyncTaskRequest, DocumentFreshnessResult, DocumentSyncStatusEntry, KnowledgeBaseNode,
    KnowledgeBaseSpace, OAuthFlowStartResult, OAuthFlowStatus, PublicAppSettings, RuntimeInfo,
    SaveAppSettingsRequest, SelectedSyncScope, StoredUserSession, SyncCounters, SyncRunError,
    SyncTask, SyncedMarkdownPreview, UserInfo,
};
use crate::render::collect_preview_inline_images;
use crate::security::{
    open_external_url, open_in_explorer, open_in_terminal, open_with_default_app,
    reveal_in_explorer,
};
use crate::service::fixtures::{
    e2e_fixture_connection_check, e2e_fixtures_enabled, fixture_space_nodes,
};
use crate::service::tree::{
    app_settings_to_openapi_config, build_failure_summary, build_feishu_online_url,
    build_selection_summary, build_task_name, calculate_task_progress,
    discover_documents_from_sources, infer_obj_type_from_manifest_record, is_document_unchanged,
    legacy_selected_scope, list_space_source_tree_from_openapi, manifest_record_has_local_output,
    normalize_selected_sources, normalize_timestamp_string, now_epoch_seconds, now_iso,
    prepare_force_repulled_documents_with_mode, purge_manifest_documents_for_ids,
    uses_export_download, validate_selected_sources,
};
use crate::storage::{
    align_manifest_versions, clear_freshness_metadata, clear_user_session,
    load_all_freshness_metadata, load_manifest, load_preferences, load_raw_tasks, load_settings,
    load_user_session, migrate_legacy_appdata_if_needed, resolve_app_data_dir,
    resolve_sync_root_path, resolve_sync_root_string, save_freshness_metadata, save_manifest,
    save_preferences, save_raw_tasks, save_settings, save_user_session, upsert_manifest_record,
};
use crate::sync::{
    SyncPipelineError, is_auth_related_message, sync_document_content, sync_document_via_export,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use uuid::Uuid;

/// 服务层事件（Tauri 薄壳桥接为前端实时事件；MCP 端通过版本号轮询同步）。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ServiceEvent {
    TaskEvent {
        event_name: String,
        task: SyncTask,
    },
    OAuthChanged {
        status: OAuthFlowStatus,
    },
}

pub type ServiceEventSink = Arc<dyn Fn(ServiceEvent) + Send + Sync>;

/// 供模型可读工具返回的精简同步概览快照（零敏感凭据）。
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeishuSyncSummary {
    pub configured: bool,
    pub signed_in: bool,
    pub user_name: Option<String>,
    pub resolved_sync_root: Option<String>,
    pub spaces_count: usize,
    pub synced_documents_count: usize,
    pub failed_documents_count: usize,
    pub updated_documents_count: usize,
    pub active_tasks_count: usize,
    pub total_tasks_count: usize,
    pub data_dir: String,
    pub state_revision: u64,
}

struct OAuthRuntime {
    status: OAuthFlowStatus,
    cancel_flag: Option<Arc<AtomicBool>>,
}

impl Default for OAuthRuntime {
    fn default() -> Self {
        Self {
            status: OAuthFlowStatus {
                state: "idle".into(),
                message: None,
                result: None,
            },
            cancel_flag: None,
        }
    }
}

/// 飞猫助手纯 Rust 统一服务层（零 `tauri::*` 依赖，双宿 100% 共享）。
pub struct FeishuSyncService {
    data_dir: PathBuf,
    tasks: Mutex<Vec<SyncTask>>,
    running_task_ids: Mutex<HashSet<String>>,
    oauth: Mutex<OAuthRuntime>,
    state_revision: AtomicU64,
    event_sink: Mutex<Option<ServiceEventSink>>,
    use_trash_on_delete: bool,
}

impl FeishuSyncService {
    /// 初始化服务实例：自动解析共享原生目录（若未传覆盖路径，则自动尝试无损迁移旧版 `%APPDATA%\com.feishu-docs-sync\`）。
    pub fn open(override_data_dir: Option<&Path>) -> Result<Arc<Self>, String> {
        let is_default_dir = override_data_dir
            .map(|p| p.to_string_lossy().trim().is_empty())
            .unwrap_or(true);
        let data_dir = resolve_app_data_dir(override_data_dir)?;
        fs::create_dir_all(&data_dir)
            .map_err(|e| format!("初始化数据目录失败（{}）：{e}", data_dir.display()))?;
        if is_default_dir {
            let migrated = migrate_legacy_appdata_if_needed(&data_dir);
            logging::init_file_logger(&data_dir);
            if migrated {
                logging::info("storage", "已从旧版 com.feishu-docs-sync 自动无损迁移配置与登录态");
            }
        } else {
            logging::init_file_logger(&data_dir);
        }

        Ok(Arc::new(Self {
            data_dir,
            tasks: Mutex::new(Vec::new()),
            running_task_ids: Mutex::new(HashSet::new()),
            oauth: Mutex::new(OAuthRuntime::default()),
            state_revision: AtomicU64::new(1),
            event_sink: Mutex::new(None),
            use_trash_on_delete: true,
        }))
    }

    #[cfg(test)]
    pub fn open_for_test(data_dir: PathBuf) -> Arc<Self> {
        let _ = fs::create_dir_all(&data_dir);
        Arc::new(Self {
            data_dir,
            tasks: Mutex::new(Vec::new()),
            running_task_ids: Mutex::new(HashSet::new()),
            oauth: Mutex::new(OAuthRuntime::default()),
            state_revision: AtomicU64::new(1),
            event_sink: Mutex::new(None),
            use_trash_on_delete: false,
        })
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    pub fn state_revision(&self) -> u64 {
        self.state_revision.load(Ordering::Relaxed)
    }

    fn bump_revision(&self) -> u64 {
        self.state_revision.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub fn set_event_sink(&self, sink: ServiceEventSink) {
        if let Ok(mut guard) = self.event_sink.lock() {
            *guard = Some(sink);
        }
    }

    fn emit_event(&self, event: ServiceEvent) {
        self.bump_revision();
        let sink = self.event_sink.lock().ok().and_then(|g| g.clone());
        if let Some(cb) = sink {
            cb(event);
        }
    }

    pub fn get_runtime_info(&self, runtime_name: &str) -> RuntimeInfo {
        RuntimeInfo {
            runtime: runtime_name.to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            data_dir: self.data_dir.to_string_lossy().replace('\\', "/"),
        }
    }

    // === 偏好与配置 ===

    pub fn get_preferences(&self) -> AppPreferences {
        load_preferences(&self.data_dir)
    }

    pub fn save_preferences(&self, prefs: &AppPreferences) -> Result<AppPreferences, String> {
        let saved = save_preferences(&self.data_dir, prefs)?;
        self.bump_revision();
        Ok(saved)
    }

    pub fn get_public_settings(&self) -> Result<Option<PublicAppSettings>, String> {
        Ok(load_settings(&self.data_dir)?.as_ref().map(PublicAppSettings::from))
    }

    /// 保存应用配置：若 `keep_existing_secret = true` 且 `app_secret` 留空，保留已保存密钥（支持前端脱敏编辑）。
    pub fn save_app_settings(&self, req: SaveAppSettingsRequest) -> Result<PublicAppSettings, String> {
        let existing = load_settings(&self.data_dir)?;
        let resolved_secret = if req.app_secret.trim().is_empty() && req.keep_existing_secret {
            existing
                .as_ref()
                .map(|s| s.app_secret.clone())
                .unwrap_or_default()
        } else {
            req.app_secret.trim().to_string()
        };

        let settings = AppSettings {
            app_id: req.app_id.trim().to_string(),
            app_secret: resolved_secret,
            endpoint: if req.endpoint.trim().is_empty() {
                "https://open.feishu.cn/open-apis".into()
            } else {
                req.endpoint.trim().to_string()
            },
            sync_root: if req.sync_root.trim().is_empty() {
                "./synced-docs".into()
            } else {
                req.sync_root.trim().to_string()
            },
            mcp_server_name: if req.mcp_server_name.trim().is_empty() {
                "user-feishu-mcp".into()
            } else {
                req.mcp_server_name.trim().to_string()
            },
            image_dir_name: if req.image_dir_name.trim().is_empty() {
                "_assets".into()
            } else {
                req.image_dir_name.trim().to_string()
            },
            wiki_space_ids: req
                .wiki_space_ids
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
        };

        save_settings(&self.data_dir, &settings)?;
        self.bump_revision();
        Ok(PublicAppSettings::from(&settings))
    }

    // === 引导、认证与连接校验 ===

    pub fn get_app_bootstrap(&self) -> Result<AppBootstrap, String> {
        let settings = load_settings(&self.data_dir)?;
        let resolved_sync_root = settings
            .as_ref()
            .map(|s| resolve_sync_root_string(&s.sync_root))
            .transpose()?;
        let connection_check = settings.as_ref().map(|s| self.resolve_connection_check(s));

        let user = connection_check.as_ref().and_then(|r| r.user.clone());
        let spaces = connection_check
            .as_ref()
            .map(|r| r.spaces.clone())
            .unwrap_or_default();
        let connection_validation = connection_check.map(|r| r.validation);

        Ok(AppBootstrap {
            settings: settings.as_ref().map(PublicAppSettings::from),
            resolved_sync_root,
            user,
            spaces,
            connection_validation,
            data_dir: self.data_dir.to_string_lossy().replace('\\', "/"),
            version: env!("CARGO_PKG_VERSION").to_string(),
        })
    }

    pub fn get_sync_summary(&self) -> Result<FeishuSyncSummary, String> {
        let settings = load_settings(&self.data_dir)?;
        let configured = settings
            .as_ref()
            .is_some_and(|s| !s.app_id.trim().is_empty() && !s.app_secret.trim().is_empty());
        let resolved_sync_root = settings
            .as_ref()
            .and_then(|s| resolve_sync_root_string(&s.sync_root).ok());
        let session = load_user_session(&self.data_dir).ok().flatten();
        let (signed_in, user_name) = match session {
            Some(s) => (true, Some(s.user.name)),
            None => (false, None),
        };

        let (synced_documents_count, failed_documents_count, updated_documents_count) =
            if let Some(root) = resolved_sync_root.as_deref() {
                let root_path = Path::new(root);
                let manifest = load_manifest(root_path).unwrap_or_default();
                let synced = manifest
                    .records
                    .iter()
                    .filter(|r| r.status == "success" && manifest_record_has_local_output(r))
                    .count();
                let failed = manifest
                    .records
                    .iter()
                    .filter(|r| r.status != "success")
                    .count();
                let freshness = load_all_freshness_metadata(root_path).unwrap_or_default();
                let updated = freshness
                    .values()
                    .filter(|f| f.status == "updated")
                    .count();
                (synced, failed, updated)
            } else {
                (0, 0, 0)
            };

        let tasks = self.list_sync_tasks().unwrap_or_default();
        let active_tasks_count = tasks
            .iter()
            .filter(|t| t.status == "pending" || t.status == "syncing")
            .count();

        let spaces_count = if configured && signed_in {
            settings
                .as_ref()
                .map(|s| self.resolve_connection_check(s).spaces.len())
                .unwrap_or(0)
        } else {
            0
        };

        Ok(FeishuSyncSummary {
            configured,
            signed_in,
            user_name,
            resolved_sync_root,
            spaces_count,
            synced_documents_count,
            failed_documents_count,
            updated_documents_count,
            active_tasks_count,
            total_tasks_count: tasks.len(),
            data_dir: self.data_dir.to_string_lossy().replace('\\', "/"),
            state_revision: self.state_revision(),
        })
    }

    pub fn begin_user_authorization(&self, redirect_uri: &str) -> Result<String, String> {
        let settings = load_settings(&self.data_dir)?
            .ok_or_else(|| "请先在设置中心保存飞书应用配置".to_string())?;
        build_authorize_url(&settings, redirect_uri)
    }

    pub fn complete_user_authorization(
        &self,
        code: &str,
        redirect_uri: &str,
    ) -> Result<ConnectionCheckResult, String> {
        let settings = load_settings(&self.data_dir)?
            .ok_or_else(|| "请先在设置中心保存飞书应用配置".to_string())?;
        let token = exchange_user_access_token(
            &settings.app_id,
            &settings.app_secret,
            code,
            redirect_uri,
        )
        .map_err(|err| err.to_string())?;
        let user = fetch_user_info(&settings.endpoint, &token.access_token)
            .map_err(|err| err.to_string())?;
        let session = build_session_from_token(
            token,
            UserInfo {
                name: user.name,
                avatar: user.avatar,
                email: user.email,
                user_id: user.user_id,
            },
        );
        save_user_session(&self.data_dir, &session)?;
        let result = self.resolve_connection_check(&settings);
        self.bump_revision();
        Ok(result)
    }

    /// 启动纯 Rust 交互式 OAuth 授权（桌面端与 MCP 插件端 100% 通用）：
    /// 绑定 `localhost:3000–3010` 回调、自动唤起系统浏览器、后台等待回调并完成令牌换取与空间校验。
    pub fn start_interactive_oauth(self: &Arc<Self>) -> Result<OAuthFlowStartResult, String> {
        let settings = load_settings(&self.data_dir)?
            .ok_or_else(|| "请先在设置中心填写并保存飞书 App ID 与 App Secret".to_string())?;
        validate_settings_for_connection(&settings)?;

        // 取消上一个仍在等待中的回调监听
        self.cancel_interactive_oauth();

        let (listener, port, redirect_uri) =
            bind_oauth_callback_listener(OAUTH_CALLBACK_PORT_START, OAUTH_CALLBACK_PORT_END)?;
        let authorize_url = build_authorize_url(&settings, &redirect_uri)?;

        let cancel = Arc::new(AtomicBool::new(false));
        {
            let mut guard = self.oauth.lock().map_err(|e| e.to_string())?;
            guard.cancel_flag = Some(cancel.clone());
            guard.status = OAuthFlowStatus {
                state: "waiting".into(),
                message: Some(format!(
                    "已在本地端口 {port} 启动回调监听，请在浏览器中完成飞书授权…"
                )),
                result: None,
            };
        }
        self.emit_event(ServiceEvent::OAuthChanged {
            status: self.get_oauth_status(),
        });

        let browser_opened = open_external_url(&authorize_url).is_ok();

        let svc = Arc::clone(self);
        let redirect_for_thread = redirect_uri.clone();
        thread::spawn(move || {
            let outcome = wait_for_oauth_callback(
                listener,
                cancel,
                Duration::from_secs(OAUTH_CALLBACK_TIMEOUT_SECS),
            );
            let final_status = match outcome {
                OAuthCallbackOutcome::Code(code) => {
                    match svc.complete_user_authorization(&code, &redirect_for_thread) {
                        Ok(result) => OAuthFlowStatus {
                            state: "completed".into(),
                            message: Some(result.validation.message.clone()),
                            result: Some(result),
                        },
                        Err(err) => OAuthFlowStatus {
                            state: "failed".into(),
                            message: Some(format!("授权回调换取令牌失败：{err}")),
                            result: None,
                        },
                    }
                }
                OAuthCallbackOutcome::Error(msg) => OAuthFlowStatus {
                    state: "failed".into(),
                    message: Some(msg),
                    result: None,
                },
                OAuthCallbackOutcome::Cancelled => OAuthFlowStatus {
                    state: "cancelled".into(),
                    message: Some("已取消飞书登录授权".into()),
                    result: None,
                },
            };

            if let Ok(mut guard) = svc.oauth.lock() {
                guard.status = final_status.clone();
                guard.cancel_flag = None;
            }
            svc.emit_event(ServiceEvent::OAuthChanged {
                status: final_status,
            });
        });

        Ok(OAuthFlowStartResult {
            authorize_url,
            redirect_uri,
            port,
            browser_opened,
        })
    }

    pub fn get_oauth_status(&self) -> OAuthFlowStatus {
        self.oauth
            .lock()
            .map(|g| g.status.clone())
            .unwrap_or(OAuthFlowStatus {
                state: "idle".into(),
                message: None,
                result: None,
            })
    }

    pub fn cancel_interactive_oauth(&self) {
        if let Ok(mut guard) = self.oauth.lock() {
            if let Some(flag) = guard.cancel_flag.take() {
                flag.store(true, Ordering::Relaxed);
            }
            if guard.status.state == "waiting" {
                guard.status = OAuthFlowStatus {
                    state: "cancelled".into(),
                    message: Some("已取消飞书登录授权".into()),
                    result: None,
                };
            }
        }
    }

    pub fn validate_feishu_connection(&self) -> Result<ConnectionCheckResult, String> {
        let settings = load_settings(&self.data_dir)?
            .ok_or_else(|| "请先在设置中心保存飞书应用配置".to_string())?;
        Ok(self.resolve_connection_check(&settings))
    }

    pub fn logout_user(&self) -> Result<(), String> {
        self.cancel_interactive_oauth();
        clear_user_session(&self.data_dir)?;
        self.bump_revision();
        Ok(())
    }

    fn authorized_config_for_session(
        &self,
        settings: &AppSettings,
    ) -> Result<(StoredUserSession, FeishuOpenApiConfig), ConnectionCheckResult> {
        if let Err(message) = validate_settings_for_connection(settings) {
            return Err(ConnectionCheckResult {
                user: None,
                spaces: vec![],
                validation: build_validation("not-configured", false, message, None, false),
            });
        }

        let stored = match load_user_session(&self.data_dir) {
            Ok(Some(session)) => session,
            Ok(None) => {
                return Err(build_not_signed_in_result(
                    "应用配置已保存，但当前还没有有效的飞书用户登录会话。",
                ));
            }
            Err(error) => {
                return Err(build_reauthorization_required_result(
                    "读取当前登录会话失败，请重新授权。",
                    Some(error),
                ));
            }
        };

        let session = if token_expiring(stored.access_token_expires_at) {
            match refresh_session(settings, &stored) {
                Ok(refreshed) => {
                    let _ = save_user_session(&self.data_dir, &refreshed);
                    refreshed
                }
                Err(error) => {
                    let _ = clear_user_session(&self.data_dir);
                    return Err(build_reauthorization_required_result(
                        "当前登录会话已过期或无法刷新，请重新授权。",
                        Some(error),
                    ));
                }
            }
        } else {
            stored
        };

        match app_settings_to_openapi_config(settings, &session) {
            Some(config) => Ok((session, config)),
            None => Err(build_session_expired_result(
                "当前用户登录状态无效，请重新授权后再访问知识库。",
            )),
        }
    }

    fn resolve_connection_check(&self, settings: &AppSettings) -> ConnectionCheckResult {
        if e2e_fixtures_enabled() {
            return e2e_fixture_connection_check();
        }

        let (session, config) = match self.authorized_config_for_session(settings) {
            Ok(values) => values,
            Err(result) => return result,
        };

        let client = FeishuOpenApiClient::new(config);
        let allowed_space_ids = configured_space_ids(settings);

        match client.list_spaces() {
            Ok(spaces) => {
                logging::info(
                    "knowledge-space-discovery",
                    &format!("list_spaces loaded {} spaces", spaces.len()),
                );
                let mut filtered = spaces
                    .iter()
                    .filter(|space| {
                        allowed_space_ids
                            .as_ref()
                            .map(|ids| ids.iter().any(|id| id == &space.space_id))
                            .unwrap_or(true)
                    })
                    .map(|space| (space.space_id.clone(), space.name.clone()))
                    .collect::<Vec<_>>();

                if filtered.is_empty() {
                    if let Some(space_ids) = allowed_space_ids.as_ref() {
                        match probe_configured_spaces(&client, space_ids) {
                            Ok(spaces) => {
                                return build_connected_result(
                                    session.user.clone(),
                                    spaces,
                                    "已通过配置的 Wiki Space IDs 验证到当前登录用户可访问的知识空间。",
                                    Some(
                                        "list_spaces did not return configured spaces; used node probe fallback".into(),
                                    ),
                                );
                            }
                            Err(probe_error) => {
                                let available: HashSet<String> =
                                    spaces.iter().map(|s| s.space_id.clone()).collect();
                                let matched: Vec<String> = space_ids
                                    .iter()
                                    .filter(|id| available.contains(*id))
                                    .cloned()
                                    .collect();
                                if matched.is_empty() && !spaces.is_empty() {
                                    return build_empty_connected_result(
                                        session.user.clone(),
                                        format!(
                                            "当前登录用户可访问知识空间，但未发现与 `Wiki Space IDs` 匹配的知识空间：{}。",
                                            space_ids.join(", ")
                                        ),
                                        Some(format!(
                                            "loaded {} spaces, none matched configured ids",
                                            spaces.len()
                                        )),
                                    );
                                }
                                return ConnectionCheckResult {
                                    user: None,
                                    spaces: vec![],
                                    validation: classify_discovery_error(
                                        &probe_error,
                                        "configured_space_probe_after_empty_filter",
                                    ),
                                };
                            }
                        }
                    }

                    return build_empty_connected_result(
                        session.user.clone(),
                        "当前登录用户下没有可访问的知识空间。请确认账号已加入至少一个知识空间。",
                        Some("list_spaces succeeded with zero accessible spaces".into()),
                    );
                }

                filtered.sort_by(|left, right| left.1.cmp(&right.1));
                let selected_spaces = to_knowledge_base_spaces(filtered);
                let count = selected_spaces.len();
                build_connected_result(
                    session.user,
                    selected_spaces,
                    format!("登录校验成功，已发现 {count} 个当前账号可访问的知识空间。"),
                    None,
                )
            }
            Err(list_error) => {
                logging::warn(
                    "knowledge-space-discovery",
                    &format!("list_spaces failed: {list_error}"),
                );
                if let Some(space_ids) = allowed_space_ids.as_ref() {
                    match probe_configured_spaces(&client, space_ids) {
                        Ok(spaces) => {
                            return build_connected_result(
                                session.user.clone(),
                                spaces,
                                "知识空间列表接口未返回可用结果，但已通过配置的 Wiki Space IDs 验证到当前登录用户可访问空间。",
                                Some(format!(
                                    "list_spaces failed before configured-id probe succeeded: {list_error}"
                                )),
                            );
                        }
                        Err(probe_error) => {
                            return ConnectionCheckResult {
                                user: None,
                                spaces: vec![],
                                validation: classify_discovery_error(
                                    &probe_error,
                                    &format!(
                                        "list_spaces_failed_then_probe_failed; list_spaces_error={list_error}"
                                    ),
                                ),
                            };
                        }
                    }
                }
                ConnectionCheckResult {
                    user: None,
                    spaces: vec![],
                    validation: classify_discovery_error(&list_error, "list_spaces"),
                }
            }
        }
    }

    // === 知识库目录树 ===

    pub fn list_space_source_tree(
        &self,
        space_id: &str,
        parent_node_token: Option<&str>,
        sync_root: Option<&str>,
    ) -> Result<Vec<KnowledgeBaseNode>, String> {
        if e2e_fixtures_enabled() {
            return Ok(fixture_space_nodes(space_id, parent_node_token));
        }

        let settings = load_settings(&self.data_dir)?
            .ok_or_else(|| "请先在设置中心保存飞书应用配置".to_string())?;
        let (session, _) = self
            .authorized_config_for_session(&settings)
            .map_err(|r| r.validation.message)?;

        let sync_root_buf = sync_root
            .map(str::trim)
            .filter(|v| !v.is_empty())
            .and_then(|raw| resolve_sync_root_path(raw).ok());

        match list_space_source_tree_from_openapi(
            space_id,
            parent_node_token,
            &settings,
            &session,
            sync_root_buf.as_deref(),
        ) {
            Ok(nodes) => Ok(nodes),
            Err(error) => {
                let fixtures = fixture_space_nodes(space_id, parent_node_token);
                if fixtures.is_empty() {
                    Err(error)
                } else {
                    Ok(fixtures)
                }
            }
        }
    }

    // === 同步状态、预览与文件操作 ===

    pub fn get_synced_document_ids(&self, sync_root: &str) -> Vec<String> {
        let path = Path::new(sync_root);
        let manifest = load_manifest(path).unwrap_or_default();
        manifest
            .records
            .into_iter()
            .filter(|r| r.status == "success" && manifest_record_has_local_output(r))
            .map(|r| r.document_id)
            .collect()
    }

    pub fn get_document_sync_statuses(
        &self,
        sync_root: &str,
    ) -> HashMap<String, DocumentSyncStatusEntry> {
        let path = Path::new(sync_root);
        let manifest = load_manifest(path).unwrap_or_default();
        let mut result = HashMap::new();
        for record in manifest.records {
            if record.status == "success" && !manifest_record_has_local_output(&record) {
                continue;
            }
            let status = if record.status == "success" {
                "synced".to_string()
            } else {
                "failed".to_string()
            };
            let obj_type = infer_obj_type_from_manifest_record(&record);
            result.insert(
                record.document_id,
                DocumentSyncStatusEntry {
                    status,
                    last_synced_at: record.last_synced_at,
                    local_feishu_version: record.version,
                    output_path: record.output_path,
                    obj_type,
                },
            );
        }
        result
    }

    pub fn read_synced_markdown_preview(
        &self,
        sync_root: &str,
        document_id: &str,
    ) -> Result<SyncedMarkdownPreview, String> {
        let root = Path::new(sync_root);
        let manifest = load_manifest(root)?;
        let record = manifest
            .records
            .into_iter()
            .find(|r| r.document_id == document_id)
            .ok_or_else(|| "未找到该文档的同步记录".to_string())?;
        if record.status != "success" {
            return Err("该文档尚未成功同步，无法预览".to_string());
        }
        if !manifest_record_has_local_output(&record) {
            return Err("本地文件不存在，请先完成同步".to_string());
        }
        if record.output_path.to_ascii_lowercase().ends_with(".xlsx") {
            return Err("该条目为已导出的 Excel 表格（.xlsx），请右键或点击按钮用默认应用打开查看。".to_string());
        }
        let markdown = fs::read_to_string(&record.output_path).map_err(|e| e.to_string())?;
        let inline_images =
            collect_preview_inline_images(root, Path::new(&record.output_path), &markdown);
        Ok(SyncedMarkdownPreview {
            markdown,
            output_path: record.output_path,
            title: record.title,
            inline_images,
        })
    }

    pub fn remove_synced_documents(&self, req: &crate::model::RemoveSyncedDocumentsRequest) -> Result<u32, String> {
        let path = Path::new(&req.sync_root);
        let mut manifest = load_manifest(path).unwrap_or_default();
        let removed = purge_manifest_documents_for_ids(
            path,
            &mut manifest,
            &req.document_ids,
            self.use_trash_on_delete,
        )?;
        self.bump_revision();
        Ok(removed)
    }

    pub fn prepare_force_repulled_documents(
        &self,
        req: &crate::model::RemoveSyncedDocumentsRequest,
    ) -> Result<u32, String> {
        let touched = prepare_force_repulled_documents_with_mode(
            Path::new(&req.sync_root),
            &req.document_ids,
            self.use_trash_on_delete,
        )?;
        self.bump_revision();
        Ok(touched)
    }

    // === 新鲜度检测与 SQLite 元数据 ===

    pub fn check_document_freshness(
        &self,
        document_ids: &[String],
        sync_root: &str,
    ) -> Result<HashMap<String, DocumentFreshnessResult>, String> {
        if document_ids.is_empty() {
            return Ok(HashMap::new());
        }

        let settings = load_settings(&self.data_dir)?
            .ok_or_else(|| "请先在设置中心保存飞书应用配置".to_string())?;
        let (_, config) = self
            .authorized_config_for_session(&settings)
            .map_err(|r| r.validation.message)?;

        let client = FeishuOpenApiClient::new(config);
        let manifest = load_manifest(Path::new(sync_root)).unwrap_or_default();
        const FRESHNESS_DOCX_REQUEST_GAP_MS: u64 = 400;

        let mut freshness_map = HashMap::new();
        let mut gap_before_next = false;

        for document_id in document_ids {
            let local_record = manifest
                .records
                .iter()
                .find(|r| r.document_id == *document_id);

            let is_export_only = local_record
                .map(|r| r.source_signature.starts_with("export:"))
                .unwrap_or(false);

            if is_export_only {
                if let Some(record) = local_record {
                    freshness_map.insert(
                        document_id.clone(),
                        DocumentFreshnessResult {
                            status: "current".into(),
                            local_version: record.version.clone(),
                            remote_version: record.version.clone(),
                            local_update_time: record.update_time.clone(),
                            remote_update_time: record.update_time.clone(),
                            error: None,
                        },
                    );
                }
                continue;
            }

            if gap_before_next {
                thread::sleep(Duration::from_millis(FRESHNESS_DOCX_REQUEST_GAP_MS));
            }

            match client.fetch_document_summary_with_retry(document_id) {
                Ok(summary) => {
                    let (status, lv, rv, lt, rt) = if let Some(record) = local_record {
                        let st = if record.version == summary.version
                            && record.update_time == summary.update_time
                        {
                            "current"
                        } else {
                            "updated"
                        };
                        (
                            st.to_string(),
                            record.version.clone(),
                            summary.version,
                            record.update_time.clone(),
                            summary.update_time,
                        )
                    } else {
                        (
                            "new".to_string(),
                            String::new(),
                            summary.version,
                            String::new(),
                            summary.update_time,
                        )
                    };
                    freshness_map.insert(
                        document_id.clone(),
                        DocumentFreshnessResult {
                            status,
                            local_version: lv,
                            remote_version: rv,
                            local_update_time: lt,
                            remote_update_time: rt,
                            error: None,
                        },
                    );
                }
                Err(err) => {
                    freshness_map.insert(
                        document_id.clone(),
                        DocumentFreshnessResult {
                            status: "error".into(),
                            local_version: local_record
                                .map(|r| r.version.clone())
                                .unwrap_or_default(),
                            remote_version: String::new(),
                            local_update_time: local_record
                                .map(|r| r.update_time.clone())
                                .unwrap_or_default(),
                            remote_update_time: String::new(),
                            error: Some(err.to_string()),
                        },
                    );
                }
            }
            gap_before_next = true;
        }

        Ok(freshness_map)
    }

    pub fn load_freshness_metadata(
        &self,
        sync_root: &str,
    ) -> Result<HashMap<String, DocumentFreshnessResult>, String> {
        load_all_freshness_metadata(Path::new(sync_root))
    }

    pub fn save_freshness_metadata(
        &self,
        sync_root: &str,
        metadata: &HashMap<String, DocumentFreshnessResult>,
    ) -> Result<(), String> {
        save_freshness_metadata(Path::new(sync_root), metadata)
    }

    pub fn align_document_sync_versions(
        &self,
        sync_root: &str,
        metadata: &HashMap<String, DocumentFreshnessResult>,
        force: bool,
    ) -> Result<HashMap<String, DocumentFreshnessResult>, String> {
        let aligned = align_manifest_versions(Path::new(sync_root), metadata, force)?;
        self.bump_revision();
        Ok(aligned)
    }

    pub fn clear_freshness_metadata(
        &self,
        sync_root: &str,
        document_ids: &[String],
    ) -> Result<(), String> {
        clear_freshness_metadata(Path::new(sync_root), document_ids)
    }

    // === 同步任务队列 ===

    fn load_normalized_tasks(&self) -> Result<Vec<SyncTask>, String> {
        let mut tasks = load_raw_tasks(&self.data_dir)?;
        for task in &mut tasks {
            normalize_task(task)?;
        }
        Ok(tasks)
    }

    fn with_tasks<T, F>(&self, updater: F) -> Result<T, String>
    where
        F: FnOnce(&mut Vec<SyncTask>) -> Result<T, String>,
    {
        let mut tasks = self.tasks.lock().map_err(|e| e.to_string())?;
        if tasks.is_empty() {
            *tasks = self.load_normalized_tasks()?;
        }
        let result = updater(&mut tasks)?;
        save_raw_tasks(&self.data_dir, &tasks)?;
        Ok(result)
    }

    pub fn list_sync_tasks(&self) -> Result<Vec<SyncTask>, String> {
        let mut tasks = self.tasks.lock().map_err(|e| e.to_string())?;
        if tasks.is_empty() {
            *tasks = self.load_normalized_tasks()?;
        }
        Ok(tasks.clone())
    }

    pub fn create_sync_task(&self, request: CreateSyncTaskRequest) -> Result<SyncTask, String> {
        let settings = load_settings(&self.data_dir)?
            .ok_or_else(|| "请先在设置中心保存飞书应用配置".to_string())?;
        let _ = self
            .authorized_config_for_session(&settings)
            .map_err(|r| r.validation.message)?;
        let selected_sources = validate_selected_sources(&request.selected_sources)?;
        let legacy_scope = legacy_selected_scope(&selected_sources);
        let resolved_output_path = resolve_sync_root_string(&request.output_path)?;
        fs::create_dir_all(&resolved_output_path).map_err(|e| e.to_string())?;

        let task = self.with_tasks(|tasks| {
            let created_at = now_iso();
            let task = SyncTask {
                id: Uuid::new_v4().to_string(),
                name: build_task_name(&created_at),
                selected_spaces: selected_sources
                    .iter()
                    .map(|s| s.space_id.clone())
                    .collect::<HashSet<_>>()
                    .into_iter()
                    .collect(),
                selected_sources: selected_sources.clone(),
                selected_scope: legacy_scope.clone(),
                selection_summary: build_selection_summary(
                    &selected_sources,
                    legacy_scope.as_ref(),
                    None,
                ),
                output_path: resolved_output_path,
                status: "pending".into(),
                progress: 0,
                counters: SyncCounters::default(),
                lifecycle_state: "idle".into(),
                discovered_document_ids: vec![],
                errors: vec![],
                failure_summary: None,
                created_at: created_at.clone(),
                updated_at: created_at,
            };
            tasks.insert(0, task.clone());
            Ok(task)
        })?;
        self.bump_revision();
        Ok(task)
    }

    pub fn delete_sync_task(&self, task_id: &str) -> Result<(), String> {
        self.with_tasks(|tasks| {
            tasks.retain(|t| t.id != task_id);
            Ok(())
        })?;
        if let Ok(mut running) = self.running_task_ids.lock() {
            running.remove(task_id);
        }
        self.bump_revision();
        Ok(())
    }

    pub fn clear_all_sync_tasks(&self) -> Result<(), String> {
        self.with_tasks(|tasks| {
            tasks.clear();
            Ok(())
        })?;
        if let Ok(mut running) = self.running_task_ids.lock() {
            running.clear();
        }
        self.bump_revision();
        Ok(())
    }

    pub fn retry_sync_task(self: &Arc<Self>, task_id: &str) -> Result<(), String> {
        self.with_tasks(|tasks| {
            if let Some(task) = tasks.iter_mut().find(|t| t.id == task_id) {
                task.status = "pending".into();
                task.progress = 0;
                task.lifecycle_state = "preparing".into();
                task.counters.processed = 0;
                task.counters.failed = 0;
                task.counters.succeeded = 0;
                task.errors.clear();
                task.failure_summary = None;
                task.updated_at = now_iso();
            }
            Ok(())
        })?;
        self.start_sync_task(task_id)
    }

    pub fn start_sync_task(self: &Arc<Self>, task_id: &str) -> Result<(), String> {
        let settings = load_settings(&self.data_dir)?
            .ok_or_else(|| "请先在设置中心保存飞书应用配置".to_string())?;
        let _ = self
            .authorized_config_for_session(&settings)
            .map_err(|r| r.validation.message)?;

        {
            let mut running = self.running_task_ids.lock().map_err(|e| e.to_string())?;
            if !running.insert(task_id.to_string()) {
                return Ok(());
            }
        }

        let started_task = self.with_tasks(|tasks| {
            if let Some(task) = tasks.iter_mut().find(|t| t.id == task_id) {
                task.status = "syncing".into();
                task.lifecycle_state = "discovering".into();
                task.updated_at = now_iso();
                return Ok(Some(task.clone()));
            }
            Ok(None)
        })?;

        if let Some(task) = started_task {
            self.emit_event(ServiceEvent::TaskEvent {
                event_name: "sync-status-changed".into(),
                task,
            });
        }

        let svc = Arc::clone(self);
        let id = task_id.to_string();
        thread::spawn(move || svc.run_sync_worker(id));
        Ok(())
    }

    pub fn resume_sync_tasks(self: &Arc<Self>) -> Result<Vec<SyncTask>, String> {
        let settings = load_settings(&self.data_dir)?
            .ok_or_else(|| "请先在设置中心保存飞书应用配置".to_string())?;
        let _ = self
            .authorized_config_for_session(&settings)
            .map_err(|r| r.validation.message)?;

        let tasks = self.list_sync_tasks()?;
        let resumable: Vec<SyncTask> = tasks
            .into_iter()
            .filter(|t| t.status == "pending" || t.status == "syncing")
            .collect();

        for task in &resumable {
            if task.status == "syncing" {
                let _ = self.with_tasks(|all| {
                    if let Some(existing) = all.iter_mut().find(|e| e.id == task.id) {
                        existing.status = "pending".into();
                        existing.lifecycle_state = "preparing".into();
                        existing.updated_at = now_iso();
                    }
                    Ok(())
                });
            }
            let _ = self.start_sync_task(&task.id);
        }

        Ok(resumable)
    }

    fn run_sync_worker(&self, task_id: String) {
        let (selected_sources, output_root) = {
            let tasks = self.tasks.lock().expect("tasks lock");
            let found = tasks.iter().find(|t| t.id == task_id);
            let sources = found.map(effective_selected_sources);
            let root = found
                .map(|t| PathBuf::from(t.output_path.trim()))
                .unwrap_or_else(|| PathBuf::from("."));
            (sources, root)
        };

        let selected_scope = selected_sources
            .as_ref()
            .and_then(|s| legacy_selected_scope(s));

        let settings = load_settings(&self.data_dir).ok().flatten();
        let (documents, discovery_error) = match settings.as_ref() {
            Some(s) => match self.authorized_config_for_session(s) {
                Ok((session, _)) => match selected_sources.as_ref() {
                    Some(sources) if !sources.is_empty() => {
                        match discover_documents_from_sources(sources, s, &session, &output_root) {
                            Ok(docs) => (docs, None),
                            Err(err) => (
                                vec![],
                                Some(SyncRunError {
                                    document_id: String::new(),
                                    title: String::new(),
                                    category: if is_auth_related_message(&err) {
                                        "auth".into()
                                    } else {
                                        "discovery".into()
                                    },
                                    message: err,
                                }),
                            ),
                        }
                    }
                    _ => (
                        vec![],
                        Some(SyncRunError {
                            document_id: String::new(),
                            title: String::new(),
                            category: "discovery".into(),
                            message: "请先选择一个同步范围。".into(),
                        }),
                    ),
                },
                Err(res) => (
                    vec![],
                    Some(SyncRunError {
                        document_id: String::new(),
                        title: String::new(),
                        category: "auth".into(),
                        message: res.validation.message,
                    }),
                ),
            },
            None => (
                vec![],
                Some(SyncRunError {
                    document_id: String::new(),
                    title: String::new(),
                    category: "auth".into(),
                    message: "请先完成飞书配置并重新登录。".into(),
                }),
            ),
        };

        if documents.is_empty() {
            let finished = self
                .with_tasks(|tasks| {
                    if let Some(task) = tasks.iter_mut().find(|t| t.id == task_id) {
                        task.selected_sources = selected_sources.clone().unwrap_or_default();
                        task.selected_scope = selected_scope.clone();
                        task.selection_summary = build_selection_summary(
                            &task.selected_sources,
                            task.selected_scope.as_ref(),
                            (task.counters.total > 0).then_some(task.counters.total),
                        );
                        task.progress = 100;
                        task.counters.total = task.counters.total.max(1);
                        task.counters.processed = task.counters.total;
                        if let Some(err) = discovery_error.clone() {
                            task.counters.failed = 1;
                            task.counters.succeeded = 0;
                            task.errors = vec![err];
                        }
                        task.failure_summary = build_failure_summary(&task.errors);
                        task.status = if task.errors.is_empty() {
                            "completed".into()
                        } else {
                            "partial-failed".into()
                        };
                        task.lifecycle_state = task.status.clone();
                        task.updated_at = now_iso();
                        return Ok(Some(task.clone()));
                    }
                    Ok(None)
                })
                .ok()
                .flatten();

            if let Some(task) = finished {
                let ev = if task.errors.is_empty() {
                    "sync-task-completed"
                } else {
                    "sync-task-failed"
                };
                self.emit_event(ServiceEvent::TaskEvent {
                    event_name: ev.into(),
                    task,
                });
            }
            if let Ok(mut r) = self.running_task_ids.lock() {
                r.remove(&task_id);
            }
            return;
        }

        let mut manifest = load_manifest(&output_root).unwrap_or_default();
        let mut queued = Vec::new();
        let mut skipped = Vec::new();
        for doc in documents {
            if is_document_unchanged(&doc, &output_root, &manifest) {
                skipped.push(doc);
            } else {
                queued.push(doc);
            }
        }

        let total_docs = (queued.len() + skipped.len()).max(1) as u32;
        let skipped_count = skipped.len() as u32;

        let progress_snapshot = self
            .with_tasks(|tasks| {
                if let Some(task) = tasks.iter_mut().find(|t| t.id == task_id) {
                    task.selected_sources = selected_sources.clone().unwrap_or_default();
                    task.selected_scope = selected_scope.clone();
                    task.counters.total = total_docs;
                    task.counters.processed = skipped_count;
                    task.counters.skipped = skipped_count;
                    task.counters.failed = 0;
                    task.counters.succeeded = 0;
                    task.progress = calculate_task_progress(skipped_count, total_docs);
                    task.lifecycle_state = "syncing".into();
                    task.selection_summary = build_selection_summary(
                        &task.selected_sources,
                        task.selected_scope.as_ref(),
                        Some(total_docs),
                    );
                    task.discovered_document_ids = queued
                        .iter()
                        .chain(skipped.iter())
                        .map(|d| d.document_id.clone())
                        .collect();
                    task.updated_at = now_iso();
                    return Ok(Some(task.clone()));
                }
                Ok(None)
            })
            .ok()
            .flatten();

        if let Some(task) = progress_snapshot {
            self.emit_event(ServiceEvent::TaskEvent {
                event_name: "sync-progress".into(),
                task,
            });
        }

        if queued.is_empty() {
            let finished = self
                .with_tasks(|tasks| {
                    if let Some(task) = tasks.iter_mut().find(|t| t.id == task_id) {
                        task.progress = 100;
                        task.status = "completed".into();
                        task.lifecycle_state = "completed".into();
                        task.updated_at = now_iso();
                        return Ok(Some(task.clone()));
                    }
                    Ok(None)
                })
                .ok()
                .flatten();
            if let Some(task) = finished {
                self.emit_event(ServiceEvent::TaskEvent {
                    event_name: "sync-task-completed".into(),
                    task,
                });
            }
            if let Ok(mut r) = self.running_task_ids.lock() {
                r.remove(&task_id);
            }
            return;
        }

        let auth_config: Result<(String, Option<FeishuOpenApiConfig>), String> =
            match settings.as_ref() {
                Some(s) => match self.authorized_config_for_session(s) {
                    Ok((session, cfg)) => {
                        let _ = save_user_session(&self.data_dir, &session);
                        Ok((configured_mcp_server_name(Some(s)), Some(cfg)))
                    }
                    Err(res) => Err(res.validation.message),
                },
                None => Err("请先完成飞书配置并重新登录。".into()),
            };

        let (mcp_server_name, openapi_config) = match auth_config {
            Ok(pair) => pair,
            Err(msg) => {
                let failed = self
                    .with_tasks(|tasks| {
                        if let Some(task) = tasks.iter_mut().find(|t| t.id == task_id) {
                            task.counters.failed = task.counters.total;
                            task.counters.processed = task.counters.total;
                            task.progress = 100;
                            task.errors.push(SyncRunError {
                                document_id: String::new(),
                                title: String::new(),
                                category: "auth".into(),
                                message: msg,
                            });
                            task.failure_summary = build_failure_summary(&task.errors);
                            task.status = "partial-failed".into();
                            task.lifecycle_state = "partial-failed".into();
                            task.updated_at = now_iso();
                            return Ok(Some(task.clone()));
                        }
                        Ok(None)
                    })
                    .ok()
                    .flatten();
                if let Some(task) = failed {
                    self.emit_event(ServiceEvent::TaskEvent {
                        event_name: "sync-task-failed".into(),
                        task,
                    });
                }
                if let Ok(mut r) = self.running_task_ids.lock() {
                    r.remove(&task_id);
                }
                return;
            }
        };

        let image_dir_name = configured_image_dir_name(settings.as_ref());

        for (idx, document) in queued.iter().enumerate() {
            let step = (idx + 1) as u32;
            let use_export = uses_export_download(document, openapi_config.is_some());
            let result = if document.cleanup_local_only {
                purge_manifest_documents_for_ids(
                    &output_root,
                    &mut manifest,
                    std::slice::from_ref(&document.document_id),
                    self.use_trash_on_delete,
                )
                .map(|_| None)
                .map_err(|message| SyncPipelineError {
                    stage: "filesystem".into(),
                    message,
                })
            } else if use_export {
                let cfg = openapi_config
                    .as_ref()
                    .expect("export download requires OpenAPI config");
                sync_document_via_export(document, &output_root, cfg, &manifest).map(Some)
            } else {
                sync_document_content(
                    document,
                    &output_root,
                    &image_dir_name,
                    &mcp_server_name,
                    openapi_config.as_ref(),
                    &manifest,
                )
                .map(|(_, record)| Some(record))
            };

            let step_snapshot = self
                .with_tasks(|tasks| {
                    if let Some(task) = tasks.iter_mut().find(|t| t.id == task_id) {
                        task.counters.processed = task.counters.skipped + step;
                        // 根治 F-06：按 processed / total 计算进度，包含已跳过文档
                        task.progress =
                            calculate_task_progress(task.counters.processed, task.counters.total);
                        match result {
                            Ok(Some(record)) => upsert_manifest_record(&mut manifest, record),
                            Ok(None) => {}
                            Err(err) => {
                                task.counters.failed = task.counters.failed.saturating_add(1);
                                let mut run_err = classify_pipeline_failure(err);
                                run_err.document_id = document.document_id.clone();
                                run_err.title = document.title.clone();
                                task.errors.push(run_err);
                            }
                        }
                        task.counters.succeeded = task
                            .counters
                            .processed
                            .saturating_sub(task.counters.skipped + task.counters.failed);
                        task.failure_summary = build_failure_summary(&task.errors);
                        task.updated_at = now_iso();
                        return Ok(Some(task.clone()));
                    }
                    Ok(None)
                })
                .ok()
                .flatten();

            let _ = save_manifest(&output_root, &manifest);
            if let Some(task) = step_snapshot {
                self.emit_event(ServiceEvent::TaskEvent {
                    event_name: "sync-progress".into(),
                    task,
                });
            }
        }

        let finished = self
            .with_tasks(|tasks| {
                if let Some(task) = tasks.iter_mut().find(|t| t.id == task_id) {
                    task.progress = 100;
                    task.status = if task.errors.is_empty() {
                        "completed".into()
                    } else {
                        "partial-failed".into()
                    };
                    task.lifecycle_state = task.status.clone();
                    task.failure_summary = build_failure_summary(&task.errors);
                    task.updated_at = now_iso();
                    return Ok(Some(task.clone()));
                }
                Ok(None)
            })
            .ok()
            .flatten();

        if let Some(task) = finished {
            let ev = if task.errors.is_empty() {
                "sync-task-completed"
            } else {
                "sync-task-failed"
            };
            self.emit_event(ServiceEvent::TaskEvent {
                event_name: ev.into(),
                task,
            });
        }

        if let Ok(mut r) = self.running_task_ids.lock() {
            r.remove(&task_id);
        }
    }

    // === 系统集成与右键菜单辅助动作（双宿共用，强制 Stdio::null()） ===

    pub fn open_workspace_folder(&self, path: &str) -> Result<(), String> {
        open_with_default_app(Path::new(path))
    }

    pub fn open_in_explorer(&self, path: &str) -> Result<(), String> {
        open_in_explorer(Path::new(path))
    }

    pub fn reveal_in_explorer(&self, path: &str) -> Result<(), String> {
        reveal_in_explorer(Path::new(path))
    }

    pub fn open_in_terminal(&self, path: &str) -> Result<(), String> {
        open_in_terminal(Path::new(path))
    }

    pub fn open_external_url(&self, url: &str) -> Result<(), String> {
        open_external_url(url)
    }

    pub fn build_online_url(
        &self,
        kind: &str,
        obj_type: &str,
        node_token: Option<&str>,
        document_id: Option<&str>,
    ) -> Option<String> {
        build_feishu_online_url(kind, obj_type, node_token, document_id)
    }
}

// === 内部纯辅助函数 ===

fn validate_settings_for_connection(settings: &AppSettings) -> Result<(), String> {
    if settings.app_id.trim().is_empty() {
        return Err("请先填写 App ID".into());
    }
    if settings.app_secret.trim().is_empty() {
        return Err("请先填写 App Secret".into());
    }
    if settings.endpoint.trim().is_empty() {
        return Err("请先填写 OpenAPI Endpoint".into());
    }
    Ok(())
}

pub fn build_authorize_url(settings: &AppSettings, redirect_uri: &str) -> Result<String, String> {
    validate_settings_for_connection(settings)?;
    let redirect_uri = urlencoding::encode(redirect_uri);
    let state = urlencoding::encode("desktop-login");
    let scope = urlencoding::encode(
        "docs:doc docs:document.media:download docs:document:export docx:document drive:drive drive:file drive:file:download offline_access",
    );
    Ok(format!(
        "https://passport.feishu.cn/suite/passport/oauth/authorize?client_id={}&redirect_uri={}&response_type=code&scope={}&state={}",
        settings.app_id, redirect_uri, scope, state
    ))
}

fn token_expiring(expires_at: i64) -> bool {
    expires_at <= now_epoch_seconds() + 300
}

fn build_session_from_token(token: FeishuOAuthTokenInfo, user: UserInfo) -> StoredUserSession {
    let now = now_epoch_seconds();
    StoredUserSession {
        access_token: token.access_token,
        refresh_token: token.refresh_token,
        access_token_expires_at: now + token.expires_in.max(0),
        refresh_token_expires_at: now + token.refresh_expires_in.max(0),
        scope: (!token.scope.trim().is_empty()).then_some(token.scope),
        user,
    }
}

fn refresh_session(
    settings: &AppSettings,
    session: &StoredUserSession,
) -> Result<StoredUserSession, String> {
    if session.refresh_token_expires_at <= now_epoch_seconds() {
        return Err("当前登录会话已过期，请重新授权。".into());
    }
    let token = refresh_user_access_token(
        &settings.app_id,
        &settings.app_secret,
        &session.refresh_token,
    )
    .map_err(|err| err.to_string())?;
    let user = fetch_user_info(&settings.endpoint, &token.access_token)
        .map_err(|err| err.to_string())?;
    Ok(build_session_from_token(
        token,
        UserInfo {
            name: user.name,
            avatar: user.avatar,
            email: user.email,
            user_id: user.user_id,
        },
    ))
}

fn configured_space_ids(settings: &AppSettings) -> Option<Vec<String>> {
    settings
        .wiki_space_ids
        .as_ref()
        .map(|value| {
            value
                .split(',')
                .map(|item| item.trim().to_string())
                .filter(|item| !item.is_empty())
                .collect::<Vec<_>>()
        })
        .filter(|items| !items.is_empty())
}

fn build_validation(
    status: &str,
    usable: bool,
    message: impl Into<String>,
    diagnostics: Option<String>,
    spaces_loaded: bool,
) -> ConnectionValidation {
    ConnectionValidation {
        status: status.to_string(),
        usable,
        message: message.into(),
        diagnostics,
        spaces_loaded,
    }
}

fn build_connected_result(
    user: UserInfo,
    spaces: Vec<KnowledgeBaseSpace>,
    message: impl Into<String>,
    diagnostics: Option<String>,
) -> ConnectionCheckResult {
    ConnectionCheckResult {
        user: Some(user),
        spaces,
        validation: build_validation("connected-with-spaces", true, message, diagnostics, true),
    }
}

fn build_empty_connected_result(
    user: UserInfo,
    message: impl Into<String>,
    diagnostics: Option<String>,
) -> ConnectionCheckResult {
    ConnectionCheckResult {
        user: Some(user),
        spaces: vec![],
        validation: build_validation("connected-no-spaces", true, message, diagnostics, true),
    }
}

fn build_not_signed_in_result(message: impl Into<String>) -> ConnectionCheckResult {
    ConnectionCheckResult {
        user: None,
        spaces: vec![],
        validation: build_validation("not-signed-in", false, message, None, false),
    }
}

fn build_session_expired_result(message: impl Into<String>) -> ConnectionCheckResult {
    ConnectionCheckResult {
        user: None,
        spaces: vec![],
        validation: build_validation("session-expired", false, message, None, false),
    }
}

fn build_reauthorization_required_result(
    message: impl Into<String>,
    diagnostics: Option<String>,
) -> ConnectionCheckResult {
    ConnectionCheckResult {
        user: None,
        spaces: vec![],
        validation: build_validation("reauthorization-required", false, message, diagnostics, false),
    }
}

fn to_knowledge_base_spaces(spaces: Vec<(String, String)>) -> Vec<KnowledgeBaseSpace> {
    let first_id = spaces.first().map(|(id, _)| id.clone());
    spaces
        .into_iter()
        .map(|(id, name)| KnowledgeBaseSpace {
            selected: first_id.as_deref() == Some(id.as_str()),
            id,
            name,
        })
        .collect()
}

fn is_permission_error(message: &str) -> bool {
    let normalized = message.to_lowercase();
    [
        "permission",
        "forbidden",
        "scope",
        "unauthorized",
        "permission denied",
        "access denied",
        "无权限",
        "权限",
    ]
    .iter()
    .any(|keyword| normalized.contains(keyword))
}

fn classify_discovery_error(error: &McpError, context: &str) -> ConnectionValidation {
    let diagnostics = Some(format!("{context}: {error}"));
    if is_permission_error(&error.to_string()) {
        return build_validation(
            "permission-denied",
            false,
            "连接已建立，但缺少知识库读取权限。请确认应用具备 wiki 读取权限，并已被加入目标知识空间。",
            diagnostics,
            false,
        );
    }
    match error {
        McpError::Transport(_) => build_validation(
            "request-failed",
            false,
            "知识空间加载失败，请检查 Endpoint、网络连通性和飞书接口状态后重试。",
            diagnostics,
            false,
        ),
        McpError::InvalidResponse(_) => build_validation(
            "unexpected-response",
            false,
            "知识空间接口返回了当前应用无法识别的响应格式，请检查接口兼容性。",
            diagnostics,
            false,
        ),
    }
}

fn probe_configured_spaces(
    client: &FeishuOpenApiClient,
    space_ids: &[String],
) -> Result<Vec<KnowledgeBaseSpace>, McpError> {
    let mut accessible = Vec::new();
    let mut last_error: Option<McpError> = None;

    for space_id in space_ids {
        match client.list_child_nodes(space_id, None) {
            Ok(_) => accessible.push(space_id.clone()),
            Err(error) => {
                logging::warn(
                    "probe_configured_spaces",
                    &format!("space_id={space_id}, error={error}"),
                );
                last_error = Some(error);
            }
        }
    }

    if accessible.is_empty() {
        return Err(last_error.unwrap_or_else(|| {
            McpError::InvalidResponse("Configured Wiki Space IDs are not accessible".into())
        }));
    }

    Ok(to_knowledge_base_spaces(
        accessible
            .into_iter()
            .map(|space_id| {
                let name = if space_id.chars().count() > 12 {
                    format!("知识空间 {}", &space_id[..12])
                } else {
                    format!("知识空间 {space_id}")
                };
                (space_id, name)
            })
            .collect(),
    ))
}

fn effective_selected_sources(task: &SyncTask) -> Vec<SelectedSyncScope> {
    if !task.selected_sources.is_empty() {
        return normalize_selected_sources(&task.selected_sources);
    }
    task.selected_scope.clone().into_iter().collect()
}

fn normalize_task(task: &mut SyncTask) -> Result<(), String> {
    task.created_at = normalize_timestamp_string(&task.created_at);
    task.updated_at = normalize_timestamp_string(&task.updated_at);
    if task.name.contains("SystemTime") {
        task.name = build_task_name(&task.created_at);
    }
    let selected_sources = if task.selected_sources.is_empty() {
        task.selected_scope.clone().into_iter().collect::<Vec<_>>()
    } else {
        task.selected_sources.clone()
    };
    task.selected_sources = normalize_selected_sources(&selected_sources);
    if task.selected_scope.is_none() {
        task.selected_scope = legacy_selected_scope(&task.selected_sources);
    }
    task.selection_summary = task.selection_summary.clone().or_else(|| {
        build_selection_summary(
            &task.selected_sources,
            task.selected_scope.as_ref(),
            (task.counters.total > 0).then_some(task.counters.total),
        )
    });
    if !Path::new(&task.output_path).is_absolute() {
        task.output_path = resolve_sync_root_string(&task.output_path)?;
    }
    if task.selected_spaces.is_empty() {
        let mut unique_spaces = Vec::new();
        for source in &task.selected_sources {
            if !unique_spaces.contains(&source.space_id) {
                unique_spaces.push(source.space_id.clone());
            }
        }
        if unique_spaces.is_empty() {
            if let Some(scope) = task.selected_scope.as_ref() {
                unique_spaces.push(scope.space_id.clone());
            }
        }
        task.selected_spaces = unique_spaces;
    }
    task.failure_summary = build_failure_summary(&task.errors);
    task.counters.failed = task.errors.len() as u32;
    task.counters.succeeded = task
        .counters
        .processed
        .saturating_sub(task.counters.skipped + task.counters.failed);
    Ok(())
}

fn configured_mcp_server_name(settings: Option<&AppSettings>) -> String {
    settings
        .map(|s| s.mcp_server_name.trim())
        .filter(|v| !v.is_empty())
        .unwrap_or("user-feishu-mcp")
        .to_string()
}

fn configured_image_dir_name(settings: Option<&AppSettings>) -> String {
    settings
        .map(|s| s.image_dir_name.trim())
        .filter(|v| !v.is_empty())
        .unwrap_or("_assets")
        .to_string()
}

fn classify_pipeline_failure(error: SyncPipelineError) -> SyncRunError {
    let category = if is_auth_related_message(&error.message) {
        "auth".to_string()
    } else {
        error.stage
    };
    SyncRunError {
        document_id: String::new(),
        title: String::new(),
        category,
        message: error.message,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::feishu::FeishuWikiNode;
    use crate::model::{ManifestRecord, SyncManifest, SyncSourceDocument};
    use crate::service::fixtures::fixture_documents_for_sources;
    use crate::service::tree::{
        build_sync_document_from_wiki_node, is_expandable_node, node_kind_from_obj_type,
        wiki_node_has_discovery_metadata,
    };
    use crate::storage::resolve_sync_root_from_base;
    use crate::sync::expected_output_path;

    fn sample_user() -> UserInfo {
        UserInfo {
            name: "测试用户".into(),
            avatar: None,
            email: None,
            user_id: Some("ou_test".into()),
        }
    }

    fn sample_space(id: &str, name: &str) -> KnowledgeBaseSpace {
        KnowledgeBaseSpace {
            id: id.into(),
            name: name.into(),
            selected: false,
        }
    }

    fn sample_document_scope(
        space_id: &str,
        space_name: &str,
        document_id: &str,
        title: &str,
    ) -> SelectedSyncScope {
        SelectedSyncScope {
            kind: "document".into(),
            space_id: space_id.into(),
            space_name: space_name.into(),
            title: title.into(),
            display_path: format!("{space_name} / {title}"),
            node_token: Some(format!("node-{document_id}")),
            document_id: Some(document_id.into()),
            path_segments: vec![title.into()],
            includes_descendants: false,
            obj_type: "docx".into(),
        }
    }

    fn sample_folder_scope(
        space_id: &str,
        space_name: &str,
        node_token: &str,
        title: &str,
    ) -> SelectedSyncScope {
        SelectedSyncScope {
            kind: "folder".into(),
            space_id: space_id.into(),
            space_name: space_name.into(),
            title: title.into(),
            display_path: format!("{space_name} / {title}"),
            node_token: Some(node_token.into()),
            document_id: None,
            path_segments: vec![title.into()],
            includes_descendants: false,
            obj_type: "folder".into(),
        }
    }

    fn sample_space_scope(space_id: &str, space_name: &str) -> SelectedSyncScope {
        SelectedSyncScope {
            kind: "space".into(),
            space_id: space_id.into(),
            space_name: space_name.into(),
            title: space_name.into(),
            display_path: space_name.into(),
            node_token: None,
            document_id: None,
            path_segments: vec![],
            includes_descendants: true,
            obj_type: String::new(),
        }
    }

    #[test]
    fn false_negative_preflight_can_recover_when_spaces_are_accessible() {
        let recovered = build_connected_result(
            sample_user(),
            vec![sample_space("space-a", "研发知识库")],
            "已通过配置的 Wiki Space IDs 验证到可访问的知识空间。",
            Some("fallback".into()),
        );
        assert_eq!(recovered.validation.status, "connected-with-spaces");
        assert!(recovered.validation.usable);
        assert_eq!(recovered.spaces.len(), 1);
    }

    #[test]
    fn permission_and_invalid_response_errors_are_classified() {
        let perm = classify_discovery_error(
            &McpError::Transport("List spaces request failed: permission denied".into()),
            "list_spaces",
        );
        assert_eq!(perm.status, "permission-denied");
        assert!(!perm.usable);

        let invalid = classify_discovery_error(
            &McpError::InvalidResponse("Space list missing items".into()),
            "list_spaces",
        );
        assert_eq!(invalid.status, "unexpected-response");
        assert!(!invalid.usable);
    }

    #[test]
    fn empty_connected_and_signed_out_results() {
        let empty = build_empty_connected_result(sample_user(), "无空间", None);
        assert_eq!(empty.validation.status, "connected-no-spaces");
        assert!(empty.validation.usable);

        let signed_out = build_not_signed_in_result("未登录");
        assert_eq!(signed_out.validation.status, "not-signed-in");
        assert!(!signed_out.validation.usable);
    }

    #[test]
    fn validates_same_space_multi_doc_and_rejects_cross_space_mixed_selection() {
        let valid = validate_selected_sources(&[
            sample_document_scope("kb-eng", "研发知识库", "doc-a", "A"),
            sample_document_scope("kb-eng", "研发知识库", "doc-b", "B"),
            sample_document_scope("kb-eng", "研发知识库", "doc-a", "A"),
        ])
        .expect("same space valid");
        assert_eq!(valid.len(), 2);

        let err = validate_selected_sources(&[
            sample_document_scope("kb-eng", "研发知识库", "doc-a", "A"),
            sample_document_scope("kb-product", "产品知识库", "doc-b", "B"),
        ])
        .expect_err("cross space mixed rejected");
        assert_eq!(err, "一次只能在同一知识库内组合选择目录或文档。");
    }

    #[test]
    fn f02_allows_multi_space_whole_kb_selection() {
        let valid = validate_selected_sources(&[
            sample_space_scope("kb-eng", "研发知识库"),
            sample_space_scope("kb-product", "产品知识库"),
            sample_space_scope("kb-ops", "运维知识库"),
        ])
        .expect("multi-space whole KB sync should be allowed (F-02)");
        assert_eq!(valid.len(), 3);
        let summary = build_selection_summary(&valid, None, Some(12)).unwrap();
        assert_eq!(summary.space_name, "全部知识库");
        assert_eq!(summary.root_count, 3);
        assert_eq!(summary.document_count, 12);
    }

    #[test]
    fn f01_builds_valid_feishu_online_urls_for_sheet_bitable_and_wiki() {
        // Wiki 节点无论 sheet/bitable/docx 统一优先走 /wiki/<node_token>，彻底根治表格打开“页面不存在”
        assert_eq!(
            build_feishu_online_url("bitable", "sheet", Some("wikcnSheet123"), Some("shtcn999"))
                .as_deref(),
            Some("https://feishu.cn/wiki/wikcnSheet123")
        );
        assert_eq!(
            build_feishu_online_url("bitable", "bitable", Some("wikcnBase123"), Some("bascn999"))
                .as_deref(),
            Some("https://feishu.cn/wiki/wikcnBase123")
        );
        // 无 node_token 时按真实 obj_type 精准分流
        assert_eq!(
            build_feishu_online_url("bitable", "sheet", None, Some("shtcn999")).as_deref(),
            Some("https://feishu.cn/sheets/shtcn999")
        );
        assert_eq!(
            build_feishu_online_url("bitable", "bitable", None, Some("bascn999")).as_deref(),
            Some("https://feishu.cn/base/bascn999")
        );
        assert_eq!(
            build_feishu_online_url("document", "docx", None, Some("doxcn999")).as_deref(),
            Some("https://feishu.cn/docx/doxcn999")
        );
    }

    #[test]
    fn f06_progress_math_includes_skipped_docs_and_reaches_100() {
        assert_eq!(calculate_task_progress(5, 10), 50);
        assert_eq!(calculate_task_progress(10, 10), 100);
        // 8 skipped + 2 synced = 10 processed / 10 total => 100%
        assert_eq!(calculate_task_progress(8 + 2, 10), 100);
    }

    #[test]
    fn normalizes_overlapping_folder_and_document_selection() {
        let selected = validate_selected_sources(&[
            sample_folder_scope("kb-product", "产品知识库", "product-library", "方案库"),
            SelectedSyncScope {
                display_path: "产品知识库 / 方案库 / Product Overview".into(),
                path_segments: vec!["方案库".into(), "Product Overview".into()],
                ..sample_document_scope(
                    "kb-product",
                    "产品知识库",
                    "doc-product-overview",
                    "Product Overview",
                )
            },
        ])
        .expect("valid");
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].kind, "folder");
    }

    #[test]
    fn normalizes_legacy_system_time_and_relative_sync_root() {
        let normalized = normalize_timestamp_string("SystemTime { intervals: 134190038946973727 }");
        assert!(chrono::DateTime::parse_from_rfc3339(&normalized).is_ok());

        let resolved =
            resolve_sync_root_from_base(Path::new("C:/Users/test/Documents"), "./synced-docs")
                .expect("resolve");
        assert_eq!(
            resolved.to_string_lossy().replace('\\', "/"),
            "C:/Users/test/Documents/synced-docs"
        );
    }

    #[test]
    fn fixture_tree_and_discovery_preserve_obj_type() {
        let root_nodes = fixture_space_nodes("kb-product", None);
        assert_eq!(root_nodes.len(), 1);
        assert!(root_nodes[0].children.is_empty());

        let docs = fixture_documents_for_sources(&[sample_folder_scope(
            "kb-product",
            "产品知识库",
            "product-library",
            "方案库",
        )]);
        assert_eq!(docs.len(), 4);
        assert_eq!(docs[3].obj_type, "bitable");

        let ops_nodes = fixture_space_nodes("kb-ops", Some("ops-runbooks"));
        assert_eq!(ops_nodes[0].obj_type, "sheet");
    }

    #[test]
    fn wiki_node_metadata_and_kind_classification() {
        let node = FeishuWikiNode {
            space_id: "kb-product".into(),
            node_token: "node-1".into(),
            obj_token: "doc-1".into(),
            obj_type: "docx".into(),
            title: "Doc".into(),
            has_child: false,
            version: "v3".into(),
            update_time: "2026-03-27T11:00:00Z".into(),
        };
        assert!(wiki_node_has_discovery_metadata(&node));
        let doc = build_sync_document_from_wiki_node("产品知识库", &["Doc".into()], &node);
        assert_eq!(doc.version, "v3");

        let ts_node = FeishuWikiNode {
            version: "1773111360".into(),
            update_time: "1773111360".into(),
            ..node
        };
        assert!(!wiki_node_has_discovery_metadata(&ts_node));

        assert_eq!(node_kind_from_obj_type("sheet", false), "bitable");
        assert!(!is_expandable_node("bitable", true));
    }

    #[test]
    fn unchanged_check_and_export_detection() {
        let dir = tempfile::tempdir().expect("tempdir");
        let document = SyncSourceDocument {
            document_id: "doc-1".into(),
            space_id: "kb-product".into(),
            space_name: "产品知识库".into(),
            node_token: "n1".into(),
            title: "T".into(),
            version: "v2".into(),
            update_time: "u2".into(),
            path_segments: vec!["A".into(), "B".into()],
            source_path: "产品知识库/A/B".into(),
            obj_type: "docx".into(),
            cleanup_local_only: false,
        };
        let out = expected_output_path(dir.path(), &document);
        fs::create_dir_all(out.parent().unwrap()).unwrap();
        fs::write(&out, b"body").unwrap();

        let manifest = SyncManifest {
            records: vec![ManifestRecord {
                document_id: "doc-1".into(),
                space_id: "kb-product".into(),
                space_name: "产品知识库".into(),
                node_token: "n1".into(),
                title: "T".into(),
                version: "v1".into(),
                update_time: "u1".into(),
                source_path: "产品知识库/A/B".into(),
                path_segments: vec!["A".into(), "B".into()],
                output_path: out.to_string_lossy().to_string(),
                content_hash: "h".into(),
                source_signature: String::new(),
                status: "success".into(),
                image_assets: vec![],
                last_synced_at: "2026-04-02T00:00:00Z".into(),
            }],
        };
        assert!(is_document_unchanged(&document, dir.path(), &manifest));

        let sheet_doc = SyncSourceDocument {
            obj_type: "sheet".into(),
            ..document
        };
        assert!(uses_export_download(&sheet_doc, true));
        assert!(!uses_export_download(&sheet_doc, false));
    }

    #[test]
    fn f03_and_f04_status_exposes_xlsx_path_and_cleanup_deletes_root_assets_safely() {
        let data_dir = tempfile::tempdir().expect("data");
        let sync_dir = tempfile::tempdir().expect("sync");
        let svc = FeishuSyncService::open_for_test(data_dir.path().to_path_buf());

        let nested_md = sync_dir.path().join("KB").join("Sub").join("Doc.md");
        let nested_xlsx = sync_dir.path().join("KB").join("Table.xlsx");
        let shared_asset = sync_dir.path().join("_assets").join("shared.png");
        let unique_asset = sync_dir.path().join("_assets").join("unique.png");
        fs::create_dir_all(nested_md.parent().unwrap()).unwrap();
        fs::create_dir_all(shared_asset.parent().unwrap()).unwrap();
        fs::write(&nested_md, b"# Doc\n![img](../../_assets/unique.png)").unwrap();
        fs::write(&nested_xlsx, b"xlsx-bytes").unwrap();
        fs::write(&shared_asset, b"\x89PNG").unwrap();
        fs::write(&unique_asset, b"\x89PNG").unwrap();

        let manifest = SyncManifest {
            records: vec![
                ManifestRecord {
                    document_id: "doc-nested".into(),
                    space_id: "kb".into(),
                    space_name: "KB".into(),
                    node_token: "n1".into(),
                    title: "Doc".into(),
                    version: "1".into(),
                    update_time: "t1".into(),
                    source_path: "KB/Sub/Doc".into(),
                    path_segments: vec!["Sub".into(), "Doc".into()],
                    output_path: nested_md.to_string_lossy().to_string(),
                    content_hash: "h1".into(),
                    source_signature: "sig".into(),
                    status: "success".into(),
                    image_assets: vec!["_assets/unique.png".into(), "_assets/shared.png".into()],
                    last_synced_at: "2026-04-02T00:00:00Z".into(),
                },
                ManifestRecord {
                    document_id: "doc-other".into(),
                    space_id: "kb".into(),
                    space_name: "KB".into(),
                    node_token: "n2".into(),
                    title: "Table".into(),
                    version: "2".into(),
                    update_time: "t2".into(),
                    source_path: "KB/Table".into(),
                    path_segments: vec!["Table".into()],
                    output_path: nested_xlsx.to_string_lossy().to_string(),
                    content_hash: "h2".into(),
                    source_signature: "export:xlsx".into(),
                    status: "success".into(),
                    image_assets: vec!["_assets/shared.png".into()],
                    last_synced_at: "2026-04-02T00:00:00Z".into(),
                },
            ],
        };
        save_manifest(sync_dir.path(), &manifest).unwrap();

        // F-03: 状态返回真实 .xlsx 路径与 obj_type
        let statuses = svc.get_document_sync_statuses(sync_dir.path().to_str().unwrap());
        let table_status = statuses.get("doc-other").expect("table status");
        assert!(table_status.output_path.ends_with(".xlsx"));
        assert_eq!(table_status.obj_type, "sheet");

        // F-07: 预览携带 inline_images
        let preview = svc
            .read_synced_markdown_preview(sync_dir.path().to_str().unwrap(), "doc-nested")
            .expect("preview");
        assert!(preview.inline_images.contains_key("../../_assets/unique.png"));

        // F-04: 删除嵌套文档时正确清理 sync_root/_assets/unique.png，同时保留被 doc-other 引用的 shared.png
        let removed = svc
            .remove_synced_documents(&crate::model::RemoveSyncedDocumentsRequest {
                sync_root: sync_dir.path().to_string_lossy().to_string(),
                document_ids: vec!["doc-nested".into()],
            })
            .expect("remove");
        assert_eq!(removed, 1);
        assert!(!nested_md.exists());
        assert!(!unique_asset.exists());
        assert!(shared_asset.exists());
    }

    #[test]
    fn settings_never_expose_secret_and_support_keep_existing_secret() {
        let data_dir = tempfile::tempdir().expect("data");
        let svc = FeishuSyncService::open_for_test(data_dir.path().to_path_buf());

        let pub1 = svc
            .save_app_settings(SaveAppSettingsRequest {
                app_id: "cli_123".into(),
                app_secret: "super-secret-xyz".into(),
                keep_existing_secret: false,
                endpoint: "https://open.feishu.cn/open-apis".into(),
                sync_root: "./synced-docs".into(),
                mcp_server_name: "user-feishu-mcp".into(),
                image_dir_name: "_assets".into(),
                wiki_space_ids: None,
            })
            .expect("save1");
        assert!(pub1.has_app_secret);

        let serialized = serde_json::to_string(&pub1).unwrap();
        assert!(!serialized.contains("super-secret-xyz"));

        // 留空 app_secret + keep_existing_secret=true 保持原密钥不变
        let pub2 = svc
            .save_app_settings(SaveAppSettingsRequest {
                app_id: "cli_123".into(),
                app_secret: String::new(),
                keep_existing_secret: true,
                endpoint: "https://open.feishu.cn/open-apis".into(),
                sync_root: "./custom-docs".into(),
                mcp_server_name: "user-feishu-mcp".into(),
                image_dir_name: "_assets".into(),
                wiki_space_ids: Some("sp1".into()),
            })
            .expect("save2");
        assert!(pub2.has_app_secret);
        let stored = load_settings(data_dir.path()).unwrap().unwrap();
        assert_eq!(stored.app_secret, "super-secret-xyz");
        assert_eq!(stored.sync_root, "./custom-docs");
    }

    #[test]
    fn prepare_force_repull_removes_file_assets_and_wiki_child_dir() {
        let data_dir = tempfile::tempdir().expect("data");
        let sync_dir = tempfile::tempdir().expect("sync");
        let svc = FeishuSyncService::open_for_test(data_dir.path().to_path_buf());

        let kb = sync_dir.path().join("KB");
        let parent_md = kb.join("Parent.md");
        let child_dir = kb.join("Parent");
        let child_md = child_dir.join("Child.md");
        let asset = sync_dir.path().join("_assets").join("p.png");
        fs::create_dir_all(&child_dir).unwrap();
        fs::create_dir_all(asset.parent().unwrap()).unwrap();
        fs::write(&parent_md, b"parent").unwrap();
        fs::write(&child_md, b"child").unwrap();
        fs::write(&asset, b"png").unwrap();

        let manifest = SyncManifest {
            records: vec![ManifestRecord {
                document_id: "doc-parent".into(),
                space_id: "s".into(),
                space_name: "KB".into(),
                node_token: "n1".into(),
                title: "Parent".into(),
                version: "v9".into(),
                update_time: "t9".into(),
                source_path: "KB/Parent".into(),
                path_segments: vec!["Parent".into()],
                output_path: parent_md.to_string_lossy().to_string(),
                content_hash: "h".into(),
                source_signature: String::new(),
                status: "success".into(),
                image_assets: vec!["_assets/p.png".into()],
                last_synced_at: "2026-04-02T00:00:00Z".into(),
            }],
        };
        save_manifest(sync_dir.path(), &manifest).unwrap();

        let touched = svc
            .prepare_force_repulled_documents(&crate::model::RemoveSyncedDocumentsRequest {
                sync_root: sync_dir.path().to_string_lossy().to_string(),
                document_ids: vec!["doc-parent".into()],
            })
            .expect("force prep");
        assert_eq!(touched, 1);
        assert!(!parent_md.exists());
        assert!(!child_dir.exists());
        assert!(!asset.exists());

        let loaded = load_manifest(sync_dir.path()).unwrap();
        assert!(loaded.records[0].version.is_empty());
        assert!(loaded.records[0].content_hash.is_empty());
    }
}
