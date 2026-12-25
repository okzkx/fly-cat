use serde_json::{Value, json};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

#[test]
fn real_mcp_binary_handles_stdio_protocol_and_plugin_manifests() {
    let bin = env!("CARGO_BIN_EXE_feishu-docs-sync-mcp");
    let data_dir = tempfile::tempdir().expect("data dir");
    let plugin_dir = tempfile::tempdir().expect("plugin dir");
    let dist_dir = plugin_dir.path().join("dist");
    fs::create_dir_all(&dist_dir).unwrap();
    fs::write(
        dist_dir.join("agy-app.html"),
        "<!doctype html><html><head><title>FlyCat</title></head><body>OK</body></html>",
    )
    .unwrap();

    let mut child = Command::new(bin)
        .arg("--mcp")
        .arg(format!("--plugin-root={}", plugin_dir.path().display()))
        .arg(format!("--data_dir={}", data_dir.path().display()))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn feishu-docs-sync-mcp");

    {
        let stdin = child.stdin.as_mut().expect("stdin");
        let msgs = [
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}),
            json!({"jsonrpc":"2.0","method":"notifications/initialized","params":{}}),
            json!({"jsonrpc":"2.0","id":2,"method":"resources/list"}),
            json!({"jsonrpc":"2.0","id":3,"method":"resources/read","params":{"uri":"ui://feishu-docs-sync/app.html"}}),
            json!({"jsonrpc":"2.0","id":4,"method":"tools/list"}),
            json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"fds_get_runtime_info","arguments":{}}}),
            json!({"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"fds_save_preferences","arguments":{"preferences":{"theme":"dark","uiZoom":1.25,"sidebarWidth":300,"sidebarCollapsed":false,"splitPreview":true,"activeTopic":"tasks","windowBounds":null}}}}),
            json!({"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"fds_get_preferences","arguments":{}}}),
        ];
        for m in msgs {
            writeln!(stdin, "{}", serde_json::to_string(&m).unwrap()).unwrap();
        }
        stdin.flush().unwrap();
    }
    // 关闭 stdin 让进程优雅退出
    drop(child.stdin.take());

    let stdout = child.stdout.take().expect("stdout");
    let lines: Vec<Value> = BufReader::new(stdout)
        .lines()
        .map(|l| l.expect("read line"))
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(&l).expect("valid json-rpc response"))
        .collect();

    let status = child.wait().expect("wait child");
    assert!(status.success(), "mcp process should exit 0");

    // 8 条请求含 1 条 notification => 严格 7 条回复
    assert_eq!(lines.len(), 7);
    assert_eq!(lines[0]["result"]["serverInfo"]["name"], "feishu-docs-sync");
    assert_eq!(lines[2]["result"]["contents"][0]["mimeType"], "text/html;profile=mcp-app");
    assert_eq!(lines[4]["result"]["structuredContent"]["data"]["runtime"], "mcp");
    assert_eq!(lines[6]["result"]["structuredContent"]["data"]["theme"], "dark");
    assert_eq!(lines[6]["result"]["structuredContent"]["data"]["uiZoom"], 1.25);

    // 校验根目录 plugin.json 与 mcp_config.json 合法且指向一致
    let repo_root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let plugin_json: Value =
        serde_json::from_str(&fs::read_to_string(repo_root.join("plugin.json")).unwrap()).unwrap();
    assert_eq!(plugin_json["name"], "feishu-docs-sync");
    assert!(repo_root.join(plugin_json["logo"].as_str().unwrap()).is_file());

    let mcp_cfg: Value =
        serde_json::from_str(&fs::read_to_string(repo_root.join("mcp_config.json")).unwrap())
            .unwrap();
    let srv = &mcp_cfg["mcpServers"]["feishu-docs-sync"];
    assert_eq!(srv["command"], "./target/release/feishu-docs-sync-mcp.exe");
    assert!(
        srv["args"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == "--data_dir=${PLUGIN_DATA}")
    );
}
