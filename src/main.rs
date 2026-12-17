#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod capture;
mod options;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Map, Value, json};
use tokio::sync::Semaphore;

use capture::BrowserPool;

/// The React UI (web/), built into one self-contained file. build.rs checks that it exists.
const INDEX_HTML: &str = include_str!("../web/dist/index.html");
const DEFAULT_SERVE_PORT: u16 = 4417;

pub struct AppState {
    pub pool: BrowserPool,
    /// Big full page captures are memory hungry, so limit parallel work.
    slots: Semaphore,
}

type Shared = Arc<AppState>;

/// Per user data folder: settings and the WebView profile.
pub fn data_dir() -> PathBuf {
    #[cfg(target_os = "macos")]
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join("Library/Application Support/web-screenshot");
    }
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_DATA_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("web-screenshot")
}

fn settings_path() -> PathBuf {
    data_dir().join("settings.json")
}

fn main() {
    let serve = std::env::args().any(|a| a == "--serve");
    // Set by the macOS app, which runs this binary as its capture backend: exit
    // when the parent closes our stdin (or dies), so no server is left behind.
    let stdin_lifeline = std::env::args().any(|a| a == "--stdin-lifeline");
    if serve {
        attach_console();
    }

    let rt = tokio::runtime::Runtime::new().expect("failed to start the async runtime");
    let state: Shared = Arc::new(AppState { pool: BrowserPool::default(), slots: Semaphore::new(3) });

    // Warm up the browser so the first capture is fast.
    {
        let state = state.clone();
        rt.spawn(async move {
            if let Err(e) = state.pool.get().await {
                eprintln!("[screenshot] browser launch failed: {e:#}");
            }
        });
    }

    // Only reachable from this machine. The app window uses a random free port.
    let port = if serve {
        std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(DEFAULT_SERVE_PORT)
    } else {
        0
    };
    let listener = match rt.block_on(tokio::net::TcpListener::bind(SocketAddr::from(([127, 0, 0, 1], port)))) {
        Ok(l) => l,
        Err(e) => return app::fatal(&format!("Could not start the local server on port {port}: {e}")),
    };
    let url = format!("http://{}", listener.local_addr().expect("listener has an address"));
    rt.spawn(axum::serve(listener, router(state.clone())).into_future());

    if serve {
        println!("web-screenshot API running at {url} (Ctrl+C to stop)");
        let (tx, parent_gone) = tokio::sync::oneshot::channel::<()>();
        if stdin_lifeline {
            // A plain thread: a blocked stdin read must not hold up runtime shutdown.
            std::thread::spawn(move || {
                let _ = std::io::copy(&mut std::io::stdin().lock(), &mut std::io::sink());
                let _ = tx.send(());
            });
        } else {
            std::mem::forget(tx);
        }
        rt.block_on(async {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = parent_gone => {}
            }
            let _ = tokio::time::timeout(std::time::Duration::from_secs(5), state.pool.shutdown()).await;
        });
        return;
    }

    app::run(rt, state, &url);
}

/// In release builds the app has no console. With --serve from a terminal,
/// attach to the parent console so log output is visible.
fn attach_console() {
    #[cfg(windows)]
    unsafe {
        windows_sys::Win32::System::Console::AttachConsole(windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS);
    }
}

fn router(state: Shared) -> Router {
    Router::new()
        .route("/", get(|| async { Html(INDEX_HTML) }))
        .route("/api/devices", get(devices))
        .route("/api/settings", get(get_settings).put(put_settings))
        .route("/api/screenshot", get(screenshot_get).post(screenshot_post))
        .with_state(state)
}

async fn get_settings() -> Response {
    match tokio::fs::read(settings_path()).await {
        Ok(bytes) => ([(header::CONTENT_TYPE, "application/json")], bytes).into_response(),
        Err(_) => Json(json!({})).into_response(),
    }
}

async fn put_settings(body: Bytes) -> Response {
    if serde_json::from_slice::<Map<String, Value>>(&body).is_err() {
        return error(StatusCode::BAD_REQUEST, "Settings must be a JSON object");
    }
    let path = settings_path();
    if let Some(dir) = path.parent() {
        let _ = tokio::fs::create_dir_all(dir).await;
    }
    match tokio::fs::write(&path, &body).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, &format!("Could not save settings: {e}")),
    }
}

async fn devices() -> Json<Value> {
    let list: Vec<Value> = options::DEVICE_PRESETS
        .iter()
        .map(|p| {
            json!({
                "id": p.id, "label": p.label, "width": p.width, "height": p.height,
                "scale": p.scale, "mobile": p.is_mobile, "touch": p.has_touch,
            })
        })
        .collect();
    Json(json!(list))
}

async fn screenshot_get(State(state): State<Shared>, Query(params): Query<HashMap<String, String>>) -> Response {
    let input: Map<String, Value> = params.into_iter().map(|(k, v)| (k, Value::String(v))).collect();
    handle(state, input).await
}

async fn screenshot_post(State(state): State<Shared>, body: Result<Json<Value>, axum::extract::rejection::JsonRejection>) -> Response {
    match body {
        Ok(Json(Value::Object(map))) => handle(state, map).await,
        Ok(_) => error(StatusCode::BAD_REQUEST, "Request body must be a JSON object"),
        Err(_) => error(StatusCode::BAD_REQUEST, "Request body must be valid JSON"),
    }
}

fn error(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}

fn file_name(url: &str, device: &str, ext: &str) -> String {
    let host = url.split("://").nth(1).unwrap_or(url).split(['/', '?', '#']).next().unwrap_or("page");
    let host: String = host.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' }).collect();
    format!("{host}-{device}.{ext}")
}

async fn handle(state: Shared, input: Map<String, Value>) -> Response {
    let opts = match options::parse(&input) {
        Ok(o) => o,
        Err(e) => return error(StatusCode::BAD_REQUEST, &e.0),
    };
    let download = matches!(input.get("download"), Some(Value::Bool(true)))
        || matches!(input.get("download"), Some(Value::String(s)) if s == "1" || s == "true");

    let _slot = state.slots.acquire().await.expect("semaphore closed");
    let started = Instant::now();
    println!("[screenshot] {} ({}, {}x{} @{}x{})", opts.url, opts.device, opts.width, opts.height, opts.scale, if opts.full_page { ", full page" } else { "" });

    match capture::capture(&state.pool, &opts).await {
        Ok(res) => {
            let ms = started.elapsed().as_millis();
            println!("[screenshot]   done in {ms} ms: {}x{} px, {} tile(s), {} KB", res.width, res.height, res.tiles, res.image.len() / 1024);
            let name = file_name(&opts.url, &opts.device, opts.format.ext());
            let mut headers = HeaderMap::new();
            let mut set = |k: &'static str, v: String| {
                if let Ok(v) = HeaderValue::from_str(&v) {
                    headers.insert(k, v);
                }
            };
            set(header::CONTENT_TYPE.as_str(), opts.format.mime().to_string());
            set(header::CONTENT_DISPOSITION.as_str(), format!("{}; filename=\"{name}\"", if download { "attachment" } else { "inline" }));
            set(header::CACHE_CONTROL.as_str(), "no-store".into());
            set("x-image-width", res.width.to_string());
            set("x-image-height", res.height.to_string());
            set("x-capture-ms", ms.to_string());
            set("x-file-name", name);
            let mut warnings = Vec::new();
            if res.load_timed_out {
                warnings.push("The page did not finish loading before the timeout; captured what had rendered.".to_string());
            }
            if res.truncated {
                warnings.push(format!("Page is taller than {} px allows for {}; the capture was cut off.", opts.format.max_height(), opts.format.ext().to_uppercase()));
            }
            if !warnings.is_empty() {
                set("x-warning", warnings.join(" "));
            }
            (StatusCode::OK, headers, res.image).into_response()
        }
        Err(e) => {
            let msg = format!("{e:#}");
            eprintln!("[screenshot]   failed: {msg}");
            let status = if msg.contains("net::ERR_") || msg.starts_with("Could not load") { StatusCode::BAD_GATEWAY } else { StatusCode::INTERNAL_SERVER_ERROR };
            error(status, &msg)
        }
    }
}
