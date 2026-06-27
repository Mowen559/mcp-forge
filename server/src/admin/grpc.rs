use axum::{
    extract::{Path, State},
    Json,
};

use ai_service_repository_core::{
    GrpcServiceConfig, GrpcParseResult, GrpcServiceInfo, GrpcMethodInfo,
    UpsertGrpcServiceConfigRequest,
};

use crate::{
    auth::{require_permission, AuthUser},
    repository,
    types::{ApiError, AppState},
};

pub async fn get_grpc_config(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
) -> Result<Json<GrpcServiceConfig>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_VIEW)?;
    let connection = state.db.lock().expect("database lock poisoned");
    let service = repository::require_service(&connection, &service_id)?;
    ensure_grpc_service(&service)?;
    let config = repository::find_grpc_config(&connection, &service_id)?
        .ok_or_else(|| {
            ApiError::not_found(format!(
                "gRPC config for service `{service_id}` was not found"
            ))
        })?;
    Ok(Json(config))
}

pub async fn upsert_grpc_config(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
    Json(request): Json<UpsertGrpcServiceConfigRequest>,
) -> Result<Json<GrpcServiceConfig>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_EDIT)?;
    let connection = state.db.lock().expect("database lock poisoned");
    let service = repository::require_service(&connection, &service_id)?;
    ensure_grpc_service(&service)?;

    let config = GrpcServiceConfig {
        service_id,
        proto_file: request.proto_file,
        service_name: request.service_name,
        method_name: request.method_name,
        request_schema_json: request.request_schema_json,
        response_schema_json: request.response_schema_json,
        endpoint: request.endpoint,
    };

    repository::upsert_grpc_config(&connection, &config)?;
    Ok(Json(config))
}

pub async fn parse_proto(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
    Json(request): Json<ParseProtoRequest>,
) -> Result<Json<GrpcParseResult>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_VIEW)?;
    let connection = state.db.lock().expect("database lock poisoned");
    let _service = repository::require_service(&connection, &service_id)?;

    let proto_content = std::fs::read_to_string(&request.proto_file)
        .map_err(|e| {
            ApiError::bad_request(format!(
                "failed to read proto file `{}`: {e}",
                request.proto_file
            ))
        })?;

    let services = parse_proto_content(&proto_content);
    Ok(Json(GrpcParseResult { services }))
}

fn ensure_grpc_service(
    service: &ai_service_repository_core::ServiceDefinition,
) -> Result<(), ApiError> {
    if service.service_type != ai_service_repository_core::ServiceType::Grpc {
        return Err(ApiError::bad_request(format!(
            "service `{}` is not a gRPC service",
            service.id
        )));
    }
    Ok(())
}

#[derive(Debug, serde::Deserialize)]
pub struct ParseProtoRequest {
    pub proto_file: String,
}

/// Simple proto file parser that extracts service and method definitions.
/// This is a basic parser that handles common proto3 syntax patterns.
fn parse_proto_content(content: &str) -> Vec<GrpcServiceInfo> {
    let mut services = Vec::new();
    let mut current_service: Option<GrpcServiceInfo> = None;

    for line in content.lines() {
        let trimmed = line.trim();

        // Match service definition
        if trimmed.starts_with("service ") {
            if let Some(svc) = current_service.take() {
                services.push(svc);
            }
            let name = trimmed
                .strip_prefix("service ")
                .unwrap_or("")
                .split('{')
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            if !name.is_empty() {
                current_service = Some(GrpcServiceInfo {
                    service_name: name,
                    methods: Vec::new(),
                });
            }
        }
        // Match rpc method definition
        else if trimmed.starts_with("rpc ") {
            if let Some(svc) = current_service.as_mut() {
                if let Some(method_info) = parse_rpc_line(trimmed) {
                    svc.methods.push(method_info);
                }
            }
        }
    }

    if let Some(svc) = current_service.take() {
        services.push(svc);
    }

    services
}

fn parse_rpc_line(line: &str) -> Option<GrpcMethodInfo> {
    // Parse: rpc MethodName (RequestType) returns (ResponseType);
    // or: rpc MethodName (RequestType) returns (ResponseType) {}
    let line = line.trim().trim_end_matches(';').trim_end_matches('{').trim();

    if !line.starts_with("rpc ") {
        return None;
    }

    let after_rpc = line.strip_prefix("rpc ")?.trim();

    // Extract method name
    let paren_pos = after_rpc.find('(')?;
    let method_name = after_rpc[..paren_pos].trim().to_string();

    // Extract request type
    let after_open = &after_rpc[paren_pos + 1..];
    let close_pos = after_open.find(')')?;
    let request_type = after_open[..close_pos].trim().to_string();

    // Extract response type
    let returns_pos = after_open.find("returns")?;
    let after_returns = &after_open[returns_pos + 7..];
    let resp_open = after_returns.find('(')?;
    let resp_close = after_returns.find(')')?;
    let response_type = after_returns[resp_open + 1..resp_close].trim().to_string();

    Some(GrpcMethodInfo {
        method_name,
        request_type,
        response_type,
        request_schema: None,
        response_schema: None,
    })
}
