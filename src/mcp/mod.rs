pub mod protocol;
pub mod server;
pub mod tools;

pub use protocol::*;
pub use server::{McpServerConfig, read_validated_app_html, resolve_app_html_path, serve_stdio_loop};
