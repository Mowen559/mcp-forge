use std::sync::{Arc, Mutex};

use ai_service_repository_core::{
    ConnectorType, HttpMethod, HttpRegistrationMode,
    McpServiceMode, OpenApiSourceType, ServiceType,
};
use axum::{
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use rusqlite::Connection;

use crate::auth::AuthConfig;
use crate::resource_registry::ResourceRegistry;

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Mutex<Connection>>,
    pub auth_config: AuthConfig,
    pub resource_registry: Arc<dyn ResourceRegistry>,
}



// ---------------------------------------------------------------------------
// Error types
// ---------------------------------------------------------------------------

#[derive(Debug, serde::Serialize)]
pub struct ErrorPayload {
    pub error: String,
}

pub struct ApiError {
    pub status: StatusCode,
    pub message: String,
}

impl ApiError {
    pub fn bad_request(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            message: message.into(),
        }
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::NOT_FOUND,
            message: message.into(),
        }
    }

    pub fn conflict(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::CONFLICT,
            message: message.into(),
        }
    }

    pub fn bad_gateway(message: impl Into<String>) -> Self {
        Self {
            status: StatusCode::BAD_GATEWAY,
            message: message.into(),
        }
    }

    pub fn internal(error: impl Into<anyhow::Error>) -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            message: error.into().to_string(),
        }
    }
}

impl From<anyhow::Error> for ApiError {
    fn from(error: anyhow::Error) -> Self {
        ApiError::internal(error)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        (
            self.status,
            Json(ErrorPayload {
                error: self.message,
            }),
        )
            .into_response()
    }
}

// ---------------------------------------------------------------------------
// Payload types
// ---------------------------------------------------------------------------

#[derive(Debug, serde::Serialize)]
pub struct HealthPayload {
    pub service: &'static str,
    pub status: &'static str,
}

#[derive(Debug, serde::Serialize)]
pub struct AdminBootstrapPayload {
    pub platform: &'static str,
    pub phase: &'static str,
    pub supported_service_types: Vec<ServiceType>,
    pub supported_mcp_modes: Vec<McpServiceMode>,
    pub supported_connectors: Vec<ConnectorType>,
}

#[derive(Debug, serde::Serialize)]
pub struct ToolSchemaPayload {
    pub tool_name: String,
    pub service: ServiceSummaryPayload,
    pub runtime: RuntimeSchemaPayload,
}

#[derive(Debug, serde::Serialize)]
pub struct ServiceSummaryPayload {
    pub service_id: String,
    pub service_name: String,
    pub service_type: ServiceType,
}

#[derive(Debug, serde::Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RuntimeSchemaPayload {
    Http(HttpRuntimeSchemaPayload),
    Mcp(McpRuntimeSchemaPayload),
    Skills(SkillsRuntimeSchemaPayload),
    Grpc(GrpcRuntimeSchemaPayload),
}

#[derive(Debug, serde::Serialize)]
pub struct HttpRuntimeSchemaPayload {
    pub service: HttpServiceRuntimePayload,
    pub tool: HttpToolRuntimePayload,
}

#[derive(Debug, serde::Serialize)]
pub struct HttpServiceRuntimePayload {
    pub base_url: String,
    pub registration_mode: HttpRegistrationMode,
    pub openapi_source_type: OpenApiSourceType,
    pub openapi_source_value: Option<String>,
    pub default_headers: serde_json::Value,
    pub default_timeout_ms: Option<i64>,
}

#[derive(Debug, serde::Serialize)]
pub struct HttpToolRuntimePayload {
    pub path: String,
    pub method: HttpMethod,
    pub query_schema: serde_json::Value,
    pub header_schema: serde_json::Value,
    pub body_schema: serde_json::Value,
    pub response_extract_path: Option<String>,
}

#[derive(Debug, serde::Serialize)]
pub struct McpRuntimeSchemaPayload {
    pub mode: String,
    pub transport: String,
    pub endpoint: Option<String>,
    pub command: Option<String>,
    pub runner_node_id: Option<String>,
    pub default_timeout_ms: Option<i64>,
}

#[derive(Debug, serde::Serialize)]
pub struct SkillsRuntimeSchemaPayload {
    pub source_type: String,
    pub git_url: Option<String>,
    pub package_name: Option<String>,
    pub entry_point: Option<String>,
    pub local_dir: Option<String>,
}

#[derive(Debug, serde::Serialize)]
pub struct GrpcRuntimeSchemaPayload {
    pub proto_file: Option<String>,
    pub service_name: Option<String>,
    pub method_name: Option<String>,
    pub endpoint: Option<String>,
    pub request_schema: serde_json::Value,
    pub response_schema: serde_json::Value,
}

// ---------------------------------------------------------------------------
// Helper
// ---------------------------------------------------------------------------

pub fn normalize_option(value: Option<String>) -> Option<String> {
    value.and_then(|inner| {
        let trimmed = inner.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    })
}
