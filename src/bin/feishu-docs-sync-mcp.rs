use feishu_docs_sync::cli::parse_cli_args;
use feishu_docs_sync::mcp::{
    McpServerConfig, resolve_app_html_path, serve_stdio_loop, tools::list_tools,
};
use feishu_docs_sync::service::FeishuSyncService;
use serde_json::json;
use std::io;
use std::process::ExitCode;

fn print_help() {
    println!(
        "飞猫助手（FlyCat）纯 Rust 无头 CLI 与 SEP-1865 MCP 服务端 v{}\n\
\n\
用法:\n\
  feishu-docs-sync-mcp [选项] [子命令]\n\
\n\
子命令:\n\
  summary        查看当前飞书知识库同步概览（凭据严格脱敏）\n\
  tasks          查看同步任务队列状态列表\n\
  spaces         查看已授权知识空间与连接状态\n\
  (无子命令)     以 SEP-1865 stdio MCP Server 模式运行\n\
\n\
选项:\n\
  --mcp                  显式启用 stdio MCP Server 模式\n\
  --self-check           输出 JSON 自检报告（工具数、数据目录、单文件 HTML 路径）\n\
  --json                 以机器可读 JSON 格式输出子命令结果\n\
  --data-dir <PATH>      指定数据目录（也兼容 --data_dir / --state-dir；传空回落原生共享目录）\n\
  --plugin-root <PATH>   指定插件根目录用于定位 dist/agy-app.html\n\
  --app-html <PATH>      显式覆盖单文件 HTML 路径\n\
  -V, --version          显示版本号\n\
  -h, --help             显示本帮助信息",
        env!("CARGO_PKG_VERSION")
    );
}

fn run_subcommand(sub: &str, json_mode: bool, svc: &FeishuSyncService) -> ExitCode {
    match sub {
        "summary" => match svc.get_sync_summary() {
            Ok(summary) => {
                if json_mode {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&summary).unwrap_or_else(|_| "{}".into())
                    );
                } else {
                    println!(
                        "飞猫助手同步概览\n  数据目录: {}\n  同步目录: {}\n  已配置: {} | 已登录: {} ({})\n  已同步文档: {} | 待更新: {} | 任务数: {}",
                        summary.data_dir,
                        summary.resolved_sync_root.as_deref().unwrap_or("(未设置)"),
                        summary.configured,
                        summary.signed_in,
                        summary.user_name.as_deref().unwrap_or("未登录"),
                        summary.synced_documents_count,
                        summary.updated_documents_count,
                        summary.total_tasks_count
                    );
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("读取同步概览失败：{err}");
                ExitCode::FAILURE
            }
        },
        "tasks" => match svc.list_sync_tasks() {
            Ok(tasks) => {
                if json_mode {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&tasks).unwrap_or_else(|_| "[]".into())
                    );
                } else if tasks.is_empty() {
                    println!("当前暂无同步任务。");
                } else {
                    for task in &tasks {
                        println!(
                            "- [{}] {} ({}% / {}/{})",
                            task.status,
                            task.name,
                            task.progress,
                            task.counters.processed,
                            task.counters.total
                        );
                    }
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("读取任务队列失败：{err}");
                ExitCode::FAILURE
            }
        },
        "spaces" => match svc.get_app_bootstrap() {
            Ok(boot) => {
                if json_mode {
                    let payload = json!({
                        "connection": boot.connection_validation,
                        "spaces": boot.spaces,
                        "resolvedSyncRoot": boot.resolved_sync_root,
                        "dataDir": boot.data_dir,
                    });
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&payload).unwrap_or_else(|_| "{}".into())
                    );
                } else if boot.spaces.is_empty() {
                    println!("当前未发现已授权的飞书知识空间。");
                } else {
                    for sp in &boot.spaces {
                        println!("- {} ({})", sp.name, sp.id);
                    }
                }
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("读取知识空间失败：{err}");
                ExitCode::FAILURE
            }
        },
        other => {
            eprintln!("未知子命令：{other}（使用 --help 查看可用命令）");
            ExitCode::FAILURE
        }
    }
}

fn main() -> ExitCode {
    let opts = parse_cli_args(std::env::args().skip(1));

    if opts.show_help {
        print_help();
        return ExitCode::SUCCESS;
    }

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

    if let Some(sub) = opts.subcommand.as_deref() {
        return run_subcommand(sub, opts.json_output, &svc);
    }

    let stdin = io::stdin();
    let stdout = io::stdout();
    if let Err(err) = serve_stdio_loop(stdin.lock(), stdout.lock(), &svc, &cfg) {
        feishu_docs_sync::logging::error("mcp-bin", &format!("stdio loop terminated: {err}"));
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
