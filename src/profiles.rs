use crate::{
    app::{AppState, HttpError, database_error},
    auth::require_user_id,
};
use axum::{Json, extract::State, http::StatusCode};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use sqlx::types::Json as DbJson;
use tower_sessions::Session;

#[derive(Deserialize)]
pub(super) struct ProfileInput {
    display_name: String,
    note: Option<String>,
    favorite_skill: Option<String>,
    appearance: Option<Appearance>,
}

#[derive(Serialize, sqlx::FromRow)]
pub(super) struct ProfileResponse {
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

// /profile get
pub(super) async fn profile(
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
pub(super) async fn save_profile(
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
pub(super) async fn partner_profile(
    State(state): State<AppState>,
    session: Session,
) -> Result<Json<ProfileResponse>, HttpError> {
    let user_id = require_user_id(&session).await?;
    let partner_id = resolve_partner_id(&state.pool, user_id)
        .await?
        .ok_or((StatusCode::NOT_FOUND, "partner not found"))?;
    let row = sqlx::query_as::<_, ProfileResponse>(
        "SELECT COALESCE(p.display_name, 'Фермер') AS display_name, p.note, p.favorite_skill, p.appearance
         FROM users u LEFT JOIN profiles p ON p.user_id = u.id WHERE u.id = ?",
    )
    .bind(partner_id)
    .fetch_optional(&state.pool)
    .await
    .map_err(database_error)?
    .ok_or((StatusCode::NOT_FOUND, "partner not found"))?;
    Ok(Json(row))
}

pub(super) async fn resolve_partner_id(
    pool: &sqlx::SqlitePool,
    user_id: i64,
) -> Result<Option<i64>, HttpError> {
    let partners = sqlx::query_scalar::<_, i64>("SELECT id FROM users WHERE id <> ? LIMIT 2")
        .bind(user_id)
        .fetch_all(pool)
        .await
        .map_err(database_error)?;
    if partners.len() > 1 {
        return Err((StatusCode::CONFLICT, "partner is ambiguous"));
    }
    Ok(partners.into_iter().next())
}
