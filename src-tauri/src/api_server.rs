//! Optional loopback-only HTTP API. Disabled by default. When enabled a
//! random token is required on every request; the server never binds to a
//! public interface.

use tauri::Manager;

use crate::models::StartOptions;

/// Token used by the running server. Updated in place so a new token takes
/// effect without restarting the process.
static TOKEN: std::sync::OnceLock<std::sync::RwLock<String>> = std::sync::OnceLock::new();
static SHUTDOWN: std::sync::OnceLock<
    std::sync::Mutex<Option<tokio::sync::oneshot::Sender<()>>>,
> = std::sync::OnceLock::new();

fn token_cell() -> &'static std::sync::RwLock<String> {
    TOKEN.get_or_init(|| std::sync::RwLock::new(String::new()))
}

fn shutdown_cell() -> &'static std::sync::Mutex<Option<tokio::sync::oneshot::Sender<()>>> {
    SHUTDOWN.get_or_init(|| std::sync::Mutex::new(None))
}

/// Start (or restart) the loopback server with the given token.
pub fn start(app: tauri::AppHandle, token: String) {
    *token_cell().write().unwrap_or_else(|e| e.into_inner()) = token;
    let (tx, rx) = tokio::sync::oneshot::channel();
    {
        let mut cell = shutdown_cell().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(old) = cell.take() {
            let _ = old.send(());
        }
        *cell = Some(tx);
    }
    tauri::async_runtime::spawn(async move {
        serve(app, 17842, rx).await;
    });
}

/// Stop the server if it is running.
pub fn stop() {
    let mut cell = shutdown_cell().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(old) = cell.take() {
        let _ = old.send(());
    }
}

pub async fn serve(
    app: tauri::AppHandle,
    port: u16,
    mut shutdown: tokio::sync::oneshot::Receiver<()>,
) {
    let listener = match tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
        Ok(listener) => listener,
        Err(e) => {
            tracing::warn!("local API could not start on port {port}: {e}");
            return;
        }
    };
    static CONN_SEM: std::sync::OnceLock<std::sync::Arc<tokio::sync::Semaphore>> =
        std::sync::OnceLock::new();
    let sem = CONN_SEM.get_or_init(|| std::sync::Arc::new(tokio::sync::Semaphore::new(8)));
    loop {
        let accepted = tokio::select! {
            _ = &mut shutdown => break,
            accepted = listener.accept() => accepted,
        };
        let Ok((mut stream, _)) = accepted else {
            continue;
        };
        let Ok(permit) = sem.clone().try_acquire_owned() else {
            // Too many open connections. Close this one immediately.
            continue;
        };
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let _permit = permit;
            // One slow client must not hold a permit forever: the header read
            // has per-read timeouts, and this caps the whole exchange.
            let _ = tokio::time::timeout(
                std::time::Duration::from_secs(30),
                handle(&app, &mut stream),
            )
            .await;
        });
    }
}

async fn handle(app: &tauri::AppHandle, stream: &mut tokio::net::TcpStream) {
    use tokio::io::AsyncReadExt;
    let token = token_cell()
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let mut buffer = Vec::with_capacity(8192);
    let mut chunk = [0u8; 4096];
    // Read until the header terminator, then keep reading the declared body.
    loop {
        let Ok(Ok(size)) = tokio::time::timeout(
            std::time::Duration::from_secs(5),
            stream.read(&mut chunk),
        )
        .await
        else {
            return;
        };
        if size == 0 {
            return;
        }
        buffer.extend_from_slice(&chunk[..size]);
        if buffer.len() > 65536 {
            return;
        }
        if let Some(pos) = buffer.windows(4).position(|w| w == b"\r\n\r\n") {
            let header = String::from_utf8_lossy(&buffer[..pos]).to_ascii_lowercase();
            let needed = header
                .lines()
                .find_map(|line| {
                    line.strip_prefix("content-length:")
                        .and_then(|value| value.trim().parse::<usize>().ok())
                })
                .unwrap_or(0)
                .min(65536);
            if buffer.len() >= pos + 4 + needed {
                break;
            }
        }
    }
    let request = String::from_utf8_lossy(&buffer).to_string();
    let provided = bearer_token(&request);
    let authorized = constant_time_eq(provided.as_bytes(), token.as_bytes());
    let (method, route) = request_route(&request);
    let (status, body): (u16, String) = if !authorized {
        (401, "{\"error\":\"unauthorized\"}".to_string())
    } else if method == "GET" && route == "/status" {
        let count = app
            .try_state::<crate::AppState>()
            .map(|state| state.queue.snapshot().len())
            .unwrap_or(0);
        (200, format!("{{\"queue\":{count}}}"))
    } else if method == "POST" && route == "/add" {
        let payload = request
            .split_once("\r\n\r\n")
            .map(|(_, body)| body)
            .unwrap_or("");
        let url = serde_json::from_str::<serde_json::Value>(payload)
            .ok()
            .and_then(|value| value.get("url").and_then(|u| u.as_str()).map(str::to_string));
        let Some(url) = url else {
            return respond(stream, 400, "{\"error\":\"missing url\"}").await;
        };
        let options = StartOptions::for_url(url.clone());
        let added = app
            .try_state::<crate::AppState>()
            .and_then(|state| {
                state
                    .queue
                    .start_counted(app, &options.url, &options)
                    .map(|(_, inserted)| inserted)
                    .ok()
            })
            .unwrap_or(false);
        if added {
            (200, "{\"queued\":true}".to_string())
        } else {
            (200, "{\"queued\":false}".to_string())
        }
    } else {
        (404, "{\"error\":\"not found\"}".to_string())
    };
    respond(stream, status, &body).await;
}

/// Compare without leaking where the first difference is.
fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Method and path from the request line. Matching is exact, so
/// `/status-anything` is not the status route.
fn request_route(request: &str) -> (&str, &str) {
    let mut parts = request.lines().next().unwrap_or("").split_whitespace();
    (parts.next().unwrap_or(""), parts.next().unwrap_or(""))
}

/// Token from the Authorization header. The scheme is case-insensitive and
/// the token itself keeps its case.
fn bearer_token(request: &str) -> &str {
    let value = request
        .lines()
        .find(|line| line.to_ascii_lowercase().starts_with("authorization:"))
        .and_then(|line| line.split_once(':'))
        .map(|(_, value)| value.trim())
        .unwrap_or("");
    match value.split_once(' ') {
        Some((scheme, rest)) if scheme.eq_ignore_ascii_case("bearer") => rest.trim(),
        _ => value,
    }
}

async fn respond(stream: &mut tokio::net::TcpStream, status: u16, body: &str) {
    use tokio::io::AsyncWriteExt;
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        _ => "Error",
    };
    let response = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.flush().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_time_eq_compares_exactly() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"ab"));
        assert!(!constant_time_eq(b"", b"a"));
        assert!(constant_time_eq(b"", b""));
    }

    #[test]
    fn request_route_is_exact() {
        assert_eq!(request_route("GET /status HTTP/1.1"), ("GET", "/status"));
        assert_eq!(request_route("POST /add HTTP/1.1"), ("POST", "/add"));
        assert_eq!(request_route("GET /status-extra HTTP/1.1"), ("GET", "/status-extra"));
        assert_eq!(request_route(""), ("", ""));
    }

    #[test]
    fn bearer_token_handles_scheme_case() {
        assert_eq!(bearer_token("Authorization: Bearer abc"), "abc");
        assert_eq!(bearer_token("authorization: bearer AbC"), "AbC");
        assert_eq!(bearer_token("Authorization: abc"), "abc");
        assert_eq!(bearer_token("X-Other: abc"), "");
    }
}
