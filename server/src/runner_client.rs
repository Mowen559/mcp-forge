use ai_service_repository_core::{
    RunnerHeartbeatRequest, RunnerLogResponse, RunnerMcpCallRequest, RunnerMcpCallResponse,
    RunnerRegistrationRequest, RunnerRegistrationResponse, RuntimeDeleteResponse,
    RuntimeDeployRequest, RuntimeDeployResponse, RuntimeInstanceResponse,
    RuntimeStartRequest, RuntimeStopRequest,
};

use crate::types::ApiError;

#[allow(dead_code)]
pub async fn register_runner(
    runner_base_url: &str,
    request: &RunnerRegistrationRequest,
) -> Result<RunnerRegistrationResponse, ApiError> {
    let url = format!("{}/runner/register", runner_base_url.trim_end_matches('/'));
    let client = reqwest::Client::new();
    client
        .post(&url)
        .json(request)
        .send()
        .await
        .map_err(|error| ApiError::bad_gateway(format!("failed to reach runner: {error}")))?
        .json::<RunnerRegistrationResponse>()
        .await
        .map_err(|error| ApiError::bad_gateway(format!("invalid runner response: {error}")))
}

#[allow(dead_code)]
pub async fn send_heartbeat(
    runner_base_url: &str,
    request: &RunnerHeartbeatRequest,
) -> Result<(), ApiError> {
    let url = format!("{}/runner/heartbeat", runner_base_url.trim_end_matches('/'));
    let client = reqwest::Client::new();
    client
        .post(&url)
        .json(request)
        .send()
        .await
        .map_err(|error| ApiError::bad_gateway(format!("failed to reach runner: {error}")))?;
    Ok(())
}

pub async fn start_runtime(
    runner_base_url: &str,
    request: &RuntimeStartRequest,
) -> Result<RuntimeInstanceResponse, ApiError> {
    let url = format!(
        "{}/runner/runtime/start",
        runner_base_url.trim_end_matches('/')
    );
    let client = reqwest::Client::new();
    client
        .post(&url)
        .json(request)
        .send()
        .await
        .map_err(|error| ApiError::bad_gateway(format!("failed to reach runner: {error}")))?
        .json::<RuntimeInstanceResponse>()
        .await
        .map_err(|error| ApiError::bad_gateway(format!("invalid runner response: {error}")))
}

pub async fn stop_runtime(
    runner_base_url: &str,
    request: &RuntimeStopRequest,
) -> Result<RuntimeInstanceResponse, ApiError> {
    let url = format!(
        "{}/runner/runtime/stop",
        runner_base_url.trim_end_matches('/')
    );
    let client = reqwest::Client::new();
    client
        .post(&url)
        .json(request)
        .send()
        .await
        .map_err(|error| ApiError::bad_gateway(format!("failed to reach runner: {error}")))?
        .json::<RuntimeInstanceResponse>()
        .await
        .map_err(|error| ApiError::bad_gateway(format!("invalid runner response: {error}")))
}

#[allow(dead_code)]
pub async fn get_runtime_status(
    runner_base_url: &str,
    instance_id: &str,
) -> Result<RuntimeInstanceResponse, ApiError> {
    let url = format!(
        "{}/runner/runtime/{}",
        runner_base_url.trim_end_matches('/'),
        instance_id
    );
    let client = reqwest::Client::new();
    client
        .get(&url)
        .send()
        .await
        .map_err(|error| ApiError::bad_gateway(format!("failed to reach runner: {error}")))?
        .json::<RuntimeInstanceResponse>()
        .await
        .map_err(|error| ApiError::bad_gateway(format!("invalid runner response: {error}")))
}

pub async fn get_runtime_logs(
    runner_base_url: &str,
    instance_id: &str,
) -> Result<RunnerLogResponse, ApiError> {
    let url = format!(
        "{}/runner/runtime/{}/logs",
        runner_base_url.trim_end_matches('/'),
        instance_id
    );
    let client = reqwest::Client::new();
    client
        .get(&url)
        .send()
        .await
        .map_err(|error| ApiError::bad_gateway(format!("failed to reach runner: {error}")))?
        .json::<RunnerLogResponse>()
        .await
        .map_err(|error| ApiError::bad_gateway(format!("invalid runner response: {error}")))
}

pub async fn call_mcp_through_runner(
    runner_base_url: &str,
    instance_id: &str,
    tool_name: &str,
    arguments: serde_json::Value,
    timeout_ms: Option<u64>,
) -> Result<RunnerMcpCallResponse, ApiError> {
    let url = format!(
        "{}/runner/runtime/{}/mcp-call",
        runner_base_url.trim_end_matches('/'),
        instance_id
    );
    let request = RunnerMcpCallRequest {
        tool_name: tool_name.to_string(),
        arguments,
        timeout_ms,
    };
    let client = reqwest::Client::new();
    client
        .post(&url)
        .json(&request)
        .send()
        .await
        .map_err(|error| ApiError::bad_gateway(format!("failed to reach runner: {error}")))?
        .json::<RunnerMcpCallResponse>()
        .await
        .map_err(|error| ApiError::bad_gateway(format!("invalid runner response: {error}")))
}

pub async fn deploy_runtime(
    runner_base_url: &str,
    request: &RuntimeDeployRequest,
) -> Result<RuntimeDeployResponse, ApiError> {
    let url = format!(
        "{}/runner/runtime/deploy",
        runner_base_url.trim_end_matches('/')
    );
    let client = reqwest::Client::new();
    let response = client
        .post(&url)
        .json(request)
        .send()
        .await
        .map_err(|error| ApiError::bad_gateway(format!("failed to reach runner: {error}")))?;
        
    let status = response.status();
    let text = response.text().await.unwrap_or_else(|_| "Failed to read response text".to_string());
    
    if !status.is_success() {
        return Err(ApiError::bad_gateway(format!("runner returned error {}: {}", status, text)));
    }

    serde_json::from_str::<RuntimeDeployResponse>(&text)
        .map_err(|error| ApiError::bad_gateway(format!("invalid runner response: error decoding response body. Raw text: {text} | Error: {error}")))
}

pub async fn restart_runtime(
    runner_base_url: &str,
    instance_id: &str,
) -> Result<RuntimeInstanceResponse, ApiError> {
    let url = format!(
        "{}/runner/runtime/{}/restart",
        runner_base_url.trim_end_matches('/'),
        instance_id
    );
    let client = reqwest::Client::new();
    client
        .post(&url)
        .send()
        .await
        .map_err(|error| ApiError::bad_gateway(format!("failed to reach runner: {error}")))?
        .json::<RuntimeInstanceResponse>()
        .await
        .map_err(|error| ApiError::bad_gateway(format!("invalid runner response: {error}")))
}

pub async fn delete_runtime(
    runner_base_url: &str,
    instance_id: &str,
) -> Result<RuntimeDeleteResponse, ApiError> {
    let url = format!(
        "{}/runner/runtime/{}/delete",
        runner_base_url.trim_end_matches('/'),
        instance_id
    );
    let client = reqwest::Client::new();
    client
        .post(&url)
        .send()
        .await
        .map_err(|error| ApiError::bad_gateway(format!("failed to reach runner: {error}")))?
        .json::<RuntimeDeleteResponse>()
        .await
        .map_err(|error| ApiError::bad_gateway(format!("invalid runner response: {error}")))
}
