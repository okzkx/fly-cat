use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

pub const OAUTH_CALLBACK_PORT_START: u16 = 3000;
pub const OAUTH_CALLBACK_PORT_END: u16 = 3010;
pub const OAUTH_CALLBACK_TIMEOUT_SECS: u64 = 300;

/// 绑定 `127.0.0.1:3000..=3010` 首个可用端口，返回 `(listener, port, redirect_uri)`。
/// 桌面端与 MCP 插件端共用，彻底移除 `tauri-plugin-oauth` 耦合。
pub fn bind_oauth_callback_listener(
    port_start: u16,
    port_end: u16,
) -> Result<(TcpListener, u16, String), String> {
    let mut last_err = String::new();
    for port in port_start..=port_end {
        match TcpListener::bind(("127.0.0.1", port)) {
            Ok(listener) => {
                let actual_port = listener
                    .local_addr()
                    .map(|addr| addr.port())
                    .unwrap_or(port);
                let redirect_uri = format!("http://localhost:{actual_port}/callback");
                return Ok((listener, actual_port, redirect_uri));
            }
            Err(err) => {
                last_err = format!("端口 {port} 被占用（{err}）");
            }
        }
    }
    Err(format!(
        "无法初始化本地 OAuth 回调服务（端口 {port_start}–{port_end} 均不可用）：{last_err}"
    ))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OAuthCallbackOutcome {
    Code(String),
    Error(String),
    Cancelled,
}

/// 从 HTTP 请求首行（例如 `GET /callback?code=xxx&state=desktop-login HTTP/1.1`）解析授权码或错误。
pub fn parse_oauth_callback_request(raw_request: &str) -> Option<Result<String, String>> {
    let first_line = raw_request.lines().next()?;
    let target = first_line.split_whitespace().nth(1)?;
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (target, ""),
    };
    if !path.starts_with("/callback") {
        return None;
    }

    let mut code: Option<String> = None;
    let mut err: Option<String> = None;
    let mut err_desc: Option<String> = None;

    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let decoded = urlencoding::decode(v)
            .map(|c| c.into_owned())
            .unwrap_or_else(|_| v.to_string());
        match k {
            "code" if !decoded.trim().is_empty() => code = Some(decoded),
            "error" if !decoded.trim().is_empty() => err = Some(decoded),
            "error_description" if !decoded.trim().is_empty() => err_desc = Some(decoded),
            _ => {}
        }
    }

    if let Some(c) = code {
        return Some(Ok(c));
    }
    if let Some(e) = err {
        let msg = match err_desc {
            Some(d) => format!("飞书授权被拒绝：{e}（{d}）"),
            None => format!("飞书授权被拒绝：{e}"),
        };
        return Some(Err(msg));
    }
    Some(Err("回调地址未携带授权码 code 参数".into()))
}

fn respond_callback_html(stream: &mut TcpStream, ok: bool, detail: &str) {
    let (title, accent, summary) = if ok {
        (
            "飞猫助手授权成功",
            "#16794f",
            "已完成飞书账号授权，可以关闭此浏览器标签页并返回飞猫助手。",
        )
    } else {
        ("飞猫助手授权未完成", "#c23030", detail)
    };
    let safe_summary = summary
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");

    let html = format!(
        "<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"/><title>{title}</title>\
         <style>body{{margin:0;min-height:100vh;display:flex;align-items:center;justify-content:center;\
         background:#f8f4d8;color:#2c2a24;font-family:'Microsoft YaHei UI',system-ui,sans-serif;}}\
         .card{{background:#fcfcf3;border:1px solid #ddd6b8;border-radius:12px;padding:28px 34px;\
         max-width:440px;box-shadow:0 6px 18px rgba(58,50,26,.12);}}\
         h1{{margin:0 0 10px;font-size:18px;color:{accent};}}p{{margin:0;font-size:14px;line-height:1.65;color:#5a574d;}}</style>\
         </head><body><div class=\"card\"><h1>{title}</h1><p>{safe_summary}</p></div></body></html>"
    );

    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        html.len(),
        html
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
}

/// 在阻塞循环中等待一次 `/callback` 请求（支持 `cancel` 取消与 `timeout` 超时）。
pub fn wait_for_oauth_callback(
    listener: TcpListener,
    cancel: Arc<AtomicBool>,
    timeout: Duration,
) -> OAuthCallbackOutcome {
    if listener.set_nonblocking(true).is_err() {
        return OAuthCallbackOutcome::Error("无法将 OAuth 回调端口设置为非阻塞模式".into());
    }

    let deadline = Instant::now() + timeout;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return OAuthCallbackOutcome::Cancelled;
        }
        if Instant::now() >= deadline {
            return OAuthCallbackOutcome::Error("等待飞书授权回调超时，请重新发起授权。".into());
        }

        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_nonblocking(false);
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]);

                match parse_oauth_callback_request(&req) {
                    Some(Ok(code)) => {
                        respond_callback_html(&mut stream, true, "");
                        return OAuthCallbackOutcome::Code(code);
                    }
                    Some(Err(msg)) => {
                        respond_callback_html(&mut stream, false, &msg);
                        return OAuthCallbackOutcome::Error(msg);
                    }
                    None => {
                        // 忽略 favicon.ico 等非 /callback 探测请求，继续等待真实回调
                        let _ = stream.write_all(
                            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                        );
                    }
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(60));
            }
            Err(err) => {
                return OAuthCallbackOutcome::Error(format!("监听 OAuth 回调失败：{err}"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_callback_code_and_ignores_favicon() {
        assert_eq!(
            parse_oauth_callback_request("GET /favicon.ico HTTP/1.1\r\n\r\n"),
            None
        );
        assert_eq!(
            parse_oauth_callback_request(
                "GET /callback?code=abc123&state=desktop-login HTTP/1.1\r\nHost: localhost\r\n\r\n"
            ),
            Some(Ok("abc123".to_string()))
        );
        let err = parse_oauth_callback_request(
            "GET /callback?error=access_denied&error_description=user%20cancelled HTTP/1.1\r\n\r\n",
        )
        .expect("should parse error")
        .expect_err("should be err");
        assert!(err.contains("access_denied"));
        assert!(err.contains("user cancelled"));
    }

    #[test]
    fn loopback_listener_receives_code_over_tcp() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind ephemeral port");
        let port = listener.local_addr().unwrap().port();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_clone = cancel.clone();

        let handle = thread::spawn(move || {
            wait_for_oauth_callback(listener, cancel_clone, Duration::from_secs(5))
        });

        let mut client = TcpStream::connect(("127.0.0.1", port)).expect("connect");
        client
            .write_all(b"GET /callback?code=live-code-42 HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .unwrap();
        let mut resp = String::new();
        let _ = client.read_to_string(&mut resp);
        assert!(resp.contains("200 OK"));
        assert!(resp.contains("飞猫助手授权成功"));

        let outcome = handle.join().expect("thread join");
        assert_eq!(outcome, OAuthCallbackOutcome::Code("live-code-42".into()));
    }
}
