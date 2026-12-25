use std::path::PathBuf;

/// 统一命令行启动参数（桌面端与无头 MCP/CLI 服务端共用）
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CliOptions {
    pub mcp_mode: bool,
    pub show_help: bool,
    pub show_version: bool,
    pub self_check: bool,
    pub json_output: bool,
    pub subcommand: Option<String>,
    pub data_dir: Option<PathBuf>,
    pub plugin_root: Option<PathBuf>,
    pub app_html: Option<PathBuf>,
    pub open_settings: Option<String>,
}

fn non_empty_path(raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(PathBuf::from(trimmed))
    }
}

/// 解析命令行参数。
///
/// 特别约定（对齐 `projects-mgr` 与 Antigravity 宿主）：
/// - 同时兼容 `--data-dir`、`--data_dir` 与 `--state-dir`（支持 `=value` 与空格两段式）；
/// - 当参数值为空串（例如 AGY 将 `${PLUGIN_DATA}` 展开为空）时视为未设置，自动回落原生共享目录。
pub fn parse_cli_args<I, S>(args: I) -> CliOptions
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let items: Vec<String> = args.into_iter().map(|s| s.as_ref().to_string()).collect();
    let mut opts = CliOptions::default();
    let mut idx = 0usize;

    while idx < items.len() {
        let arg = items[idx].as_str();
        match arg {
            "--mcp" => opts.mcp_mode = true,
            "--help" | "-h" => opts.show_help = true,
            "--version" | "-V" => opts.show_version = true,
            "--self-check" => opts.self_check = true,
            "--json" => opts.json_output = true,
            "--data-dir" | "--data_dir" | "--state-dir" => {
                if let Some(next) = items.get(idx + 1) {
                    if !next.starts_with("--") {
                        opts.data_dir = non_empty_path(next);
                        idx += 1;
                    }
                }
            }
            "--plugin-root" => {
                if let Some(next) = items.get(idx + 1) {
                    if !next.starts_with("--") {
                        opts.plugin_root = non_empty_path(next);
                        idx += 1;
                    }
                }
            }
            "--app-html" => {
                if let Some(next) = items.get(idx + 1) {
                    if !next.starts_with("--") {
                        opts.app_html = non_empty_path(next);
                        idx += 1;
                    }
                }
            }
            "--open-settings" => {
                if let Some(next) = items.get(idx + 1) {
                    if !next.starts_with("--") {
                        let t = next.trim();
                        if !t.is_empty() {
                            opts.open_settings = Some(t.to_string());
                        }
                        idx += 1;
                    }
                }
            }
            _ => {
                if let Some(val) = arg
                    .strip_prefix("--data-dir=")
                    .or_else(|| arg.strip_prefix("--data_dir="))
                    .or_else(|| arg.strip_prefix("--state-dir="))
                {
                    opts.data_dir = non_empty_path(val);
                } else if let Some(val) = arg.strip_prefix("--plugin-root=") {
                    opts.plugin_root = non_empty_path(val);
                } else if let Some(val) = arg.strip_prefix("--app-html=") {
                    opts.app_html = non_empty_path(val);
                } else if let Some(val) = arg.strip_prefix("--open-settings=") {
                    let t = val.trim();
                    if !t.is_empty() {
                        opts.open_settings = Some(t.to_string());
                    }
                } else if !arg.starts_with('-') && opts.subcommand.is_none() {
                    opts.subcommand = Some(arg.to_string());
                }
            }
        }
        idx += 1;
    }

    opts
}

/// Windows 发布版使用 `windows_subsystem = "windows"` 隐藏黑窗；当显式传 `--version`/`--self-check` 时附着父控制台以打印输出。
pub fn attach_parent_console_if_needed() {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_plugin_data_falls_back_to_none() {
        let opts = parse_cli_args([
            "--mcp",
            "--plugin-root=F:/okzkx/feishu_docs_sync",
            "--data_dir=",
        ]);
        assert!(opts.mcp_mode);
        assert_eq!(opts.data_dir, None);
        assert_eq!(
            opts.plugin_root,
            Some(PathBuf::from("F:/okzkx/feishu_docs_sync"))
        );
    }

    #[test]
    fn parses_state_dir_and_open_settings_both_forms() {
        let opts = parse_cli_args([
            "--state-dir",
            "C:/tmp/fds-test",
            "--open-settings=appearance",
            "--self-check",
        ]);
        assert!(opts.self_check);
        assert_eq!(opts.data_dir, Some(PathBuf::from("C:/tmp/fds-test")));
        assert_eq!(opts.open_settings.as_deref(), Some("appearance"));
    }

    #[test]
    fn empty_two_token_data_dir_does_not_consume_next_flag() {
        let opts = parse_cli_args(["--data-dir", "--mcp", "--version"]);
        assert_eq!(opts.data_dir, None);
        assert!(opts.mcp_mode);
        assert!(opts.show_version);
    }

    #[test]
    fn parses_headless_subcommand_help_and_json() {
        let opts = parse_cli_args(["summary", "--json", "--data-dir", "C:/tmp/fds"]);
        assert_eq!(opts.subcommand.as_deref(), Some("summary"));
        assert!(opts.json_output);
        assert_eq!(opts.data_dir, Some(PathBuf::from("C:/tmp/fds")));

        let help = parse_cli_args(["--help"]);
        assert!(help.show_help);
    }
}
