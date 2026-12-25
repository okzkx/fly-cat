use crate::mcp::protocol::{UI_RESOURCE_URI, wrap_tool_err, wrap_tool_ok};
use crate::model::{
    AppPreferences, CreateSyncTaskRequest, DocumentFreshnessResult, RemoveSyncedDocumentsRequest,
    SaveAppSettingsRequest,
};
use crate::service::FeishuSyncService;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::Arc;

fn app_only_tool(name: &str, description: &str) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": {
            "type": "object",
            "additionalProperties": true
        },
        "_meta": {
            "ui": {
                "visibility": ["app"]
            }
        }
    })
}

/// 返回全量 MCP `tools/list` 清单：
/// 1. 入口 UI 工具 `open_feishu_docs_sync`（支持 AGY `aux_pane` 与 `global` 双入口）
/// 2. 模型可见只读工具 `list_feishu_spaces` / `get_feishu_sync_summary`（零敏感凭据）
/// 3. 全部 `fds_*` app-only 业务工具（1:1 对齐 Tauri 命令）
pub fn list_tools() -> Value {
    json!({
        "tools": [
            {
                "name": "open_feishu_docs_sync",
                "title": "飞猫助手",
                "description": "打开飞猫助手（FlyCat）飞书知识库本地同步可视化工作台（支持知识库树多选同步、版本新鲜度、双宿图文 Markdown 预览与任务队列管理）。",
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "topic": {
                            "type": "string",
                            "enum": ["knowledge", "tasks"],
                            "description": "可选：初始打开的专题页（knowledge=知识库同步，tasks=任务队列）"
                        },
                        "spaceId": {
                            "type": "string",
                            "description": "可选：初始聚焦的飞书知识空间 ID"
                        },
                        "openSettings": {
                            "type": "string",
                            "enum": ["appearance", "feishu", "workspace", "platform"],
                            "description": "可选：启动后直接打开设置中心的指定分区"
                        }
                    },
                    "additionalProperties": false
                },
                "_meta": {
                    "ui": {
                        "resourceUri": UI_RESOURCE_URI
                    },
                    "com.google.antigravity/ui": {
                        "entrypoints": [
                            {
                                "type": "aux_pane",
                                "title": "飞猫助手",
                                "hideFloatingComposer": true
                            },
                            {
                                "type": "global",
                                "title": "飞猫助手"
                            }
                        ]
                    }
                }
            },
            {
                "name": "list_feishu_spaces",
                "title": "列出飞书知识空间",
                "description": "只读查询当前已登录飞书账号下可访问的知识库空间列表及连接校验状态（不返回任何密钥或令牌）。",
                "inputSchema": {
                    "type": "object",
                    "properties": {},
                    "additionalProperties": false
                }
            },
            {
                "name": "get_feishu_sync_summary",
                "title": "获取飞书同步概览",
                "description": "只读获取飞猫助手当前配置状态、登录用户、本地同步根目录、已同步/待更新/失败文档计数及任务队列概况（不返回任何密钥或令牌）。",
                "inputSchema": {
                    "type": "object",
                    "properties": {},
                    "additionalProperties": false
                }
            },
            app_only_tool("fds_get_runtime_info", "获取当前 MCP 宿主运行信息与共享数据目录"),
            app_only_tool("fds_get_state_revision", "获取轻量状态修订号供前端轮询同步"),
            app_only_tool("fds_get_preferences", "读取工作台偏好设置"),
            app_only_tool("fds_save_preferences", "保存工作台偏好设置"),
            app_only_tool("fds_get_app_bootstrap", "获取应用初始化引导状态（脱敏配置、登录态与空间列表）"),
            app_only_tool("fds_save_app_settings", "保存飞书应用配置与同步根目录（支持保留原密钥）"),
            app_only_tool("fds_start_interactive_oauth", "启动纯 Rust 本地 OAuth 回调监听并打开飞书授权页"),
            app_only_tool("fds_get_oauth_status", "查询本地 OAuth 授权监听状态"),
            app_only_tool("fds_cancel_interactive_oauth", "取消进行中的 OAuth 授权监听"),
            app_only_tool("fds_begin_user_authorization", "按指定回调地址构造飞书 OAuth 授权 URL"),
            app_only_tool("fds_complete_user_authorization", "使用 OAuth 授权码换取令牌并校验知识空间"),
            app_only_tool("fds_validate_feishu_connection", "校验并按需刷新飞书登录会话与知识空间"),
            app_only_tool("fds_logout_user", "退出飞书账号登录并清除本地会话"),
            app_only_tool("fds_list_space_source_tree", "懒加载知识空间目录树并合并仅本地条目"),
            app_only_tool("fds_get_synced_document_ids", "读取本地有效已同步文档 ID 列表"),
            app_only_tool("fds_get_document_sync_statuses", "读取各文档同步状态、本地版本与实际落盘路径"),
            app_only_tool("fds_read_synced_markdown_preview", "读取已同步 Markdown 文档正文及受控内联本地图片"),
            app_only_tool("fds_list_sync_tasks", "获取同步任务队列列表"),
            app_only_tool("fds_create_sync_task", "创建新的知识库同步任务"),
            app_only_tool("fds_start_sync_task", "启动指定同步任务"),
            app_only_tool("fds_retry_sync_task", "重置并重试失败或暂停的同步任务"),
            app_only_tool("fds_resume_sync_tasks", "恢复并执行等待中或未完成的同步任务"),
            app_only_tool("fds_delete_sync_task", "删除单条同步任务记录"),
            app_only_tool("fds_clear_all_sync_tasks", "清空所有同步任务记录"),
            app_only_tool("fds_remove_synced_documents", "将选中已同步文档移入系统回收站并移除清单记录"),
            app_only_tool("fds_prepare_force_repulled_documents", "强制更新预处理：旧副本与同名子目录移入回收站并清空版本号"),
            app_only_tool("fds_check_document_freshness", "串行防限频检测远端飞书文档版本新鲜度"),
            app_only_tool("fds_load_freshness_metadata", "从 SQLite 读取本地缓存的新鲜度元数据"),
            app_only_tool("fds_save_freshness_metadata", "保存新鲜度元数据到 SQLite"),
            app_only_tool("fds_align_document_sync_versions", "对齐本地清单版本号与远端版本号"),
            app_only_tool("fds_clear_freshness_metadata", "清除指定文档的新鲜度缓存"),
            app_only_tool("fds_open_workspace_folder", "使用系统默认程序打开本地文件或目录"),
            app_only_tool("fds_open_in_explorer", "在系统资源管理器中打开目录"),
            app_only_tool("fds_reveal_in_explorer", "在系统资源管理器中定位高亮文件"),
            app_only_tool("fds_open_in_terminal", "在目标目录打开系统终端"),
            app_only_tool("fds_open_external_url", "在系统默认浏览器打开白名单外部链接")
        ]
    })
}

fn parse_arg<T: DeserializeOwned>(args: &Value, wrapper_key: Option<&str>) -> Result<T, String> {
    let target = wrapper_key
        .and_then(|k| args.get(k))
        .unwrap_or(args);
    serde_json::from_value(target.clone()).map_err(|e| format!("参数解析失败：{e}"))
}

fn require_str<'a>(args: &'a Value, keys: &[&str]) -> Result<&'a str, String> {
    for k in keys {
        if let Some(s) = args.get(*k).and_then(Value::as_str) {
            return Ok(s);
        }
    }
    Err(format!("缺少必要字符串参数：{}", keys.join(" / ")))
}

fn opt_str<'a>(args: &'a Value, keys: &[&str]) -> Option<&'a str> {
    for k in keys {
        if let Some(s) = args.get(*k).and_then(Value::as_str) {
            if !s.trim().is_empty() {
                return Some(s);
            }
        }
    }
    None
}

pub fn dispatch_tool_call(svc: &Arc<FeishuSyncService>, name: &str, args: &Value) -> Value {
    match dispatch_inner(svc, name, args) {
        Ok(val) => val,
        Err(err) => wrap_tool_err(err),
    }
}

fn dispatch_inner(
    svc: &Arc<FeishuSyncService>,
    name: &str,
    args: &Value,
) -> Result<Value, String> {
    match name {
        "open_feishu_docs_sync" => {
            let summary = svc.get_sync_summary()?;
            let topic = opt_str(args, &["topic"]).unwrap_or("knowledge");
            let space_id = opt_str(args, &["spaceId", "space_id"]);
            let open_settings = opt_str(args, &["openSettings", "open_settings"]);
            let status_text = if summary.signed_in {
                format!(
                    "已打开飞猫助手工作台（账号：{}，已同步 {} 篇文档，待更新 {} 篇）。",
                    summary.user_name.as_deref().unwrap_or("已登录"),
                    summary.synced_documents_count,
                    summary.updated_documents_count
                )
            } else if summary.configured {
                "已打开飞猫助手工作台（已完成飞书应用配置，等待账号登录授权）。".into()
            } else {
                "已打开飞猫助手工作台（尚未配置飞书 App ID / App Secret，请在设置中心填写）。"
                    .into()
            };
            Ok(json!({
                "content": [{ "type": "text", "text": status_text }],
                "structuredContent": {
                    "initialTopic": topic,
                    "initialSpaceId": space_id,
                    "openSettings": open_settings,
                    "summary": summary
                }
            }))
        }
        "list_feishu_spaces" => {
            let check = svc.validate_feishu_connection()?;
            Ok(wrap_tool_ok(serde_json::to_value(check).map_err(|e| e.to_string())?))
        }
        "get_feishu_sync_summary" => {
            let summary = svc.get_sync_summary()?;
            Ok(wrap_tool_ok(serde_json::to_value(summary).map_err(|e| e.to_string())?))
        }
        "fds_get_runtime_info" => {
            let info = svc.get_runtime_info("mcp");
            Ok(wrap_tool_ok(serde_json::to_value(info).map_err(|e| e.to_string())?))
        }
        "fds_get_state_revision" => Ok(wrap_tool_ok(json!({
            "revision": svc.state_revision()
        }))),
        "fds_get_preferences" => {
            let prefs = svc.get_preferences();
            Ok(wrap_tool_ok(serde_json::to_value(prefs).map_err(|e| e.to_string())?))
        }
        "fds_save_preferences" => {
            let prefs: AppPreferences = parse_arg(args, Some("preferences"))?;
            let saved = svc.save_preferences(&prefs)?;
            Ok(wrap_tool_ok(serde_json::to_value(saved).map_err(|e| e.to_string())?))
        }
        "fds_get_app_bootstrap" => {
            let boot = svc.get_app_bootstrap()?;
            Ok(wrap_tool_ok(serde_json::to_value(boot).map_err(|e| e.to_string())?))
        }
        "fds_save_app_settings" => {
            let req: SaveAppSettingsRequest = parse_arg(args, Some("settings"))?;
            let saved = svc.save_app_settings(req)?;
            Ok(wrap_tool_ok(serde_json::to_value(saved).map_err(|e| e.to_string())?))
        }
        "fds_start_interactive_oauth" => {
            let res = svc.start_interactive_oauth()?;
            Ok(wrap_tool_ok(serde_json::to_value(res).map_err(|e| e.to_string())?))
        }
        "fds_get_oauth_status" => {
            let st = svc.get_oauth_status();
            Ok(wrap_tool_ok(serde_json::to_value(st).map_err(|e| e.to_string())?))
        }
        "fds_cancel_interactive_oauth" => {
            svc.cancel_interactive_oauth();
            Ok(wrap_tool_ok(json!({ "ok": true })))
        }
        "fds_begin_user_authorization" => {
            let redirect_uri = require_str(args, &["redirectUri", "redirect_uri"])?;
            let url = svc.begin_user_authorization(redirect_uri)?;
            Ok(wrap_tool_ok(Value::String(url)))
        }
        "fds_complete_user_authorization" => {
            let code = require_str(args, &["code"])?;
            let redirect_uri = require_str(args, &["redirectUri", "redirect_uri"])?;
            let res = svc.complete_user_authorization(code, redirect_uri)?;
            Ok(wrap_tool_ok(serde_json::to_value(res).map_err(|e| e.to_string())?))
        }
        "fds_validate_feishu_connection" => {
            let res = svc.validate_feishu_connection()?;
            Ok(wrap_tool_ok(serde_json::to_value(res).map_err(|e| e.to_string())?))
        }
        "fds_logout_user" => {
            svc.logout_user()?;
            Ok(wrap_tool_ok(json!({ "ok": true })))
        }
        "fds_list_space_source_tree" => {
            let space_id = require_str(args, &["spaceId", "space_id"])?;
            let parent = opt_str(args, &["parentNodeToken", "parent_node_token"]);
            let sync_root = opt_str(args, &["syncRoot", "sync_root"]);
            let nodes = svc.list_space_source_tree(space_id, parent, sync_root)?;
            Ok(wrap_tool_ok(serde_json::to_value(nodes).map_err(|e| e.to_string())?))
        }
        "fds_get_synced_document_ids" => {
            let sync_root = require_str(args, &["syncRoot", "sync_root"])?;
            let ids = svc.get_synced_document_ids(sync_root);
            Ok(wrap_tool_ok(serde_json::to_value(ids).map_err(|e| e.to_string())?))
        }
        "fds_get_document_sync_statuses" => {
            let sync_root = require_str(args, &["syncRoot", "sync_root"])?;
            let statuses = svc.get_document_sync_statuses(sync_root);
            Ok(wrap_tool_ok(serde_json::to_value(statuses).map_err(|e| e.to_string())?))
        }
        "fds_read_synced_markdown_preview" => {
            let sync_root = require_str(args, &["syncRoot", "sync_root"])?;
            let document_id = require_str(args, &["documentId", "document_id"])?;
            let preview = svc.read_synced_markdown_preview(sync_root, document_id)?;
            Ok(wrap_tool_ok(serde_json::to_value(preview).map_err(|e| e.to_string())?))
        }
        "fds_list_sync_tasks" => {
            let tasks = svc.list_sync_tasks()?;
            Ok(wrap_tool_ok(serde_json::to_value(tasks).map_err(|e| e.to_string())?))
        }
        "fds_create_sync_task" => {
            let req: CreateSyncTaskRequest = parse_arg(args, Some("request"))?;
            let task = svc.create_sync_task(req)?;
            Ok(wrap_tool_ok(serde_json::to_value(task).map_err(|e| e.to_string())?))
        }
        "fds_start_sync_task" => {
            let task_id = require_str(args, &["taskId", "task_id"])?;
            svc.start_sync_task(task_id)?;
            Ok(wrap_tool_ok(json!({ "ok": true })))
        }
        "fds_retry_sync_task" => {
            let task_id = require_str(args, &["taskId", "task_id"])?;
            svc.retry_sync_task(task_id)?;
            Ok(wrap_tool_ok(json!({ "ok": true })))
        }
        "fds_resume_sync_tasks" => {
            let tasks = svc.resume_sync_tasks()?;
            Ok(wrap_tool_ok(serde_json::to_value(tasks).map_err(|e| e.to_string())?))
        }
        "fds_delete_sync_task" => {
            let task_id = require_str(args, &["taskId", "task_id"])?;
            svc.delete_sync_task(task_id)?;
            Ok(wrap_tool_ok(json!({ "ok": true })))
        }
        "fds_clear_all_sync_tasks" => {
            svc.clear_all_sync_tasks()?;
            Ok(wrap_tool_ok(json!({ "ok": true })))
        }
        "fds_remove_synced_documents" => {
            let req: RemoveSyncedDocumentsRequest = parse_arg(args, Some("request"))?;
            let removed = svc.remove_synced_documents(&req)?;
            Ok(wrap_tool_ok(json!(removed)))
        }
        "fds_prepare_force_repulled_documents" => {
            let req: RemoveSyncedDocumentsRequest = parse_arg(args, Some("request"))?;
            let touched = svc.prepare_force_repulled_documents(&req)?;
            Ok(wrap_tool_ok(json!(touched)))
        }
        "fds_check_document_freshness" => {
            let sync_root = require_str(args, &["syncRoot", "sync_root"])?;
            let doc_ids: Vec<String> = args
                .get("documentIds")
                .or_else(|| args.get("document_ids"))
                .cloned()
                .map(serde_json::from_value)
                .transpose()
                .map_err(|e| format!("documentIds 参数无效：{e}"))?
                .unwrap_or_default();
            let res = svc.check_document_freshness(&doc_ids, sync_root)?;
            Ok(wrap_tool_ok(serde_json::to_value(res).map_err(|e| e.to_string())?))
        }
        "fds_load_freshness_metadata" => {
            let sync_root = require_str(args, &["syncRoot", "sync_root"])?;
            let res = svc.load_freshness_metadata(sync_root)?;
            Ok(wrap_tool_ok(serde_json::to_value(res).map_err(|e| e.to_string())?))
        }
        "fds_save_freshness_metadata" => {
            let sync_root = require_str(args, &["syncRoot", "sync_root"])?;
            let metadata: HashMap<String, DocumentFreshnessResult> = args
                .get("metadata")
                .cloned()
                .ok_or_else(|| "缺少 metadata 参数".to_string())
                .and_then(|v| serde_json::from_value(v).map_err(|e| e.to_string()))?;
            svc.save_freshness_metadata(sync_root, &metadata)?;
            Ok(wrap_tool_ok(json!({ "ok": true })))
        }
        "fds_align_document_sync_versions" => {
            let sync_root = require_str(args, &["syncRoot", "sync_root"])?;
            let metadata: HashMap<String, DocumentFreshnessResult> = args
                .get("metadata")
                .cloned()
                .ok_or_else(|| "缺少 metadata 参数".to_string())
                .and_then(|v| serde_json::from_value(v).map_err(|e| e.to_string()))?;
            let force = args.get("force").and_then(Value::as_bool).unwrap_or(false);
            let res = svc.align_document_sync_versions(sync_root, &metadata, force)?;
            Ok(wrap_tool_ok(serde_json::to_value(res).map_err(|e| e.to_string())?))
        }
        "fds_clear_freshness_metadata" => {
            let sync_root = require_str(args, &["syncRoot", "sync_root"])?;
            let doc_ids: Vec<String> = args
                .get("documentIds")
                .or_else(|| args.get("document_ids"))
                .cloned()
                .map(serde_json::from_value)
                .transpose()
                .map_err(|e| format!("documentIds 参数无效：{e}"))?
                .unwrap_or_default();
            svc.clear_freshness_metadata(sync_root, &doc_ids)?;
            Ok(wrap_tool_ok(json!({ "ok": true })))
        }
        "fds_open_workspace_folder" => {
            let path = require_str(args, &["path"])?;
            svc.open_workspace_folder(path)?;
            Ok(wrap_tool_ok(json!({ "ok": true })))
        }
        "fds_open_in_explorer" => {
            let path = require_str(args, &["path"])?;
            svc.open_in_explorer(path)?;
            Ok(wrap_tool_ok(json!({ "ok": true })))
        }
        "fds_reveal_in_explorer" => {
            let path = require_str(args, &["path"])?;
            svc.reveal_in_explorer(path)?;
            Ok(wrap_tool_ok(json!({ "ok": true })))
        }
        "fds_open_in_terminal" => {
            let path = require_str(args, &["path"])?;
            svc.open_in_terminal(path)?;
            Ok(wrap_tool_ok(json!({ "ok": true })))
        }
        "fds_open_external_url" => {
            let url = require_str(args, &["url"])?;
            svc.open_external_url(url)?;
            Ok(wrap_tool_ok(json!({ "ok": true })))
        }
        other => Err(format!("未知 MCP 工具：{other}")),
    }
}
