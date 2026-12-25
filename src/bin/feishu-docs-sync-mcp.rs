use feishu_docs_sync::cli::parse_cli_args;
use feishu_docs_sync::mcp::{
    McpServerConfig, resolve_app_html_path, serve_stdio_loop, tools::list_tools,
};
use feishu_docs_sync::service::FeishuSyncService;
use serde_json::json;
use std::io;
use std::process::ExitCode;

fn main() -> ExitCode {
    let opts = parse_cli_args(std::env::args().skip(1));

    if opts.show_version {
        println!("feishu-docs-sync-mcp {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    let svc = match FeishuSyncService::open(opts.data_dir.as_deref()) {
        Ok(s) => s,
        Err(err) => {
            eprintln!("初始化飞猫助手核心服务失败：{err}");
            return ExitCode::FAILURE;
        }
    };

    let cfg = McpServerConfig {
        plugin_root: opts.plugin_root.clone(),
        app_html_override: opts.app_html.clone(),
    };

    if opts.self_check {
        let html_path = resolve_app_html_path(&cfg);
        let tools_count = list_tools()["tools"].as_array().map_or(0, Vec::len);
        let payload = json!({
            "ok": true,
            "name": "feishu-docs-sync-mcp",
            "version": env!("CARGO_PKG_VERSION"),
            "dataDir": svc.data_dir().to_string_lossy().replace('\\', "/"),
            "appHtml": html_path.as_ref().map(|p| p.to_string_lossy().replace('\\', "/")),
            "toolsCount": tools_count
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".into())
        );
        return ExitCode::SUCCESS;
    }

    let stdin = io::stdin();
    let stdout = io::stdout();
    if let Err(err) = serve_stdio_loop(stdin.lock(), stdout.lock(), &svc, &cfg) {
        feishu_docs_sync::logging::error("mcp-bin", &format!("stdio loop terminated: {err}"));
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
