use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};

use ai_service_repository_core::{
    AuthConfig, AuthType, UpsertAuthConfigRequest,
};

use crate::{
    auth::{require_permission, AuthUser},
    repository,
    types::{ApiError, AppState},
};

pub async fn get_auth_config(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
) -> Result<Json<AuthConfig>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_VIEW)?;
    let connection = state.db.lock().expect("database lock poisoned");
    let _service = repository::require_service(&connection, &service_id)?;
    let config = repository::find_auth_config(&connection, &service_id)?
        .ok_or_else(|| {
            ApiError::not_found(format!(
                "auth config for service `{service_id}` was not found"
            ))
        })?;
    Ok(Json(config))
}

pub async fn upsert_auth_config(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
    Json(request): Json<UpsertAuthConfigRequest>,
) -> Result<(StatusCode, Json<AuthConfig>), ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_EDIT)?;
    let connection = state.db.lock().expect("database lock poisoned");
    let _service = repository::require_service(&connection, &service_id)?;

    validate_auth_config(&request)?;

    let config = AuthConfig {
        id: format!("auth-{}", uuid::Uuid::new_v4().simple()),
        service_id: service_id.clone(),
        auth_type: request.auth_type,
        config_json: request.config_json.clone(),
    };

    repository::upsert_auth_config(&connection, &config)?;
    Ok((StatusCode::OK, Json(config)))
}

pub async fn delete_auth_config(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
) -> Result<StatusCode, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_EDIT)?;
    let connection = state.db.lock().expect("database lock poisoned");
    let _service = repository::require_service(&connection, &service_id)?;
    repository::delete_auth_config(&connection, &service_id)?;
    Ok(StatusCode::NO_CONTENT)
}

fn validate_auth_config(request: &UpsertAuthConfigRequest) -> Result<(), ApiError> {
    // Validate config_json is valid JSON
    if serde_json::from_str::<serde_json::Value>(&request.config_json).is_err() {
        return Err(ApiError::bad_request(
            "config_json must be valid JSON".to_string(),
        ));
    }

    // Validate required fields per auth type
    let config: serde_json::Value = serde_json::from_str(&request.config_json).unwrap();
    match request.auth_type {
        AuthType::None => {}
        AuthType::ApiKey => {
            if config.get("header_name").is_none() || config.get("key_value").is_none() {
                return Err(ApiError::bad_request(
                    "api_key auth requires header_name and key_value".to_string(),
                ));
            }
        }
        AuthType::BearerToken => {
            if config.get("token_value").is_none() {
                return Err(ApiError::bad_request(
                    "bearer_token auth requires token_value".to_string(),
                ));
            }
        }
        AuthType::OAuth2 => {
            if config.get("client_id").is_none()
                || config.get("client_secret").is_none()
                || config.get("token_url").is_none()
            {
                return Err(ApiError::bad_request(
                    "oauth2 auth requires client_id, client_secret, and token_url".to_string(),
                ));
            }
        }
        AuthType::BasicAuth => {
            if config.get("username").is_none() || config.get("password").is_none() {
                return Err(ApiError::bad_request(
                    "basic_auth requires username and password".to_string(),
                ));
            }
        }
        AuthType::CustomHeader => {
            if config.get("header_name").is_none() || config.get("header_value").is_none() {
                return Err(ApiError::bad_request(
                    "custom_header auth requires header_name and header_value".to_string(),
                ));
            }
        }
        AuthType::EnvVarRef => {
            if config.get("env_var_name").is_none() {
                return Err(ApiError::bad_request(
                    "env_var_ref auth requires env_var_name".to_string(),
                ));
            }
        }
    }
    Ok(())
}
