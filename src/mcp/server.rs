use crate::logging;
use crate::mcp::protocol::{
    DEFAULT_PROTOCOL_VERSION, ERR_INVALID_PARAMS, ERR_METHOD_NOT_FOUND, ERR_PARSE,
    JsonRpcRequest, JsonRpcResponse, MAX_APP_HTML_BYTES, MCP_APP_MIME_TYPE, UI_RESOURCE_URI,
};
use crate::mcp::tools::{dispatch_tool_call, list_tools};
use crate::service::FeishuSyncService;
use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Debug, Default)]
pub struct McpServerConfig {
    pub plugin_root: Option<PathBuf>,
    pub app_html_override: Option<PathBuf>,
}

/// 按既定优先级查找单文件 AGY MCP App HTML（`dist/agy-app.html`）：
/// 1. 环境变量 `FEISHU_DOCS_SYNC_APP_HTML`
/// 2. `--app-html` 命令行覆盖
/// 3. `<plugin_root>/dist/agy-app.html`
/// 4. 当前可执行文件向上最多 5 级父目录中的 `dist/agy-app.html`
/// 5. 当前工作目录及编译期 `CARGO_MANIFEST_DIR`
pub fn resolve_app_html_path(cfg: &McpServerConfig) -> Option<PathBuf> {
    if let Ok(env_path) = std::env::var("FEISHU_DOCS_SYNC_APP_HTML") {
        let p = PathBuf::from(env_path.trim());
        if p.is_file() {
            return Some(p);
        }
    }

    if let Some(p) = cfg.app_html_override.as_ref() {
        if p.is_file() {
            return Some(p.clone());
        }
    }

    if let Some(root) = cfg.plugin_root.as_ref() {
        for rel in ["dist/agy-app.html", "dist-mcp/app.html"] {
            let cand = root.join(rel);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }

    if let Ok(exe) = std::env::current_exe() {
        for anc in exe.ancestors().skip(1).take(5) {
            for rel in ["dist/agy-app.html", "dist-mcp/app.html"] {
                let cand = anc.join(rel);
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }

    if let Ok(cwd) = std::env::current_dir() {
        for rel in ["dist/agy-app.html", "dist-mcp/app.html"] {
            let cand = cwd.join(rel);
            if cand.is_file() {
                return Some(cand);
            }
        }
    }

    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    for rel in ["dist/agy-app.html", "dist-mcp/app.html"] {
        let cand = manifest_dir.join(rel);
        if cand.is_file() {
            return Some(cand);
        }
    }

    None
}

/// 严格校验单文件 HTML（存在、非空、合法 UTF-8 且严格 `<= 10 MiB`）。
pub fn read_validated_app_html(path: &Path) -> Result<String, String> {
    let meta = fs::metadata(path)
        .map_err(|e| format!("无法读取单文件 UI 产物（{}）：{e}", path.display()))?;
    let size = meta.len() as usize;
    if size == 0 {
        return Err(format!("单文件 UI 产物为空：{}", path.display()));
    }
    if size > MAX_APP_HTML_BYTES {
        return Err(format!(
            "单文件 UI 产物超出 10 MiB 限制（当前 {:.2} MiB）：{}",
            size as f64 / (1024.0 * 1024.0),
            path.display()
        ));
    }
    let bytes = fs::read(path)
        .map_err(|e| format!("读取单文件 UI 产物失败（{}）：{e}", path.display()))?;
    String::from_utf8(bytes)
        .map_err(|e| format!("单文件 UI 产物不是合法 UTF-8（{}）：{e}", path.display()))
}

fn handle_request(
    req: JsonRpcRequest,
    svc: &Arc<FeishuSyncService>,
    cfg: &McpServerConfig,
) -> Option<JsonRpcResponse> {
    // 严格遵守 JSON-RPC 2.0：无 id 的通知类消息（如 notifications/initialized）绝不回包
    let id = req.id?;

    match req.method.as_str() {
        "initialize" => {
            let proto = req
                .params
                .get("protocolVersion")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(DEFAULT_PROTOCOL_VERSION);

            Some(JsonRpcResponse::ok(
                id,
                json!({
                    "protocolVersion": proto,
                    "capabilities": {
                        "tools": { "listChanged": false },
                        "resources": { "subscribe": false, "listChanged": false }
                    },
                    "serverInfo": {
                        "name": "feishu-docs-sync",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }),
            ))
        }
        "ping" => Some(JsonRpcResponse::ok(id, json!({}))),
        "resources/list" => Some(JsonRpcResponse::ok(
            id,
            json!({
                "resources": [
                    {
                        "uri": UI_RESOURCE_URI,
                        "name": "飞猫助手（FlyCat）UI",
                        "description": "飞书知识库本地同步可视化工作台（暖纸浮卡双宿单文件应用）",
                        "mimeType": MCP_APP_MIME_TYPE,
                        "_meta": {
                            "ui": {
                                "prefersBorder": false
                            }
                        }
                    }
                ]
            }),
        )),
        "resources/read" => {
            let uri = req
                .params
                .get("uri")
                .and_then(Value::as_str)
                .unwrap_or_default();
            if uri != UI_RESOURCE_URI {
                return Some(JsonRpcResponse::err(
                    id,
                    ERR_INVALID_PARAMS,
                    format!("未知 UI 资源 URI：{uri}"),
                ));
            }
            let Some(html_path) = resolve_app_html_path(cfg) else {
                return Some(JsonRpcResponse::err(
                    id,
                    ERR_INVALID_PARAMS,
                    "未找到 dist/agy-app.html 单文件产物，请先运行 npm run build:agy",
                ));
            };
            match read_validated_app_html(&html_path) {
                Ok(html) => Some(JsonRpcResponse::ok(
                    id,
                    json!({
                        "contents": [
                            {
                                "uri": UI_RESOURCE_URI,
                                "mimeType": MCP_APP_MIME_TYPE,
                                "text": html,
                                "_meta": {
                                    "ui": {
                                        "prefersBorder": false
                                    }
                                }
                            }
                        ]
                    }),
                )),
                Err(msg) => Some(JsonRpcResponse::err(id, ERR_INVALID_PARAMS, msg)),
            }
        }
        "tools/list" => Some(JsonRpcResponse::ok(id, list_tools())),
        "tools/call" => {
            let Some(name) = req.params.get("name").and_then(Value::as_str) else {
                return Some(JsonRpcResponse::err(
                    id,
                    ERR_INVALID_PARAMS,
                    "tools/call 缺少 name 参数",
                ));
            };
            let args = req
                .params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let result = dispatch_tool_call(svc, name, &args);
            Some(JsonRpcResponse::ok(id, result))
        }
        other => Some(JsonRpcResponse::err(
            id,
            ERR_METHOD_NOT_FOUND,
            format!("不支持的 MCP 方法：{other}"),
        )),
    }
}

/// 可无头测试的 JSON-RPC 2.0 stdio 循环（零 stdout/stderr 噪音，按行收发紧凑 JSON）。
pub fn serve_stdio_loop<R: BufRead, W: Write>(
    mut reader: R,
    mut writer: W,
    svc: &Arc<FeishuSyncService>,
    cfg: &McpServerConfig,
) -> std::io::Result<()> {
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line)?;
        if n == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let response = match serde_json::from_str::<JsonRpcRequest>(trimmed) {
            Ok(req) => handle_request(req, svc, cfg),
            Err(err) => {
                logging::warn("mcp", &format!("JSON-RPC parse error: {err}"));
                Some(JsonRpcResponse::err(
                    Value::Null,
                    ERR_PARSE,
                    format!("JSON 解析失败：{err}"),
                ))
            }
        };

        if let Some(resp) = response {
            let encoded = serde_json::to_string(&resp)
                .unwrap_or_else(|_| r#"{"jsonrpc":"2.0","id":null,"error":{"code":-32603,"message":"serialize error"}}"#.to_string());
            writeln!(writer, "{encoded}")?;
            writer.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn run_rpc(
        lines: &[Value],
        svc: &Arc<FeishuSyncService>,
        cfg: &McpServerConfig,
    ) -> Vec<Value> {
        let mut input = String::new();
        for l in lines {
            input.push_str(&serde_json::to_string(l).unwrap());
            input.push('\n');
        }
        let mut out = Vec::new();
        serve_stdio_loop(Cursor::new(input.into_bytes()), &mut out, svc, cfg)
            .expect("stdio loop");
        let text = String::from_utf8(out).expect("utf8 output");
        text.lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| serde_json::from_str(l).expect("valid json line"))
            .collect()
    }

    #[test]
    fn mcp_handshake_notifications_resources_and_tools_roundtrip() {
        let data_dir = tempfile::tempdir().expect("data");
        let plugin_dir = tempfile::tempdir().expect("plugin");
        let dist_dir = plugin_dir.path().join("dist");
        fs::create_dir_all(&dist_dir).unwrap();
        let app_html = dist_dir.join("agy-app.html");
        fs::write(&app_html, "<!doctype html><html><body>FlyCat</body></html>").unwrap();

        let svc = FeishuSyncService::open_for_test(data_dir.path().to_path_buf());
        let cfg = McpServerConfig {
            plugin_root: Some(plugin_dir.path().to_path_buf()),
            app_html_override: None,
        };

        let responses = run_rpc(
            &[
                json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}),
                // 通知类消息绝不能回包
                json!({"jsonrpc":"2.0","method":"notifications/initialized","params":{}}),
                json!({"jsonrpc":"2.0","id":2,"method":"ping"}),
                json!({"jsonrpc":"2.0","id":3,"method":"resources/list"}),
                json!({"jsonrpc":"2.0","id":4,"method":"resources/read","params":{"uri":UI_RESOURCE_URI}}),
                json!({"jsonrpc":"2.0","id":5,"method":"tools/list"}),
                json!({
                    "jsonrpc":"2.0","id":6,"method":"tools/call",
                    "params":{
                        "name":"fds_save_app_settings",
                        "arguments":{
                            "appId":"cli_test",
                            "appSecret":"top-secret-999",
                            "endpoint":"https://open.feishu.cn/open-apis",
                            "syncRoot":"./synced-docs",
                            "mcpServerName":"user-feishu-mcp",
                            "imageDirName":"_assets"
                        }
                    }
                }),
                json!({"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"fds_get_app_bootstrap","arguments":{}}}),
                json!({"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"get_feishu_sync_summary","arguments":{}}}),
                json!({"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"open_feishu_docs_sync","arguments":{"topic":"tasks"}}}),
                json!({"jsonrpc":"2.0","id":10,"method":"tools/call","params":{"name":"fds_nonexistent","arguments":{}}}),
            ],
            &svc,
            &cfg,
        );

        // 11 条输入里 1 条是 notification，应严格返回 10 条响应
        assert_eq!(responses.len(), 10);
        assert_eq!(responses[0]["result"]["protocolVersion"], "2025-03-26");
        assert_eq!(responses[0]["result"]["serverInfo"]["name"], "feishu-docs-sync");
        assert_eq!(responses[1]["id"], 2);
        assert_eq!(responses[2]["result"]["resources"][0]["uri"], UI_RESOURCE_URI);
        assert_eq!(
            responses[3]["result"]["contents"][0]["mimeType"],
            MCP_APP_MIME_TYPE
        );
        assert!(
            responses[3]["result"]["contents"][0]["text"]
                .as_str()
                .unwrap()
                .contains("FlyCat")
        );

        // tools/list 校验入口双模式与 app-only visibility
        let tools = responses[4]["result"]["tools"].as_array().unwrap();
        let entry = tools
            .iter()
            .find(|t| t["name"] == "open_feishu_docs_sync")
            .expect("entry tool");
        assert_eq!(entry["_meta"]["ui"]["resourceUri"], UI_RESOURCE_URI);
        let entrypoints = entry["_meta"]["com.google.antigravity/ui"]["entrypoints"]
            .as_array()
            .unwrap();
        assert_eq!(entrypoints.len(), 2);

        for t in tools.iter().filter(|t| {
            t["name"]
                .as_str()
                .is_some_and(|n| n.starts_with("fds_"))
        }) {
            assert_eq!(t["_meta"]["ui"]["visibility"], json!(["app"]));
        }

        // 凭据脱敏硬红线：任何工具返回都绝不能出现明文 appSecret
        let save_raw = serde_json::to_string(&responses[5]).unwrap();
        let boot_raw = serde_json::to_string(&responses[6]).unwrap();
        let summary_raw = serde_json::to_string(&responses[7]).unwrap();
        assert!(!save_raw.contains("top-secret-999"));
        assert!(!boot_raw.contains("top-secret-999"));
        assert!(!summary_raw.contains("top-secret-999"));
        assert_eq!(
            responses[6]["result"]["structuredContent"]["data"]["settings"]["hasAppSecret"],
            true
        );
        assert_eq!(
            responses[7]["result"]["structuredContent"]["data"]["configured"],
            true
        );
        assert_eq!(
            responses[8]["result"]["structuredContent"]["initialTopic"],
            "tasks"
        );
        assert_eq!(responses[9]["result"]["isError"], true);
    }

    #[test]
    fn rejects_oversized_or_empty_app_html() {
        let dir = tempfile::tempdir().expect("tempdir");
        let empty = dir.path().join("empty.html");
        fs::write(&empty, b"").unwrap();
        assert!(read_validated_app_html(&empty).is_err());

        let huge = dir.path().join("huge.html");
        fs::write(&huge, vec![b'a'; MAX_APP_HTML_BYTES + 1]).unwrap();
        let err = read_validated_app_html(&huge).expect_err("oversized must fail");
        assert!(err.contains("10 MiB"));
    }
}
