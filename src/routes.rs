use crate::cards::{CardError, Category, WishCard};
use axum::{Json, Router, extract::State, http::StatusCode, routing::get};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tower_http::services::ServeDir;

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

type HttpError = (StatusCode, &'static str);

fn database_error(error: sqlx::Error) -> HttpError {
    eprintln!("Wish database query failed: {error}");
    (StatusCode::INTERNAL_SERVER_ERROR, "database error")
}

// /health
async fn health() -> &'static str {
    "ok"
}

async fn wishes(State(pool): State<SqlitePool>) -> Result<Json<Vec<WishResponse>>, HttpError> {
    let rows = sqlx::query_as::<_, WishResponse>(
        "SELECT id, name, category, note FROM wishes ORDER BY id",
    )
    .fetch_all(&pool)
    .await
    .map_err(database_error)?;

    Ok(Json(rows))
}

async fn create_wish(
    State(pool): State<SqlitePool>,
    Json(data): Json<CreateWishRequest>,
) -> Result<(StatusCode, Json<WishResponse>), HttpError> {
    let card = WishCard::new(data.category, &data.name, None).map_err(|error| match error {
        CardError::EmptyName => (StatusCode::UNPROCESSABLE_ENTITY, "name is empty"),
    })?;
    let (category, name, _) = card.into_parts();

    let row = sqlx::query_as::<_, WishResponse>(
        "INSERT INTO wishes (name, category, note) VALUES (?, ?, ?)
         RETURNING id, name, category, note",
    )
    .bind(name)
    .bind(category.as_str())
    .bind(data.note)
    .fetch_one(&pool)
    .await
    .map_err(database_error)?;

    Ok((StatusCode::CREATED, Json(row)))
}

pub(crate) fn build_app(pool: SqlitePool) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/wishes", get(wishes).post(create_wish))
        .fallback_service(ServeDir::new("web"))
        .with_state(pool)
}
