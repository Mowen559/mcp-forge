use axum::{
    extract::{Path, State},
    Json,
};

use ai_service_repository_core::{
    McpServiceConfig, McpSyncResult, McpSyncedToolPayload, McpToolConfig,
    ResourceRegisterPayload, ServiceType, UpsertMcpServiceConfigRequest,
};

use crate::{
    auth::{require_permission, AuthUser},
    mcp_client, mcp_sync,
    repository,
    types::{normalize_option, ApiError, AppState},
    validation::{ensure_mcp_service, validate_mcp_service_config_request},
};

pub async fn get_mcp_service_config(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
) -> Result<Json<McpServiceConfig>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::MCP_VIEW)?;
    let connection = state.db.lock().expect("database lock poisoned");
    let service = repository::require_service(&connection, &service_id)?;
    ensure_mcp_service(&service)?;
    let config =
        repository::find_mcp_service_config(&connection, &service_id)?.ok_or_else(|| {
            ApiError::not_found(format!(
                "MCP config for service `{service_id}` was not found"
            ))
        })?;
    Ok(Json(config))
}

pub async fn upsert_mcp_service_config(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
    Json(request): Json<UpsertMcpServiceConfigRequest>,
) -> Result<Json<McpServiceConfig>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_EDIT)?;
    validate_mcp_service_config_request(&request)?;
    let connection = state.db.lock().expect("database lock poisoned");
    let service = repository::require_service(&connection, &service_id)?;
    ensure_mcp_service(&service)?;

    let config = McpServiceConfig {
        service_id: service_id.clone(),
        mode: request.mode,
        transport: request.transport,
        endpoint: normalize_option(request.endpoint),
        command: normalize_option(request.command),
        args_json: normalize_option(request.args_json),
        env_json: normalize_option(request.env_json),
        working_dir: normalize_option(request.working_dir),
        default_timeout_ms: request.default_timeout_ms,
        runner_node_id: normalize_option(request.runner_node_id),
        initialize_policy: normalize_option(request.initialize_policy),
        sync_policy: normalize_option(request.sync_policy),
        source_type: normalize_option(request.source_type),
        package_name: normalize_option(request.package_name),
        git_url: normalize_option(request.git_url),
        git_ref: normalize_option(request.git_ref),
    };

    repository::upsert_mcp_service_config_record(&connection, &config)?;
    
    // Auto-sync in background
    let state_clone = state.clone();
    let sid = service_id.clone();
    let uid = user.0.user_id.clone();
    tokio::spawn(async move {
        if let Err(e) = do_sync_mcp_service_tools(state_clone, sid.clone(), uid).await {
            tracing::warn!("Auto-sync failed for {}: {}", sid, e.message);
        } else {
            tracing::info!("Auto-synced MCP tools for {}", sid);
        }
    });

    Ok(Json(config))
}

pub async fn sync_mcp_service_tools_handler(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
) -> Result<Json<McpSyncResult>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_SYNC)?;
    let result = do_sync_mcp_service_tools(state, service_id, user.0.user_id).await?;
    Ok(Json(result))
}

pub async fn do_sync_mcp_service_tools(
    state: AppState,
    service_id: String,
    user_id: String,
) -> Result<McpSyncResult, ApiError> {
    let (service, mcp_config) = {
        let connection = state.db.lock().expect("database lock poisoned");
        let service = repository::require_service(&connection, &service_id)?;
        if !matches!(service.service_type, ServiceType::Mcp) {
            return Err(ApiError::bad_request(format!(
                "service `{service_id}` is not an MCP service"
            )));
        }
        let mcp_config = repository::find_mcp_service_config(&connection, &service_id)?
            .ok_or_else(|| {
                ApiError::not_found(format!(
                    "MCP config for service `{service_id}` was not found"
                ))
            })?;
        (service, mcp_config)
    };
    let mut session = mcp_client::McpSession::connect(&mcp_config).await?;
    let listed_tools = session.list_tools().await?;

    let mut created_tools = Vec::with_capacity(listed_tools.len());
    let mut registered_tools: Vec<(String, String)> = Vec::new();
    let removed_count;

    {
        let connection = state.db.lock().expect("database lock poisoned");
        removed_count = repository::delete_tools_by_service_id(&connection, &service.id)?;
        for listed in &listed_tools {
            let tool_id = format!("tool-{}", uuid::Uuid::new_v4().simple());
            let tool_name = mcp_sync::sanitize_mcp_tool_name(&listed.name, &service.name);
            let tool = ai_service_repository_core::ToolDefinition {
                id: tool_id.clone(),
                service_id: service.id.clone(),
                tool_name: tool_name.clone(),
                display_name: if listed.display_name.is_empty() {
                    listed.name.clone()
                } else {
                    listed.display_name.clone()
                },
                description: listed.description.clone(),
                status: ai_service_repository_core::ToolStatus::Active,
                adapter_kind: Some("mcp_tool".to_string()),
                timeout_ms: None,
                input_schema_id: None,
                output_schema_id: None,
                tags: vec![],
            };
            repository::insert_tool_record(&connection, &tool)?;

            let input_schema_json = listed
                .input_schema
                .as_ref()
                .map(|v| serde_json::to_string(v).unwrap_or_default());
            repository::upsert_mcp_tool_config_record(
                &connection,
                &McpToolConfig {
                    tool_id: tool_id.clone(),
                    remote_tool_name: listed.name.clone(),
                    mcp_input_schema_json: input_schema_json,
                    last_synced_at: Some(mcp_sync::chrono_now()),
                    sync_source_hash: Some(mcp_sync::compute_tools_hash(&listed_tools)),
                },
            )?;
            registered_tools.push((tool_id.clone(), tool_name.clone()));
            created_tools.push(McpSyncedToolPayload {
                tool_id,
                tool_name,
                remote_tool_name: listed.name.clone(),
            });
        }
    }

    // Register newly synced tool resources
    for (tool_id, tool_name) in &registered_tools {
        state
            .resource_registry
            .register(&ResourceRegisterPayload::for_tool(
                tool_id,
                tool_name,
                &service.id,
                &user_id,
            ))
            .await;
    }
    Ok(McpSyncResult {
        service_id: service.id.clone(),
        created_count: created_tools.len(),
        updated_count: 0,
        removed_count,
        tools: created_tools,
    })
}

#[derive(serde::Deserialize)]
pub struct ParseGithubMcpRequest {
    pub url: String,
}

pub async fn parse_github_mcp_handler(
    user: AuthUser,
    Json(request): Json<ParseGithubMcpRequest>,
) -> Result<Json<ai_service_repository_core::McpGithubParseResult>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_ADD)?;
    
    let result = crate::github_parser::parse_github_mcp(&request.url)
        .await
        .map_err(|e| ApiError::internal(anyhow::anyhow!("Failed to parse GitHub MCP: {}", e)))?;
        
    Ok(Json(result))
}
