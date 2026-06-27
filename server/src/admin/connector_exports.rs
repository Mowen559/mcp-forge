use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};

use ai_service_repository_core::{
    ConnectorExportSnapshot, GenerateConnectorExportRequest,
};

use crate::{
    auth::{require_permission, AuthUser},
    repository,
    types::{ApiError, AppState},
};

pub async fn list_connector_exports(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<ConnectorExportSnapshot>>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::CONNECTOR_EXPORT)?;
    let connection = state.db.lock().expect("database lock poisoned");
    let snapshots = repository::list_connector_export_snapshots(
        &connection,
        &user.0.tenant_id,
    )?;
    Ok(Json(snapshots))
}

pub async fn get_connector_export(
    user: AuthUser,
    State(state): State<AppState>,
    Path(snapshot_id): Path<String>,
) -> Result<Json<ConnectorExportSnapshot>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::CONNECTOR_EXPORT)?;
    let connection = state.db.lock().expect("database lock poisoned");
    let snapshot = repository::find_connector_export_snapshot(&connection, &snapshot_id)?
        .ok_or_else(|| {
            ApiError::not_found(format!("connector export snapshot `{snapshot_id}` was not found"))
        })?;
    Ok(Json(snapshot))
}

pub async fn generate_connector_export(
    user: AuthUser,
    State(state): State<AppState>,
    Json(request): Json<GenerateConnectorExportRequest>,
) -> Result<(StatusCode, Json<ConnectorExportSnapshot>), ApiError> {
    require_permission(&user.0, ai_service_repository_core::CONNECTOR_EXPORT)?;

    let services = {
        let connection = state.db.lock().expect("database lock poisoned");
        let all_services = repository::load_services(&connection)?;
        let connector_tag = format!("connector:{}", request.connector_type);
        all_services.into_iter().filter(|s| s.tags.contains(&connector_tag)).collect::<Vec<_>>()
    };

    let payload_format = request.payload_format.as_deref().unwrap_or("json");
    let scope_type = request.scope_type.as_deref().unwrap_or("all");
    let scope_id = request.scope_id.as_deref().unwrap_or("");

    let payload_content = match request.connector_type.as_str() {
        "codex" => generate_codex_payload(&services, payload_format)?,
        "claude" => generate_claude_payload(&services, payload_format)?,
        "cursor" => generate_cursor_payload(&services, payload_format)?,
        "openai" => generate_openai_payload(&services, payload_format)?,
        other => {
            return Err(ApiError::bad_request(format!(
                "unsupported connector type `{other}`"
            )));
        }
    };

    let snapshot = ConnectorExportSnapshot {
        id: format!("export-{}", uuid::Uuid::new_v4().simple()),
        tenant_id: user.0.tenant_id.clone(),
        connector_type: request.connector_type,
        scope_type: scope_type.to_string(),
        scope_id: scope_id.to_string(),
        payload_format: payload_format.to_string(),
        payload_content,
        generated_by: user.0.user_id.clone(),
        generated_at: chrono_now(),
    };

    {
        let connection = state.db.lock().expect("database lock poisoned");
        repository::insert_connector_export_snapshot(&connection, &snapshot)?;
    }

    Ok((StatusCode::CREATED, Json(snapshot)))
}

fn generate_codex_payload(
    services: &[ai_service_repository_core::ServiceDefinition],
    _format: &str,
) -> Result<String, ApiError> {
    let mcp_servers = build_mcp_servers_object(services);
    let config = serde_json::json!({
        "mcpServers": mcp_servers,
    });
    serde_json::to_string_pretty(&config).map_err(ApiError::internal)
}

fn generate_claude_payload(
    services: &[ai_service_repository_core::ServiceDefinition],
    _format: &str,
) -> Result<String, ApiError> {
    let mcp_servers = build_mcp_servers_object(services);
    let config = serde_json::json!({
        "mcpServers": mcp_servers,
    });
    serde_json::to_string_pretty(&config).map_err(ApiError::internal)
}

fn generate_cursor_payload(
    services: &[ai_service_repository_core::ServiceDefinition],
    _format: &str,
) -> Result<String, ApiError> {
    let mcp_servers = build_mcp_servers_object(services);
    let config = serde_json::json!({
        "mcpServers": mcp_servers,
    });
    serde_json::to_string_pretty(&config).map_err(ApiError::internal)
}

fn generate_openai_payload(
    services: &[ai_service_repository_core::ServiceDefinition],
    _format: &str,
) -> Result<String, ApiError> {
    let tools = build_openai_tools_array(services);
    serde_json::to_string_pretty(&tools).map_err(ApiError::internal)
}

fn build_mcp_servers_object(
    services: &[ai_service_repository_core::ServiceDefinition],
) -> serde_json::Value {
    let mut servers = serde_json::Map::new();
    for service in services {
        if !matches!(service.service_type, ai_service_repository_core::ServiceType::Mcp) {
            continue;
        }
        if !matches!(service.status, ai_service_repository_core::ServiceStatus::Active) {
            continue;
        }
        let entry = serde_json::json!({
            "name": service.name,
            "description": service.description,
            "service_id": service.id,
        });
        servers.insert(service.name.clone(), entry);
    }
    serde_json::Value::Object(servers)
}

fn build_openai_tools_array(
    _services: &[ai_service_repository_core::ServiceDefinition],
) -> serde_json::Value {
    serde_json::json!([])
}

fn chrono_now() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs().to_string())
        .unwrap_or_default()
}
