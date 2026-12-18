use std::sync::Arc;

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::Deserialize;

use crate::{fixed_token_matches, AppState};

const VALID_PERMISSIONS: [&str; 2] = ["tunnel:connect", "tunnel:proxy"];

#[derive(Deserialize)]
pub struct CreateTokenRequest {
    created_by: String,
    #[serde(default)]
    expires_in_secs: Option<u64>,
    #[serde(default = "default_permissions")]
    permissions: Vec<String>,
}

#[derive(Deserialize)]
pub struct TokenIdRequest {
    id: String,
}

fn default_permissions() -> Vec<String> {
    VALID_PERMISSIONS
        .iter()
        .map(|permission| permission.to_string())
        .collect()
}

fn authorize_admin(headers: &HeaderMap, state: &AppState) -> Option<Response> {
    let Some(admin_key) = state.admin_key.as_deref() else {
        return Some(
            (
                StatusCode::SERVICE_UNAVAILABLE,
                "token management is disabled; configure TUNLY_ADMIN_KEY",
            )
                .into_response(),
        );
    };
    let supplied_key = headers
        .get("x-admin-key")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    if fixed_token_matches(supplied_key, admin_key) {
        None
    } else {
        Some((StatusCode::UNAUTHORIZED, "invalid admin key").into_response())
    }
}

pub async fn list_tokens(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Some(response) = authorize_admin(&headers, &state) {
        return response;
    }
    match state.token_store.lock().await.list() {
        Ok(tokens) => Json(tokens).into_response(),
        Err(error) => {
            tracing::error!(event = "managed_token_list_failed", error = %error);
            (StatusCode::INTERNAL_SERVER_ERROR, "failed to list tokens").into_response()
        }
    }
}

pub async fn create_token(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<CreateTokenRequest>,
) -> Response {
    if let Some(response) = authorize_admin(&headers, &state) {
        return response;
    }
    if request.created_by.trim().is_empty()
        || request.created_by.len() > 128
        || request.expires_in_secs == Some(0)
        || request.permissions.is_empty()
        || request
            .permissions
            .iter()
            .any(|permission| !VALID_PERMISSIONS.contains(&permission.as_str()))
    {
        return (
            StatusCode::BAD_REQUEST,
            "created_by, expiry, or permissions are invalid",
        )
            .into_response();
    }

    match state.token_store.lock().await.create(
        request.created_by.trim(),
        request.expires_in_secs,
        &request.permissions,
    ) {
        Ok(token) => (
            StatusCode::CREATED,
            [("cache-control", "no-store")],
            Json(token),
        )
            .into_response(),
        Err(error) => {
            tracing::error!(event = "managed_token_create_failed", error = %error);
            (StatusCode::INTERNAL_SERVER_ERROR, "failed to create token").into_response()
        }
    }
}

pub async fn revoke_token(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<TokenIdRequest>,
) -> Response {
    if let Some(response) = authorize_admin(&headers, &state) {
        return response;
    }
    match state.token_store.lock().await.revoke(request.id.trim()) {
        Ok(true) => {
            Json(serde_json::json!({ "id": request.id, "status": "revoked" })).into_response()
        }
        Ok(false) => (StatusCode::NOT_FOUND, "token not found").into_response(),
        Err(error) => {
            tracing::error!(event = "managed_token_revoke_failed", error = %error);
            (StatusCode::INTERNAL_SERVER_ERROR, "failed to revoke token").into_response()
        }
    }
}

pub async fn rotate_token(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(request): Json<TokenIdRequest>,
) -> Response {
    if let Some(response) = authorize_admin(&headers, &state) {
        return response;
    }
    match state.token_store.lock().await.rotate(request.id.trim()) {
        Ok(Some(token)) => (
            StatusCode::CREATED,
            [("cache-control", "no-store")],
            Json(token),
        )
            .into_response(),
        Ok(None) => (StatusCode::NOT_FOUND, "active token not found").into_response(),
        Err(error) => {
            tracing::error!(event = "managed_token_rotate_failed", error = %error);
            (StatusCode::INTERNAL_SERVER_ERROR, "failed to rotate token").into_response()
        }
    }
}
