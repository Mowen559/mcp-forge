use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};

use ai_service_repository_core::{
    CreateServiceRequest, HttpServiceConfig, HttpToolConfig, ResourceRegisterPayload, ServiceDefinition,
};

use crate::{
    auth::{require_permission, AuthUser},
    openapi_import::{build_openapi_import_plan, load_openapi_source, HttpImportPayload, ImportedToolPayload},
    repository,
    resource_registry,
    types::{normalize_option, ApiError, AppState},
    validation::{
        ensure_http_service, validate_http_service_config_request, validate_service_request,
    },
};

pub async fn list_services(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<ServiceDefinition>>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_LIST)?;
    let connection = state.db.lock().expect("database lock poisoned");
    Ok(Json(repository::load_services(&connection)?))
}



pub async fn get_service(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
) -> Result<Json<ServiceDefinition>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_VIEW)?;
    let connection = state.db.lock().expect("database lock poisoned");
    let service = repository::find_service_by_id(&connection, &service_id)?
        .ok_or_else(|| ApiError::not_found(format!("service `{service_id}` was not found")))?;
    Ok(Json(service))
}

pub async fn create_service(
    user: AuthUser,
    State(state): State<AppState>,
    Json(request): Json<CreateServiceRequest>,
) -> Result<(StatusCode, Json<ServiceDefinition>), ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_ADD)?;
    validate_service_request(&request)?;

    let service = ServiceDefinition {
        id: format!("svc-{}", uuid::Uuid::new_v4().simple()),
        scope: ai_service_repository_core::EnvironmentScope {
            tenant_id: request.tenant_id.trim().to_string(),
            project_id: normalize_option(request.project_id),
            environment: normalize_option(request.environment),
        },
        service_type: request.service_type,
        name: request.name.trim().to_string(),
        display_name: request.display_name.trim().to_string(),
        description: request.description.trim().to_string(),
        status: ai_service_repository_core::ServiceStatus::Active,
        category: normalize_option(request.category),
        tags: request.tags,
        version: normalize_option(request.version),
        owner_subject_type: normalize_option(request.owner_subject_type).or_else(|| Some("user".to_string())),
        owner_subject_id: normalize_option(request.owner_subject_id).or_else(|| Some(user.0.user_id.clone())),
        deleted_at: None,
    };

    {
        let connection = state.db.lock().expect("database lock poisoned");
        if repository::find_service_by_scope_name(
            &connection,
            &service.scope.tenant_id,
            service.scope.project_id.as_deref(),
            service.scope.environment.as_deref(),
            &service.name,
        )?
        .is_some()
        {
            return Err(ApiError::conflict(format!(
                "service `{}` already exists in the same scope",
                service.name
            )));
        }

        repository::insert_service_record(&connection, &service)?;
    }

    // Register resource with permission-center-service
    state
        .resource_registry
        .register(&ResourceRegisterPayload::for_service(
            &service.id,
            &service.name,
            &user.0.user_id,
        ))
        .await;

    Ok((StatusCode::CREATED, Json(service)))
}

pub async fn get_http_service_config(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
) -> Result<Json<HttpServiceConfig>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_VIEW)?;
    let connection = state.db.lock().expect("database lock poisoned");
    let service = repository::require_service(&connection, &service_id)?;
    ensure_http_service(&service)?;
    let config =
        repository::find_http_service_config(&connection, &service_id)?.ok_or_else(|| {
            ApiError::not_found(format!(
                "http config for service `{service_id}` was not found"
            ))
        })?;
    Ok(Json(config))
}

pub async fn upsert_http_service_config(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
    Json(request): Json<ai_service_repository_core::UpsertHttpServiceConfigRequest>,
) -> Result<Json<HttpServiceConfig>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_EDIT)?;
    validate_http_service_config_request(&request)?;
    let connection = state.db.lock().expect("database lock poisoned");
    let service = repository::require_service(&connection, &service_id)?;
    ensure_http_service(&service)?;

    let config = HttpServiceConfig {
        service_id,
        base_url: request.base_url.trim().to_string(),
        registration_mode: request.registration_mode,
        openapi_source_type: request.openapi_source_type,
        openapi_source_value: normalize_option(request.openapi_source_value),
        default_headers_json: normalize_option(request.default_headers_json),
        default_timeout_ms: request.default_timeout_ms,
        auth_config_id: normalize_option(request.auth_config_id),
    };

    repository::upsert_http_service_config_record(&connection, &config)?;
    Ok(Json(config))
}

pub async fn import_http_service_openapi(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
) -> Result<Json<HttpImportPayload>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_SYNC)?;
    let (service, service_config) = {
        let connection = state.db.lock().expect("database lock poisoned");
        let service = repository::require_service(&connection, &service_id)?;
        ensure_http_service(&service)?;
        let service_config = repository::find_http_service_config(&connection, &service_id)?
            .ok_or_else(|| {
                ApiError::not_found(format!(
                    "http config for service `{service_id}` was not found"
                ))
            })?;
        (service, service_config)
    };

    let source = load_openapi_source(&service_config).await?;
    let import_plan = build_openapi_import_plan(&service, &service_config, &source)?;

    let mut created = 0usize;
    let mut updated = 0usize;
    let mut imported_tools = Vec::with_capacity(import_plan.tools.len());
    let mut created_tools: Vec<(String, String)> = Vec::new();

    {
        let connection = state.db.lock().expect("database lock poisoned");
        for draft in import_plan.tools {
            let response_method = draft.http_config.method.clone();
            let response_path = draft.http_config.path.clone();
            let response_tool_name = draft.tool.tool_name.clone();
            let existing = repository::find_tool_by_service_name(
                &connection,
                &service.id,
                &draft.tool.tool_name,
            )?;
            let tool_id = match existing {
                Some(existing_tool) => {
                    repository::update_tool_record(&connection, &existing_tool.id, &draft.tool)?;
                    repository::upsert_http_tool_config_record(
                        &connection,
                        &HttpToolConfig {
                            tool_id: existing_tool.id.clone(),
                            ..draft.http_config
                        },
                    )?;
                    updated += 1;
                    existing_tool.id
                }
                None => {
                    repository::insert_tool_record(&connection, &draft.tool)?;
                    repository::upsert_http_tool_config_record(&connection, &draft.http_config)?;
                    created += 1;
                    created_tools.push((draft.tool.id.clone(), draft.tool.tool_name.clone()));
                    draft.tool.id.clone()
                }
            };

            imported_tools.push(ImportedToolPayload {
                tool_id,
                tool_name: response_tool_name,
                method: response_method,
                path: response_path,
            });
        }
    }

    // Register newly created tool resources
    for (tool_id, tool_name) in &created_tools {
        state
            .resource_registry
            .register(&ResourceRegisterPayload::for_tool(
                tool_id,
                tool_name,
                &service.id,
                &user.0.user_id,
            ))
            .await;
    }

    Ok(Json(HttpImportPayload {
        service_id: service.id,
        service_name: service.name,
        source_type: service_config.openapi_source_type,
        source_value: service_config.openapi_source_value,
        created_count: created,
        updated_count: updated,
        imported_tools,
    }))
}

pub async fn delete_service(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_REMOVE)?;

    // Get service and its tools before deletion
    let (service, tool_ids) = {
        let connection = state.db.lock().expect("database lock poisoned");
        let service = repository::find_service_by_id(&connection, &service_id)?
            .ok_or_else(|| ApiError::not_found(format!("service `{service_id}` was not found")))?;
        let tools = repository::load_tools_for_service(&connection, &service_id)?;
        let tool_ids: Vec<String> = tools.iter().map(|t| t.id.clone()).collect();
        (service, tool_ids)
    };

    // Delete from database (soft delete)
    {
        let connection = state.db.lock().expect("database lock poisoned");
        repository::soft_delete_service_by_id(&connection, &service_id)?;
    }

    // Unregister from resource registry
    let tool_id_refs: Vec<&str> = tool_ids.iter().map(|s| s.as_str()).collect();
    resource_registry::unregister_service_and_tools(
        state.resource_registry.as_ref(),
        &service.id,
        &tool_id_refs,
    )
    .await;

    Ok(Json(serde_json::json!({
        "service_id": service_id,
        "deleted": true,
        "tools_removed": tool_ids.len()
    })))
}

pub async fn force_delete_service(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_REMOVE)?;

    // Get service and its tools before deletion
    let (_service, tool_ids) = {
        let connection = state.db.lock().expect("database lock poisoned");
        let service = repository::find_service_by_id(&connection, &service_id)?
            .ok_or_else(|| ApiError::not_found(format!("service `{service_id}` was not found")))?;
        let tools = repository::load_tools_for_service(&connection, &service_id)?;
        let tool_ids: Vec<String> = tools.iter().map(|t| t.id.clone()).collect();
        (service, tool_ids)
    };

    // Hard delete from database and cleanup local files
    {
        let connection = state.db.lock().expect("database lock poisoned");
        
        // Clean up local directory if it exists (for skill services)
        if let Ok(Some(skill_config)) = repository::find_skill_config(&connection, &service_id) {
            if let Some(local_dir) = skill_config.local_dir {
                if !local_dir.trim().is_empty() {
                    let path = std::path::Path::new(&local_dir);
                    if path.exists() {
                        tracing::info!("Cleaning up local directory: {}", local_dir);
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
                        tracing::info!("Cleaning up MCP working directory: {}", working_dir);
                        let _ = std::fs::remove_dir_all(path);
                    }
                }
            }
        }

        repository::hard_delete_service_by_id(&connection, &service_id)?;
    }

    Ok(Json(serde_json::json!({
        "service_id": service_id,
        "hard_deleted": true,
        "tools_removed": tool_ids.len()
    })))
}

pub async fn restore_service(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_REMOVE)?; // reuse remove or create new permission

    let (service, tools) = {
        let connection = state.db.lock().expect("database lock poisoned");
        repository::restore_service_by_id(&connection, &service_id)?;
        let service = repository::find_service_by_id(&connection, &service_id)?
            .ok_or_else(|| ApiError::not_found(format!("service `{service_id}` was not found")))?;
        let tools = repository::load_tools_for_service(&connection, &service_id)?;
        (service, tools)
    };

    let owner = service.owner_subject_id.clone().unwrap_or_else(|| "system".to_string());
    
    // Register back with resource registry
    let tool_refs: Vec<(&str, &str)> = tools.iter().map(|t| (t.id.as_str(), t.tool_name.as_str())).collect();
    resource_registry::register_service_and_tools(
        state.resource_registry.as_ref(),
        &service.id,
        &service.name,
        &owner,
        &tool_refs,
    )
    .await;

    Ok(Json(serde_json::json!({
        "service_id": service_id,
        "restored": true
    })))
}

pub async fn list_deleted_services(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<Vec<ai_service_repository_core::ServiceDefinition>>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_LIST)?;
    let connection = state.db.lock().expect("database lock poisoned");
    let services = repository::load_deleted_services(&connection)?;
    Ok(Json(services))
}


pub async fn update_service_tags(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
    Json(request): Json<ai_service_repository_core::UpdateServiceTagsRequest>,
) -> Result<Json<ServiceDefinition>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_EDIT)?;
    let connection = state.db.lock().expect("database lock poisoned");
    
    let mut service = repository::find_service_by_id(&connection, &service_id)?
        .ok_or_else(|| ApiError::not_found(format!("service `{}` was not found", service_id)))?;
        
    repository::update_service_tags(&connection, &service_id, &request.tags)?;
    
    service.tags = request.tags;
    Ok(Json(service))
}

