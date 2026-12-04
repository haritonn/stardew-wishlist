use crate::{
    app::{AppState, HttpError, database_error},
    auth::require_user_id,
    cards::{CardError, Category, WishCard},
};
use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use tower_sessions::Session;

#[derive(Deserialize)]
pub(super) struct CreateWishRequest {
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
pub(super) struct WishResponse {
    id: i64,
    name: String,
    category: String,
    note: Option<String>,
    url: Option<String>,
    price_kopecks: Option<i64>,
    wish_strength: Option<i64>,
}

// /wishes (get)
pub(super) async fn wishes(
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
pub(super) async fn create_wish(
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
pub(super) async fn partner_wishes(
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
pub(super) async fn wishes_id_put(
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
pub(super) async fn wishes_id_delete(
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
