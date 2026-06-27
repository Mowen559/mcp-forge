use axum::{
    extract::State,
    Json,
};

use ai_service_repository_core::{McpGatewayRequest, McpToolCallRequest, McpToolCallResponse, McpToolCallResult};

use crate::{
    auth::{require_permission, AuthUser},
    mcp_client, repository, runner_client,
    types::{ApiError, AppState},
};

pub async fn mcp_gateway(
    user: AuthUser,
    State(state): State<AppState>,
    Json(request): Json<McpGatewayRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::TOOL_INVOKE)?;
    match request.method.as_str() {
        "initialize" => Ok(Json(serde_json::json!({
            "protocolVersion": "2025-03-26",
            "serverInfo": {
                "name": "ai-service-repository",
                "version": "0.1.0"
            },
            "capabilities": {
                "tools": {}
            }
        }))),
        "tools/list" => {
            let connection = state.db.lock().expect("database lock poisoned");
            let all_tools = repository::load_all_tools(&connection)?;
            let mut gateway_tools = Vec::new();

            for tool in &all_tools {
                if !matches!(tool.status, ai_service_repository_core::ToolStatus::Active) {
                    continue;
                }
                let service = repository::find_service_by_id(&connection, &tool.service_id)?
                    .ok_or_else(|| {
                        ApiError::not_found(format!(
                            "service `{}` was not found",
                            tool.service_id
                        ))
                    })?;
                if !matches!(service.status, ai_service_repository_core::ServiceStatus::Active) {
                    continue;
                }

                let input_schema = match service.service_type {
                    ai_service_repository_core::ServiceType::Mcp => {
                        let mcp_config = repository::find_mcp_tool_config(&connection, &tool.id)?;
                        mcp_config
                            .as_ref()
                            .and_then(|config| config.mcp_input_schema_json.as_deref())
                            .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok())
                            .unwrap_or_else(|| serde_json::json!({"type": "object"}))
                    }
                    ai_service_repository_core::ServiceType::Http => {
                        let http_config = repository::find_http_tool_config(&connection, &tool.id)?;
                        http_config
                            .as_ref()
                            .and_then(|config| config.body_schema_json.as_deref())
                            .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok())
                            .unwrap_or_else(|| serde_json::json!({"type": "object"}))
                    }
                    ai_service_repository_core::ServiceType::Skills => {
                        serde_json::json!({"type": "object"})
                    }
                    ai_service_repository_core::ServiceType::Grpc => {
                        let grpc_config = repository::find_grpc_config(&connection, &service.id)?;
                        grpc_config
                            .as_ref()
                            .and_then(|config| config.request_schema_json.as_deref())
                            .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok())
                            .unwrap_or_else(|| serde_json::json!({"type": "object"}))
                    }
                };

                gateway_tools.push(serde_json::json!({
                    "name": tool.tool_name,
                    "description": tool.description,
                    "inputSchema": input_schema,
                    "adapter_kind": tool.adapter_kind,
                    "service_type": service.service_type,
                }));
            }

            Ok(Json(serde_json::json!({ "tools": gateway_tools })))
        }
        "tools/call" => {
            let call_request: McpToolCallRequest =
                serde_json::from_value(request.params).map_err(|error| {
                    ApiError::bad_request(format!("invalid tools/call params: {error}"))
                })?;

            let (tool, service) = {
                let connection = state.db.lock().expect("database lock poisoned");
                let tool = repository::find_tool_by_name(&connection, &call_request.tool_name)?
                    .ok_or_else(|| {
                        ApiError::not_found(format!(
                            "tool `{}` was not found",
                            call_request.tool_name
                        ))
                    })?;
                let service = repository::require_service(&connection, &tool.service_id)?;
                (tool, service)
            };

            let request_snapshot =
                serde_json::to_string(&call_request).map_err(ApiError::internal)?;
            let started_at = std::time::Instant::now();

            // Dispatch based on service type
            let result = match service.service_type {
                ai_service_repository_core::ServiceType::Mcp => {
                    let (mcp_tool_config, mcp_service_config) = {
                        let connection = state.db.lock().expect("database lock poisoned");
                        let mcp_tool_config = repository::find_mcp_tool_config(&connection, &tool.id)?
                            .ok_or_else(|| {
                                ApiError::not_found(format!(
                                    "MCP tool config for `{}` was not found",
                                    call_request.tool_name
                                ))
                            })?;
                        let mcp_service_config =
                            repository::find_mcp_service_config(&connection, &service.id)?.ok_or_else(
                                || {
                                    ApiError::not_found(format!(
                                        "MCP service config for `{}` was not found",
                                        service.id
                                    ))
                                },
                            )?;
                        (mcp_tool_config, mcp_service_config)
                    };

                    if matches!(
                        mcp_service_config.mode,
                        ai_service_repository_core::McpServiceMode::ManagedLocal
                            | ai_service_repository_core::McpServiceMode::ManagedRemote
                    ) {
                        let active_instance = {
                            let connection = state.db.lock().expect("database lock poisoned");
                            repository::find_active_instance_for_service(
                                &connection,
                                &service.id,
                            )?
                        };
                        match active_instance {
                            Some(instance) => {
                                let runner = {
                                    let connection = state.db.lock().expect("database lock poisoned");
                                    repository::find_runner_node_by_id(
                                        &connection,
                                        &instance.runner_node_id,
                                    )?
                                };
                                match runner {
                                    Some(runner_node) => runner_client::call_mcp_through_runner(
                                        &runner_node.base_url,
                                        &instance.id,
                                        &mcp_tool_config.remote_tool_name,
                                        call_request.arguments,
                                        call_request.timeout_ms,
                                    )
                                    .await
                                    .map(|resp| McpToolCallResult {
                                        content: resp.content,
                                        is_error: resp.is_error,
                                    })?,
                                    None => {
                                        return Err(ApiError::bad_gateway(format!(
                                            "runner `{}` not found",
                                            instance.runner_node_id
                                        )))
                                    }
                                }
                            }
                            None => {
                                return Err(ApiError::bad_request(format!(
                                    "no active runtime instance for managed MCP service `{}`",
                                    service.id
                                )))
                            }
                        }
                    } else {
                        let mut session = mcp_client::McpSession::connect(&mcp_service_config).await?;
                        session
                            .call_tool(
                                &mcp_tool_config.remote_tool_name,
                                call_request.arguments,
                                call_request.timeout_ms,
                            )
                            .await?
                    }
                }
                ai_service_repository_core::ServiceType::Http => {
                    // For HTTP tools, return a placeholder result (full implementation in runtime.rs)
                    McpToolCallResult {
                        content: vec![ai_service_repository_core::McpContent {
                            content_type: "text".to_string(),
                            text: Some(format!(
                                "HTTP tool `{}` invocation via gateway is handled by runtime endpoint",
                                call_request.tool_name
                            )),
                            resource: None,
                        }],
                        is_error: false,
                    }
                }
                ai_service_repository_core::ServiceType::Skills => {
                    McpToolCallResult {
                        content: vec![ai_service_repository_core::McpContent {
                            content_type: "text".to_string(),
                            text: Some(format!(
                                "Skills tool `{}` invocation via gateway is reserved",
                                call_request.tool_name
                            )),
                            resource: None,
                        }],
                        is_error: false,
                    }
                }
                ai_service_repository_core::ServiceType::Grpc => {
                    McpToolCallResult {
                        content: vec![ai_service_repository_core::McpContent {
                            content_type: "text".to_string(),
                            text: Some(format!(
                                "gRPC tool `{}` invocation via gateway is reserved",
                                call_request.tool_name
                            )),
                            resource: None,
                        }],
                        is_error: false,
                    }
                }
            };

            let response = McpToolCallResponse {
                tool_name: tool.tool_name.clone(),
                content: result.content,
                is_error: result.is_error,
            };
            let response_snapshot = serde_json::to_string(&response).map_err(ApiError::internal)?;
            let duration_ms = started_at.elapsed().as_millis() as i64;

            let connection = state.db.lock().expect("database lock poisoned");
            repository::insert_invocation_record(
                &connection,
                &service.id,
                &tool.id,
                &request_snapshot,
                Some(&response_snapshot),
                !response.is_error,
                if response.is_error {
                    Some("mcp_tool_error")
                } else {
                    None
                },
                Some(duration_ms),
            )?;

            Ok(Json(
                serde_json::to_value(&response).map_err(ApiError::internal)?,
            ))
        }
        other => Err(ApiError::bad_request(format!(
            "unsupported MCP gateway method `{other}`"
        ))),
    }
}
