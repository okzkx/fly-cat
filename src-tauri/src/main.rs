//! 飞猫助手（FlyCat）Tauri v2 桌面入口：支持 `--mcp` / `--version` / `--self-check` 无窗口模式与零黑窗体验。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use feishu_docs_sync::cli::{attach_parent_console_if_needed, parse_cli_args};
use feishu_docs_sync::mcp::{
    McpServerConfig, resolve_app_html_path, serve_stdio_loop, tools::list_tools,
};
use feishu_docs_sync::service::FeishuSyncService;
use serde_json::json;
use std::io;

fn main() {
    let opts = parse_cli_args(std::env::args().skip(1));

    if opts.mcp_mode {
        let svc = match FeishuSyncService::open(opts.data_dir.as_deref()) {
            Ok(s) => s,
            Err(err) => {
                eprintln!("feishu-docs-sync --mcp 初始化失败: {err}");
                std::process::exit(1);
            }
        };
        let cfg = McpServerConfig {
            plugin_root: opts.plugin_root.clone(),
            app_html_override: opts.app_html.clone(),
        };
        let stdin = io::stdin();
        let stdout = io::stdout();
        if let Err(err) = serve_stdio_loop(stdin.lock(), stdout.lock(), &svc, &cfg) {
            eprintln!("feishu-docs-sync --mcp 运行失败: {err}");
            std::process::exit(1);
        }
        return;
    }

    if opts.show_version || opts.self_check {
        attach_parent_console_if_needed();
    }

    if opts.show_version {
        println!("feishu-docs-sync {}", env!("CARGO_PKG_VERSION"));
        return;
    }

    if opts.self_check {
        let svc = match FeishuSyncService::open(opts.data_dir.as_deref()) {
            Ok(s) => s,
            Err(err) => {
                eprintln!("self-check 初始化失败: {err}");
                std::process::exit(1);
            }
        };
        let cfg = McpServerConfig {
            plugin_root: opts.plugin_root.clone(),
            app_html_override: opts.app_html.clone(),
        };
        let html_path = resolve_app_html_path(&cfg);
        let tools_count = list_tools()["tools"].as_array().map_or(0, Vec::len);
        let payload = json!({
            "ok": true,
            "name": "feishu-docs-sync",
            "version": env!("CARGO_PKG_VERSION"),
            "dataDir": svc.data_dir().to_string_lossy().replace('\\', "/"),
            "appHtml": html_path.as_ref().map(|p| p.to_string_lossy().replace('\\', "/")),
            "toolsCount": tools_count
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".into())
        );
        return;
    }

    feishu_docs_sync_desktop_lib::run(opts);
}
