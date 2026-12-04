use crate::{auth, profiles, wishes};
use axum::{
    Router,
    http::{HeaderValue, StatusCode, header::CACHE_CONTROL},
    middleware::{self, Next},
    response::Response,
    routing::{get, post, put},
};
use sqlx::SqlitePool;
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Instant,
};
use tower_http::services::ServeDir;
use tower_sessions::{MemoryStore, SessionManagerLayer};

#[derive(Clone)]
pub(super) struct AppState {
    pub(super) pool: SqlitePool,
    pub(super) attempts: Arc<Mutex<VecDeque<Instant>>>,
}

impl AppState {
    fn new(pool: SqlitePool) -> Self {
        Self {
            pool,
            attempts: Arc::default(),
        }
    }
}

pub(super) type HttpError = (StatusCode, &'static str);

pub(super) fn database_error(error: sqlx::Error) -> HttpError {
    eprintln!("Database query failed: {error}");
    (StatusCode::INTERNAL_SERVER_ERROR, "database error")
}

// /health
async fn health() -> &'static str {
    "ok"
}

async fn no_cache(request: axum::extract::Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

pub(crate) fn build_app(pool: SqlitePool) -> Router {
    let state = AppState::new(pool);
    let session_manager = SessionManagerLayer::new(MemoryStore::default())
        .with_secure(std::env::var("WISHLIST_HTTPS").as_deref() == Ok("1"));
    Router::new()
        .route("/health", get(health))
        .route("/wishes", get(wishes::wishes).post(wishes::create_wish))
        .route("/login", post(auth::login))
        .route("/logout", post(auth::logout))
        .route(
            "/profile",
            get(profiles::profile).put(profiles::save_profile),
        )
        .route("/partner/profile", get(profiles::partner_profile))
        .route("/partner/wishes", get(wishes::partner_wishes))
        .route(
            "/wishes/{id}",
            put(wishes::wishes_id_put).delete(wishes::wishes_id_delete),
        )
        .layer(session_manager)
        .layer(middleware::from_fn(no_cache))
        .fallback_service(ServeDir::new("web"))
        .with_state(state)
}
