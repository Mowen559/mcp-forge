import os

path = r'd:\cloud\deepcloud\platform\ai-service-repository\server\src\admin\tools.rs'

content = '''use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};

use ai_service_repository_core::{
    CreateToolRequest, HttpToolConfig, ResourceRegisterPayload, ToolDefinition, UpsertHttpToolConfigRequest,
    McpToolConfig, UpsertMcpToolConfigRequest,
};

use crate::{
    auth::{require_permission, AuthUser},
    repository,
    types::{normalize_option, ApiError, AppState},
    validation::{ensure_http_service, ensure_mcp_service, validate_http_tool_config_request, validate_tool_request},
};

pub async fn list_service_tools(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
) -> Result<Json<Vec<ToolDefinition>>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::TOOL_VIEW)?;
    let connection = state.db.lock().expect("database lock poisoned");
    repository::ensure_service_exists(&connection, &service_id)?;
    Ok(Json(repository::load_tools_for_service(
        &connection,
        &service_id,
    )?))
}

pub async fn create_tool(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
    Json(request): Json<CreateToolRequest>,
) -> Result<(StatusCode, Json<ToolDefinition>), ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_EDIT)?;
    validate_tool_request(&request)?;

    let tool = ToolDefinition {
        id: format!("tool-{}", uuid::Uuid::new_v4().simple()),
        service_id: service_id.clone(),
        tool_name: request.tool_name.trim().to_string(),
        display_name: request.display_name.trim().to_string(),
        description: request.description.trim().to_string(),
        status: ai_service_repository_core::ToolStatus::Active,
        adapter_kind: None,
        timeout_ms: None,
        input_schema_id: None,
        output_schema_id: None,
        tags: vec![],
    };

    {
        let connection = state.db.lock().expect("database lock poisoned");
        repository::ensure_service_exists(&connection, &tool.service_id)?;

        if repository::find_tool_by_service_name(&connection, &tool.service_id, &tool.tool_name)?
            .is_some()
        {
            return Err(ApiError::conflict(format!(
                "tool `{}` already exists under service `{}`",
                tool.tool_name, tool.service_id
            )));
        }

        repository::insert_tool_record(&connection, &tool)?;
    }

    // Register new tool resource
    state
        .resource_registry
        .register(&ResourceRegisterPayload::for_tool(
            &tool.id,
            &tool.tool_name,
            &tool.service_id,
            &user.0.user_id,
        ))
        .await;

    Ok((StatusCode::CREATED, Json(tool)))
}

pub async fn get_http_tool_config(
    user: AuthUser,
    State(state): State<AppState>,
    Path(tool_id): Path<String>,
) -> Result<Json<HttpToolConfig>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::TOOL_VIEW)?;
    let connection = state.db.lock().expect("database lock poisoned");
    let tool = repository::require_tool(&connection, &tool_id)?;
    let service = repository::require_service(&connection, &tool.service_id)?;
    ensure_http_service(&service)?;
    let config = repository::find_http_tool_config(&connection, &tool_id)?.ok_or_else(|| {
        ApiError::not_found(format!("http config for tool `{tool_id}` was not found"))
    })?;
    Ok(Json(config))
}

pub async fn upsert_http_tool_config(
    user: AuthUser,
    State(state): State<AppState>,
    Path(tool_id): Path<String>,
    Json(request): Json<UpsertHttpToolConfigRequest>,
) -> Result<Json<HttpToolConfig>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_EDIT)?;
    validate_http_tool_config_request(&request)?;
    let connection = state.db.lock().expect("database lock poisoned");
    let tool = repository::require_tool(&connection, &tool_id)?;
    let service = repository::require_service(&connection, &tool.service_id)?;
    ensure_http_service(&service)?;

    let config = HttpToolConfig {
        tool_id,
        path: request.path.trim().to_string(),
        method: request.method,
        query_schema_json: normalize_option(request.query_schema_json),
        header_schema_json: normalize_option(request.header_schema_json),
        body_schema_json: normalize_option(request.body_schema_json),
        response_extract_path: normalize_option(request.response_extract_path),
        response_schema_json: normalize_option(request.response_schema_json),
    };

    repository::upsert_http_tool_config_record(&connection, &config)?;
    Ok(Json(config))
}

pub async fn get_mcp_tool_config(
    user: AuthUser,
    State(state): State<AppState>,
    Path(tool_id): Path<String>,
) -> Result<Json<McpToolConfig>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::TOOL_VIEW)?;
    let connection = state.db.lock().expect("database lock poisoned");
    let tool = repository::require_tool(&connection, &tool_id)?;
    let service = repository::require_service(&connection, &tool.service_id)?;
    ensure_mcp_service(&service)?;
    let config = repository::find_mcp_tool_config(&connection, &tool_id)?.ok_or_else(|| {
        ApiError::not_found(format!("mcp config for tool `{tool_id}` was not found"))
    })?;
    Ok(Json(config))
}

pub async fn upsert_mcp_tool_config(
    user: AuthUser,
    State(state): State<AppState>,
    Path(tool_id): Path<String>,
    Json(request): Json<UpsertMcpToolConfigRequest>,
) -> Result<Json<McpToolConfig>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_EDIT)?;
    let connection = state.db.lock().expect("database lock poisoned");
    let tool = repository::require_tool(&connection, &tool_id)?;
    let service = repository::require_service(&connection, &tool.service_id)?;
    ensure_mcp_service(&service)?;

    // We keep existing sync fields, just updating the input schema
    let mut config = repository::find_mcp_tool_config(&connection, &tool_id)?.unwrap_or_else(|| McpToolConfig {
        tool_id: tool_id.clone(),
        remote_tool_name: tool.tool_name.clone(),
        mcp_input_schema_json: None,
        last_synced_at: None,
        sync_source_hash: None,
    });

    config.mcp_input_schema_json = normalize_option(request.mcp_input_schema_json);

    repository::upsert_mcp_tool_config_record(&connection, &config)?;
    Ok(Json(config))
}

pub async fn delete_tool(
    user: AuthUser,
    State(state): State<AppState>,
    Path(tool_id): Path<String>,
) -> Result<StatusCode, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_EDIT)?;
    
    let connection = state.db.lock().expect("database lock poisoned");
    // Ensure tool exists
    let tool = repository::require_tool(&connection, &tool_id)?;
    
    // Delete tool
    repository::delete_tool(&connection, &tool_id)?;
    
    // Unregister tool resource
    state
        .resource_registry
        .unregister(&ResourceRegisterPayload::for_tool(
            &tool.id,
            &tool.tool_name,
            &tool.service_id,
            &user.0.user_id,
        ))
        .await;

    Ok(StatusCode::NO_CONTENT)
}

#[derive(serde::Deserialize)]
pub struct UpdateToolTagsRequest {
    pub tags: Vec<String>,
}

pub async fn update_tool_tags(
    user: AuthUser,
    State(state): State<AppState>,
    Path(tool_id): Path<String>,
    Json(request): Json<UpdateToolTagsRequest>,
) -> Result<StatusCode, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_EDIT)?;
    
    let connection = state.db.lock().expect("database lock poisoned");
    let _tool = repository::require_tool(&connection, &tool_id)?;
    
    repository::update_tool_tags(&connection, &tool_id, &request.tags)?;
    
    Ok(StatusCode::OK)
}
'''
with open(path, 'w', encoding='utf-8') as f:
    f.write(content)
