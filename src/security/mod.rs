use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[cfg(target_os = "windows")]
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg(target_os = "windows")]
pub const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

/// 剥离 Windows 扩展长度前缀 `\\?\` 与 `\\?\UNC\`，供资源管理器、终端与界面展示使用。
pub fn strip_windows_verbatim_prefix(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{unc}"));
    }
    if let Some(rest) = raw.strip_prefix(r"\\?\") {
        return PathBuf::from(rest);
    }
    path.to_path_buf()
}

/// 词法级规范化路径（消除 `.` 与 `..`）。
pub fn normalize_lexical_path(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            Component::Prefix(prefix) => normalized.push(prefix.as_os_str()),
            Component::RootDir => normalized.push(component.as_os_str()),
            Component::Normal(part) => normalized.push(part),
        }
    }
    normalized
}

/// 校验目标路径严格位于给定 `root` 目录之内（防 `..` 与符号链接越界）。
pub fn assert_inside_root(root: &Path, candidate: &Path) -> Result<PathBuf, String> {
    let canonical_root = fs::canonicalize(root)
        .map(|p| strip_windows_verbatim_prefix(&p))
        .unwrap_or_else(|_| normalize_lexical_path(root));

    let joined = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        canonical_root.join(candidate)
    };

    let resolved = if joined.exists() {
        fs::canonicalize(&joined)
            .map(|p| strip_windows_verbatim_prefix(&p))
            .map_err(|e| format!("无法规范化路径 {}: {e}", joined.display()))?
    } else {
        let mut cursor = joined.clone();
        let mut tail: Vec<std::ffi::OsString> = Vec::new();
        while !cursor.exists() {
            let Some(name) = cursor.file_name() else {
                break;
            };
            tail.push(name.to_os_string());
            if !cursor.pop() {
                break;
            }
        }
        let mut base = if cursor.exists() {
            fs::canonicalize(&cursor)
                .map(|p| strip_windows_verbatim_prefix(&p))
                .unwrap_or_else(|_| normalize_lexical_path(&cursor))
        } else {
            normalize_lexical_path(&cursor)
        };
        for seg in tail.into_iter().rev() {
            base.push(seg);
        }
        normalize_lexical_path(&base)
    };

    let root_norm = path_compare_key(&canonical_root);
    let cand_norm = path_compare_key(&resolved);

    let inside = cand_norm == root_norm
        || cand_norm
            .strip_prefix(&root_norm)
            .is_some_and(|rest| rest.starts_with('/') || root_norm.ends_with('/'));

    if !inside {
        return Err(format!(
            "路径越界被拦截：{} 不在允许目录 {} 之内",
            resolved.display(),
            canonical_root.display()
        ));
    }

    Ok(resolved)
}

fn path_compare_key(path: &Path) -> String {
    let s = strip_windows_verbatim_prefix(path)
        .to_string_lossy()
        .replace('\\', "/");
    let trimmed = if s.len() > 1 {
        s.trim_end_matches('/').to_string()
    } else {
        s
    };
    #[cfg(target_os = "windows")]
    {
        trimmed.to_ascii_lowercase()
    }
    #[cfg(not(target_os = "windows"))]
    {
        trimmed
    }
}

/// 删除单个文件或目录：生产环境一律移入系统回收站（`trash` crate），单元测试可指定 `use_trash = false` 避免污染回收站。
pub fn safe_delete_path(path: &Path, use_trash: bool) -> Result<bool, String> {
    if !path.exists() {
        return Ok(false);
    }
    if use_trash {
        trash::delete(path).map_err(|e| format!("移入系统回收站失败（{}）：{e}", path.display()))?;
        return Ok(true);
    }
    if path.is_dir() {
        fs::remove_dir_all(path).map_err(|e| format!("删除目录失败（{}）：{e}", path.display()))?;
    } else {
        fs::remove_file(path).map_err(|e| format!("删除文件失败（{}）：{e}", path.display()))?;
    }
    Ok(true)
}

/// 校验外部 URL 白名单（仅允许 `http://`、`https://`、`mailto:`，防注入与任意协议拉起）。
pub fn validate_external_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("外部链接不能为空".into());
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err("外部链接包含非法控制字符".into());
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:")
    {
        Ok(trimmed.to_string())
    } else {
        Err("仅支持打开 http、https 或 mailto 外部链接".into())
    }
}

/// 直接在系统资源管理器中打开目录（全部外部进程强制 `Stdio::null()`，绝不继承 MCP stdout 管道）。
pub fn open_in_explorer(dir_path: &Path) -> Result<(), String> {
    if !dir_path.exists() {
        return Err(format!("目录不存在：{}", dir_path.display()));
    }
    let target = if dir_path.is_file() {
        dir_path.parent().unwrap_or(dir_path)
    } else {
        dir_path
    };
    let clean = strip_windows_verbatim_prefix(
        &fs::canonicalize(target).unwrap_or_else(|_| target.to_path_buf()),
    );

    #[cfg(target_os = "windows")]
    {
        Command::new("explorer.exe")
            .arg(&clean)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("打开资源管理器失败：{e}"))?;
        Ok(())
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(&clean)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("打开 Finder 失败：{e}"))?;
        Ok(())
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(&clean)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("打开文件管理器失败：{e}"))?;
        Ok(())
    }
}

/// 在系统资源管理器中定位并高亮目标文件或子目录。
pub fn reveal_in_explorer(target_path: &Path) -> Result<(), String> {
    if !target_path.exists() {
        return Err(format!("目标路径不存在：{}", target_path.display()));
    }
    let clean = strip_windows_verbatim_prefix(
        &fs::canonicalize(target_path).unwrap_or_else(|_| target_path.to_path_buf()),
    );

    #[cfg(target_os = "windows")]
    {
        let clean_str = clean.to_string_lossy();
        let escaped = clean_str.replace('"', "");
        Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{escaped}\""))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("在资源管理器中定位失败：{e}"))?;
        Ok(())
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg("-R")
            .arg(&clean)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("在 Finder 中定位失败：{e}"))?;
        Ok(())
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let parent = clean.parent().unwrap_or(&clean);
        open_in_explorer(parent)
    }
}

/// 在目标目录打开系统终端（Windows 优先 `wt.exe`，安全回退 `pwsh`/`powershell`/`cmd`，零 `cmd /C` 注入与管道继承）。
pub fn open_in_terminal(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("目录不存在：{}", path.display()));
    }
    let dir = if path.is_file() {
        path.parent().unwrap_or(path)
    } else {
        path
    };
    let clean =
        strip_windows_verbatim_prefix(&fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf()));

    #[cfg(target_os = "windows")]
    {
        if Command::new("wt.exe")
            .arg("-d")
            .arg(&clean)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
        {
            return Ok(());
        }

        for (exe, args) in [
            ("pwsh.exe", &["-NoExit"][..]),
            ("powershell.exe", &["-NoExit"][..]),
            ("cmd.exe", &[][..]),
        ] {
            let mut cmd = Command::new(exe);
            cmd.args(args)
                .current_dir(&clean)
                .creation_flags(CREATE_NEW_CONSOLE)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            if cmd.spawn().is_ok() {
                return Ok(());
            }
        }
        Err("未能找到可用的系统终端（wt / pwsh / powershell / cmd）".into())
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .args(["-a", "Terminal"])
            .arg(&clean)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("打开终端失败：{e}"))?;
        Ok(())
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        for exe in ["x-terminal-emulator", "gnome-terminal", "konsole", "xterm"] {
            if Command::new(exe)
                .current_dir(&clean)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .is_ok()
            {
                return Ok(());
            }
        }
        Err("未找到可用的系统终端程序".into())
    }
}

#[cfg(target_os = "windows")]
fn win32_shell_execute_open(target: &str) -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let verb: Vec<u16> = OsStr::new("open")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let file: Vec<u16> = OsStr::new(target)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let h = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(file.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (h.0 as isize) <= 32 {
        return Err(format!("系统打开失败（错误码 {}）：{target}", h.0 as isize));
    }
    Ok(())
}

/// 使用系统默认应用打开本地文件或目录。
pub fn open_with_default_app(path: &Path) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("路径不存在：{}", path.display()));
    }
    if path.is_dir() {
        return open_in_explorer(path);
    }
    let clean = strip_windows_verbatim_prefix(
        &fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf()),
    );

    #[cfg(target_os = "windows")]
    {
        win32_shell_execute_open(&clean.to_string_lossy())
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(&clean)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("打开文件失败：{e}"))?;
        Ok(())
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(&clean)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("打开文件失败：{e}"))?;
        Ok(())
    }
}

/// 在系统默认浏览器中打开外部链接（严格校验白名单协议）。
pub fn open_external_url(url: &str) -> Result<(), String> {
    let safe_url = validate_external_url(url)?;

    #[cfg(target_os = "windows")]
    {
        win32_shell_execute_open(&safe_url)
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(&safe_url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("打开外部链接失败：{e}"))?;
        Ok(())
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        Command::new("xdg-open")
            .arg(&safe_url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("打开外部链接失败：{e}"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_windows_verbatim_prefixes() {
        assert_eq!(
            strip_windows_verbatim_prefix(Path::new(r"\\?\F:\okzkx\demo")),
            PathBuf::from(r"F:\okzkx\demo")
        );
        assert_eq!(
            strip_windows_verbatim_prefix(Path::new(r"\\?\UNC\server\share\a.md")),
            PathBuf::from(r"\\server\share\a.md")
        );
    }

    #[test]
    fn blocks_parent_traversal_outside_root() {
        let dir = tempfile::tempdir().expect("tempdir");
        let inside = dir.path().join("sub").join("doc.md");
        assert!(assert_inside_root(dir.path(), &inside).is_ok());

        let outside = dir.path().join("..").join("secret.txt");
        assert!(assert_inside_root(dir.path(), &outside).is_err());
    }

    #[test]
    fn validates_external_url_schemes() {
        assert!(validate_external_url("https://feishu.cn/wiki/abc").is_ok());
        assert!(validate_external_url("http://localhost:3000/callback").is_ok());
        assert!(validate_external_url("mailto:test@example.com").is_ok());
        assert!(validate_external_url("javascript:alert(1)").is_err());
        assert!(validate_external_url("file:///C:/Windows/win.ini").is_err());
        assert!(validate_external_url("https://example.com\ncalc").is_err());
    }
}
