use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const DEFAULT_PROTOCOL_VERSION: &str = "2025-03-26";
pub const UI_RESOURCE_URI: &str = "ui://feishu-docs-sync/app.html";
pub const MCP_APP_MIME_TYPE: &str = "text/html;profile=mcp-app";
pub const MAX_APP_HTML_BYTES: usize = 10 * 1024 * 1024;

pub const ERR_PARSE: i64 = -32700;
pub const ERR_INVALID_REQUEST: i64 = -32600;
pub const ERR_METHOD_NOT_FOUND: i64 = -32601;
pub const ERR_INVALID_PARAMS: i64 = -32602;
pub const ERR_INTERNAL: i64 = -32603;

#[derive(Debug, Deserialize)]
pub struct JsonRpcRequest {
    #[allow(dead_code)]
    pub jsonrpc: Option<String>,
    pub id: Option<Value>,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Serialize)]
pub struct JsonRpcErrorObj {
    pub code: i64,
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct JsonRpcResponse {
    pub jsonrpc: &'static str,
    pub id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<JsonRpcErrorObj>,
}

impl JsonRpcResponse {
    pub fn ok(id: Value, result: Value) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            result: Some(result),
            error: None,
        }
    }

    pub fn err(id: Value, code: i64, message: impl Into<String>) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            result: None,
            error: Some(JsonRpcErrorObj {
                code,
                message: message.into(),
            }),
        }
    }
}

/// 包装 MCP 工具成功返回（兼容 `structuredContent.data` 与 `content[0].text`）。
pub fn wrap_tool_ok(data: Value) -> Value {
    let text = serde_json::to_string(&data).unwrap_or_else(|_| "{}".to_string());
    json!({
        "content": [{ "type": "text", "text": text }],
        "structuredContent": { "data": data }
    })
}

/// 包装 MCP 工具业务失败返回（JSON-RPC 仍为 ok，MCP 协议层标记 `isError: true`）。
pub fn wrap_tool_err(message: impl Into<String>) -> Value {
    let msg = message.into();
    json!({
        "isError": true,
        "content": [{ "type": "text", "text": msg }],
        "structuredContent": { "error": msg }
    })
}
