use axum::Json;
use axum::extract::State;
use serde::{Deserialize, Serialize};

use crate::api::state::AppState;
use crate::auth::{hash_password, issue_token, verify_password};
use crate::error::{ExchangeError, ExchangeResult};
use crate::types::UserId;

#[derive(Debug, Deserialize)]
pub struct AuthRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub token: String,
    pub user_id: UserId,
    pub username: String,
}

fn validate(req: &AuthRequest) -> ExchangeResult<()> {
    let u = req.username.trim();
    if u.len() < 3 || u.len() > 32 {
        return Err(ExchangeError::Validation(
            "username must be 3-32 characters".into(),
        ));
    }
    if !u
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(ExchangeError::Validation(
            "username may contain only letters, digits, _ or -".into(),
        ));
    }
    if req.password.len() < 8 {
        return Err(ExchangeError::Validation(
            "password must be at least 8 characters".into(),
        ));
    }
    Ok(())
}

pub async fn register(
    State(state): State<AppState>,
    Json(req): Json<AuthRequest>,
) -> ExchangeResult<Json<AuthResponse>> {
    validate(&req)?;
    let username = req.username.trim().to_string();
    let hash = hash_password(&req.password)?;
    let user_id = state.db.create_user(&username, &hash).await?;
    let token = issue_token(&state.jwt, user_id, &username)?;
    Ok(Json(AuthResponse {
        token,
        user_id,
        username,
    }))
}

pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<AuthRequest>,
) -> ExchangeResult<Json<AuthResponse>> {
    let username = req.username.trim().to_string();
    let found = state.db.find_user_by_username(&username).await?;
    let (user_id, hash) =
        found.ok_or_else(|| ExchangeError::Unauthorized("invalid username or password".into()))?;
    if !verify_password(&req.password, &hash) {
        return Err(ExchangeError::Unauthorized(
            "invalid username or password".into(),
        ));
    }
    let token = issue_token(&state.jwt, user_id, &username)?;
    Ok(Json(AuthResponse {
        token,
        user_id,
        username,
    }))
}
