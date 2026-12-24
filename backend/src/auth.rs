use crate::{
    AppState,
    error::{AppError, Result},
};
use argon2::{
    Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
    password_hash::{SaltString, rand_core::OsRng},
};
use axum::{
    Json,
    body::Body,
    extract::State,
    http::{Request, StatusCode},
    middleware::Next,
    response::Response,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{FromRow, SqlitePool};
use tower_sessions::Session;
use uuid::Uuid;

#[derive(Clone, Serialize, FromRow)]
pub struct User {
    pub id: String,
    pub username: String,
    pub currency: String,
    pub currency_locked: bool,
}

pub fn hash_password(password: &str) -> std::result::Result<String, String> {
    Argon2::default()
        .hash_password(password.as_bytes(), &SaltString::generate(&mut OsRng))
        .map(|hash| hash.to_string())
        .map_err(|error| error.to_string())
}

async fn validated_hash(
    password: &str,
) -> std::result::Result<String, Box<dyn std::error::Error + Send + Sync>> {
    if !(12..=128).contains(&password.chars().count()) {
        return Err("Password must contain 12–128 characters.".into());
    }
    let password = password.to_owned();
    let hash = tokio::task::spawn_blocking(move || hash_password(&password)).await??;
    Ok(hash)
}

pub async fn reset_password(
    pool: &SqlitePool,
    username: &str,
    password: &str,
) -> std::result::Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let username = normalize_username(username).map_err(|error| error.1)?;
    let hash = validated_hash(password).await?;
    let result = sqlx::query(
        "UPDATE users SET password_hash=?, session_version=session_version+1 WHERE username=?",
    )
    .bind(hash)
    .bind(username)
    .execute(pool)
    .await?;
    if result.rows_affected() != 1 {
        return Err("No such local user.".into());
    }
    Ok(())
}

pub async fn create_user(
    pool: &SqlitePool,
    username: &str,
    password: &str,
) -> std::result::Result<User, Box<dyn std::error::Error + Send + Sync>> {
    let username = normalize_username(username).map_err(|error| error.1)?;
    let hash = validated_hash(password).await?;
    let user = User {
        id: Uuid::new_v4().to_string(),
        username,
        currency: crate::currency::euro(),
        currency_locked: false,
    };
    sqlx::query("INSERT INTO users (id, username, password_hash) VALUES (?, ?, ?)")
        .bind(&user.id)
        .bind(&user.username)
        .bind(hash)
        .execute(pool)
        .await?;
    Ok(user)
}

pub(crate) fn normalize_username(username: &str) -> Result<String> {
    let username = username.trim().to_ascii_lowercase();
    if username.is_empty()
        || username.len() > 80
        || !username
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
    {
        return Err(AppError::invalid(
            "Username must be 1–80 letters, numbers, dots, underscores, or hyphens.",
        ));
    }
    Ok(username)
}

pub async fn user(session: &Session, pool: &SqlitePool) -> Result<User> {
    let id = session
        .get::<String>("user_id")
        .await?
        .ok_or_else(AppError::unauthorized)?;
    let version = session.get::<i64>("session_version").await?.unwrap_or(0);
    sqlx::query_as::<_, User>("SELECT id, username,currency,currency_locked FROM users WHERE id = ? AND session_version=?")
        .bind(id)
        .bind(version)
        .fetch_optional(pool)
        .await?
        .ok_or_else(AppError::unauthorized)
}

async fn csrf_token(session: &Session) -> Result<String> {
    if let Some(token) = session.get::<String>("csrf_token").await? {
        return Ok(token);
    }
    let token = Uuid::new_v4().to_string();
    session.insert("csrf_token", &token).await?;
    Ok(token)
}

pub async fn session_info(State(state): State<AppState>, session: Session) -> Result<Json<Value>> {
    let user = match session.get::<String>("user_id").await? {
        Some(_) => match user(&session, &state.pool).await {
            Ok(user) => Some(user),
            Err(error) if error.0 == StatusCode::UNAUTHORIZED => {
                session.flush().await?;
                None
            }
            Err(error) => return Err(error),
        },
        None => None,
    };
    Ok(Json(
        json!({ "user": user, "csrf_token": csrf_token(&session).await? }),
    ))
}

#[derive(Deserialize)]
pub struct Login {
    username: String,
    password: String,
}

pub async fn login(
    State(state): State<AppState>,
    session: Session,
    Json(input): Json<Login>,
) -> Result<Json<Value>> {
    let invalid = || {
        AppError::new(
            StatusCode::UNAUTHORIZED,
            "Username or password is incorrect.",
        )
    };
    if input.password.len() > 512 || input.username.len() > 80 {
        return Err(invalid());
    }
    let username = normalize_username(&input.username).map_err(|_| invalid())?;
    let record: Option<(String, String, String, i64)> = sqlx::query_as(
        "SELECT id, username, password_hash,session_version FROM users WHERE username = ?",
    )
    .bind(username)
    .fetch_optional(&state.pool)
    .await?;
    let hash = record
        .as_ref()
        .map(|row| row.2.clone())
        .unwrap_or(state.dummy_hash);
    let valid = tokio::task::spawn_blocking(move || {
        PasswordHash::new(&hash).is_ok_and(|hash| {
            Argon2::default()
                .verify_password(input.password.as_bytes(), &hash)
                .is_ok()
        })
    })
    .await
    .map_err(AppError::internal)?;
    if !valid {
        return Err(invalid());
    }
    let (id, _, _, version) = record.ok_or_else(invalid)?;
    session.cycle_id().await?;
    session.insert("user_id", &id).await?;
    // Use the version read with the verified hash, even if a reset raced login.
    session.insert("session_version", version).await?;
    session
        .insert("csrf_token", Uuid::new_v4().to_string())
        .await?;
    Ok(Json(
        json!({ "user": user(&session,&state.pool).await?, "csrf_token": csrf_token(&session).await? }),
    ))
}

pub async fn logout(session: Session) -> Result<StatusCode> {
    session.flush().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn csrf(
    State(state): State<AppState>,
    session: Session,
    request: Request<Body>,
    next: Next,
) -> Result<Response> {
    // A tab keeps its login token even when another tab replaces the shared cookie.
    if let Some(token) = request.headers().get("x-coinz-session") {
        let expected = session.get::<String>("csrf_token").await?;
        if expected.as_deref().is_none_or(|value| token != value) {
            return Err(AppError::unauthorized());
        }
        user(&session, &state.pool).await?;
    }
    if !matches!(
        *request.method(),
        axum::http::Method::GET | axum::http::Method::HEAD | axum::http::Method::OPTIONS
    ) {
        let expected = session.get::<String>("csrf_token").await?;
        let supplied = request
            .headers()
            .get("x-csrf-token")
            .and_then(|v| v.to_str().ok());
        let origin_ok = request
            .headers()
            .get("origin")
            .is_none_or(|value| value.to_str().is_ok_and(|origin| origin == state.origin));
        if !origin_ok {
            return Err(AppError::new(
                StatusCode::FORBIDDEN,
                format!(
                    "This address does not match the configured app address. Open {} and try again.",
                    state.origin
                ),
            ));
        }
        if expected
            .as_deref()
            .zip(supplied)
            .is_none_or(|(a, b)| a != b)
        {
            return Err(AppError::new(
                StatusCode::FORBIDDEN,
                "Your session changed. Refresh the page and try again.",
            ));
        }
    }
    // A different tab may have chosen a currency and saved data during this read.
    let displayed = (request.method() == axum::http::Method::GET)
        .then(|| request.headers().get("x-coinz-currency").cloned())
        .flatten();
    let response = next.run(request).await;
    if response.status().is_success()
        && let Some(expected) = displayed
        && expected != user(&session, &state.pool).await?.currency.as_str()
    {
        return Err(crate::currency::changed());
    }
    Ok(response)
}
