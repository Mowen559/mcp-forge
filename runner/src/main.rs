mod env_manager;
mod git_manager;
mod process_manager;

use std::{env, net::SocketAddr, sync::Arc};

use ai_service_repository_core::{
    RunnerHeartbeatRequest, RunnerLogResponse, RunnerMcpCallRequest, RunnerMcpCallResponse,
    RunnerRegistrationRequest, RunnerRegistrationResponse, RuntimeDeleteResponse,
    RuntimeDeployRequest, RuntimeDeployResponse, RuntimeInstanceResponse,
    RuntimeInstanceStatus, RuntimeStartRequest, RuntimeStopRequest,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
    Json, Router,
};
use serde::Serialize;
use tracing::info;

use crate::process_manager::ProcessManager;

#[derive(Clone)]
struct RunnerState {
    process_manager: Arc<ProcessManager>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    bootstrap_tracing();

    let port = env::var("AIREPO_RUNNER_PORT")
        .ok()
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(18181);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));

    let state = RunnerState {
        process_manager: Arc::new(ProcessManager::new()),
    };

    let app = Router::new()
        .route("/health", get(health))
        .route("/runner/about", get(about))
        .route("/runner/register", post(register))
        .route("/runner/heartbeat", post(heartbeat))
        .route("/runner/runtime/start", post(runtime_start))
        .route("/runner/runtime/stop", post(runtime_stop))
        .route("/runner/runtime/:instance_id", get(runtime_instance_status))
        .route(
            "/runner/runtime/:instance_id/logs",
            get(runtime_instance_logs),
        )
        .route(
            "/runner/runtime/:instance_id/mcp-call",
            post(runtime_mcp_call),
        )
        .route(
            "/runner/runtime/deploy",
            post(runtime_deploy),
        )
        .route(
            "/runner/runtime/:instance_id/restart",
            post(runtime_restart),
        )
        .route(
            "/runner/runtime/:instance_id/delete",
            post(runtime_delete),
        )
        .with_state(state);

    info!("ai-service-repository-runner listening on {addr}");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

fn bootstrap_tracing() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "ai_service_repository_runner=info".into()),
        )
        .with_target(false)
        .compact()
        .init();
}

async fn health() -> Json<HealthPayload> {
    Json(HealthPayload {
        service: "ai-service-repository-runner",
        status: "up",
    })
}

async fn about() -> Json<RunnerAboutPayload> {
    Json(RunnerAboutPayload {
        node_type: "local_or_remote_runner",
        capabilities: vec![
            "process-lifecycle",
            "heartbeat-reporting",
            "mcp-health-check",
            "managed-local",
            "managed-remote",
        ],
    })
}

async fn register(
    Json(request): Json<RunnerRegistrationRequest>,
) -> Json<RunnerRegistrationResponse> {
    info!(
        "runner registration received: node_name={}, node_type={:?}",
        request.node_name, request.node_type
    );
    // Runner registration is handled server-side (repository).
    // The runner sends this request TO the repository.
    // For now, return a placeholder response; the actual node_id comes from the repository.
    Json(RunnerRegistrationResponse {
        runner_node_id: String::new(),
        status: ai_service_repository_core::RunnerNodeStatus::Online,
    })
}

async fn heartbeat(Json(request): Json<RunnerHeartbeatRequest>) -> Json<HeartbeatResponse> {
    info!(
        "heartbeat from runner_node_id={}, active_instances={}",
        request.runner_node_id, request.active_instances
    );
    Json(HeartbeatResponse { acknowledged: true })
}

async fn runtime_start(
    State(state): State<RunnerState>,
    Json(request): Json<RuntimeStartRequest>,
) -> Result<Json<RuntimeInstanceResponse>, StatusCode> {
    let instance_id = request.instance_id.clone();

    info!(
        "runtime start request: instance_id={}, command={}, transport={:?}",
        instance_id, request.command, request.transport
    );

    match state
        .process_manager
        .start_process(
            instance_id.clone(),
            request.runtime_spec_id,
            request.service_id,
            request.command,
            request.args,
            request.env,
            request.working_dir,
            request.transport,
            request.endpoint_hint,
            crate::process_manager::RestartPolicy::from_str(request.restart_policy.as_deref()),
        )
        .await
    {
        Ok(result) => Ok(Json(RuntimeInstanceResponse {
            instance_id: result.instance_id,
            status: result.status,
            resolved_endpoint: result.resolved_endpoint,
            started_at: result.started_at,
            last_error: None,
        })),
        Err(error) => {
            tracing::error!("failed to start process: {error}");
            Ok(Json(RuntimeInstanceResponse {
                instance_id,
                status: RuntimeInstanceStatus::Failed,
                resolved_endpoint: None,
                started_at: None,
                last_error: Some(error),
            }))
        }
    }
}

async fn runtime_stop(
    State(state): State<RunnerState>,
    Json(request): Json<RuntimeStopRequest>,
) -> Result<Json<RuntimeInstanceResponse>, StatusCode> {
    info!("runtime stop request: instance_id={}", request.instance_id);

    match state
        .process_manager
        .stop_process(&request.instance_id)
        .await
    {
        Ok(()) => {
            let status_result = state
                .process_manager
                .get_instance_status(&request.instance_id)
                .await
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
            Ok(Json(RuntimeInstanceResponse {
                instance_id: status_result.instance_id,
                status: status_result.status,
                resolved_endpoint: status_result.resolved_endpoint,
                started_at: status_result.started_at,
                last_error: status_result.last_error,
            }))
        }
        Err(error) => {
            tracing::error!("failed to stop process: {error}");
            Err(StatusCode::NOT_FOUND)
        }
    }
}

async fn runtime_instance_status(
    State(state): State<RunnerState>,
    Path(instance_id): Path<String>,
) -> Result<Json<RuntimeInstanceResponse>, StatusCode> {
    match state
        .process_manager
        .get_instance_status(&instance_id)
        .await
    {
        Ok(result) => Ok(Json(RuntimeInstanceResponse {
            instance_id: result.instance_id,
            status: result.status,
            resolved_endpoint: result.resolved_endpoint,
            started_at: result.started_at,
            last_error: result.last_error,
        })),
        Err(_) => Err(StatusCode::NOT_FOUND),
    }
}

async fn runtime_instance_logs(
    State(state): State<RunnerState>,
    Path(instance_id): Path<String>,
) -> Result<Json<RunnerLogResponse>, StatusCode> {
    match state.process_manager.get_instance_logs(&instance_id).await {
        Ok(logs) => Ok(Json(RunnerLogResponse { instance_id, logs })),
        Err(_) => Err(StatusCode::NOT_FOUND),
    }
}

async fn runtime_mcp_call(
    State(state): State<RunnerState>,
    Path(instance_id): Path<String>,
    Json(request): Json<RunnerMcpCallRequest>,
) -> Result<Json<RunnerMcpCallResponse>, (StatusCode, Json<serde_json::Value>)> {
    info!(
        "MCP call request: instance_id={}, tool={}",
        instance_id, request.tool_name
    );
    match state
        .process_manager
        .mcp_call_tool(
            &instance_id,
            &request.tool_name,
            request.arguments,
            request.timeout_ms,
        )
        .await
    {
        Ok(response) => Ok(Json(response)),
        Err(error) => {
            tracing::error!("MCP call failed: {error}");
            Err((
                StatusCode::BAD_GATEWAY,
                Json(serde_json::json!({ "error": error })),
            ))
        }
    }
}

async fn runtime_deploy(
    State(state): State<RunnerState>,
    Json(request): Json<RuntimeDeployRequest>,
) -> Result<Json<RuntimeDeployResponse>, (StatusCode, Json<serde_json::Value>)> {
    info!(
        "runtime deploy request: service_id={}, service_type={:?}",
        request.service_id, request.service_type
    );

    match state
        .process_manager
        .deploy_service(
            &request.service_id,
            request.source_type.as_deref(),
            request.source_url.as_deref(),
            request.package_name.as_deref(),
            request.target_dir.as_deref(),
        )
        .await
    {
        Ok(result) => Ok(Json(RuntimeDeployResponse {
            service_id: result.service_id,
            deployed_dir: result.deployed_dir,
            status: result.status,
            message: result.message,
        })),
        Err(error) => {
            tracing::error!("deploy failed: {error}");
            Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": format!("{}", error) })),
            ))
        }
    }
}

async fn runtime_restart(
    State(state): State<RunnerState>,
    Path(instance_id): Path<String>,
) -> Result<Json<RuntimeInstanceResponse>, StatusCode> {
    info!("runtime restart request: instance_id={}", instance_id);

    // Stop the existing process first
    let _ = state.process_manager.stop_process(&instance_id).await;

    // Return stopped status — the caller should issue a new start request
    Ok(Json(RuntimeInstanceResponse {
        instance_id,
        status: RuntimeInstanceStatus::Stopped,
        resolved_endpoint: None,
        started_at: None,
        last_error: None,
    }))
}

async fn runtime_delete(
    State(state): State<RunnerState>,
    Path(instance_id): Path<String>,
) -> Result<Json<RuntimeDeleteResponse>, StatusCode> {
    info!("runtime delete request: instance_id={}", instance_id);

    match state
        .process_manager
        .delete_service_instance(&instance_id)
        .await
    {
        Ok(result) => Ok(Json(RuntimeDeleteResponse {
            instance_id: result.instance_id,
            status: result.status,
        })),
        Err(_) => Err(StatusCode::NOT_FOUND),
    }
}

#[derive(Debug, Serialize)]
struct HealthPayload {
    service: &'static str,
    status: &'static str,
}

#[derive(Debug, Serialize)]
struct RunnerAboutPayload {
    node_type: &'static str,
    capabilities: Vec<&'static str>,
}

#[derive(Debug, Serialize)]
struct HeartbeatResponse {
    acknowledged: bool,
}
