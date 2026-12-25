//! Tauri v2 无边框桌面薄外壳：组装纯 Rust `FeishuSyncService`、恢复多屏安全窗口边界与启动无闪烁缩放、桥接服务事件。

mod commands;

use feishu_docs_sync::cli::CliOptions;
use feishu_docs_sync::logging;
use feishu_docs_sync::model::{WindowBounds, clamp_ui_zoom};
use feishu_docs_sync::service::{FeishuSyncService, ServiceEvent};
use std::sync::Arc;
use tauri::{Emitter, LogicalPosition, LogicalSize, Manager, WebviewWindow, WindowEvent};

pub struct AppState {
    pub service: Arc<FeishuSyncService>,
    pub open_settings: Option<String>,
}

fn restore_window_bounds_and_zoom(window: &WebviewWindow, service: &FeishuSyncService) {
    let prefs = service.get_preferences();

    if let Some(bounds) = prefs.window_bounds {
        let w = bounds.width.clamp(880, 3840);
        let h = bounds.height.clamp(560, 2160);
        let _ = window.set_size(LogicalSize::new(f64::from(w), f64::from(h)));

        // 校验坐标落在任意可用显示器内，防止拔掉副屏后窗口开在屏幕外
        let visible_on_any_monitor = window
            .available_monitors()
            .ok()
            .map(|monitors| {
                monitors.iter().any(|m| {
                    let scale = m.scale_factor().max(1.0);
                    let pos = m.position();
                    let size = m.size();
                    let left = (pos.x as f64 / scale) as i32;
                    let top = (pos.y as f64 / scale) as i32;
                    let right = left + (size.width as f64 / scale) as i32;
                    let bottom = top + (size.height as f64 / scale) as i32;
                    bounds.x + 80 > left
                        && bounds.x < right - 80
                        && bounds.y + 40 > top
                        && bounds.y < bottom - 40
                })
            })
            .unwrap_or(false);

        if visible_on_any_monitor {
            let _ = window.set_position(LogicalPosition::new(f64::from(bounds.x), f64::from(bounds.y)));
        }

        if bounds.maximized {
            let _ = window.maximize();
        }
    }

    // 启动无闪烁原生缩放恢复（先 set_zoom 再 show）
    let clamped_zoom = clamp_ui_zoom(prefs.ui_zoom);
    if (clamped_zoom - 1.0).abs() > f64::EPSILON {
        let _ = window.set_zoom(clamped_zoom);
    }
}

fn persist_window_bounds(window: &WebviewWindow, service: &FeishuSyncService) {
    let is_minimized = window.is_minimized().unwrap_or(false);
    if is_minimized {
        return;
    }
    let maximized = window.is_maximized().unwrap_or(false);
    let mut prefs = service.get_preferences();
    if maximized {
        if let Some(ref mut prev) = prefs.window_bounds {
            prev.maximized = true;
        } else {
            prefs.window_bounds = Some(WindowBounds {
                x: 80,
                y: 60,
                width: 1320,
                height: 820,
                maximized: true,
            });
        }
        let _ = service.save_preferences(&prefs);
        return;
    }

    let scale = window.scale_factor().unwrap_or(1.0).max(0.5);
    if let (Ok(pos), Ok(size)) = (window.outer_position(), window.inner_size()) {
        let width = ((size.width as f64) / scale).round() as u32;
        let height = ((size.height as f64) / scale).round() as u32;
        if width >= 880 && height >= 560 {
            prefs.window_bounds = Some(WindowBounds {
                x: ((pos.x as f64) / scale).round() as i32,
                y: ((pos.y as f64) / scale).round() as i32,
                width,
                height,
                maximized: false,
            });
            let _ = service.save_preferences(&prefs);
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run(opts: CliOptions) {
    let service = FeishuSyncService::open(opts.data_dir.as_deref())
        .expect("初始化飞猫助手纯 Rust 服务失败");
    let svc_for_setup = Arc::clone(&service);

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState {
            service,
            open_settings: opts.open_settings,
        })
        .setup(move |app| {
            let handle = app.handle().clone();
            svc_for_setup.set_event_sink(Arc::new(move |ev: ServiceEvent| match ev {
                ServiceEvent::TaskEvent { event_name, task } => {
                    if let Err(err) = handle.emit(&event_name, &task) {
                        logging::warn("tauri", &format!("推送任务事件 {event_name} 失败：{err}"));
                    }
                }
                ServiceEvent::OAuthChanged { status } => {
                    if let Err(err) = handle.emit("oauth-status-changed", &status) {
                        logging::warn("tauri", &format!("推送 OAuth 事件失败：{err}"));
                    }
                }
            }));

            if let Some(window) = app.get_webview_window("main") {
                restore_window_bounds_and_zoom(&window, &svc_for_setup);
                let _ = window.show();

                let svc_events = Arc::clone(&svc_for_setup);
                let win_events = window.clone();
                window.on_window_event(move |event| {
                    if matches!(
                        event,
                        WindowEvent::CloseRequested { .. }
                            | WindowEvent::Destroyed
                            | WindowEvent::Moved(_)
                            | WindowEvent::Resized(_)
                    ) {
                        persist_window_bounds(&win_events, &svc_events);
                    }
                });
            }

            logging::info("tauri", "飞猫助手（FlyCat）无边框桌面工作台就绪");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::set_ui_zoom,
            commands::force_close_window,
            commands::get_launch_options,
            commands::get_runtime_info,
            commands::get_state_revision,
            commands::get_preferences,
            commands::save_preferences,
            commands::get_app_bootstrap,
            commands::save_app_settings,
            commands::start_interactive_oauth,
            commands::get_oauth_status,
            commands::cancel_interactive_oauth,
            commands::begin_user_authorization,
            commands::complete_user_authorization,
            commands::validate_feishu_connection,
            commands::logout_user,
            commands::list_space_source_tree,
            commands::get_synced_document_ids,
            commands::get_document_sync_statuses,
            commands::read_synced_markdown_preview,
            commands::list_sync_tasks,
            commands::create_sync_task,
            commands::start_sync_task,
            commands::retry_sync_task,
            commands::resume_sync_tasks,
            commands::delete_sync_task,
            commands::clear_all_sync_tasks,
            commands::remove_synced_documents,
            commands::prepare_force_repulled_documents,
            commands::check_document_freshness,
            commands::load_freshness_metadata,
            commands::save_freshness_metadata,
            commands::align_document_sync_versions,
            commands::clear_freshness_metadata,
            commands::open_workspace_folder,
            commands::open_in_explorer,
            commands::reveal_in_explorer,
            commands::open_in_terminal,
            commands::open_external_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use serde_json::Value;
    use std::fs;
    use std::path::Path;

    #[test]
    fn tauri_conf_and_capabilities_enforce_frameless_zoom_and_close_permissions() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        let conf: Value =
            serde_json::from_str(&fs::read_to_string(dir.join("tauri.conf.json")).unwrap())
                .unwrap();
        let win = &conf["app"]["windows"][0];
        assert_eq!(win["visible"], false);
        assert_eq!(win["decorations"], false);
        assert_eq!(win["shadow"], true);

        let csp = conf["app"]["security"]["csp"].as_str().unwrap();
        assert!(csp.contains("font-src 'self' data:;"));
        assert!(csp.contains("asset.localhost"));

        let cap: Value = serde_json::from_str(
            &fs::read_to_string(dir.join("capabilities/default.json")).unwrap(),
        )
        .unwrap();
        let perms: Vec<String> = cap["permissions"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|item| {
                item.as_str()
                    .map(String::from)
                    .or_else(|| item.get("identifier").and_then(Value::as_str).map(String::from))
            })
            .collect();

        for required in [
            "core:default",
            "core:window:allow-start-dragging",
            "core:window:allow-minimize",
            "core:window:allow-toggle-maximize",
            "core:window:allow-close",
            "core:window:allow-destroy",
            "core:webview:allow-set-webview-zoom",
            "dialog:allow-open",
        ] {
            assert!(
                perms.iter().any(|p| p == required),
                "capabilities/default.json 缺少必配权限：{required}"
            );
        }
    }
}
