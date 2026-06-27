use ai_service_repository_core::UserContext;
use axum::{
    async_trait,
    extract::FromRequestParts,
    http::{request::Parts, StatusCode},
    response::{IntoResponse, Response},
    Json,
};

use crate::types::{ApiError, AppState, ErrorPayload};

// ---------------------------------------------------------------------------
// Global auth config (runtime-switchable between single-user and full auth)
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct AuthConfig {
    /// When `true` every request is treated as the default admin user.
    pub(crate) single_user_mode: bool,
    /// Optional externally-provided admin context (dev / test).
    pub(crate) admin_context: UserContext,
}

impl AuthConfig {
    pub fn new_single_user() -> Self {
        Self {
            single_user_mode: true,
            admin_context: UserContext::default_admin(),
        }
    }
}

// ---------------------------------------------------------------------------
// Axum extractor – inject UserContext into handler arguments
// ---------------------------------------------------------------------------

/// Axum extractor that provides the caller's [`UserContext`].
///
/// In Phase-1 single-user mode this always returns the default admin.
/// In team deployments it will resolve from the upstream auth middleware.
#[derive(Clone, Debug)]
pub struct AuthUser(pub UserContext);

#[async_trait]
impl FromRequestParts<AppState> for AuthUser {
    type Rejection = AuthRejection;

    async fn from_request_parts(
        _parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        if state.auth_config.single_user_mode {
            return Ok(AuthUser(state.auth_config.admin_context.clone()));
        }
        Ok(AuthUser(state.auth_config.admin_context.clone()))
    }
}

// ---------------------------------------------------------------------------
// Rejection type
// ---------------------------------------------------------------------------

/// Rejection type for the auth extractor.
#[allow(dead_code)]
pub enum AuthRejection {
    Unauthorized(String),
}

impl IntoResponse for AuthRejection {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::Unauthorized(msg) => (StatusCode::UNAUTHORIZED, msg),
        };
        (status, Json(ErrorPayload { error: message })).into_response()
    }
}

impl From<AuthRejection> for ApiError {
    fn from(rejection: AuthRejection) -> Self {
        match rejection {
            AuthRejection::Unauthorized(msg) => ApiError::bad_request(msg),
        }
    }
}

// ---------------------------------------------------------------------------
// Convenience guard for route handlers
// ---------------------------------------------------------------------------

/// Require a specific `airepo:*` permission.
///
/// Usage inside a handler:
/// ```ignore
/// require_permission(&user, airepo::SERVICE_LIST)?;
/// ```
pub fn require_permission(user: &UserContext, permission: &str) -> Result<(), ApiError> {
    if user.has_permission(permission) {
        Ok(())
    } else {
        Err(ApiError::bad_request(format!(
            "missing required permission `{permission}`"
        )))
    }
}
