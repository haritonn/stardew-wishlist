use crate::cards::{CardError, Category, WishCard};
use argon2::{Argon2, PasswordHash, PasswordVerifier};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post, put},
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
    url: Option<String>,
    price_kopecks: Option<i64>,
    wish_strength: Option<f32>,
}

impl CreateWishRequest {
    fn validate_card(self) -> Result<WishCard, HttpError> {
        WishCard::new(
            self.category,
            &self.name,
            self.note,
            self.url.as_deref(),
            self.price_kopecks,
            self.wish_strength,
        )
        .map_err(|error| {
            let message = match error {
                CardError::EmptyName => "name is empty",
                CardError::InvalidUrl => "invalid wish URL",
                CardError::NegativePrice => "price must be non-negative",
            };
            (StatusCode::UNPROCESSABLE_ENTITY, message)
        })
    }
}

#[derive(Serialize, sqlx::FromRow)]
struct WishResponse {
    id: i64,
    name: String,
    category: String,
    note: Option<String>,
    url: Option<String>,
    price_kopecks: Option<i64>,
    wish_strength: Option<f32>,
}

#[derive(Deserialize)]
struct LoginRequest {
    login: String,
    password: String,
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
        "SELECT id, name, category, note, url, price_kopecks, wish_strength
         FROM wishes WHERE owner_id = ? ORDER BY id",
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
    let card = data.validate_card()?;

    let row = sqlx::query_as::<_, WishResponse>(
        "INSERT INTO wishes (name, category, note, owner_id, url, price_kopecks, wish_strength)
         VALUES (?, ?, ?, ?, ?, ?, ?)
         RETURNING id, name, category, note, url, price_kopecks, wish_strength",
    )
    .bind(card.name())
    .bind(card.category().as_str())
    .bind(card.note())
    .bind(user_id)
    .bind(card.url())
    .bind(card.price_kopecks())
    .bind(card.wish_strength())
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
        "SELECT wishes.id, wishes.name, wishes.category, wishes.note, wishes.url, wishes.price_kopecks, wishes.wish_strength
        FROM wishes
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

// /wishes/{id} put
async fn wishes_id_put(
    State(state): State<AppState>,
    session: Session,
    Path(wish_id): Path<i64>,
    Json(data): Json<CreateWishRequest>,
) -> Result<Json<WishResponse>, HttpError> {
    let user_id = require_user_id(&session).await?;
    let updated_card = data.validate_card()?;
    let updated_row = sqlx::query_as::<_, WishResponse>(
        "UPDATE wishes SET
        name = ?,
        category = ?,
        note = ?,
        url = ?,
        price_kopecks = ?,
        wish_strength = ?
        WHERE id = ? AND owner_id = ?
        RETURNING id, name, category, note, url, price_kopecks, wish_strength",
    )
    .bind(updated_card.name())
    .bind(updated_card.category().as_str())
    .bind(updated_card.note())
    .bind(updated_card.url())
    .bind(updated_card.price_kopecks())
    .bind(updated_card.wish_strength())
    .bind(wish_id)
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(database_error)?;

    let row = updated_row.ok_or((StatusCode::NOT_FOUND, "wish not found"))?;
    Ok(Json(row))
}

// /wishes/{id} delete
async fn wishes_id_delete(
    State(state): State<AppState>,
    session: Session,
    Path(wish_id): Path<i64>,
) -> Result<StatusCode, HttpError> {
    let user_id = require_user_id(&session).await?;
    let result = sqlx::query(
        "DELETE FROM wishes
        WHERE id = ? AND  owner_id = ?",
    )
    .bind(wish_id)
    .bind(user_id)
    .execute(&state.pool)
    .await
    .map_err(database_error)?;
    if result.rows_affected() == 0 {
        return Ok(StatusCode::OK);
    } else {
        return Err((StatusCode::NOT_FOUND, "wish not found (delete)"));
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
        match Argon2::default().verify_password(password.as_bytes(), &parsed_hash) {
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
        .route("/wishes/{id}", put(wishes_id_put).delete(wishes_id_delete))
        .layer(session_manager)
        .fallback_service(ServeDir::new("web"))
        .with_state(state)
}
