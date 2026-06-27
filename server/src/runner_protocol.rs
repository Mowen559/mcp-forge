use axum::{
    extract::State,
    Json,
};

use ai_service_repository_core::{
    RunnerHeartbeatRequest, RunnerNodeDefinition, RunnerNodeStatus, RunnerRegistrationRequest,
    RunnerRegistrationResponse,
};

use crate::{
    repository,
    types::ApiError,
    AppState,
};

pub async fn runner_register(
    State(state): State<AppState>,
    Json(request): Json<RunnerRegistrationRequest>,
) -> Result<Json<RunnerRegistrationResponse>, ApiError> {
    let existing = repository::find_runner_node_by_name(
        &state.db.lock().expect("database lock poisoned"),
        &request.node_name,
    )?;

    let connection = state.db.lock().expect("database lock poisoned");
    let node = match existing {
        Some(mut existing_node) => {
            existing_node.base_url = request.base_url.clone();
            existing_node.host_label = request.host_label.clone();
            existing_node.capabilities_json =
                Some(serde_json::to_string(&request.capabilities).unwrap_or_default());
            existing_node.last_seen_version = request.runner_version.clone();
            existing_node.status = RunnerNodeStatus::Online;
            repository::register_runner_node(&connection, &existing_node)?;
            existing_node
        }
        None => {
            let node = RunnerNodeDefinition {
                id: format!("runner-{}", uuid::Uuid::new_v4().simple()),
                node_name: request.node_name.clone(),
                node_type: request.node_type.clone(),
                host_label: request.host_label.clone(),
                base_url: request.base_url.clone(),
                status: RunnerNodeStatus::Online,
                capabilities_json: Some(
                    serde_json::to_string(&request.capabilities).unwrap_or_default(),
                ),
                last_heartbeat_at: None,
                last_seen_version: request.runner_version.clone(),
            };
            repository::register_runner_node(&connection, &node)?;
            node
        }
    };

    Ok(Json(RunnerRegistrationResponse {
        runner_node_id: node.id,
        status: RunnerNodeStatus::Online,
    }))
}

pub async fn runner_heartbeat(
    State(state): State<AppState>,
    Json(request): Json<RunnerHeartbeatRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let connection = state.db.lock().expect("database lock poisoned");
    repository::update_runner_heartbeat(
        &connection,
        &request.runner_node_id,
        request.active_instances,
        request.runner_version.as_deref(),
    )?;
    Ok(Json(serde_json::json!({ "acknowledged": true })))
}
