use ai_service_repository_core::{ServiceDefinition, ToolDefinition, GrpcServiceConfig};
use crate::http_runtime::InvokeToolRequest;
use crate::types::ApiError;
use serde_json::Value;

pub async fn invoke_grpc_tool(
    _service: &ServiceDefinition,
    _tool: &ToolDefinition,
    grpc_config: &GrpcServiceConfig,
    request: InvokeToolRequest,
) -> Result<crate::http_runtime::InvokeToolResponse, ApiError> {
    let proto_file = grpc_config.proto_file.as_deref().unwrap_or("");
    let service_name = grpc_config.service_name.as_deref().unwrap_or("");
    let method_name = grpc_config.method_name.as_deref().unwrap_or("");
    let endpoint = grpc_config.endpoint.as_deref().unwrap_or("");

    let request_body = request.body.unwrap_or_else(|| serde_json::json!({}));
    let request_body_str = serde_json::to_string(&request_body).unwrap_or_else(|_| "{}".to_string());

    let full_method = format!("{}/{}", service_name, method_name);

    let output = tokio::process::Command::new("grpcurl")
        .args([
            "-plaintext",
            "-proto",
            proto_file,
            "-d",
            &request_body_str,
            endpoint,
            &full_method,
        ])
        .output()
        .await
        .map_err(|e| ApiError::internal(anyhow::anyhow!("failed to execute grpcurl: {e}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(ApiError::bad_request(format!("gRPC call failed: {}", stderr.trim())));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let parsed_response: Value = serde_json::from_str(&stdout).unwrap_or_else(|_| {
        serde_json::json!({ "raw": stdout.to_string() })
    });

    Ok(crate::http_runtime::InvokeToolResponse {
        tool_name: _tool.tool_name.clone(),
        service_name: _service.name.clone(),
        request: crate::http_runtime::HttpInvocationRequestPayload {
            url: format!("grpc://{}/{}", endpoint, full_method),
            method: ai_service_repository_core::HttpMethod::Post,
            headers: serde_json::json!({}),
            body: Some(request_body),
        },
        response: crate::http_runtime::HttpInvocationResponsePayload {
            status: 200,
            headers: serde_json::json!({}),
            body: parsed_response,
            extracted: None,
        },
    })
}
