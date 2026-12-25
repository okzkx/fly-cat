//! 飞猫助手（FlyCat）纯 Rust 业务核心库
//!
//! 严格零 `tauri::*` 依赖，供 Tauri v2 桌面薄壳与 SEP-1865 MCP App 服务端 100% 复用。

pub mod cli;
pub mod feishu;
pub mod logging;
pub mod mcp;
pub mod model;
pub mod render;
pub mod security;
pub mod service;
pub mod storage;
pub mod sync;
