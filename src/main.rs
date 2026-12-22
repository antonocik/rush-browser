mod proxy;
mod store;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::{delete, get};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use tower_http::services::ServeDir;
use tracing_subscriber::EnvFilter;

use store::{Entry, Store};

#[derive(Clone)]
struct AppState {
    store: Arc<Store>,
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
    Json(BookmarkResponse {
        ok: true,
        bookmark,
    })
    .into_response()
}

async fn drop_bookmark(State(state): State<AppState>, Path(id): Path<u64>) -> impl IntoResponse {
    state.store.remove_bookmark(id);
    Json(OkResponse { ok: true })
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let data_dir = PathBuf::from(std::env::var("RUSH_DATA_DIR").unwrap_or_else(|_| "data".into()));
    let static_dir =
        PathBuf::from(std::env::var("RUSH_STATIC_DIR").unwrap_or_else(|_| "static".into()));
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(12000);

    let state = AppState {
        store: Arc::new(Store::load(data_dir)),
    };

    let api = Router::new()
        .route("/health", get(health))
        .route("/page", get(proxy::page))
        .route("/favicon", get(proxy::favicon))
        .route("/history", get(list_history).post(push_history).delete(clear_history))
        .route("/history/:id", delete(drop_history))
        .route("/bookmarks", get(list_bookmarks).post(create_bookmark))
        .route("/bookmarks/:id", delete(drop_bookmark))
        .with_state(state);

    let app = Router::new()
        .nest("/api", api)
        .route("/healthz", get(health))
        .fallback_service(ServeDir::new(&static_dir).append_index_html_on_directories(true));

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .unwrap_or_else(|e| panic!("tidak dapat membuka port {port}: {e}"));
    tracing::info!("Rush berjalan di http://{addr} (static: {})", static_dir.display());
    axum::serve(listener, app).await.expect("server gagal");
}
