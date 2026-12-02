use crate::cards::{CardError, Category, WishCard};
use argon2::{Argon2, PasswordHash, PasswordVerifier};
use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tower_http::services::ServeDir;
use tower_sessions::{MemoryStore, Session, SessionManagerLayer};

#[derive(Deserialize)]
struct CreateWishRequest {
    name: String,
    category: Category,
    note: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
struct WishResponse {
    id: i64,
    name: String,
    category: String,
    note: Option<String>,
}

#[derive(Deserialize)]
struct LoginRequest {
    login: String,
    password: String,
}

type HttpError = (StatusCode, &'static str);

fn database_error(error: sqlx::Error) -> HttpError {
    eprintln!("Wish database query failed: {error}");
    (StatusCode::INTERNAL_SERVER_ERROR, "database error")
}

// /health
async fn health() -> &'static str {
    "ok"
}

// /login post
async fn login(
    State(state): State<AppState>,
    session: Session,
    Json(data): Json<LoginRequest>,
) -> Result<StatusCode, HttpError> {
    let LoginRequest { login, password } = data;
    if let Some(user_id) = authenticate(&state.pool, login, password).await? {
        session
            .cycle_id()
            .await
            .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "session error"))?;
        session
            .insert("user_id", user_id)
            .await
            .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "session error"))?;
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err((StatusCode::UNAUTHORIZED, "invalid login or password"))
    }
}

// /wishes (get)
async fn wishes(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<Vec<WishResponse>>, HttpError> {
    let user_id = require_user_id(&session).await?;
    let rows = sqlx::query_as::<_, WishResponse>(
        "SELECT id, name, category, note FROM wishes WHERE owner_id = (?) ORDER BY id",
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await
    .map_err(database_error)?;

    Ok(Json(rows))
}

// /wishes (post)
async fn create_wish(
    State(state): State<AppState>,
    session: Session,
    Json(data): Json<CreateWishRequest>,
) -> Result<(StatusCode, Json<WishResponse>), HttpError> {
    let user_id = require_user_id(&session).await?;
    let card = WishCard::new(data.category, &data.name, None).map_err(|error| match error {
        CardError::EmptyName => (StatusCode::UNPROCESSABLE_ENTITY, "name is empty"),
    })?;
    let (category, name, _) = card.into_parts();

    let row = sqlx::query_as::<_, WishResponse>(
        "INSERT INTO wishes (name, category, note, owner_id) VALUES (?, ?, ?, ?)
         RETURNING id, name, category, note",
    )
    .bind(name)
    .bind(category.as_str())
    .bind(data.note)
    .bind(user_id)
    .fetch_one(&state.pool)
    .await
    .map_err(database_error)?;

    Ok((StatusCode::CREATED, Json(row)))
}

// /partner/wishes get
async fn partner_wishes(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<Vec<WishResponse>>, HttpError> {
    let user_id = require_user_id(&session).await?;
    let rows = sqlx::query_as::<_, WishResponse>(
        "SELECT wishes.id, wishes.name, wishes.category, wishes.note FROM wishes
        JOIN users ON wishes.owner_id = users.id
        WHERE users.id != (?)
        AND users.password_hash IS NOT NULL
        ORDER BY wishes.id
        ",
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await
    .map_err(database_error)?;

    Ok(Json(rows))
}

#[derive(Clone)]
struct AppState {
    pool: SqlitePool,
}

impl AppState {
    fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

async fn require_user_id(session: &Session) -> Result<i64, HttpError> {
    session
        .get::<i64>("user_id")
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "session error"))?
        .ok_or((StatusCode::UNAUTHORIZED, "unable to authorize"))
}

async fn authenticate(
    pool: &SqlitePool,
    login: String,
    password: String,
) -> Result<Option<i64>, HttpError> {
    let row = sqlx::query_as::<_, (i64, Option<String>)>(
        "SELECT id, password_hash FROM users WHERE login = ?",
    )
    .bind(login)
    .fetch_optional(pool)
    .await
    .map_err(database_error)?;
    let Some((id, Some(hash))) = row else {
        return Ok(None);
    };
    tokio::task::spawn_blocking(move || {
        let parsed_hash = PasswordHash::new(&hash).map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "invalid stored password hash",
            )
        })?;
        let verifier = Argon2::default();
        match verifier.verify_password(password.as_bytes(), &parsed_hash) {
            Ok(()) => Ok(Some(id)),
            Err(argon2::password_hash::Error::Password) => Ok(None),
            _ => Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                "password verification failed",
            )),
        }
    })
    .await
    .map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "password verification unavailable",
        )
    })?
}

pub(crate) fn build_app(pool: SqlitePool) -> Router {
    let state = AppState::new(pool);
    let session_manager = SessionManagerLayer::new(MemoryStore::default());
    Router::new()
        .route("/health", get(health))
        .route("/wishes", get(wishes).post(create_wish))
        .route("/login", post(login))
        .route("/partner/wishes", get(partner_wishes))
        .layer(session_manager)
        .fallback_service(ServeDir::new("web"))
        .with_state(state)
}
