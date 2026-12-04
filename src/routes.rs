use crate::cards::{CardError, Category, WishCard};
use argon2::{Argon2, PasswordHash, PasswordVerifier};
use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderValue, StatusCode, header::CACHE_CONTROL},
    middleware::{self, Next},
    response::Response,
    routing::{get, post, put},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use sqlx::types::Json as DbJson;
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tower_http::services::ServeDir;
use tower_sessions::{MemoryStore, Session, SessionManagerLayer};

#[derive(Deserialize)]
struct CreateWishRequest {
    name: String,
    category: Category,
    note: Option<String>,
    url: Option<String>,
    price_kopecks: Option<i64>,
    wish_strength: Option<i64>,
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
                CardError::InvalidWishStrength => {
                    "wish_strength must be between 0 and 10 half-hearts"
                }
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
    wish_strength: Option<i64>,
}

#[derive(Deserialize)]
struct LoginRequest {
    login: String,
    password: String,
}

#[derive(Deserialize)]
struct ProfileInput {
    display_name: String,
    note: Option<String>,
    favorite_skill: Option<String>,
    appearance: Option<Appearance>,
}

#[derive(Serialize, sqlx::FromRow)]
struct ProfileResponse {
    display_name: String,
    note: Option<String>,
    favorite_skill: Option<String>,
    appearance: Option<DbJson<Appearance>>,
}

#[derive(Deserialize, Serialize)]
struct Appearance {
    scene: String,
    tone: String,
    banner: String,
    items: [String; 3],
    portrait: Option<String>,
    custom_banner: Option<String>,
}

impl Appearance {
    fn is_valid(&self) -> bool {
        [
            "spring",
            "summer",
            "autumn",
            "winter",
            "mountains",
            "coast",
            "starry-sea",
        ]
        .contains(&self.scene.as_str())
            && ["honey", "fern", "rose", "mist"].contains(&self.tone.as_str())
            && ["hills", "waves", "stars", "snow", "off", "custom"].contains(&self.banner.as_str())
            && self.items.iter().all(|item| {
                [
                    "",
                    "junimo",
                    "rose",
                    "daffodil",
                    "stardrop",
                    "strawberry",
                    "sunflower",
                    "grapes",
                    "diamond",
                    "ruby",
                    "shell",
                    "coral",
                    "nautilus",
                    "amethyst",
                    "emerald",
                    "prismatic",
                    "pearl",
                    "coffee",
                    "cake",
                    "honey",
                    "icecream",
                    "bluejazz",
                    "tulip",
                    "poppy",
                ]
                .contains(&item.as_str())
            })
            && (self.banner != "custom" || self.custom_banner.is_some())
            && [&self.portrait, &self.custom_banner]
                .into_iter()
                .flatten()
                .all(|image| {
                    // Restrict embedded images to bounded JPEG payloads, never external URLs or SVG.
                    image.len() <= 300_000
                        && image
                            .strip_prefix("data:image/jpeg;base64,")
                            .and_then(|encoded| STANDARD.decode(encoded).ok())
                            .is_some_and(|bytes| {
                                bytes.starts_with(&[0xff, 0xd8, 0xff])
                                    && bytes.ends_with(&[0xff, 0xd9])
                            })
                })
    }
}

#[derive(Clone)]
struct AppState {
    pool: SqlitePool,
    attempts: Arc<Mutex<VecDeque<Instant>>>,
}

impl AppState {
    fn new(pool: SqlitePool) -> Self {
        Self {
            pool,
            attempts: Arc::default(),
        }
    }
}

type HttpError = (StatusCode, &'static str);

fn database_error(error: sqlx::Error) -> HttpError {
    eprintln!("Database query failed: {error}");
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
    {
        let mut attempts = state
            .attempts
            .lock()
            .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "login state error"))?;
        let now = Instant::now();
        while attempts
            .front()
            .is_some_and(|time| now.duration_since(*time) >= Duration::from_secs(60))
        {
            attempts.pop_front();
        }
        if attempts.len() >= 12 {
            return Err((StatusCode::TOO_MANY_REQUESTS, "too many login attempts"));
        }
        attempts.push_back(now);
    }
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

// /logout post
async fn logout(session: Session) -> Result<StatusCode, HttpError> {
    session
        .flush()
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "session error"))?;
    Ok(StatusCode::NO_CONTENT)
}


// /profile get
async fn profile(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<ProfileResponse>, HttpError> {
    let user_id = require_user_id(&session).await?;
    let row = sqlx::query_as::<_, ProfileResponse>(
        "SELECT COALESCE(p.display_name, 'Фермер') AS display_name, p.note, p.favorite_skill, p.appearance
         FROM users u LEFT JOIN profiles p ON p.user_id = u.id WHERE u.id = ?",
    )
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(database_error)?;
    let row = row.ok_or((StatusCode::UNAUTHORIZED, "account not found"))?;
    Ok(Json(row))
}


// /profile put
async fn save_profile(
    State(state): State<AppState>,
    session: Session,
    Json(input): Json<ProfileInput>,
) -> Result<Json<ProfileResponse>, HttpError> {
    let user_id = require_user_id(&session).await?;
    let name = input.display_name.trim();
    let note = input
        .note
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let skill = input.favorite_skill.as_deref().filter(|s| !s.is_empty());
    let invalid = |message| (StatusCode::UNPROCESSABLE_ENTITY, message);
    if !(1..=40).contains(&name.chars().count()) || name.chars().any(char::is_control) {
        return Err(invalid(
            "display_name must be 1 to 40 characters without control characters",
        ));
    }
    if note.is_some_and(|s| s.chars().count() > 120 || s.contains('\0')) {
        return Err(invalid("note must be at most 120 characters without NUL"));
    }
    if skill.is_some_and(|s| !matches!(s, "farming" | "fishing" | "foraging" | "mining" | "combat"))
    {
        return Err(invalid("invalid favorite_skill"));
    }

    if input
        .appearance
        .as_ref()
        .is_some_and(|appearance| !appearance.is_valid())
    {
        return Err(invalid("invalid profile appearance"));
    }
    // Both first save and later edits target the account resolved from the session.
    let row = sqlx::query_as::<_, ProfileResponse>(
        "INSERT INTO profiles (user_id, display_name, note, favorite_skill, appearance)
         VALUES (?, ?, ?, ?, ?)
         ON CONFLICT(user_id) DO UPDATE SET display_name = excluded.display_name,
             note = excluded.note, favorite_skill = excluded.favorite_skill,
             appearance = COALESCE(excluded.appearance, profiles.appearance)
         RETURNING display_name, note, favorite_skill, appearance",
    )
    .bind(user_id)
    .bind(name)
    .bind(note)
    .bind(skill)
    .bind(input.appearance.map(DbJson))
    .fetch_one(&state.pool)
    .await
    .map_err(database_error)?;
    Ok(Json(row))
}

// partner_profile get
async fn partner_profile(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<ProfileResponse>, HttpError> {
    let user_id = require_user_id(&session).await?;
    let mut rows = sqlx::query_as::<_, ProfileResponse>(
        "SELECT COALESCE(p.display_name, 'Фермер') AS display_name, p.note, p.favorite_skill, p.appearance
         FROM users u LEFT JOIN profiles p ON p.user_id = u.id WHERE u.id <> ? LIMIT 2",
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await
    .map_err(database_error)?;
    // This album supports one partner; do not silently select one of several accounts.
    if rows.len() > 1 {
        return Err((StatusCode::CONFLICT, "partner is ambiguous"));
    }
    let row = rows
        .pop()
        .ok_or((StatusCode::NOT_FOUND, "partner not found"))?;
    Ok(Json(row))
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
        Err((StatusCode::NOT_FOUND, "wish not found"))
    } else {
        Ok(StatusCode::NO_CONTENT)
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
        .route("/wishes", get(wishes).post(create_wish))
        .route("/login", post(login))
        .route("/logout", post(logout))
        .route("/profile", get(profile).put(save_profile))
        .route("/partner/profile", get(partner_profile))
        .route("/partner/wishes", get(partner_wishes))
        .route("/wishes/{id}", put(wishes_id_put).delete(wishes_id_delete))
        .layer(session_manager)
        .layer(middleware::from_fn(no_cache))
        .fallback_service(ServeDir::new("web"))
        .with_state(state)
}
