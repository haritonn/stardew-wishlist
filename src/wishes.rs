use crate::{
    app::{AppState, HttpError, database_error},
    auth::require_user_id,
    cards::{CardError, Category, WishCard},
    profiles::resolve_partner_id,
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
    price_max_kopecks: Option<i64>,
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
            self.price_max_kopecks,
            self.wish_strength,
        )
        .map_err(|error| {
            let message = match error {
                CardError::EmptyName => "name is empty",
                CardError::InvalidUrl => "invalid wish URL",
                CardError::NegativePrice => "price must be non-negative",
                CardError::InvalidPriceRange => {
                    "price range requires a minimum no greater than the maximum"
                }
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
    price_max_kopecks: Option<i64>,
    wish_strength: Option<i64>,
}

// /wishes (get)
pub(super) async fn wishes(
    State(state): State<AppState>,
    session: Session,
) -> Result<impl axum::response::IntoResponse, HttpError> {
    let user_id = require_user_id(&session).await?;
    let rows = sqlx::query_as::<_, WishResponse>(
        "SELECT id, name, category, note, url, price_kopecks, price_max_kopecks, wish_strength
         FROM wishes WHERE owner_id = ? ORDER BY id",
    )
    .bind(user_id)
    .fetch_all(&state.pool)
    .await
    .map_err(database_error)?;

    // The static UI can be updated before the running binary is restarted.
    Ok(([("x-wish-price-range", "1")], Json(rows)))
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
        "INSERT INTO wishes (name, category, note, owner_id, url, price_kopecks, price_max_kopecks, wish_strength)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)
         RETURNING id, name, category, note, url, price_kopecks, price_max_kopecks, wish_strength",
    )
    .bind(card.name())
    .bind(card.category().as_str())
    .bind(card.note())
    .bind(user_id)
    .bind(card.url())
    .bind(card.price_kopecks())
    .bind(card.price_max_kopecks())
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
    let Some(partner_id) = resolve_partner_id(&state.pool, user_id).await? else {
        return Ok(Json(Vec::new()));
    };
    let rows = sqlx::query_as::<_, WishResponse>(
        "SELECT id, name, category, note, url, price_kopecks, price_max_kopecks, wish_strength
         FROM wishes WHERE owner_id = ? ORDER BY id",
    )
    .bind(partner_id)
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
        price_max_kopecks = ?,
        wish_strength = ?
        WHERE id = ? AND owner_id = ?
        RETURNING id, name, category, note, url, price_kopecks, price_max_kopecks, wish_strength",
    )
    .bind(updated_card.name())
    .bind(updated_card.category().as_str())
    .bind(updated_card.note())
    .bind(updated_card.url())
    .bind(updated_card.price_kopecks())
    .bind(updated_card.price_max_kopecks())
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

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::to_bytes, response::IntoResponse};
    use sqlx::{sqlite::SqlitePoolOptions, types::JsonValue};
    use std::sync::Arc;
    use tower_sessions::MemoryStore;

    async fn session(user_id: i64) -> Session {
        let session = Session::new(None, Arc::new(MemoryStore::default()), None);
        session.insert("user_id", user_id).await.unwrap();
        session
    }

    fn request(price_fields: &str) -> Json<CreateWishRequest> {
        let json = format!(r#"{{"name":"Книга","category":"gift"{price_fields}}}"#);
        Json::from_bytes(json.as_bytes()).unwrap()
    }

    async fn json(response: impl IntoResponse) -> JsonValue {
        let body = to_bytes(response.into_response().into_body(), 4096)
            .await
            .unwrap();
        Json::<JsonValue>::from_bytes(&body).unwrap().0
    }

    #[tokio::test]
    async fn price_range_round_trips_and_can_be_cleared() {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::migrate!().run(&pool).await.unwrap();
        sqlx::query("INSERT INTO users (id, login, password_hash) VALUES (1, 'owner', ''), (2, 'partner', '')")
            .execute(&pool)
            .await
            .unwrap();
        let state = AppState {
            pool,
            attempts: Default::default(),
        };
        let owner = session(1).await;
        let partner = session(2).await;
        let created = create_wish(
            State(state.clone()),
            owner.clone(),
            request(r#", "price_kopecks":150050, "price_max_kopecks":200000"#),
        )
        .await
        .unwrap();
        let created = json(created).await;
        assert_eq!(created["price_kopecks"], 150050);
        assert_eq!(created["price_max_kopecks"], 200000);
        let id = created["id"].as_i64().unwrap();

        for list in [
            json(wishes(State(state.clone()), owner.clone()).await.unwrap()).await,
            json(partner_wishes(State(state.clone()), partner).await.unwrap()).await,
        ] {
            assert_eq!(list[0], created);
        }

        for (fields, expected) in [(r#", "price_kopecks":0"#, Some(0)), ("", None)] {
            let updated = wishes_id_put(
                State(state.clone()),
                owner.clone(),
                Path(id),
                request(fields),
            )
            .await
            .unwrap();
            let updated = json(updated).await;
            assert_eq!(updated["price_kopecks"].as_i64(), expected);
            assert!(updated["price_max_kopecks"].is_null());
            let saved = wishes(State(state.clone()), owner.clone()).await.unwrap();
            assert_eq!(json(saved).await[0], updated);
        }
    }

    #[test]
    fn rejects_invalid_price_ranges() {
        for fields in [
            r#", "price_max_kopecks":100"#,
            r#", "price_kopecks":100, "price_max_kopecks":99"#,
            r#", "price_kopecks":0, "price_max_kopecks":-1"#,
            r#", "price_kopecks":-1, "price_max_kopecks":100"#,
        ] {
            assert!(
                matches!(
                    request(fields).0.validate_card(),
                    Err((StatusCode::UNPROCESSABLE_ENTITY, _))
                ),
                "accepted {fields}"
            );
        }
    }
}
