use axum::{
    extract::{Path, State},
    Json,
};

use ai_service_repository_core::{
    SkillServiceConfig, UpsertSkillServiceConfigRequest, SkillDeployRequest, SkillDeployResult,
    SkillSchemaPayload, SkillSource,
};

use crate::{
    auth::{require_permission, AuthUser},
    repository,
    types::{ApiError, AppState},
};

pub async fn get_skill_config(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
) -> Result<Json<SkillServiceConfig>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_VIEW)?;
    let connection = state.db.lock().expect("database lock poisoned");
    let service = repository::require_service(&connection, &service_id)?;
    ensure_skills_service(&service)?;
    let config = repository::find_skill_config(&connection, &service_id)?
        .ok_or_else(|| {
            ApiError::not_found(format!(
                "skill config for service `{service_id}` was not found"
            ))
        })?;
    Ok(Json(config))
}

pub async fn upsert_skill_config(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
    Json(request): Json<UpsertSkillServiceConfigRequest>,
) -> Result<Json<SkillServiceConfig>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_EDIT)?;
    let connection = state.db.lock().expect("database lock poisoned");
    let service = repository::require_service(&connection, &service_id)?;
    ensure_skills_service(&service)?;

    validate_skill_request(&request)?;

    let config = SkillServiceConfig {
        service_id,
        source_type: request.source_type,
        git_url: request.git_url,
        git_ref: request.git_ref,
        package_name: request.package_name,
        package_manager: request.package_manager,
        entry_point: request.entry_point,
        params_schema_json: request.params_schema_json,
        local_dir: request.local_dir,
    };

    repository::upsert_skill_config(&connection, &config)?;
    Ok(Json(config))
}

pub async fn deploy_skill(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
    Json(request): Json<SkillDeployRequest>,
) -> Result<Json<SkillDeployResult>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_EDIT)?;
    
    let (service, config) = {
        let connection = state.db.lock().expect("database lock poisoned");
        let service = repository::require_service(&connection, &service_id)?;
        ensure_skills_service(&service)?;
        let config = repository::find_skill_config(&connection, &service_id)?
            .ok_or_else(|| {
                ApiError::not_found(format!(
                    "skill config for service `{service_id}` was not found"
                ))
            })?;
        (service, config)
    };

    let target_dir = match request.target_dir {
        Some(dir) if dir != "(Managed by system)" && !dir.is_empty() => dir,
        _ => {
            let current_dir = std::env::current_dir()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|_| ".".to_string());
            format!("{current_dir}/skill/{}/{}", service.scope.tenant_id, service.name)
        }
    };
    let deployed_dir = match config.source_type {
        SkillSource::GitRepo => {
            let git_url = config.git_url.as_deref().unwrap_or("");
            let git_ref = config.git_ref.as_deref().unwrap_or("main");
            deploy_skill_from_git(git_url, git_ref, &target_dir).await?
        }
        SkillSource::NpmPackage => {
            let package_name = config.package_name.as_deref().unwrap_or("");
            deploy_skill_from_npm(package_name, &target_dir).await?
        }
        SkillSource::PipPackage => {
            let package_name = config.package_name.as_deref().unwrap_or("");
            deploy_skill_from_pip(package_name, &target_dir).await?
        }
        SkillSource::LocalDir => {
            let local_dir = config.local_dir.as_deref().unwrap_or("");
            if !std::path::Path::new(local_dir).exists() {
                return Err(ApiError::bad_request(format!(
                    "local directory `{local_dir}` does not exist"
                )));
            }
            local_dir.to_string()
        }
    };

    // Try to parse skill schema from deployed directory
    let mut parsed_schema_val = None;
    if let Ok(parsed_schemas) = find_and_parse_skills(&deployed_dir).await {
        if !parsed_schemas.is_empty() {
            parsed_schema_val = serde_json::to_value(&parsed_schemas[0]).ok();
        }
        
        let mut connection = state.db.lock().expect("database lock poisoned");
        let tx = connection.transaction().map_err(ApiError::internal)?;
        
        repository::delete_tools_by_service_id(&tx, &service_id)?;
        
        for parsed_schema in parsed_schemas {
            let mut input_schema_id = None;
            if let Some(input_schema) = &parsed_schema.input_schema {
                let id = format!("sch-in-{}", uuid::Uuid::new_v4().simple());
                let content = serde_json::to_string(input_schema).unwrap_or_default();
                use sha2::{Digest, Sha256};
                let mut hasher = Sha256::new();
                hasher.update(content.as_bytes());
                let content_hash = hex::encode(hasher.finalize());
                
                let schema_record = ai_service_repository_core::SchemaRecord {
                    id: id.clone(),
                    schema_kind: "input".to_string(),
                    format: "json_schema".to_string(),
                    content,
                    content_hash,
                    source_type: Some("skill_json".to_string()),
                    source_ref: Some(service_id.clone()),
                    created_at: chrono_now(),
                };
                repository::insert_schema(&tx, &schema_record)?;
                input_schema_id = Some(id);
            }

            let mut output_schema_id = None;
            if let Some(output_schema) = &parsed_schema.output_schema {
                let id = format!("sch-out-{}", uuid::Uuid::new_v4().simple());
                let content = serde_json::to_string(output_schema).unwrap_or_default();
                use sha2::{Digest, Sha256};
                let mut hasher = Sha256::new();
                hasher.update(content.as_bytes());
                let content_hash = hex::encode(hasher.finalize());
                
                let schema_record = ai_service_repository_core::SchemaRecord {
                    id: id.clone(),
                    schema_kind: "output".to_string(),
                    format: "json_schema".to_string(),
                    content,
                    content_hash,
                    source_type: Some("skill_json".to_string()),
                    source_ref: Some(service_id.clone()),
                    created_at: chrono_now(),
                };
                repository::insert_schema(&tx, &schema_record)?;
                output_schema_id = Some(id);
            }

            let tool = ai_service_repository_core::ToolDefinition {
                id: format!("tool-{}", uuid::Uuid::new_v4().simple()),
                service_id: service_id.clone(),
                tool_name: parsed_schema.tool_name,
                display_name: parsed_schema.description.clone(), // Fallback
                description: parsed_schema.description,
                status: ai_service_repository_core::ToolStatus::Active,
                adapter_kind: Some("skill".to_string()),
                timeout_ms: None,
                input_schema_id,
                output_schema_id,
                tags: vec![],
            };
            repository::insert_tool_record(&tx, &tool)?;
        }
        
        // Update the local_dir in the database to reflect the actual deployed path
        let update_query = "UPDATE airepo_service_skill_configs SET local_dir = ?1 WHERE service_id = ?2";
        tx.execute(update_query, rusqlite::params![deployed_dir, service_id]).map_err(ApiError::internal)?;

        tx.commit().map_err(ApiError::internal)?;
    }

    Ok(Json(SkillDeployResult {
        service_id,
        deployed_dir,
        source_type: config.source_type,
        parsed_schema: parsed_schema_val,
    }))
}

pub async fn get_skill_schema(
    user: AuthUser,
    State(state): State<AppState>,
    Path(service_id): Path<String>,
) -> Result<Json<SkillSchemaPayload>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_VIEW)?;
    let config = {
        let connection = state.db.lock().expect("database lock poisoned");
        let service = repository::require_service(&connection, &service_id)?;
        ensure_skills_service(&service)?;
        repository::find_skill_config(&connection, &service_id)?
            .ok_or_else(|| {
                ApiError::not_found(format!(
                    "skill config for service `{service_id}` was not found"
                ))
            })?
    };

    let deployed_dir = config.local_dir.as_deref().unwrap_or("");
    let schemas = find_and_parse_skills(deployed_dir)
        .await
        .map_err(|e| ApiError::bad_request(e))?;

    let schema = schemas.into_iter().next().unwrap_or(SkillSchemaPayload {
        tool_name: "unknown".to_string(),
        description: "".to_string(),
        input_schema: None,
        output_schema: None,
        entry_point: None,
    });

    Ok(Json(schema))
}

fn ensure_skills_service(
    service: &ai_service_repository_core::ServiceDefinition,
) -> Result<(), ApiError> {
    if service.service_type != ai_service_repository_core::ServiceType::Skills {
        return Err(ApiError::bad_request(format!(
            "service `{}` is not a Skills service",
            service.id
        )));
    }
    Ok(())
}

fn validate_skill_request(request: &UpsertSkillServiceConfigRequest) -> Result<(), ApiError> {
    match request.source_type {
        SkillSource::GitRepo => {
            if request.git_url.as_deref().unwrap_or("").is_empty() {
                return Err(ApiError::bad_request(
                    "git_repo source requires git_url".to_string(),
                ));
            }
        }
        SkillSource::NpmPackage | SkillSource::PipPackage => {
            if request.package_name.as_deref().unwrap_or("").is_empty() {
                return Err(ApiError::bad_request(
                    "package source requires package_name".to_string(),
                ));
            }
        }
        SkillSource::LocalDir => {
            if request.local_dir.as_deref().unwrap_or("").is_empty() {
                return Err(ApiError::bad_request(
                    "local_dir source requires local_dir".to_string(),
                ));
            }
        }
    }
    Ok(())
}

async fn deploy_skill_from_git(
    git_url: &str,
    git_ref: &str,
    target_dir: &str,
) -> Result<String, ApiError> {
    let target_path = std::path::Path::new(target_dir);
    if !target_path.join(".git").exists() {
        let is_empty = match std::fs::read_dir(target_path) {
            Ok(mut iter) => iter.next().is_none(),
            Err(_) => true,
        };

        if is_empty {
            if !target_path.exists() {
                std::fs::create_dir_all(target_path)
                    .map_err(|e| ApiError::bad_request(format!("failed to create dir: {e}")))?;
            }
            let output = tokio::process::Command::new("git")
                .args(["clone", "--depth", "1", "--branch", git_ref, git_url, target_dir])
                .output()
                .await
                .map_err(|e| ApiError::bad_request(format!("failed to run git clone: {e}")))?;

            if !output.status.success() {
                let stderr = String::from_utf8_lossy(&output.stderr);
                return Err(ApiError::bad_request(format!(
                    "git clone failed: {stderr}"
                )));
            }
        }
    }
    Ok(target_dir.to_string())
}

async fn deploy_skill_from_npm(
    package_name: &str,
    target_dir: &str,
) -> Result<String, ApiError> {
    std::fs::create_dir_all(target_dir)
        .map_err(|e| ApiError::bad_request(format!("failed to create target dir: {e}")))?;

    let output = tokio::process::Command::new("npm")
        .args(["install", package_name, "--prefix", target_dir])
        .output()
        .await
        .map_err(|e| ApiError::bad_request(format!("failed to run npm install: {e}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(ApiError::bad_request(format!(
            "npm install failed: {stderr}"
        )));
    }
    Ok(format!("{target_dir}/node_modules/{package_name}"))
}

async fn deploy_skill_from_pip(
    package_name: &str,
    target_dir: &str,
) -> Result<String, ApiError> {
    std::fs::create_dir_all(target_dir)
        .map_err(|e| ApiError::bad_request(format!("failed to create target dir: {e}")))?;

    let output = tokio::process::Command::new("pip")
        .args(["install", package_name, "--target", target_dir])
        .output()
        .await
        .map_err(|e| ApiError::bad_request(format!("failed to run pip install: {e}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(ApiError::bad_request(format!(
            "pip install failed: {stderr}"
        )));
    }
    Ok(target_dir.to_string())
}

async fn find_and_parse_skills(deployed_dir: &str) -> Result<Vec<SkillSchemaPayload>, String> {
    let mut skills = Vec::new();
    
    // Check root directory
    if let Some(schema) = parse_single_dir(deployed_dir) {
        skills.push(schema);
    }
    
    // Check 1 level deep subdirectories
    if let Ok(entries) = std::fs::read_dir(deployed_dir) {
        for entry in entries.flatten() {
            if let Ok(file_type) = entry.file_type() {
                if file_type.is_dir() {
                    let dir_name = entry.file_name().to_string_lossy().to_string();
                    if dir_name == "node_modules" || dir_name == ".git" {
                        continue;
                    }
                    if let Some(schema) = parse_single_dir(&entry.path().to_string_lossy()) {
                        skills.push(schema);
                    }
                }
            }
        }
    }
    
    if skills.is_empty() {
        Err("no skill schema found in repository".to_string())
    } else {
        Ok(skills)
    }
}

fn parse_single_dir(dir: &str) -> Option<SkillSchemaPayload> {
    let skill_md_path = format!("{dir}/SKILL.md");
    let skill_json_path = format!("{dir}/skill.json");
    let package_json_path = format!("{dir}/package.json");

    if let Ok(content) = std::fs::read_to_string(&skill_md_path) {
        if let Some(schema) = parse_skill_md(&content) {
            return Some(schema);
        }
    }

    if let Ok(content) = std::fs::read_to_string(&skill_json_path) {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&content) {
            return Some(SkillSchemaPayload {
                tool_name: value
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown")
                    .to_string(),
                description: value
                    .get("description")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                input_schema: value.get("input_schema").cloned(),
                output_schema: value.get("output_schema").cloned(),
                entry_point: value
                    .get("entry_point")
                    .and_then(|v| v.as_str())
                    .map(String::from),
            });
        }
    }

    if let Ok(content) = std::fs::read_to_string(&package_json_path) {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&content) {
            return Some(SkillSchemaPayload {
                tool_name: value
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown")
                    .to_string(),
                description: value
                    .get("description")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                input_schema: value.get("input_schema").cloned(),
                output_schema: value.get("output_schema").cloned(),
                entry_point: value
                    .get("main")
                    .and_then(|v| v.as_str())
                    .map(String::from),
            });
        }
    }

    None
}

fn parse_skill_md(content: &str) -> Option<SkillSchemaPayload> {
    if !content.starts_with("---\n") && !content.starts_with("---\r\n") {
        return None;
    }
    let start_idx = if content.starts_with("---\r\n") { 5 } else { 4 };
    let end = content[start_idx..].find("\n---")?;
    let frontmatter = &content[start_idx..start_idx + end];
    
    let mut name = None;
    let mut desc = None;
    for line in frontmatter.lines() {
        if let Some(n) = line.strip_prefix("name:") {
            name = Some(n.trim().trim_matches('"').trim_matches('\'').to_string());
        }
        if let Some(d) = line.strip_prefix("description:") {
            desc = Some(d.trim().trim_matches('"').trim_matches('\'').to_string());
        }
    }
    
    let tool_name = name?;
    Some(SkillSchemaPayload {
        tool_name,
        description: desc.unwrap_or_default(),
        input_schema: None,
        output_schema: None,
        entry_point: None,
    })
}

fn chrono_now() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs().to_string())
        .unwrap_or_default()
}
