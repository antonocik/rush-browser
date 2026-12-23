use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::{OriginalUri, Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use rust_embed::RustEmbed;
use serde::{Deserialize, Serialize};

#[cfg(all(feature = "gui", not(any(target_os = "android", target_os = "ios"))))]
pub mod gui;
pub mod proxy;
pub mod store;

use store::{Entry, Store};

#[derive(RustEmbed)]
#[folder = "static/"]
struct Assets;

#[derive(Clone)]
struct AppState {
    store: Arc<Store>,
    static_dir: Option<PathBuf>,
    /// Set by the window shell: a second launch asks the running instance for another window
    /// instead of starting a competing engine. `None` in server-only mode.
    window_hook: Option<WindowHook>,
}

/// Callback the window shell installs so a second launch can ask for another window.
pub type WindowHook = Arc<dyn Fn(Option<String>) + Send + Sync>;

#[derive(Debug, Clone)]
pub struct Config {
    pub host: IpAddr,
    pub port: u16,
    pub data_dir: PathBuf,
    pub static_dir: Option<PathBuf>,
}

impl Config {
    pub fn from_env() -> Self {
        let data_dir = std::env::var_os("RUSH_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(default_data_dir);
        let static_dir: PathBuf =
            PathBuf::from(std::env::var("RUSH_STATIC_DIR").unwrap_or_else(|_| "static".into()));
        let port = std::env::var("PORT")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(12000);
        let host = std::env::var("RUSH_HOST")
            .ok()
            .and_then(|h| h.parse().ok())
            .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST));
        Self {
            host,
            port,
            data_dir,
            static_dir: static_dir.is_dir().then_some(static_dir),
        }
    }

    pub fn url(&self) -> String {
        let host = if self.host.is_unspecified() {
            "127.0.0.1".to_string()
        } else if self.host.is_ipv6() {
            format!("[{}]", self.host)
        } else {
            self.host.to_string()
        };
        format!("http://{host}:{}", self.port)
    }
}

/// `base` with the page a CLI argument asked for attached as `?open=`, which `boot()` in `app.js`
/// turns into the first tab.
pub fn open_url(base: &str, target: Option<&str>) -> String {
    let Some(target) = target else {
        return base.to_string();
    };
    match url::Url::parse(base) {
        Ok(mut parsed) => {
            parsed.query_pairs_mut().append_pair("open", target);
            parsed.to_string()
        }
        Err(_) => base.to_string(),
    }
}

/// Windows installs the binary under `%ProgramFiles%`, so the working directory is read-only;
/// user data belongs in `%APPDATA%\Rush`. Portable builds on other systems keep `./data`.
fn default_data_dir() -> PathBuf {
    #[cfg(windows)]
    if let Some(appdata) = std::env::var_os("APPDATA") {
        if !appdata.is_empty() {
            return PathBuf::from(appdata).join("Rush");
        }
    }
    PathBuf::from("data")
}

#[derive(Deserialize)]
struct WindowPayload {
    #[serde(default)]
    url: Option<String>,
}

#[derive(Deserialize)]
struct VisitPayload {
    url: String,
    #[serde(default)]
    title: String,
}

#[derive(Serialize)]
struct OkResponse {
    ok: bool,
}

#[derive(Serialize)]
struct BookmarkResponse {
    ok: bool,
    bookmark: Entry,
}

async fn request_window(
    State(state): State<AppState>,
    body: Option<Json<WindowPayload>>,
) -> StatusCode {
    let Some(hook) = state.window_hook.clone() else {
        return StatusCode::NOT_IMPLEMENTED;
    };
    hook(body.and_then(|Json(payload)| payload.url));
    StatusCode::ACCEPTED
}

async fn health() -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "ok",
        "app": "rush-browser",
        "version": env!("CARGO_PKG_VERSION"),
        "engine": "rust",
    }))
}

async fn list_history(State(state): State<AppState>) -> impl IntoResponse {
    Json(state.store.history())
}

async fn push_history(
    State(state): State<AppState>,
    Json(payload): Json<VisitPayload>,
) -> impl IntoResponse {
    if payload.url.trim().is_empty() {
        return StatusCode::BAD_REQUEST.into_response();
    }
    state.store.add_history(payload.url, payload.title);
    Json(OkResponse { ok: true }).into_response()
}

async fn clear_history(State(state): State<AppState>) -> impl IntoResponse {
    state.store.clear_history();
    Json(OkResponse { ok: true })
}

async fn drop_history(State(state): State<AppState>, Path(id): Path<u64>) -> impl IntoResponse {
    state.store.remove_history(id);
    Json(OkResponse { ok: true })
}

async fn list_bookmarks(State(state): State<AppState>) -> impl IntoResponse {
    Json(state.store.bookmarks())
}

async fn create_bookmark(
    State(state): State<AppState>,
    Json(payload): Json<VisitPayload>,
) -> impl IntoResponse {
    if payload.url.trim().is_empty() {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let bookmark = state.store.add_bookmark(payload.url, payload.title);
    Json(BookmarkResponse { ok: true, bookmark }).into_response()
}

async fn drop_bookmark(State(state): State<AppState>, Path(id): Path<u64>) -> impl IntoResponse {
    state.store.remove_bookmark(id);
    Json(OkResponse { ok: true })
}

fn content_type(path: &str) -> &'static str {
    match path.rsplit('.').next().unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "webmanifest" => "application/manifest+json",
        _ => "application/octet-stream",
    }
}

fn asset_response(name: &str, body: Vec<u8>) -> Response {
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, content_type(name)),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        body,
    )
        .into_response()
}

async fn asset(State(state): State<AppState>, OriginalUri(uri): OriginalUri) -> Response {
    let mut rel = uri.path().trim_start_matches('/').to_string();
    if rel.is_empty() {
        rel = "index.html".into();
    }
    if rel.contains("..") {
        return StatusCode::NOT_FOUND.into_response();
    }

    if let Some(dir) = &state.static_dir {
        if let Ok(bytes) = std::fs::read(dir.join(&rel)) {
            return asset_response(&rel, bytes);
        }
    }

    match Assets::get(&rel) {
        Some(file) => asset_response(&rel, file.data.into_owned()),
        None => (StatusCode::NOT_FOUND, "404 — tidak ditemukan").into_response(),
    }
}

fn router(state: AppState) -> Router {
    let api = Router::new()
        .route("/health", get(health))
        .route("/window", post(request_window))
        .route("/page", get(proxy::page))
        .route("/favicon", get(proxy::favicon))
        .route(
            "/history",
            get(list_history).post(push_history).delete(clear_history),
        )
        .route("/history/:id", delete(drop_history))
        .route("/bookmarks", get(list_bookmarks).post(create_bookmark))
        .route("/bookmarks/:id", delete(drop_bookmark))
        .with_state(state.clone());

    Router::new()
        .nest("/api", api)
        .route("/healthz", get(health))
        .fallback(asset)
        .with_state(state)
}

pub async fn serve(cfg: Config) -> std::io::Result<()> {
    serve_with(cfg, |_| {}).await
}

/// Binds the configured address, reports it through `ready`, then serves forever.
pub async fn serve_with<F>(cfg: Config, ready: F) -> std::io::Result<()>
where
    F: FnOnce(SocketAddr),
{
    serve_with_window(cfg, ready, None).await
}

/// As [`serve_with`], plus a hook that the window shell installs so `POST /api/window` can ask
/// for another window.
pub async fn serve_with_window<F>(
    cfg: Config,
    ready: F,
    window_hook: Option<WindowHook>,
) -> std::io::Result<()>
where
    F: FnOnce(SocketAddr),
{
    let state = AppState {
        store: Arc::new(Store::load(cfg.data_dir.clone())),
        static_dir: cfg.static_dir.clone(),
        window_hook,
    };
    let app = router(state);
    let addr = SocketAddr::new(cfg.host, cfg.port);
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let local = listener.local_addr().unwrap_or(addr);
    tracing::info!("Rush berjalan di http://{local}");
    ready(local);
    axum::serve(listener, app).await
}

/// Starts the server on a background thread. Used by the Android and iOS wrappers.
pub fn start_background(cfg: Config) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("rush-server".into())
        .spawn(move || {
            let runtime = match tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    tracing::error!("runtime tokio gagal dibuat: {e}");
                    return;
                }
            };
            if let Err(e) = runtime.block_on(serve(cfg)) {
                tracing::error!("server berhenti: {e}");
            }
        })?;
    Ok(())
}

/// Like [`start_background`], but reports the bound address (or the bind error) through a
/// channel so the desktop window knows which URL to load before it paints.
pub fn start_background_with(
    cfg: Config,
    window_hook: Option<WindowHook>,
) -> std::io::Result<std::sync::mpsc::Receiver<std::io::Result<SocketAddr>>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("rush-server".into())
        .spawn(move || {
            let runtime = match tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    let _ = tx.send(Err(e));
                    return;
                }
            };
            let ready = {
                let tx = tx.clone();
                move |addr| {
                    let _ = tx.send(Ok(addr));
                }
            };
            if let Err(e) = runtime.block_on(serve_with_window(cfg, ready, window_hook)) {
                let _ = tx.send(Err(e));
            }
        })?;
    Ok(rx)
}

/// C entry point for the iOS wrapper. Returns 0 on success, -1 when the thread cannot start.
///
/// # Safety
/// `data_dir` must be null or a valid NUL-terminated C string.
#[no_mangle]
pub unsafe extern "C" fn rush_start_server(
    port: u16,
    data_dir: *const std::os::raw::c_char,
) -> i32 {
    let dir = if data_dir.is_null() {
        PathBuf::from("data")
    } else {
        PathBuf::from(
            std::ffi::CStr::from_ptr(data_dir)
                .to_string_lossy()
                .into_owned(),
        )
    };
    let cfg = Config {
        host: IpAddr::V4(Ipv4Addr::LOCALHOST),
        port,
        data_dir: dir,
        static_dir: None,
    };
    match start_background(cfg) {
        Ok(()) => 0,
        Err(_) => -1,
    }
}

#[cfg(target_os = "android")]
mod android {
    use jni::objects::{JClass, JString};
    use jni::sys::jint;
    use jni::JNIEnv;

    use super::rush_start_server;

    #[no_mangle]
    pub extern "system" fn Java_dev_rush_browser_MainActivity_rushStart<'local>(
        mut env: JNIEnv<'local>,
        _class: JClass<'local>,
        port: jint,
        data_dir: JString<'local>,
    ) -> jint {
        let dir: String = env
            .get_string(&data_dir)
            .map(|s| s.into())
            .unwrap_or_else(|_| "/data/local/tmp".to_string());
        let c_dir = match std::ffi::CString::new(dir) {
            Ok(v) => v,
            Err(_) => return -1,
        };
        unsafe { rush_start_server(port as u16, c_dir.as_ptr()) as jint }
    }
}
