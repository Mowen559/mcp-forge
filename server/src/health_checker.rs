// ---------------------------------------------------------------------------
// Health Check Engine – 4 strategies per architecture mcp-runtime.md §7
// ---------------------------------------------------------------------------

use axum::{
    extract::{Path, State},
    Json,
};

use ai_service_repository_core::{RuntimeInstanceDefinition, RuntimeSpecDefinition};

use crate::{
    auth::{require_permission, AuthUser},
    repository,
    types::{ApiError, AppState},
};

// ---------------------------------------------------------------------------
// Public types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HealthCheckConfig {
    ProcessAlive,
    TcpReachable { host: String, port: u16 },
    HttpReachable { url: String },
    McpInitialize { endpoint: String },
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HealthStatus {
    Healthy,
    Degraded,
    Failed,
}

#[derive(Debug, serde::Serialize)]
pub struct HealthCheckResult {
    pub instance_id: String,
    pub status: HealthStatus,
    pub strategy: String,
    pub latency_ms: u64,
    pub detail: Option<String>,
}

// ---------------------------------------------------------------------------
// Core check dispatcher
// ---------------------------------------------------------------------------

pub async fn run_health_check(
    instance: &RuntimeInstanceDefinition,
    spec: &RuntimeSpecDefinition,
) -> HealthCheckResult {
    let started = std::time::Instant::now();

    // Parse healthcheck config from spec
    let config = parse_healthcheck_config(spec, instance);

    let strategy_name = match &config {
        HealthCheckConfig::ProcessAlive => "process_alive",
        HealthCheckConfig::TcpReachable { .. } => "tcp_reachable",
        HealthCheckConfig::HttpReachable { .. } => "http_reachable",
        HealthCheckConfig::McpInitialize { .. } => "mcp_initialize",
    }
    .to_string();

    let (status, detail) = execute_check(&config, instance).await;

    let latency_ms = started.elapsed().as_millis() as u64;

    HealthCheckResult {
        instance_id: instance.id.clone(),
        status,
        strategy: strategy_name,
        latency_ms,
        detail,
    }
}

fn parse_healthcheck_config(
    spec: &RuntimeSpecDefinition,
    instance: &RuntimeInstanceDefinition,
) -> HealthCheckConfig {
    // Try to parse from healthcheck_config_json first
    if let Some(config_json) = &spec.healthcheck_config_json {
        if let Ok(config) = serde_json::from_str::<HealthCheckConfig>(config_json) {
            return config;
        }
    }

    // Fall back to healthcheck_type field
    match spec.healthcheck_type.as_deref() {
        Some("tcp") => {
            // Try to extract host/port from endpoint_hint
            let (host, port) = parse_host_port(&spec.endpoint_hint).unwrap_or_else(|| {
                ("127.0.0.1".to_string(), 8080)
            });
            HealthCheckConfig::TcpReachable { host, port }
        }
        Some("http") | Some("http_initialize") => {
            let url = spec
                .endpoint_hint
                .clone()
                .or_else(|| instance.resolved_endpoint.clone())
                .unwrap_or_else(|| "http://127.0.0.1:8080/health".to_string());
            HealthCheckConfig::HttpReachable { url }
        }
        Some("initialize") | Some("mcp_initialize") => {
            let endpoint = spec
                .endpoint_hint
                .clone()
                .or_else(|| instance.resolved_endpoint.clone())
                .unwrap_or_else(|| "http://127.0.0.1:8080".to_string());
            HealthCheckConfig::McpInitialize { endpoint }
        }
        _ => HealthCheckConfig::ProcessAlive,
    }
}

fn parse_host_port(endpoint: &Option<String>) -> Option<(String, u16)> {
    let ep = endpoint.as_ref()?;
    // Try to parse as host:port
    let without_scheme = ep
        .strip_prefix("http://")
        .or_else(|| ep.strip_prefix("https://"))
        .unwrap_or(ep);
    let parts: Vec<&str> = without_scheme.split(':').collect();
    if parts.len() == 2 {
        let host = parts[0].to_string();
        let port = parts[1].trim_end_matches('/').parse::<u16>().ok()?;
        Some((host, port))
    } else {
        None
    }
}

async fn execute_check(
    config: &HealthCheckConfig,
    instance: &RuntimeInstanceDefinition,
) -> (HealthStatus, Option<String>) {
    match config {
        HealthCheckConfig::ProcessAlive => {
            // Check if instance is in running state
            if matches!(
                instance.status,
                ai_service_repository_core::RuntimeInstanceStatus::Running
            ) {
                (HealthStatus::Healthy, Some("process is running".to_string()))
            } else if matches!(
                instance.status,
                ai_service_repository_core::RuntimeInstanceStatus::Starting
            ) {
                (
                    HealthStatus::Degraded,
                    Some("process is starting".to_string()),
                )
            } else {
                (
                    HealthStatus::Failed,
                    Some(format!("process status: {:?}", instance.status)),
                )
            }
        }
        HealthCheckConfig::TcpReachable { host, port } => {
            let addr = format!("{host}:{port}");
            match tokio::time::timeout(
                std::time::Duration::from_secs(5),
                tokio::net::TcpStream::connect(&addr),
            )
            .await
            {
                Ok(Ok(_stream)) => (HealthStatus::Healthy, Some(format!("tcp {addr} reachable"))),
                Ok(Err(e)) => (
                    HealthStatus::Failed,
                    Some(format!("tcp {addr} unreachable: {e}")),
                ),
                Err(_) => (
                    HealthStatus::Failed,
                    Some(format!("tcp {addr} connection timed out")),
                ),
            }
        }
        HealthCheckConfig::HttpReachable { url } => {
            let client = reqwest::Client::new();
            match client
                .get(url)
                .timeout(std::time::Duration::from_secs(5))
                .send()
                .await
            {
                Ok(resp) if resp.status().is_success() => {
                    (HealthStatus::Healthy, Some(format!("http {url} returned {}", resp.status())))
                }
                Ok(resp) => (
                    HealthStatus::Degraded,
                    Some(format!("http {url} returned {}", resp.status())),
                ),
                Err(e) => (
                    HealthStatus::Failed,
                    Some(format!("http {url} unreachable: {e}")),
                ),
            }
        }
        HealthCheckConfig::McpInitialize { endpoint } => {
            let client = reqwest::Client::new();
            let init_request = serde_json::json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "protocolVersion": "2025-03-26",
                    "capabilities": {},
                    "clientInfo": { "name": "health-checker", "version": "0.1.0" }
                }
            });
            match client
                .post(endpoint)
                .json(&init_request)
                .header("Content-Type", "application/json")
                .header("Accept", "application/json")
                .timeout(std::time::Duration::from_secs(10))
                .send()
                .await
            {
                Ok(resp) if resp.status().is_success() => {
                    match resp.json::<serde_json::Value>().await {
                        Ok(body) if body.get("error").is_none() => {
                            (HealthStatus::Healthy, Some(format!("mcp initialize at {endpoint} succeeded")))
                        }
                        Ok(body) => {
                            let err_msg = body
                                .get("error")
                                .and_then(|e| e.get("message"))
                                .and_then(|m| m.as_str())
                                .unwrap_or("unknown error");
                            (
                                HealthStatus::Failed,
                                Some(format!("mcp initialize error: {err_msg}")),
                            )
                        }
                        Err(e) => (
                            HealthStatus::Degraded,
                            Some(format!("mcp initialize response parse error: {e}")),
                        ),
                    }
                }
                Ok(resp) => (
                    HealthStatus::Failed,
                    Some(format!("mcp initialize at {endpoint} returned {}", resp.status())),
                ),
                Err(e) => (
                    HealthStatus::Failed,
                    Some(format!("mcp initialize at {endpoint} unreachable: {e}")),
                ),
            }
        }
    }
}

// ---------------------------------------------------------------------------
// HTTP handler
// ---------------------------------------------------------------------------

pub async fn run_instance_health_check(
    user: AuthUser,
    State(state): State<AppState>,
    Path(instance_id): Path<String>,
) -> Result<Json<HealthCheckResult>, ApiError> {
    require_permission(&user.0, ai_service_repository_core::MCP_VIEW)?;

    let (instance, spec) = {
        let connection = state.db.lock().expect("database lock poisoned");
        let instance = repository::find_runtime_instance_by_id(&connection, &instance_id)?
            .ok_or_else(|| {
                ApiError::not_found(format!("runtime instance `{instance_id}` not found"))
            })?;
        let spec = repository::find_runtime_spec_by_id(&connection, &instance.runtime_spec_id)?
            .ok_or_else(|| {
                ApiError::not_found(format!(
                    "runtime spec `{}` not found",
                    instance.runtime_spec_id
                ))
            })?;
        (instance, spec)
    };

    let result = run_health_check(&instance, &spec).await;
    Ok(Json(result))
}
