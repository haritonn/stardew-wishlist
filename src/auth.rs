use crate::app::{AppState, HttpError, database_error};
use argon2::{Argon2, PasswordHash, PasswordVerifier};
use axum::{Json, extract::State, http::StatusCode};
use serde::Deserialize;
use sqlx::SqlitePool;
use std::time::{Duration, Instant};
use tower_sessions::Session;

#[derive(Deserialize)]
pub(super) struct LoginRequest {
    login: String,
    password: String,
}

// /login post
pub(super) async fn login(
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
pub(super) async fn logout(session: Session) -> Result<StatusCode, HttpError> {
    session
        .flush()
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "session error"))?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn require_user_id(session: &Session) -> Result<i64, HttpError> {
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
