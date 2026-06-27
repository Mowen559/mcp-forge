use ai_service_repository_core::{
    CreateServiceRequest, CreateToolRequest, EnvironmentScope, HttpRegistrationMode,
    McpTransport, OpenApiSourceType, ServiceDefinition, ServiceStatus,
    ServiceType, ToolDefinition, ToolStatus, UpsertHttpServiceConfigRequest,
    UpsertHttpToolConfigRequest, UpsertMcpServiceConfigRequest,
};

use crate::repository;
use crate::types::ApiError;

pub fn validate_service_request(request: &CreateServiceRequest) -> Result<(), ApiError> {
    if request.tenant_id.trim().is_empty() {
        return Err(ApiError::bad_request("tenant_id is required"));
    }
    if request.name.trim().is_empty() {
        return Err(ApiError::bad_request("name is required"));
    }
    if request.display_name.trim().is_empty() {
        return Err(ApiError::bad_request("display_name is required"));
    }
    Ok(())
}

pub fn validate_tool_request(request: &CreateToolRequest) -> Result<(), ApiError> {
    if request.tool_name.trim().is_empty() {
        return Err(ApiError::bad_request("tool_name is required"));
    }
    if request.display_name.trim().is_empty() {
        return Err(ApiError::bad_request("display_name is required"));
    }
    Ok(())
}

pub fn validate_http_service_config_request(
    request: &UpsertHttpServiceConfigRequest,
) -> Result<(), ApiError> {
    if request.base_url.trim().is_empty() {
        return Err(ApiError::bad_request("base_url is required"));
    }

    if matches!(
        request.registration_mode,
        HttpRegistrationMode::OpenapiImport
    ) && matches!(request.openapi_source_type, OpenApiSourceType::None)
    {
        return Err(ApiError::bad_request(
            "openapi_source_type is required when registration_mode is openapi_import",
        ));
    }

    if request
        .default_timeout_ms
        .is_some_and(|timeout| timeout <= 0 || timeout > 300_000)
    {
        return Err(ApiError::bad_request(
            "default_timeout_ms must be between 1 and 300000",
        ));
    }

    Ok(())
}

pub fn validate_http_tool_config_request(
    request: &UpsertHttpToolConfigRequest,
) -> Result<(), ApiError> {
    if request.path.trim().is_empty() {
        return Err(ApiError::bad_request("path is required"));
    }

    if !request.path.trim().starts_with('/') {
        return Err(ApiError::bad_request("path must start with '/'"));
    }

    Ok(())
}

pub fn validate_mcp_service_config_request(
    request: &UpsertMcpServiceConfigRequest,
) -> Result<(), ApiError> {
    match request.transport {
        McpTransport::Stdio => {
            if request.command.as_deref().unwrap_or("").trim().is_empty() {
                return Err(ApiError::bad_request(
                    "command is required for stdio MCP transport",
                ));
            }
        }
        McpTransport::Sse | McpTransport::StreamableHttp => {
            if request.endpoint.as_deref().unwrap_or("").trim().is_empty() {
                return Err(ApiError::bad_request(
                    "endpoint is required for this MCP transport",
                ));
            }
        }
    }

    if request
        .default_timeout_ms
        .is_some_and(|timeout| timeout <= 0 || timeout > 300_000)
    {
        return Err(ApiError::bad_request(
            "default_timeout_ms must be between 1 and 300000",
        ));
    }

    Ok(())
}

pub fn ensure_http_service(service: &ServiceDefinition) -> Result<(), ApiError> {
    if matches!(service.service_type, ServiceType::Http) {
        Ok(())
    } else {
        Err(ApiError::bad_request(format!(
            "service `{}` is not an http service",
            service.id
        )))
    }
}

pub fn ensure_mcp_service(service: &ServiceDefinition) -> Result<(), ApiError> {
    if matches!(service.service_type, ServiceType::Mcp) {
        Ok(())
    } else {
        Err(ApiError::bad_request(format!(
            "service `{}` is not an MCP service",
            service.id
        )))
    }
}

// ---------------------------------------------------------------------------
// Seed data
// ---------------------------------------------------------------------------

pub fn sample_service() -> ServiceDefinition {
    ServiceDefinition {
        id: "svc-demo-http".to_string(),
        scope: EnvironmentScope {
            tenant_id: "default".to_string(),
            project_id: Some("demo".to_string()),
            environment: Some("dev".to_string()),
        },
        service_type: ServiceType::Http,
        name: "demo-http".to_string(),
        display_name: "Demo HTTP Service".to_string(),
        description: "Initial repository scaffold service.".to_string(),
        status: ServiceStatus::Active,
        category: Some("demo".to_string()),
        tags: vec!["demo".to_string(), "http".to_string()],
        version: Some("1.0.0".to_string()),
        owner_subject_type: Some("user".to_string()),
        owner_subject_id: Some("admin".to_string()),
        deleted_at: None,
    }
}

pub fn seed_database(
    connection: &rusqlite::Connection,
) -> anyhow::Result<()> {
    let service_count: i64 =
        connection.query_row("select count(1) from airepo_services", [], |row| row.get(0))?;
    if service_count > 0 {
        return Ok(());
    }

    let service = sample_service();
    let tool = ToolDefinition {
        id: "tool-demo-http".to_string(),
        service_id: service.id.clone(),
        tool_name: "demo_http_status".to_string(),
        display_name: "Demo HTTP Status".to_string(),
        description: "Placeholder runtime tool surfaced by the initial scaffold.".to_string(),
        status: ToolStatus::Active,
        adapter_kind: Some("http_endpoint".to_string()),
        timeout_ms: None,
        input_schema_id: None,
        output_schema_id: None,
        tags: vec![],
    };

    repository::insert_service_record(connection, &service)
        .map_err(|error| anyhow::anyhow!(error.message))?;
    repository::insert_tool_record(connection, &tool)
        .map_err(|error| anyhow::anyhow!(error.message))?;
    Ok(())
}
