use axum::{
    extract::{Path, State},
    Json,
};

use ai_service_repository_core::{
    RunnerNodeDefinition, RuntimeDeleteResponse, RuntimeDeployRequest,
    RuntimeDeployResponse, RuntimeInstanceDefinition, RuntimeInstanceResponse,
    RuntimeInstanceStatus, RuntimeSpecDefinition, RuntimeStartRequest, RuntimeStopRequest,
};

use crate::{
    auth::{require_permission, AuthUser},
    repository,
    runner_client,
    types::ApiError,
    types::AppState,
};

pub async fn list_runners(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<RunnerNodeDefinition>>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::RUNNER_VIEW)?;
    let connection = state.db.lock().expect("database lock poisoned");
    Ok(Json(repository::load_runner_nodes(&connection)?))
}

pub async fn get_runner(
    user: AuthUser,
    State(state): State<AppState>,
    Path(runner_node_id): Path<String>,
) -> Result<Json<RunnerNodeDefinition>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::RUNNER_VIEW)?;
    let connection = state.db.lock().expect("database lock poisoned");
    let runner = repository::find_runner_node_by_id(&connection, &runner_node_id)?
        .ok_or_else(|| ApiError::not_found(format!("runner `{runner_node_id}` was not found")))?;
    Ok(Json(runner))
}

pub async fn start_managed_runtime(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
) -> Result<Json<RuntimeInstanceResponse>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_EDIT)?;
    
    let (service, spec_data) = {
        let connection = state.db.lock().expect("database lock poisoned");
        let service = repository::require_service(&connection, &service_id)?;
        
        let spec_data = match service.service_type {
            ai_service_repository_core::ServiceType::Mcp => {
                let mcp_config = repository::find_mcp_service_config(&connection, &service_id)?
                    .ok_or_else(|| {
                        ApiError::not_found(format!("MCP config for service `{service_id}` was not found"))
                    })?;
                
                let runner_node_id = mcp_config.runner_node_id.clone().ok_or_else(|| {
                    ApiError::bad_request(format!("service `{service_id}` does not have an assigned runner node"))
                })?;

                (runner_node_id, mcp_config.command.unwrap_or_default(), mcp_config.args_json, mcp_config.env_json, mcp_config.working_dir, mcp_config.transport, mcp_config.endpoint)
            }
            ai_service_repository_core::ServiceType::Skills => {
                let skill_config = repository::find_skill_config(&connection, &service_id)?
                    .ok_or_else(|| {
                        ApiError::not_found(format!("Skill config for service `{service_id}` was not found"))
                    })?;
                
                let runners = repository::load_runner_nodes(&connection)?;
                let runner = runners
                    .into_iter()
                    .find(|r| matches!(r.status, ai_service_repository_core::RunnerNodeStatus::Online))
                    .ok_or_else(|| ApiError::bad_request("no online runner available for skill execution"))?;
                
                let working_dir = skill_config.local_dir;
                let entry_point = skill_config.entry_point.unwrap_or_default();
                let mut command = String::new();
                let mut args = vec![];
                
                if entry_point.ends_with(".py") {
                    command = "python".to_string();
                    args.push(entry_point);
                } else if entry_point.ends_with(".js") {
                    command = "node".to_string();
                    args.push(entry_point);
                } else {
                    command = entry_point;
                }
                
                let args_json = serde_json::to_string(&args).ok();
                
                (runner.id, command, args_json, None, working_dir, ai_service_repository_core::McpTransport::Stdio, None)
            }
            _ => return Err(ApiError::bad_request(format!("service type `{:?}` does not support managed runtime", service.service_type))),
        };
        (service, spec_data)
    };

    // Check if there's already an active instance
    {
        let connection = state.db.lock().expect("database lock poisoned");
        if let Some(active) =
            repository::find_active_instance_for_service(&connection, &service_id)?
        {
            return Ok(Json(RuntimeInstanceResponse {
                instance_id: active.id,
                status: active.status,
                resolved_endpoint: active.resolved_endpoint,
                started_at: active.started_at,
                last_error: active.last_error,
            }));
        }
        
        // Consolidate records by deleting old, inactive instances before creating a new one
        let _ = repository::delete_runtime_instances_for_service(&connection, &service_id);
    }

    let (runner_node_id, command, args_json, env_json, working_dir, transport, endpoint_hint) = spec_data;

    let runner = {
        let connection = state.db.lock().expect("database lock poisoned");
        repository::find_runner_node_by_id(&connection, &runner_node_id)?
            .ok_or_else(|| ApiError::not_found(format!("runner `{runner_node_id}` not found")))?
    };

    // Create runtime spec
    let spec_id = format!("spec-{}", uuid::Uuid::new_v4().simple());
    let spec = RuntimeSpecDefinition {
        id: spec_id.clone(),
        service_id: service_id.clone(),
        runner_node_id: runner_node_id.clone(),
        command: command.clone(),
        args_json: args_json.clone(),
        env_json: env_json.clone(),
        working_dir: working_dir.clone(),
        transport: transport.clone(),
        endpoint_hint: endpoint_hint.clone(),
        healthcheck_type: Some("initialize".to_string()),
        healthcheck_config_json: None,
        launch_mode: Some("command".to_string()),
        restart_policy: "on_failure".to_string(),
        startup_timeout_ms: 30000,
        shutdown_timeout_ms: 10000,
    };

    let instance_id = format!("inst-{}", uuid::Uuid::new_v4().simple());
    let instance = RuntimeInstanceDefinition {
        id: instance_id.clone(),
        runtime_spec_id: spec_id.clone(),
        service_id: service_id.clone(),
        runner_node_id: runner_node_id.clone(),
        status: RuntimeInstanceStatus::Pending,
        process_ref: None,
        resolved_endpoint: None,
        started_at: None,
        last_heartbeat_at: None,
        last_error: None,
        metadata_json: None,
    };

    {
        let connection = state.db.lock().expect("database lock poisoned");
        repository::upsert_runtime_spec(&connection, &spec)?;
        repository::insert_runtime_instance(&connection, &instance)?;
    }

    // Parse args and env
    let args: Vec<String> = args_json
        .as_deref()
        .and_then(|raw| serde_json::from_str(raw).ok())
        .unwrap_or_default();
    let env_map: std::collections::HashMap<String, String> = env_json
        .as_deref()
        .and_then(|raw| serde_json::from_str(raw).ok())
        .unwrap_or_default();

    // Send start request to runner
    let start_request = RuntimeStartRequest {
        instance_id: instance_id.clone(),
        runtime_spec_id: spec_id,
        service_id: service_id.clone(),
        service_type: service.service_type.clone(),
        command,
        args,
        env: env_map,
        working_dir,
        transport,
        endpoint_hint,
        restart_policy: Some(spec.restart_policy.clone()),
    };

    let result = runner_client::start_runtime(&runner.base_url, &start_request).await?;

    // Update instance in DB
    {
        let connection = state.db.lock().expect("database lock poisoned");
        repository::update_runtime_instance_status(
            &connection,
            &instance_id,
            &result.status,
            result.resolved_endpoint.as_deref(),
            result.last_error.as_deref(),
        )?;
    }
    // Auto-sync MCP tools if it's an MCP service
    if matches!(service.service_type, ai_service_repository_core::ServiceType::Mcp) {
        let state_clone = state.clone();
        let sid = service_id.clone();
        let uid = user.0.user_id.clone();
        tokio::spawn(async move {
            // Give the process a moment to actually boot before hitting it
            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
            tracing::info!("Auto-syncing MCP tools for service {} after runner start...", sid);
            if let Err(e) = crate::admin::mcp::do_sync_mcp_service_tools(state_clone, sid.clone(), uid).await {
                tracing::warn!("Auto-sync failed for service {}: {}", sid, e.message);
            } else {
                tracing::info!("Auto-synced MCP tools for service {}", sid);
            }
        });
    }

    Ok(Json(result))
}

pub async fn stop_managed_runtime(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
) -> Result<Json<RuntimeInstanceResponse>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_EDIT)?;
    let active_instance = {
        let connection = state.db.lock().expect("database lock poisoned");
        repository::find_active_instance_for_service(&connection, &service_id)?.ok_or_else(
            || {
                ApiError::not_found(format!(
                    "no active runtime instance for service `{service_id}`"
                ))
            },
        )?
    };

    let runner = {
        let connection = state.db.lock().expect("database lock poisoned");
        repository::find_runner_node_by_id(&connection, &active_instance.runner_node_id)?
            .ok_or_else(|| {
                ApiError::not_found(format!(
                    "runner `{}` not found",
                    active_instance.runner_node_id
                ))
            })?
    };

    let stop_request = RuntimeStopRequest {
        instance_id: active_instance.id.clone(),
    };

    let result = runner_client::stop_runtime(&runner.base_url, &stop_request).await?;

    // Update instance in DB
    {
        let connection = state.db.lock().expect("database lock poisoned");
        repository::update_runtime_instance_status(
            &connection,
            &active_instance.id,
            &result.status,
            None,
            result.last_error.as_deref(),
        )?;
    }

    Ok(Json(result))
}

pub async fn list_service_runtime_instances(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
) -> Result<Json<Vec<RuntimeInstanceDefinition>>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_VIEW)?;
    let connection = state.db.lock().expect("database lock poisoned");
    repository::ensure_service_exists(&connection, &service_id)?;
    Ok(Json(repository::load_runtime_instances_for_service(
        &connection,
        &service_id,
    )?))
}

pub async fn get_runtime_instance_logs(
    user: AuthUser,
    State(state): State<AppState>,
    Path(instance_id): Path<String>,
) -> Result<Json<ai_service_repository_core::RunnerLogResponse>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_VIEW)?;
    let instance = {
        let connection = state.db.lock().expect("database lock poisoned");
        repository::find_runtime_instance_by_id(&connection, &instance_id)?.ok_or_else(|| {
            ApiError::not_found(format!("runtime instance `{instance_id}` not found"))
        })?
    };

    let runner = {
        let connection = state.db.lock().expect("database lock poisoned");
        repository::find_runner_node_by_id(&connection, &instance.runner_node_id)?.ok_or_else(
            || ApiError::not_found(format!("runner `{}` not found", instance.runner_node_id)),
        )?
    };

    let logs = runner_client::get_runtime_logs(&runner.base_url, &instance_id).await?;
    Ok(Json(logs))
}

pub async fn deploy_service_runtime(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
    Json(request): Json<RuntimeDeployRequest>,
) -> Result<Json<RuntimeDeployResponse>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_EDIT)?;

    let service = {
        let connection = state.db.lock().expect("database lock poisoned");
        repository::require_service(&connection, &service_id)?
    };

    // Find a runner to deploy to
    let runner = {
        let connection = state.db.lock().expect("database lock poisoned");
        let runners = repository::load_runner_nodes(&connection)?;
        runners
            .into_iter()
            .find(|r| matches!(r.status, ai_service_repository_core::RunnerNodeStatus::Online))
            .ok_or_else(|| ApiError::bad_request("no online runner available"))?
    };

    // Resolve source info from the service-type-specific config.
    // Fields provided in `request` take priority; config values are the fallback.
    let (resolved_source_type, resolved_source_url, resolved_package_name) = {
        let connection = state.db.lock().expect("database lock poisoned");
        match service.service_type {
            ai_service_repository_core::ServiceType::Mcp => {
                if let Ok(Some(mcp_cfg)) =
                    repository::find_mcp_service_config(&connection, &service_id)
                {
                    (
                        request.source_type.or(mcp_cfg.source_type),
                        request.source_url.or(mcp_cfg.git_url),
                        request.package_name.or(mcp_cfg.package_name),
                    )
                } else {
                    (request.source_type, request.source_url, request.package_name)
                }
            }
            ai_service_repository_core::ServiceType::Skills => {
                if let Ok(Some(skill_cfg)) =
                    repository::find_skill_config(&connection, &service_id)
                {
                    let fallback_src_type =
                        format!("{:?}", skill_cfg.source_type).to_lowercase();
                    (
                        Some(request.source_type.unwrap_or(fallback_src_type)),
                        request.source_url.or(skill_cfg.git_url),
                        request.package_name.or(skill_cfg.package_name),
                    )
                } else {
                    (request.source_type, request.source_url, request.package_name)
                }
            }
            _ => (request.source_type, request.source_url, request.package_name),
        }
    };

    let target_dir = request.target_dir.or_else(|| {
        if matches!(service.service_type, ai_service_repository_core::ServiceType::Mcp) {
            let current_dir = std::env::current_dir()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| ".".to_string());
            Some(format!(
                "{}/mcp/{}/{}",
                current_dir,
                service.scope.tenant_id,
                service.name
            ))
        } else {
            None
        }
    });

    let deploy_request = RuntimeDeployRequest {
        service_id: service_id.clone(),
        service_type: service.service_type.clone(),
        source_type: resolved_source_type,
        source_url: resolved_source_url,
        package_name: resolved_package_name,
        target_dir,
    };

    let result = runner_client::deploy_runtime(&runner.base_url, &deploy_request).await?;

    if matches!(service.service_type, ai_service_repository_core::ServiceType::Mcp) {
        let connection = state.db.lock().expect("database lock poisoned");
        if let Ok(Some(mut mcp_config)) = crate::repository::find_mcp_service_config(&connection, &service_id) {
            mcp_config.working_dir = Some(result.deployed_dir.clone());
            let _ = crate::repository::upsert_mcp_service_config_record(&connection, &mcp_config);
        }
    }

    Ok(Json(result))
}

pub async fn undeploy_service_runtime(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
) -> Result<Json<RuntimeDeleteResponse>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_EDIT)?;

    let service = {
        let connection = state.db.lock().expect("database lock poisoned");
        repository::require_service(&connection, &service_id)?
    };

    // Find a runner to undeploy from. For now, we pick an online runner.
    // In the future, we may want to track which runner it was deployed to.
    let runner = {
        let connection = state.db.lock().expect("database lock poisoned");
        let runners = repository::load_runner_nodes(&connection)?;
        runners
            .into_iter()
            .find(|r| matches!(r.status, ai_service_repository_core::RunnerNodeStatus::Online))
            .ok_or_else(|| ApiError::bad_request("no online runner available"))?
    };

    let deploy_key = format!("deploy-{}", service_id);
    let result = runner_client::delete_runtime(&runner.base_url, &deploy_key).await?;

    if matches!(service.service_type, ai_service_repository_core::ServiceType::Mcp) {
        let connection = state.db.lock().expect("database lock poisoned");
        if let Ok(Some(mut mcp_config)) = crate::repository::find_mcp_service_config(&connection, &service_id) {
            mcp_config.working_dir = None;
            let _ = crate::repository::upsert_mcp_service_config_record(&connection, &mcp_config);
        }
    }

    Ok(Json(result))
}

pub async fn restart_service_runtime(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
) -> Result<Json<RuntimeInstanceResponse>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_EDIT)?;

    let active_instance = {
        let connection = state.db.lock().expect("database lock poisoned");
        repository::find_active_instance_for_service(&connection, &service_id)?.ok_or_else(
            || ApiError::not_found(format!("no active runtime instance for service `{service_id}`")),
        )?
    };

    let runner = {
        let connection = state.db.lock().expect("database lock poisoned");
        repository::find_runner_node_by_id(&connection, &active_instance.runner_node_id)?
            .ok_or_else(|| ApiError::not_found(format!("runner `{}` not found", active_instance.runner_node_id)))?
    };

    let result = runner_client::restart_runtime(&runner.base_url, &active_instance.id).await?;

    // Update instance status in DB
    {
        let connection = state.db.lock().expect("database lock poisoned");
        repository::update_runtime_instance_status(
            &connection,
            &active_instance.id,
            &result.status,
            None,
            None,
        )?;
    }

    Ok(Json(result))
}

pub async fn delete_service_runtime(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
) -> Result<Json<RuntimeDeleteResponse>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_EDIT)?;

    let all_instances = {
        let connection = state.db.lock().expect("database lock poisoned");
        repository::load_runtime_instances_for_service(&connection, &service_id)?
    };

    let mut final_status = ai_service_repository_core::RuntimeInstanceStatus::Stopped;

    for instance in all_instances {
        let runner = {
            let connection = state.db.lock().expect("database lock poisoned");
            repository::find_runner_node_by_id(&connection, &instance.runner_node_id)?
        };

        if let Some(runner) = runner {
            if let Ok(res) = runner_client::delete_runtime(&runner.base_url, &instance.id).await {
                if matches!(instance.status, ai_service_repository_core::RuntimeInstanceStatus::Running | ai_service_repository_core::RuntimeInstanceStatus::Starting) {
                    final_status = res.status;
                }
            }
        }
    }

    // Clear all instances from database for this service and clean up local directories
    {
        let connection = state.db.lock().expect("database lock poisoned");
        repository::delete_runtime_instances_for_service(&connection, &service_id)?;
        
        // Clean up local directory if it exists (for skill services)
        if let Ok(Some(skill_config)) = repository::find_skill_config(&connection, &service_id) {
            if let Some(local_dir) = skill_config.local_dir {
                if !local_dir.trim().is_empty() {
                    let path = std::path::Path::new(&local_dir);
                    if path.exists() {
                        tracing::info!("Cleaning up local directory on runtime deletion: {}", local_dir);
                        let _ = std::fs::remove_dir_all(path);
                    }
                }
            }
        }
        // Clean up working directory if it exists (for mcp services)
        if let Ok(Some(mcp_config)) = repository::find_mcp_service_config(&connection, &service_id) {
            if let Some(working_dir) = mcp_config.working_dir {
                if !working_dir.trim().is_empty() {
                    let path = std::path::Path::new(&working_dir);
                    if path.exists() {
                        tracing::info!("Cleaning up MCP working directory on runtime deletion: {}", working_dir);
                        let _ = std::fs::remove_dir_all(path);
                    }
                }
            }
        }
    }

    Ok(Json(RuntimeDeleteResponse { 
        instance_id: String::new(),
        status: final_status 
    }))
}

pub async fn mcp_call_managed_runtime(
    user: AuthUser,
    State(state): State<AppState>,
    Path(instance_id): Path<String>,
    Json(payload): Json<ai_service_repository_core::RunnerMcpCallRequest>,
) -> Result<Json<ai_service_repository_core::RunnerMcpCallResponse>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_VIEW)?;

    let active_instance = {
        let connection = state.db.lock().expect("database lock poisoned");
        repository::find_runtime_instance_by_id(&connection, &instance_id)?
            .ok_or_else(|| ApiError::not_found(format!("runtime instance `{instance_id}` not found")))?
    };

    let runner = {
        let connection = state.db.lock().expect("database lock poisoned");
        repository::find_runner_node_by_id(&connection, &active_instance.runner_node_id)?
            .ok_or_else(|| ApiError::not_found(format!("runner `{}` not found", active_instance.runner_node_id)))?
    };

    let result = runner_client::call_mcp_through_runner(
        &runner.base_url,
        &instance_id,
        &payload.tool_name,
        payload.arguments,
        payload.timeout_ms,
    )
    .await?;

    Ok(Json(result))
}
