use axum::{
    extract::{Path, State},
    Json,
};

use ai_service_repository_core::{
    HttpMethod, McpServiceMode, McpToolCallResult, ToolDefinition,
};

use crate::{
    auth::{require_permission, AuthUser},
    http_runtime::{
        invoke_http_tool_runtime, parse_json_field, InvokeToolRequest, InvokeToolResponse,
    },
    mcp_client, repository, runner_client,
    types::{
        ApiError, AppState, GrpcRuntimeSchemaPayload, HttpRuntimeSchemaPayload,
        HttpServiceRuntimePayload, HttpToolRuntimePayload, McpRuntimeSchemaPayload,
        RuntimeSchemaPayload, ServiceSummaryPayload, SkillsRuntimeSchemaPayload, ToolSchemaPayload,
    },
};

pub async fn list_tools(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<ToolDefinition>>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::TOOL_VIEW)?;
    let connection = state.db.lock().expect("database lock poisoned");
    Ok(Json(repository::load_all_tools(&connection)?))
}

pub async fn get_tool_schema(
    user: AuthUser,
    State(state): State<AppState>,
    Path(tool_name): Path<String>,
) -> Result<Json<ToolSchemaPayload>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::TOOL_VIEW)?;
    let connection = state.db.lock().expect("database lock poisoned");
    let tool = repository::find_tool_by_name(&connection, &tool_name)?
        .ok_or_else(|| ApiError::not_found(format!("tool `{tool_name}` was not found")))?;
    let service =
        repository::find_service_by_id(&connection, &tool.service_id)?.ok_or_else(|| {
            ApiError::not_found(format!("service `{}` was not found", tool.service_id))
        })?;

    let service_summary = ServiceSummaryPayload {
        service_id: service.id.clone(),
        service_name: service.name.clone(),
        service_type: service.service_type.clone(),
    };

    let runtime = match service.service_type {
        ai_service_repository_core::ServiceType::Http => {
            let service_config = repository::find_http_service_config(&connection, &service.id)?
                .ok_or_else(|| {
                    ApiError::not_found(format!(
                        "http config for service `{}` was not found",
                        service.id
                    ))
                })?;
            let tool_config = repository::find_http_tool_config(&connection, &tool.id)?
                .ok_or_else(|| {
                    ApiError::not_found(format!(
                        "http config for tool `{}` was not found",
                        tool.id
                    ))
                })?;

            RuntimeSchemaPayload::Http(HttpRuntimeSchemaPayload {
                service: HttpServiceRuntimePayload {
                    base_url: service_config.base_url,
                    registration_mode: service_config.registration_mode,
                    openapi_source_type: service_config.openapi_source_type,
                    openapi_source_value: service_config.openapi_source_value,
                    default_headers: parse_json_field(service_config.default_headers_json),
                    default_timeout_ms: service_config.default_timeout_ms,
                },
                tool: HttpToolRuntimePayload {
                    path: tool_config.path,
                    method: tool_config.method,
                    query_schema: parse_json_field(tool_config.query_schema_json),
                    header_schema: parse_json_field(tool_config.header_schema_json),
                    body_schema: parse_json_field(tool_config.body_schema_json),
                    response_extract_path: tool_config.response_extract_path,
                },
            })
        }
        ai_service_repository_core::ServiceType::Mcp => {
            let mcp_config = repository::find_mcp_service_config(&connection, &service.id)?
                .ok_or_else(|| {
                    ApiError::not_found(format!(
                        "MCP config for service `{}` was not found",
                        service.id
                    ))
                })?;
            RuntimeSchemaPayload::Mcp(McpRuntimeSchemaPayload {
                mode: format!("{:?}", mcp_config.mode).to_lowercase(),
                transport: format!("{:?}", mcp_config.transport).to_lowercase(),
                endpoint: mcp_config.endpoint,
                command: mcp_config.command,
                runner_node_id: mcp_config.runner_node_id,
                default_timeout_ms: mcp_config.default_timeout_ms,
            })
        }
        ai_service_repository_core::ServiceType::Skills => {
            let skill_config = repository::find_skill_config(&connection, &service.id)?
                .ok_or_else(|| {
                    ApiError::not_found(format!(
                        "Skills config for service `{}` was not found",
                        service.id
                    ))
                })?;
            RuntimeSchemaPayload::Skills(SkillsRuntimeSchemaPayload {
                source_type: format!("{:?}", skill_config.source_type).to_lowercase(),
                git_url: skill_config.git_url,
                package_name: skill_config.package_name,
                entry_point: skill_config.entry_point,
                local_dir: skill_config.local_dir,
            })
        }
        ai_service_repository_core::ServiceType::Grpc => {
            let grpc_config = repository::find_grpc_config(&connection, &service.id)?
                .ok_or_else(|| {
                    ApiError::not_found(format!(
                        "gRPC config for service `{}` was not found",
                        service.id
                    ))
                })?;
            let request_schema = grpc_config
                .request_schema_json
                .as_deref()
                .and_then(|raw| serde_json::from_str(raw).ok())
                .unwrap_or_else(|| serde_json::json!({"type": "object"}));
            let response_schema = grpc_config
                .response_schema_json
                .as_deref()
                .and_then(|raw| serde_json::from_str(raw).ok())
                .unwrap_or_else(|| serde_json::json!({"type": "object"}));
            RuntimeSchemaPayload::Grpc(GrpcRuntimeSchemaPayload {
                proto_file: grpc_config.proto_file,
                service_name: grpc_config.service_name,
                method_name: grpc_config.method_name,
                endpoint: grpc_config.endpoint,
                request_schema,
                response_schema,
            })
        }
    };

    Ok(Json(ToolSchemaPayload {
        tool_name: tool.tool_name,
        service: service_summary,
        runtime,
    }))
}

pub async fn invoke_tool(
    user: AuthUser,
    State(state): State<AppState>,
    Path(tool_name): Path<String>,
    Json(request): Json<InvokeToolRequest>,
) -> Result<Json<InvokeToolResponse>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::TOOL_INVOKE)?;
    let (tool, service) = {
        let connection = state.db.lock().expect("database lock poisoned");
        let tool = repository::find_tool_by_name(&connection, &tool_name)?
            .ok_or_else(|| ApiError::not_found(format!("tool `{tool_name}` was not found")))?;
        let service = repository::require_service(&connection, &tool.service_id)?;
        (tool, service)
    };

    // MCP services are handled in a separate early-return path
    if matches!(service.service_type, ai_service_repository_core::ServiceType::Mcp) {
        let (mcp_service_config, mcp_tool_config) = {
            let connection = state.db.lock().expect("database lock poisoned");
            let mcp_svc = repository::find_mcp_service_config(&connection, &service.id)?
                .ok_or_else(|| {
                    ApiError::not_found(format!(
                        "MCP config for service `{}` was not found",
                        service.id
                    ))
                })?;
            let mcp_tool =
                repository::find_mcp_tool_config(&connection, &tool.id)?.ok_or_else(|| {
                    ApiError::not_found(format!(
                        "MCP tool config for `{}` was not found",
                        tool.id
                    ))
                })?;
            (mcp_svc, mcp_tool)
        };
        let request_snapshot = serde_json::to_string(&request).map_err(ApiError::internal)?;
        let started_at = std::time::Instant::now();
        let mcp_body = request.body.clone().unwrap_or(serde_json::json!({}));

        // Dispatch based on MCP service mode
        let call_result = if matches!(
            mcp_service_config.mode,
            McpServiceMode::ManagedLocal | McpServiceMode::ManagedRemote
        ) {
            // Managed mode: route through Runner
            let active_instance = {
                let connection = state.db.lock().expect("database lock poisoned");
                repository::find_active_instance_for_service(&connection, &service.id)?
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
                        Some(runner_node) => {
                            runner_client::call_mcp_through_runner(
                                &runner_node.base_url,
                                &instance.id,
                                &mcp_tool_config.remote_tool_name,
                                mcp_body.clone(),
                                request.timeout_ms,
                            )
                            .await
                            .map(|resp| McpToolCallResult {
                                content: resp.content,
                                is_error: resp.is_error,
                            })
                        }
                        None => Err(ApiError::bad_gateway(format!(
                            "runner `{}` not found for managed MCP service",
                            instance.runner_node_id
                        ))),
                    }
                }
                None => Err(ApiError::bad_request(format!(
                    "no active runtime instance for managed MCP service `{}`; start the runtime first",
                    service.id
                ))),
            }
        } else {
            // External mode: connect directly
            let mut session = mcp_client::McpSession::connect(&mcp_service_config).await?;
            session
                .call_tool(
                    &mcp_tool_config.remote_tool_name,
                    mcp_body.clone(),
                    request.timeout_ms,
                )
                .await
        };

        let duration_ms = started_at.elapsed().as_millis() as i64;
        match call_result {
            Ok(result) => {
                let response = InvokeToolResponse {
                    tool_name: tool.tool_name.clone(),
                    service_name: service.name.clone(),
                    request: crate::http_runtime::HttpInvocationRequestPayload {
                        url: format!("mcp://{}", mcp_tool_config.remote_tool_name),
                        method: HttpMethod::Post,
                        headers: serde_json::json!({}),
                        body: Some(mcp_body),
                    },
                    response: crate::http_runtime::HttpInvocationResponsePayload {
                        status: if result.is_error { 500 } else { 200 },
                        headers: serde_json::json!({}),
                        body: serde_json::json!({ "content": result.content }),
                        extracted: None,
                    },
                };
                let response_snapshot =
                    serde_json::to_string(&response).map_err(ApiError::internal)?;
                let connection = state.db.lock().expect("database lock poisoned");
                repository::insert_invocation_record(
                    &connection,
                    &service.id,
                    &tool.id,
                    &request_snapshot,
                    Some(&response_snapshot),
                    true,
                    None,
                    Some(duration_ms),
                )?;
                return Ok(Json(response));
            }
            Err(error) => {
                let connection = state.db.lock().expect("database lock poisoned");
                repository::insert_invocation_record(
                    &connection,
                    &service.id,
                    &tool.id,
                    &request_snapshot,
                    None,
                    false,
                    Some(&error.message),
                    Some(duration_ms),
                )?;
                return Err(error);
            }
        }
    }

    if matches!(service.service_type, ai_service_repository_core::ServiceType::Grpc) {
        let grpc_service_config = {
            let connection = state.db.lock().expect("database lock poisoned");
            repository::find_grpc_config(&connection, &service.id)?
                .ok_or_else(|| {
                    ApiError::not_found(format!(
                        "gRPC config for service `{}` was not found",
                        service.id
                    ))
                })?
        };

        let request_snapshot = serde_json::to_string(&request).map_err(ApiError::internal)?;
        let started_at = std::time::Instant::now();
        let outcome = crate::grpc_adapter::invoke_grpc_tool(&service, &tool, &grpc_service_config, request).await;
        let duration_ms = started_at.elapsed().as_millis() as i64;

        let connection = state.db.lock().expect("database lock poisoned");
        match outcome {
            Ok(response) => {
                let response_snapshot = serde_json::to_string(&response).map_err(ApiError::internal)?;
                repository::insert_invocation_record(
                    &connection,
                    &service.id,
                    &tool.id,
                    &request_snapshot,
                    Some(&response_snapshot),
                    true,
                    None,
                    Some(duration_ms),
                )?;
                return Ok(Json(response));
            }
            Err(error) => {
                repository::insert_invocation_record(
                    &connection,
                    &service.id,
                    &tool.id,
                    &request_snapshot,
                    None,
                    false,
                    Some(&error.message),
                    Some(duration_ms),
                )?;
                return Err(error);
            }
        }
    }

    // HTTP service path
    let (service_config, tool_config) = {
        let connection = state.db.lock().expect("database lock poisoned");
        let svc_cfg =
            repository::find_http_service_config(&connection, &service.id)?.ok_or_else(|| {
                ApiError::not_found(format!(
                    "http config for service `{}` was not found",
                    service.id
                ))
            })?;
        let tool_cfg =
            repository::find_http_tool_config(&connection, &tool.id)?.ok_or_else(|| {
                ApiError::not_found(format!("http config for tool `{}` was not found", tool.id))
            })?;
        (svc_cfg, tool_cfg)
    };

    let request_snapshot = serde_json::to_string(&request).map_err(ApiError::internal)?;
    let started_at = std::time::Instant::now();
    let outcome =
        invoke_http_tool_runtime(&service, &tool, &service_config, &tool_config, request).await;
    let duration_ms = started_at.elapsed().as_millis() as i64;

    let connection = state.db.lock().expect("database lock poisoned");
    match outcome {
        Ok(response) => {
            let response_snapshot = serde_json::to_string(&response).map_err(ApiError::internal)?;
            repository::insert_invocation_record(
                &connection,
                &service.id,
                &tool.id,
                &request_snapshot,
                Some(&response_snapshot),
                true,
                None,
                Some(duration_ms),
            )?;
            Ok(Json(response))
        }
        Err(error) => {
            repository::insert_invocation_record(
                &connection,
                &service.id,
                &tool.id,
                &request_snapshot,
                None,
                false,
                Some(&error.message),
                Some(duration_ms),
            )?;
            Err(error)
        }
    }
}
