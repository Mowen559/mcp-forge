use std::sync::{Arc, Mutex};

use ai_service_repository_core::{
    McpServiceMode, McpSyncResult, McpSyncedToolPayload, McpToolConfig, ServiceType,
    ToolDefinition, ToolStatus,
};
use rusqlite::Connection;
use uuid::Uuid;

use crate::mcp_client::McpSession;
use crate::repository;
use crate::types::ApiError;

#[allow(dead_code)]
pub async fn sync_mcp_service_tools(
    db: Arc<Mutex<Connection>>,
    service_id: &str,
) -> Result<McpSyncResult, ApiError> {
    let (service, mcp_config) = {
        let connection = db.lock().expect("database lock poisoned");
        let service = repository::require_service(&connection, service_id)?;
        if !matches!(service.service_type, ServiceType::Mcp) {
            return Err(ApiError::bad_request(format!(
                "service `{service_id}` is not an MCP service"
            )));
        }
        let mcp_config =
            repository::find_mcp_service_config(&connection, service_id)?.ok_or_else(|| {
                ApiError::not_found(format!(
                    "MCP config for service `{service_id}` was not found"
                ))
            })?;
        (service, mcp_config)
    };

    let listed_tools = {
        if matches!(
            mcp_config.mode,
            McpServiceMode::ManagedLocal | McpServiceMode::ManagedRemote
        ) {
            // For managed mode, check if there's an active runtime instance
            let connection = db.lock().expect("database lock poisoned");
            let active = repository::find_active_instance_for_service(&connection, service_id)?;
            match active {
                Some(instance) => {
                    let runner =
                        repository::find_runner_node_by_id(&connection, &instance.runner_node_id)?;
                    match runner {
                        Some(_runner_node) => {
                            // Use the runner's resolved endpoint for SSE/HTTP
                            if let Some(endpoint) = &instance.resolved_endpoint {
                                let mut managed_config = mcp_config.clone();
                                managed_config.endpoint = Some(endpoint.clone());
                                drop(connection);
                                let mut session = McpSession::connect(&managed_config).await?;
                                session.list_tools().await?
                            } else {
                                return Err(ApiError::bad_request(format!(
                                    "managed MCP service `{service_id}` has no resolved endpoint; \
                                     start the runtime with an endpoint hint for SSE/HTTP transports"
                                )));
                            }
                        }
                        None => {
                            return Err(ApiError::bad_request(format!(
                                "runner for managed MCP service `{service_id}` not found"
                            )));
                        }
                    }
                }
                None => {
                    return Err(ApiError::bad_request(format!(
                        "no active runtime instance for managed MCP service `{service_id}`; \
                         start the runtime before syncing tools"
                    )));
                }
            }
        } else {
            // External mode: connect directly
            let mut session = McpSession::connect(&mcp_config).await?;
            session.list_tools().await?
        }
    };

    let sync_timestamp = chrono_now();
    let source_hash = compute_tools_hash(&listed_tools);

    let connection = db.lock().expect("database lock poisoned");

    let removed_count = repository::delete_tools_by_service_id(&connection, &service.id)?;

    let mut created_tools = Vec::with_capacity(listed_tools.len());

    for listed in &listed_tools {
        let tool_id = format!("tool-{}", Uuid::new_v4().simple());
        let tool_name = sanitize_mcp_tool_name(&listed.name, &service.name);
        let display_name = if listed.display_name.is_empty() {
            listed.name.clone()
        } else {
            listed.display_name.clone()
        };
        let description = listed.description.clone();

        let tool = ToolDefinition {
            id: tool_id.clone(),
            service_id: service.id.clone(),
            tool_name: tool_name.clone(),
            display_name,
            description,
            status: ToolStatus::Active,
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
            .map(|value| serde_json::to_string(value).unwrap_or_default());

        let mcp_config = McpToolConfig {
            tool_id: tool_id.clone(),
            remote_tool_name: listed.name.clone(),
            mcp_input_schema_json: input_schema_json,
            last_synced_at: Some(sync_timestamp.clone()),
            sync_source_hash: Some(source_hash.clone()),
        };

        repository::upsert_mcp_tool_config_record(&connection, &mcp_config)?;

        created_tools.push(McpSyncedToolPayload {
            tool_id,
            tool_name,
            remote_tool_name: listed.name.clone(),
        });
    }

    Ok(McpSyncResult {
        service_id: service.id.clone(),
        created_count: created_tools.len(),
        updated_count: 0,
        removed_count,
        tools: created_tools,
    })
}

pub fn sanitize_mcp_tool_name(remote_name: &str, service_name: &str) -> String {
    let mut output = String::with_capacity(remote_name.len());
    let mut previous_is_separator = false;
    for ch in remote_name.chars() {
        if ch.is_ascii_alphanumeric() {
            output.push(ch.to_ascii_lowercase());
            previous_is_separator = false;
        } else if !previous_is_separator {
            output.push('_');
            previous_is_separator = true;
        }
    }
    let trimmed = output.trim_matches('_').to_string();
    if trimmed.is_empty() {
        format!("{}_tool", service_name)
    } else {
        trimmed
    }
}

pub fn compute_tools_hash(tools: &[ai_service_repository_core::McpListedTool]) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    let mut hasher = DefaultHasher::new();
    for tool in tools {
        tool.name.hash(&mut hasher);
        tool.description.hash(&mut hasher);
    }
    format!("{:016x}", hasher.finish())
}

pub fn chrono_now() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| format!("{}", duration.as_secs()))
        .unwrap_or_else(|_| "0".to_string())
}
