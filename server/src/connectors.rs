use std::path::PathBuf;

use axum::{extract::State, Json};
use serde::{Deserialize, Serialize};

use ai_service_repository_core::{ServiceDefinition, ToolDefinition};

use crate::{
    auth::{require_permission, AuthUser},
    repository,
    types::{ApiError, AppState},
};

// ---------------------------------------------------------------------------
// Response types
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize)]
pub struct RegisteredService {
    pub name: String,
    pub command: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DetectedAgent {
    pub agent_type: String,
    pub label: String,
    pub detected: bool,
    pub config_path: Option<String>,
    pub mcp_path: Option<String>,
    pub skills_path: Option<String>,
    #[serde(default)]
    pub registered_services: Vec<RegisteredService>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DetectResponse {
    pub agents: Vec<DetectedAgent>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RegisterResult {
    pub agent_type: String,
    pub success: bool,
    pub message: String,
    pub config_path: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UninstallSkillPayload {
    pub skill_name: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct UninstallSkillResult {
    pub success: bool,
    pub message: String,
}

// ---------------------------------------------------------------------------
// Config generation endpoints
// ---------------------------------------------------------------------------

pub async fn get_codex_config(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::TOOL_VIEW)?;
    let tools = load_all_tools(&state)?;
    let config = generate_codex_config(&tools);
    Ok(Json(config))
}

pub async fn get_claude_config(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::TOOL_VIEW)?;
    let tools = load_all_tools(&state)?;
    let config = generate_claude_config(&state, &tools)?;
    Ok(Json(config))
}

pub async fn get_cursor_config(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::TOOL_VIEW)?;
    let tools = load_all_tools(&state)?;
    let config = generate_cursor_config(&state, &tools)?;
    Ok(Json(config))
}

pub async fn get_gemini_config(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::TOOL_VIEW)?;
    let tools = load_all_tools(&state)?;
    let config = generate_gemini_config(&state, &tools)?;
    Ok(Json(config))
}

pub async fn get_openai_tools_schema(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::TOOL_VIEW)?;
    let tools = load_all_tools(&state)?;
    let schema = generate_openai_tools_schema(&tools);
    Ok(Json(schema))
}

// ---------------------------------------------------------------------------
// Agent detection
// ---------------------------------------------------------------------------

pub async fn detect_agents(
    user: AuthUser,
) -> Result<Json<DetectResponse>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::SERVICE_VIEW)?;
    let agents = vec![
        detect_codex(),
        detect_claude(),
        detect_cursor(),
        detect_gemini(),
    ];
    Ok(Json(DetectResponse { agents }))
}

// ---------------------------------------------------------------------------
// Auto-registration
// ---------------------------------------------------------------------------

pub async fn register_codex(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<RegisterResult>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::CONNECTOR_EXPORT)?;
    let tools = load_all_tools(&state)?;
    let config = generate_codex_config(&tools);

    let config_path = get_codex_config_path();
    let skills_count = deploy_skills_for_connector(&state, "connector:codex", &detect_codex().skills_path).await?;
    
    match write_config_file(&config_path, &config) {
        Ok(()) => Ok(Json(RegisterResult {
            agent_type: "codex".to_string(),
            success: true,
            message: format!("Codex configuration written successfully. {} skills deployed.", skills_count),
            config_path: Some(config_path.to_string_lossy().to_string()),
        })),
        Err(e) => Ok(Json(RegisterResult {
            agent_type: "codex".to_string(),
            success: false,
            message: format!("Failed to write config: {}", e),
            config_path: Some(config_path.to_string_lossy().to_string()),
        })),
    }
}

pub async fn register_claude(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<RegisterResult>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::CONNECTOR_EXPORT)?;
    let tools = load_all_tools(&state)?;
    let mcp_config = generate_claude_config(&state, &tools)?;

    let config_path = get_claude_config_path();
    let skills_count = deploy_skills_for_connector(&state, "connector:claude", &detect_claude().skills_path).await?;
    
    match merge_claude_config(&config_path, &mcp_config) {
        Ok(()) => Ok(Json(RegisterResult {
            agent_type: "claude".to_string(),
            success: true,
            message: format!("Claude Desktop configuration updated successfully. {} skills deployed.", skills_count),
            config_path: Some(config_path.to_string_lossy().to_string()),
        })),
        Err(e) => Ok(Json(RegisterResult {
            agent_type: "claude".to_string(),
            success: false,
            message: format!("Failed to write config: {}", e),
            config_path: Some(config_path.to_string_lossy().to_string()),
        })),
    }
}

pub async fn register_cursor(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<RegisterResult>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::CONNECTOR_EXPORT)?;
    let tools = load_all_tools(&state)?;
    let config = generate_cursor_config(&state, &tools)?;

    let config_path = get_cursor_config_path();
    let skills_count = deploy_skills_for_connector(&state, "connector:cursor", &detect_cursor().skills_path).await?;
    
    match write_config_file(&config_path, &config) {
        Ok(()) => Ok(Json(RegisterResult {
            agent_type: "cursor".to_string(),
            success: true,
            message: format!("Cursor configuration written successfully. {} skills deployed.", skills_count),
            config_path: Some(config_path.to_string_lossy().to_string()),
        })),
        Err(e) => Ok(Json(RegisterResult {
            agent_type: "cursor".to_string(),
            success: false,
            message: format!("Failed to write config: {}", e),
            config_path: Some(config_path.to_string_lossy().to_string()),
        })),
    }
}

pub async fn register_gemini(
    user: AuthUser,
    State(state): State<AppState>,
) -> Result<Json<RegisterResult>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::CONNECTOR_EXPORT)?;
    let tools = load_all_tools(&state)?;
    let mcp_config = generate_gemini_config(&state, &tools)?;

    let config_path = get_gemini_config_path();
    let skills_count = deploy_skills_for_connector(&state, "connector:gemini", &detect_gemini().skills_path).await?;
    
    match merge_claude_config(&config_path, &mcp_config) {
        Ok(()) => Ok(Json(RegisterResult {
            agent_type: "gemini".to_string(),
            success: true,
            message: format!("Gemini configuration updated successfully. {} skills deployed.", skills_count),
            config_path: Some(config_path.to_string_lossy().to_string()),
        })),
        Err(e) => Ok(Json(RegisterResult {
            agent_type: "gemini".to_string(),
            success: false,
            message: format!("Failed to write config: {}", e),
            config_path: Some(config_path.to_string_lossy().to_string()),
        })),
    }
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

#[derive(serde::Deserialize)]
pub struct UninstallSkillRequest {
    pub skill_name: String,
}

pub async fn uninstall_skill(
    user: AuthUser,
    axum::extract::Path(agent_type): axum::extract::Path<String>,
    Json(req): Json<UninstallSkillRequest>,
) -> Result<Json<RegisterResult>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::CONNECTOR_EXPORT)?;

    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_else(|_| ".".to_string());
    
    let agent_dir = if agent_type == "codex" { ".codex" } else { ".gemini" };
    let skills_dir = if agent_type == "codex" {
        std::path::PathBuf::from(&home).join(agent_dir).join("skills")
    } else {
        std::path::PathBuf::from(&home).join(agent_dir).join("config").join("skills")
    };

    let target_dir = skills_dir.join(&req.skill_name);

    let mut removed = false;
    if target_dir.exists() && target_dir.is_dir() {
        if let Err(e) = std::fs::remove_dir_all(&target_dir) {
            return Err(ApiError::internal(anyhow::anyhow!("failed to remove skill directory: {}", e)));
        }
        removed = true;
    }
    
    // Also remove from skills.json if it exists
    let skills_json = skills_dir.parent().unwrap().join("skills.json");
    if skills_json.exists() {
        if let Ok(content) = std::fs::read_to_string(&skills_json) {
            if let Ok(mut json) = serde_json::from_str::<serde_json::Value>(&content) {
                if let Some(obj) = json.as_object_mut() {
                    if let Some(entries) = obj.get_mut("entries").and_then(|e| e.as_array_mut()) {
                        let original_len = entries.len();
                        entries.retain(|entry| {
                            if let Some(p) = entry.get("path").and_then(|p| p.as_str()) {
                                let path_buf = std::path::PathBuf::from(p);
                                if let Some(name) = path_buf.file_name().and_then(|n| n.to_str()) {
                                    return name != req.skill_name;
                                }
                            }
                            true
                        });
                        if entries.len() < original_len {
                            removed = true;
                        }
                    }
                }
                if let Ok(new_content) = serde_json::to_string_pretty(&json) {
                    let _ = std::fs::write(&skills_json, new_content);
                }
            }
        }
    }

    if !removed {
        return Err(ApiError::not_found("skill not found in local configuration"));
    }

    Ok(Json(RegisterResult {
        agent_type: agent_type.clone(),
        success: true,
        message: format!("Skill {} uninstalled successfully.", req.skill_name),
        config_path: None,
    }))
}

async fn deploy_skills_for_connector(
    state: &AppState,
    agent_tag: &str,
    skills_path_opt: &Option<String>,
) -> Result<usize, ApiError> {
    let Some(skills_path) = skills_path_opt else {
        return Ok(0);
    };

    let runner_base_url;
    let mut deploy_requests = Vec::new();

    {
        let connection = state.db.lock().expect("database lock poisoned");
        
        let runners = repository::load_runner_nodes(&connection)?;
        let runner = runners
            .into_iter()
            .find(|r| matches!(r.status, ai_service_repository_core::RunnerNodeStatus::Online))
            .ok_or_else(|| ApiError::bad_request("no online runner available for skill deployment"))?;
        runner_base_url = runner.base_url;

        let services = repository::load_services(&connection)?;
        for service in services {
            if matches!(service.service_type, ai_service_repository_core::ServiceType::Skills) && service.tags.iter().any(|t| t == agent_tag) {
                if let Ok(Some(skill_cfg)) = repository::find_skill_config(&connection, &service.id) {
                    let package_name = skill_cfg.package_name.clone().unwrap_or(service.id.clone());
                    let target_dir = format!("{}/{}", skills_path, package_name);
                    
                    deploy_requests.push(ai_service_repository_core::RuntimeDeployRequest {
                        service_id: service.id.clone(),
                        service_type: service.service_type.clone(),
                        source_type: Some(match skill_cfg.source_type {
                            ai_service_repository_core::SkillSource::GitRepo => "git_repo".to_string(),
                            ai_service_repository_core::SkillSource::NpmPackage => "npm_package".to_string(),
                            ai_service_repository_core::SkillSource::PipPackage => "pip_package".to_string(),
                            ai_service_repository_core::SkillSource::LocalDir => "local_dir".to_string(),
                        }),
                        source_url: if matches!(skill_cfg.source_type, ai_service_repository_core::SkillSource::LocalDir) {
                            skill_cfg.local_dir.clone()
                        } else {
                            skill_cfg.git_url.clone()
                        },
                        package_name: skill_cfg.package_name.clone(),
                        target_dir: Some(target_dir),
                    });
                }
            }
        }
    }

    let mut deployed_count = 0;
    for req in deploy_requests {
        match crate::runner_client::deploy_runtime(&runner_base_url, &req).await {
            Ok(resp) => {
                let success = resp.status == "success" || resp.status == "deployed";
                tracing::info!("Deployed skill {}: status={}, message={}", req.service_id, resp.status, resp.message.unwrap_or_default());
                if success {
                    deployed_count += 1;
                }
            },
            Err(e) => {
                tracing::error!("Failed to deploy skill {}: {}", req.service_id, e.message);
            }
        }
    }

    Ok(deployed_count)
}

fn load_all_tools(state: &AppState) -> Result<Vec<(ServiceDefinition, Vec<ToolDefinition>)>, ApiError> {
    let connection = state.db.lock().expect("database lock poisoned");
    let services = repository::load_services(&connection)?;
    let mut result = Vec::new();
    for service in services {
        let tools = repository::load_tools_for_service(&connection, &service.id)?;
        if !tools.is_empty() {
            result.push((service, tools));
        }
    }
    Ok(result)
}

fn generate_codex_config(
    tools: &[(ServiceDefinition, Vec<ToolDefinition>)],
) -> serde_json::Value {
    let tool_list: Vec<serde_json::Value> = tools
        .iter()
        .flat_map(|(_, tool_list)| {
            tool_list.iter().map(|tool| {
                serde_json::json!({
                    "name": tool.tool_name,
                    "description": tool.description,
                })
            })
        })
        .collect();

    serde_json::json!({
        "schema_version": "v1",
        "tools": tool_list,
    })
}

fn generate_claude_config(
    _state: &AppState,
    tools: &[(ServiceDefinition, Vec<ToolDefinition>)],
) -> Result<serde_json::Value, ApiError> {
    let mcp_servers = serde_json::json!({
        "ai-service-repository": {
            "command": "ai-service-repository-server",
            "args": ["--mcp-gateway"],
            "env": {},
        }
    });

    let _ = tools; // tools are available through the gateway
    Ok(serde_json::json!({
        "mcpServers": mcp_servers,
    }))
}

fn generate_cursor_config(
    _state: &AppState,
    tools: &[(ServiceDefinition, Vec<ToolDefinition>)],
) -> Result<serde_json::Value, ApiError> {
    let tool_names: Vec<String> = tools
        .iter()
        .flat_map(|(_, tool_list)| tool_list.iter().map(|t| t.tool_name.clone()))
        .collect();

    let mcp_servers = serde_json::json!({
        "ai-service-repository": {
            "command": "ai-service-repository-server",
            "args": ["--mcp-gateway"],
            "env": {},
        }
    });

    Ok(serde_json::json!({
        "mcp_tools": tool_names,
        "mcp_servers": mcp_servers,
    }))
}

fn generate_gemini_config(
    _state: &AppState,
    tools: &[(ServiceDefinition, Vec<ToolDefinition>)],
) -> Result<serde_json::Value, ApiError> {
    let mcp_servers = serde_json::json!({
        "ai-service-repository": {
            "command": "ai-service-repository-server",
            "args": ["--mcp-gateway"],
            "env": {},
        }
    });

    let _ = tools; // tools are available through the gateway
    Ok(serde_json::json!({
        "mcpServers": mcp_servers,
    }))
}

fn generate_openai_tools_schema(
    tools: &[(ServiceDefinition, Vec<ToolDefinition>)],
) -> serde_json::Value {
    let functions: Vec<serde_json::Value> = tools
        .iter()
        .flat_map(|(_, tool_list)| {
            tool_list.iter().map(|tool| {
                serde_json::json!({
                    "type": "function",
                    "function": {
                        "name": tool.tool_name,
                        "description": tool.description,
                        "parameters": {
                            "type": "object",
                            "properties": {}
                        }
                    }
                })
            })
        })
        .collect();

    serde_json::json!({
        "tools": functions,
    })
}

// ---------------------------------------------------------------------------
// Agent detection
// ---------------------------------------------------------------------------

fn parse_registered_services(config_path: &std::path::PathBuf, mcp_key: &str) -> Vec<RegisteredService> {
    let mut services = Vec::new();
    if config_path.exists() {
        if let Ok(content) = std::fs::read_to_string(config_path) {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                if let Some(mcp_servers) = json.get(mcp_key).and_then(|v| v.as_object()) {
                    for (name, config) in mcp_servers {
                        let command = config.get("command").and_then(|c| c.as_str()).map(String::from);
                        services.push(RegisteredService {
                            name: name.clone(),
                            command,
                        });
                    }
                }
            }
        }
    }
    services
}

fn scan_registered_skills(skills_path_opt: &Option<String>) -> Vec<RegisteredService> {
    let mut services = Vec::new();
    if let Some(path_str) = skills_path_opt {
        let path = std::path::PathBuf::from(path_str);
        
        // 1. Scan directory
        if path.exists() && path.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&path) {
                for entry in entries.flatten() {
                    let entry_path = entry.path();
                    if entry_path.is_dir() && entry_path.join("SKILL.md").exists() {
                        if let Some(name) = entry_path.file_name().and_then(|n| n.to_str()) {
                            services.push(RegisteredService {
                                name: name.to_string(),
                                command: None,
                            });
                        }
                    }
                }
            }
        }
        
        // 2. Scan skills.json
        if let Some(parent) = path.parent() {
            let skills_json = parent.join("skills.json");
            if skills_json.exists() {
                if let Ok(content) = std::fs::read_to_string(&skills_json) {
                    if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                        if let Some(entries) = json.get("entries").and_then(|e| e.as_array()) {
                            for entry in entries {
                                if let Some(p) = entry.get("path").and_then(|p| p.as_str()) {
                                    let skill_path = std::path::PathBuf::from(p);
                                    if skill_path.exists() && skill_path.join("SKILL.md").exists() {
                                        if let Some(name) = skill_path.file_name().and_then(|n| n.to_str()) {
                                            // Avoid duplicates
                                            if !services.iter().any(|s| s.name == name) {
                                                services.push(RegisteredService {
                                                    name: name.to_string(),
                                                    command: None,
                                                });
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    services
}

fn detect_codex() -> DetectedAgent {
    let config_path = get_codex_config_path();
    let mut registered_services = parse_registered_services(&config_path, "mcp_servers");
    
    let skills_path = if config_path.exists() {
        let home = std::env::var("USERPROFILE")
            .or_else(|_| std::env::var("HOME"))
            .unwrap_or_else(|_| ".".to_string());
        let skills = std::path::PathBuf::from(home).join(".codex").join("skills");
        Some(skills.to_string_lossy().to_string())
    } else {
        None
    };
    
    let mut skills = scan_registered_skills(&skills_path);
    registered_services.append(&mut skills);

    DetectedAgent {
        agent_type: "codex".to_string(),
        label: "Codex".to_string(),
        detected: config_path.exists(),
        config_path: if config_path.exists() {
            Some(config_path.to_string_lossy().to_string())
        } else {
            None
        },
        mcp_path: None,
        skills_path,
        registered_services,
    }
}

fn detect_claude() -> DetectedAgent {
    let config_path = get_claude_config_path();
    let registered_services = parse_registered_services(&config_path, "mcpServers");
    DetectedAgent {
        agent_type: "claude".to_string(),
        label: "Claude Desktop".to_string(),
        detected: config_path.exists(),
        config_path: if config_path.exists() {
            Some(config_path.to_string_lossy().to_string())
        } else {
            None
        },
        mcp_path: if config_path.exists() {
            Some(config_path.to_string_lossy().to_string())
        } else {
            None
        },
        skills_path: None,
        registered_services,
    }
}

fn detect_cursor() -> DetectedAgent {
    let config_path = get_cursor_config_path();
    let registered_services = parse_registered_services(&config_path, "mcp_servers");
    DetectedAgent {
        agent_type: "cursor".to_string(),
        label: "Cursor".to_string(),
        detected: config_path.exists(),
        config_path: if config_path.exists() {
            Some(config_path.to_string_lossy().to_string())
        } else {
            None
        },
        mcp_path: if config_path.exists() {
            Some(config_path.to_string_lossy().to_string())
        } else {
            None
        },
        skills_path: None,
        registered_services,
    }
}

fn detect_gemini() -> DetectedAgent {
    let config_path = get_gemini_config_path();
    let mut registered_services = parse_registered_services(&config_path, "mcpServers");
    
    let skills_path = if config_path.exists() {
        let home = std::env::var("USERPROFILE")
            .or_else(|_| std::env::var("HOME"))
            .unwrap_or_else(|_| ".".to_string());
        let skills = std::path::PathBuf::from(home).join(".gemini").join("config").join("skills");
        Some(skills.to_string_lossy().to_string())
    } else {
        None
    };
    
    let mut skills = scan_registered_skills(&skills_path);
    registered_services.append(&mut skills);

    DetectedAgent {
        agent_type: "gemini".to_string(),
        label: "Gemini".to_string(),
        detected: config_path.exists(),
        config_path: if config_path.exists() {
            Some(config_path.to_string_lossy().to_string())
        } else {
            None
        },
        mcp_path: if config_path.exists() {
            Some(config_path.to_string_lossy().to_string())
        } else {
            None
        },
        skills_path,
        registered_services,
    }
}

// ---------------------------------------------------------------------------
// Config file paths
// ---------------------------------------------------------------------------

pub fn get_codex_config_path() -> PathBuf {
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_else(|_| ".".to_string());
    let home = PathBuf::from(home);

    // Check ~/.codex/config.toml first, then .codex/config.toml
    let path1 = home.join(".codex").join("config.toml");
    if path1.exists() {
        return path1;
    }
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let path2 = cwd.join(".codex").join("config.toml");
    if path2.exists() {
        return path2;
    }
    // Default to ~/.codex/config.toml
    path1
}

pub fn get_claude_config_path() -> PathBuf {
    if cfg!(target_os = "macos") {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        PathBuf::from(home)
            .join("Library")
            .join("Application Support")
            .join("Claude")
            .join("claude_desktop_config.json")
    } else if cfg!(target_os = "windows") {
        let appdata = std::env::var("APPDATA")
            .unwrap_or_else(|_| {
                let home = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".to_string());
                format!("{}\\AppData\\Roaming", home)
            });
        PathBuf::from(appdata)
            .join("Claude")
            .join("claude_desktop_config.json")
    } else {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        PathBuf::from(home)
            .join(".config")
            .join("Claude")
            .join("claude_desktop_config.json")
    }
}

pub fn get_cursor_config_path() -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let path1 = cwd.join(".cursor").join("mcp.json");
    if path1.exists() {
        return path1;
    }
    // Check home directory
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".cursor").join("mcp.json")
}

pub fn get_gemini_config_path() -> PathBuf {
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join(".gemini").join("settings.json")
}

// ---------------------------------------------------------------------------
// Config file writing
// ---------------------------------------------------------------------------

fn write_config_file(path: &PathBuf, config: &serde_json::Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create config directory: {}", e))?;
    }

    // Backup existing file
    if path.exists() {
        let backup = path.with_extension("json.bak");
        std::fs::copy(path, &backup)
            .map_err(|e| format!("failed to backup config: {}", e))?;
    }

    let content = serde_json::to_string_pretty(config)
        .map_err(|e| format!("failed to serialize config: {}", e))?;
    std::fs::write(path, content)
        .map_err(|e| format!("failed to write config file: {}", e))?;
    Ok(())
}

fn merge_claude_config(path: &PathBuf, new_config: &serde_json::Value) -> Result<(), String> {
    // Read existing config if it exists
    let mut existing: serde_json::Value = if path.exists() {
        let content = std::fs::read_to_string(path)
            .map_err(|e| format!("failed to read existing config: {}", e))?;
        serde_json::from_str(&content)
            .map_err(|e| format!("failed to parse existing config: {}", e))?
    } else {
        serde_json::json!({})
    };

    // Merge mcpServers
    if let Some(new_servers) = new_config.get("mcpServers") {
        if let Some(existing_servers) = existing.as_object_mut() {
            if !existing_servers.contains_key("mcpServers") {
                existing_servers.insert("mcpServers".to_string(), serde_json::json!({}));
            }
            if let Some(servers) = existing_servers.get_mut("mcpServers") {
                if let (Some(existing_map), Some(new_map)) = (servers.as_object_mut(), new_servers.as_object()) {
                    for (key, value) in new_map {
                        existing_map.insert(key.clone(), value.clone());
                    }
                }
            }
        }
    }

    write_config_file(path, &existing)
}
