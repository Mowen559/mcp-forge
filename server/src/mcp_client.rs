use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use ai_service_repository_core::{
    McpContent, McpListedTool, McpServiceConfig, McpToolCallResult, McpTransport,
};
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::Request;
use hyper_util::{
    client::legacy::{connect::HttpConnector, Client},
    rt::TokioExecutor,
};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::Mutex;
use tracing::{debug, warn};

use crate::types::ApiError;

// ---------------------------------------------------------------------------
// JSON-RPC 2.0 types
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
struct JsonRpcRequest {
    jsonrpc: &'static str,
    id: u64,
    method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    params: Option<serde_json::Value>,
}

#[derive(Debug, Serialize)]
struct JsonRpcNotification {
    jsonrpc: &'static str,
    method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    params: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct JsonRpcResponse {
    #[allow(dead_code)]
    jsonrpc: String,
    #[allow(dead_code)]
    id: Option<u64>,
    result: Option<serde_json::Value>,
    error: Option<JsonRpcError>,
}

#[derive(Debug, Deserialize)]
struct JsonRpcError {
    #[allow(dead_code)]
    code: i64,
    message: String,
    #[allow(dead_code)]
    data: Option<serde_json::Value>,
}

struct RequestIdGenerator {
    next: AtomicU64,
}

impl RequestIdGenerator {
    fn new() -> Self {
        Self {
            next: AtomicU64::new(1),
        }
    }

    fn next(&self) -> u64 {
        self.next.fetch_add(1, Ordering::SeqCst)
    }
}

// ---------------------------------------------------------------------------
// Transport connection (enum dispatch)
// ---------------------------------------------------------------------------

enum McpTransportConnection {
    StreamableHttp(StreamableHttpTransport),
    Sse(SseTransport),
    Stdio(Arc<Mutex<StdioTransport>>),
}

impl McpTransportConnection {
    async fn send_request(&mut self, request: JsonRpcRequest) -> Result<JsonRpcResponse, ApiError> {
        match self {
            Self::StreamableHttp(transport) => transport.send_request(request).await,
            Self::Sse(transport) => transport.send_request(request).await,
            Self::Stdio(transport) => transport.lock().await.send_request(request).await,
        }
    }

    async fn send_notification(
        &mut self,
        notification: JsonRpcNotification,
    ) -> Result<(), ApiError> {
        match self {
            Self::StreamableHttp(transport) => transport.send_notification(notification).await,
            Self::Sse(transport) => transport.send_notification(notification).await,
            Self::Stdio(transport) => transport.lock().await.send_notification(notification).await,
        }
    }
}

// ---------------------------------------------------------------------------
// Streamable HTTP transport
// ---------------------------------------------------------------------------

struct StreamableHttpTransport {
    client: Client<HttpConnector, Full<Bytes>>,
    endpoint: String,
}

impl StreamableHttpTransport {
    async fn send_request(&self, request: JsonRpcRequest) -> Result<JsonRpcResponse, ApiError> {
        let body_bytes = serde_json::to_vec(&request).map_err(ApiError::internal)?;
        let body = Full::new(Bytes::from(body_bytes));

        let http_request = Request::builder()
            .method("POST")
            .uri(&self.endpoint)
            .header("content-type", "application/json")
            .header("accept", "application/json, text/event-stream")
            .body(body)
            .map_err(ApiError::internal)?;

        let response = tokio::time::timeout(
            std::time::Duration::from_secs(30),
            self.client.request(http_request),
        )
        .await
        .map_err(|_| ApiError::bad_gateway("MCP streamable HTTP request timed out"))?
        .map_err(|error| {
            ApiError::bad_gateway(format!("MCP streamable HTTP request failed: {error}"))
        })?;

        let status = response.status();
        let content_type = response
            .headers()
            .get("content-type")
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .to_string();

        let body_bytes = response
            .into_body()
            .collect()
            .await
            .map_err(|error| {
                ApiError::bad_gateway(format!("failed to read MCP response body: {error}"))
            })?
            .to_bytes();

        if !status.is_success() {
            return Err(ApiError::bad_gateway(format!(
                "MCP streamable HTTP returned status {status}"
            )));
        }

        if content_type.contains("text/event-stream") {
            let sse_text = String::from_utf8_lossy(&body_bytes);
            parse_sse_response_for_jsonrpc(&sse_text)
        } else {
            let response_text = String::from_utf8_lossy(&body_bytes);
            parse_jsonrpc_response_str(&response_text)
        }
    }

    async fn send_notification(&self, notification: JsonRpcNotification) -> Result<(), ApiError> {
        let body_bytes = serde_json::to_vec(&notification).map_err(ApiError::internal)?;
        let body = Full::new(Bytes::from(body_bytes));

        let http_request = Request::builder()
            .method("POST")
            .uri(&self.endpoint)
            .header("content-type", "application/json")
            .body(body)
            .map_err(ApiError::internal)?;

        let _response = tokio::time::timeout(
            std::time::Duration::from_secs(10),
            self.client.request(http_request),
        )
        .await
        .map_err(|_| ApiError::bad_gateway("MCP notification timed out"))?
        .map_err(|error| ApiError::bad_gateway(format!("MCP notification failed: {error}")))?;

        Ok(())
    }
}

// ---------------------------------------------------------------------------
// SSE transport
// ---------------------------------------------------------------------------

struct SseTransport {
    post_endpoint: Arc<Mutex<String>>,
    pending_responses: Arc<Mutex<HashMap<u64, tokio::sync::oneshot::Sender<JsonRpcResponse>>>>,
    #[allow(dead_code)]
    reader_handle: tokio::task::JoinHandle<()>,
    client: Client<HttpConnector, Full<Bytes>>,
}

impl SseTransport {
    async fn connect(base_url: &str) -> Result<Self, ApiError> {
        let client: Client<HttpConnector, Full<Bytes>> =
            Client::builder(TokioExecutor::new()).build(HttpConnector::new());

        let sse_request = Request::builder()
            .method("GET")
            .uri(base_url)
            .header("accept", "text/event-stream")
            .body(Full::new(Bytes::new()))
            .map_err(ApiError::internal)?;

        let response = tokio::time::timeout(
            std::time::Duration::from_secs(30),
            client.request(sse_request),
        )
        .await
        .map_err(|_| ApiError::bad_gateway("MCP SSE connection timed out"))?
        .map_err(|error| ApiError::bad_gateway(format!("MCP SSE connection failed: {error}")))?;

        let body = response.into_body();

        let post_endpoint: Arc<Mutex<String>> = Arc::new(Mutex::new(String::new()));
        let pending: Arc<Mutex<HashMap<u64, tokio::sync::oneshot::Sender<JsonRpcResponse>>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let (endpoint_tx, endpoint_rx) = tokio::sync::oneshot::channel();
        let mut endpoint_tx = Some(endpoint_tx);

        let post_endpoint_clone = post_endpoint.clone();
        let pending_clone = pending.clone();

        let reader_handle = tokio::spawn(async move {
            let mut body = body;
            let mut endpoint_sent = false;

            loop {
                match BodyExt::frame(&mut body).await {
                    Some(Ok(frame)) => {
                        let Some(data) = frame.into_data().ok() else {
                            continue;
                        };
                        let text = String::from_utf8_lossy(&data);
                        for event in parse_sse_events(&text) {
                            if event.event_type.as_deref() == Some("endpoint") && !endpoint_sent {
                                if let Some(tx) = endpoint_tx.take() {
                                    if tx.send(event.data.clone()).is_err() {
                                        return;
                                    }
                                }
                                let mut ep = post_endpoint_clone.lock().await;
                                *ep = event.data;
                                endpoint_sent = true;
                            } else if event.event_type.as_deref() == Some("message") {
                                if let Ok(response) =
                                    serde_json::from_str::<JsonRpcResponse>(&event.data)
                                {
                                    if let Some(id) = response.id {
                                        let mut pending = pending_clone.lock().await;
                                        if let Some(sender) = pending.remove(&id) {
                                            let _ = sender.send(response);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Some(Err(error)) => {
                        warn!(error = %error, "MCP SSE stream error");
                        return;
                    }
                    None => {
                        debug!("MCP SSE stream ended");
                        return;
                    }
                }
            }
        });

        let endpoint = tokio::time::timeout(std::time::Duration::from_secs(30), endpoint_rx)
            .await
            .map_err(|_| ApiError::bad_gateway("timed out waiting for MCP SSE endpoint event"))?
            .map_err(|_| {
                ApiError::bad_gateway("MCP SSE reader task ended before sending endpoint")
            })?;

        let resolved_endpoint = if endpoint.starts_with("http://")
            || endpoint.starts_with("https://")
        {
            endpoint
        } else {
            let base = url::Url::parse(base_url).map_err(|error| {
                ApiError::bad_gateway(format!("invalid MCP SSE base url: {error}"))
            })?;
            base.join(&endpoint)
                .map_err(|error| {
                    ApiError::bad_gateway(format!("failed to resolve MCP SSE endpoint: {error}"))
                })?
                .to_string()
        };

        *post_endpoint.lock().await = resolved_endpoint;

        Ok(Self {
            post_endpoint,
            pending_responses: pending,
            reader_handle,
            client,
        })
    }

    async fn send_request(&self, request: JsonRpcRequest) -> Result<JsonRpcResponse, ApiError> {
        let request_id = request.id;
        let body_bytes = serde_json::to_vec(&request).map_err(ApiError::internal)?;

        let endpoint = self.post_endpoint.lock().await.clone();
        let body = Full::new(Bytes::from(body_bytes));

        let http_request = Request::builder()
            .method("POST")
            .uri(&endpoint)
            .header("content-type", "application/json")
            .body(body)
            .map_err(ApiError::internal)?;

        let (response_tx, response_rx) = tokio::sync::oneshot::channel();
        self.pending_responses
            .lock()
            .await
            .insert(request_id, response_tx);

        match tokio::time::timeout(
            std::time::Duration::from_secs(30),
            self.client.request(http_request),
        )
        .await
        {
            Ok(Ok(_response)) => {}
            Ok(Err(error)) => {
                self.pending_responses.lock().await.remove(&request_id);
                return Err(ApiError::bad_gateway(format!(
                    "MCP SSE POST failed: {error}"
                )));
            }
            Err(_) => {
                self.pending_responses.lock().await.remove(&request_id);
                return Err(ApiError::bad_gateway("MCP SSE POST timed out"));
            }
        }

        let response = tokio::time::timeout(std::time::Duration::from_secs(60), response_rx)
            .await
            .map_err(|_| ApiError::bad_gateway("timed out waiting for MCP SSE response event"))?
            .map_err(|_| ApiError::bad_gateway("MCP SSE response channel dropped"))?;

        Ok(response)
    }

    async fn send_notification(&self, notification: JsonRpcNotification) -> Result<(), ApiError> {
        let body_bytes = serde_json::to_vec(&notification).map_err(ApiError::internal)?;
        let endpoint = self.post_endpoint.lock().await.clone();
        let body = Full::new(Bytes::from(body_bytes));

        let http_request = Request::builder()
            .method("POST")
            .uri(&endpoint)
            .header("content-type", "application/json")
            .body(body)
            .map_err(ApiError::internal)?;

        let _response = tokio::time::timeout(
            std::time::Duration::from_secs(10),
            self.client.request(http_request),
        )
        .await
        .map_err(|_| ApiError::bad_gateway("MCP SSE notification timed out"))?
        .map_err(|error| ApiError::bad_gateway(format!("MCP SSE notification failed: {error}")))?;

        Ok(())
    }
}

// ---------------------------------------------------------------------------
// stdio transport
// ---------------------------------------------------------------------------

struct StdioTransport {
    #[allow(dead_code)]
    child: Child,
    stdin: tokio::io::BufWriter<tokio::process::ChildStdin>,
    pending_responses: Arc<Mutex<HashMap<u64, tokio::sync::oneshot::Sender<JsonRpcResponse>>>>,
    #[allow(dead_code)]
    reader_handle: tokio::task::JoinHandle<()>,
    last_stderr: Arc<Mutex<String>>,
}

impl StdioTransport {
    async fn connect(config: &McpServiceConfig) -> Result<Self, ApiError> {
        let command = config
            .command
            .as_deref()
            .ok_or_else(|| ApiError::bad_request("command is required for stdio MCP transport"))?;

        let args: Vec<String> = config
            .args_json
            .as_deref()
            .and_then(|raw| serde_json::from_str(raw).ok())
            .unwrap_or_default();

        let env_vars: Option<HashMap<String, String>> = config
            .env_json
            .as_deref()
            .and_then(|raw| serde_json::from_str(raw).ok());

        let mut resolved_command = command.to_string();
        
        // On Windows, resolve common commands like npm and npx to their .cmd equivalents
        #[cfg(target_os = "windows")]
        {
            if resolved_command == "npm" {
                resolved_command = "npm.cmd".to_string();
            } else if resolved_command == "npx" {
                resolved_command = "npx.cmd".to_string();
            } else if resolved_command == "node" {
                resolved_command = "node.exe".to_string();
            } else if resolved_command == "python" || resolved_command == "python3" {
                resolved_command = "python.exe".to_string();
            } else if let Ok(path) = which::which(&resolved_command) {
                resolved_command = path.to_string_lossy().to_string();
            }
        }

        let mut cmd = Command::new(&resolved_command);
        cmd.args(&args);
        cmd.stdin(std::process::Stdio::piped());
        cmd.stdout(std::process::Stdio::piped());
        cmd.stderr(std::process::Stdio::piped());

        if let Some(dir) = &config.working_dir {
            cmd.current_dir(dir);
        }

        if let Some(env) = &env_vars {
            for (key, value) in env {
                cmd.env(key, value);
            }
        }

        // Force UTF-8 on Windows
        cmd.env("PYTHONIOENCODING", "utf-8");
        cmd.env("LANG", "en_US.UTF-8");
        cmd.env("LC_ALL", "en_US.UTF-8");

        let mut child = cmd.spawn().map_err(|error| {
            ApiError::bad_gateway(format!(
                "failed to spawn MCP stdio process `{command}`: {error}"
            ))
        })?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| ApiError::bad_gateway("failed to capture MCP stdio process stdin"))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| ApiError::bad_gateway("failed to capture MCP stdio process stdout"))?;
        let stderr = child
            .stderr
            .take()
            .ok_or_else(|| ApiError::bad_gateway("failed to capture MCP stdio process stderr"))?;

        let stderr_buffer = Arc::new(Mutex::new(String::new()));
        let stderr_clone = stderr_buffer.clone();

        tokio::spawn(async move {
            use tokio::io::AsyncReadExt;
            let mut reader = tokio::io::BufReader::new(stderr);
            let mut buf = Vec::new();
            if let Ok(_) = reader.read_to_end(&mut buf).await {
                *stderr_clone.lock().await = String::from_utf8_lossy(&buf).into_owned();
            }
        });

        let pending: Arc<Mutex<HashMap<u64, tokio::sync::oneshot::Sender<JsonRpcResponse>>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let pending_clone = pending.clone();

        let reader_handle = tokio::spawn(async move {
            use tokio::io::AsyncBufReadExt;
            let mut reader = BufReader::new(stdout);
            let mut buf = Vec::new();

            loop {
                buf.clear();
                match reader.read_until(b'\n', &mut buf).await {
                    Ok(0) => {
                        tracing::debug!("MCP stdio process stdout ended");
                        pending_clone.lock().await.clear();
                        return;
                    }
                    Ok(_) => {
                        let line = String::from_utf8_lossy(&buf);
                        if line.trim().is_empty() {
                            continue;
                        }
                        match serde_json::from_str::<JsonRpcResponse>(&line) {
                            Ok(response) => {
                                if let Some(id) = response.id {
                                    let mut pending = pending_clone.lock().await;
                                    if let Some(sender) = pending.remove(&id) {
                                        let _ = sender.send(response);
                                    }
                                }
                            }
                            Err(error) => {
                                warn!(
                                    error = %error,
                                    line = line.trim(),
                                    "failed to parse MCP stdio response line"
                                );
                            }
                        }
                    }
                    Err(error) => {
                        warn!(error = %error, "MCP stdio stdout read error");
                        pending_clone.lock().await.clear();
                        return;
                    }
                }
            }
        });

        Ok(Self {
            child,
            stdin: tokio::io::BufWriter::new(stdin),
            pending_responses: pending,
            reader_handle,
            last_stderr: stderr_buffer,
        })
    }

    async fn send_request(&mut self, request: JsonRpcRequest) -> Result<JsonRpcResponse, ApiError> {
        let request_id = request.id;
        let mut line = serde_json::to_string(&request).map_err(ApiError::internal)?;
        line.push('\n');

        let (response_tx, response_rx) = tokio::sync::oneshot::channel();
        self.pending_responses
            .lock()
            .await
            .insert(request_id, response_tx);

        if let Err(error) = self.stdin.write_all(line.as_bytes()).await {
            self.pending_responses.lock().await.remove(&request_id);
            return Err(ApiError::bad_gateway(format!(
                "failed to write to MCP stdio stdin: {error}"
            )));
        }
        if let Err(error) = self.stdin.flush().await {
            return Err(ApiError::bad_gateway(format!(
                "failed to flush MCP stdio stdin: {error}"
            )));
        }

        let response =
            match tokio::time::timeout(std::time::Duration::from_secs(60), response_rx).await {
                Ok(Ok(response)) => response,
                Ok(Err(_)) => {
                    let err = self.last_stderr.lock().await.clone();
                    let msg = if err.trim().is_empty() {
                        "MCP stdio response channel dropped (process exited)".to_string()
                    } else {
                        format!("MCP stdio process exited. Stderr: {}", err.trim())
                    };
                    return Err(ApiError::bad_gateway(msg));
                }
                Err(_) => {
                    self.pending_responses.lock().await.remove(&request_id);
                    return Err(ApiError::bad_gateway(
                        "timed out waiting for MCP stdio response",
                    ));
                }
            };

        Ok(response)
    }

    async fn send_notification(
        &mut self,
        notification: JsonRpcNotification,
    ) -> Result<(), ApiError> {
        let mut line = serde_json::to_string(&notification).map_err(ApiError::internal)?;
        line.push('\n');

        self.stdin
            .write_all(line.as_bytes())
            .await
            .map_err(|error| {
                ApiError::bad_gateway(format!("failed to write MCP stdio notification: {error}"))
            })?;
        self.stdin.flush().await.map_err(|error| {
            ApiError::bad_gateway(format!("failed to flush MCP stdio notification: {error}"))
        })?;

        Ok(())
    }
}

// ---------------------------------------------------------------------------
// MCP session (high-level protocol)
// ---------------------------------------------------------------------------

pub struct McpSession {
    transport: McpTransportConnection,
    id_gen: RequestIdGenerator,
    #[allow(dead_code)]
    server_info: Option<serde_json::Value>,
}

impl McpSession {
    pub async fn connect(config: &McpServiceConfig) -> Result<Self, ApiError> {
        let transport = match config.transport {
            McpTransport::StreamableHttp => {
                let endpoint = config.endpoint.as_deref().ok_or_else(|| {
                    ApiError::bad_request("endpoint is required for streamable_http MCP transport")
                })?;
                McpTransportConnection::StreamableHttp(StreamableHttpTransport {
                    client: Client::builder(TokioExecutor::new()).build(HttpConnector::new()),
                    endpoint: endpoint.to_string(),
                })
            }
            McpTransport::Sse => {
                let endpoint = config.endpoint.as_deref().ok_or_else(|| {
                    ApiError::bad_request("endpoint is required for SSE MCP transport")
                })?;
                McpTransportConnection::Sse(SseTransport::connect(endpoint).await?)
            }
            McpTransport::Stdio => McpTransportConnection::Stdio(Arc::new(Mutex::new(
                StdioTransport::connect(config).await?,
            ))),
        };

        let mut session = Self {
            transport,
            id_gen: RequestIdGenerator::new(),
            server_info: None,
        };

        session.initialize().await?;
        Ok(session)
    }

    async fn initialize(&mut self) -> Result<serde_json::Value, ApiError> {
        let id = self.id_gen.next();
        let request = JsonRpcRequest {
            jsonrpc: "2.0",
            id,
            method: "initialize".to_string(),
            params: Some(serde_json::json!({
                "protocolVersion": "2025-03-26",
                "capabilities": {},
                "clientInfo": {
                    "name": "ai-service-repository",
                    "version": "0.1.0"
                }
            })),
        };

        let response = self.transport.send_request(request).await?;
        let result = extract_jsonrpc_result(response)?;

        let notification = JsonRpcNotification {
            jsonrpc: "2.0",
            method: "notifications/initialized".to_string(),
            params: None,
        };
        self.transport.send_notification(notification).await?;

        self.server_info = Some(result.clone());
        Ok(result)
    }

    pub async fn list_tools(&mut self) -> Result<Vec<McpListedTool>, ApiError> {
        let mut all_tools = Vec::new();
        let mut cursor: Option<String> = None;

        loop {
            let id = self.id_gen.next();
            let mut params = serde_json::Map::new();
            if let Some(ref cursor_value) = cursor {
                params.insert(
                    "cursor".to_string(),
                    serde_json::Value::String(cursor_value.clone()),
                );
            }

            let request = JsonRpcRequest {
                jsonrpc: "2.0",
                id,
                method: "tools/list".to_string(),
                params: if params.is_empty() {
                    None
                } else {
                    Some(serde_json::Value::Object(params))
                },
            };

            let response = self.transport.send_request(request).await?;
            let result = extract_jsonrpc_result(response)?;

            if let Some(tools_array) = result.get("tools").and_then(|value| value.as_array()) {
                for tool_value in tools_array {
                    let name = tool_value
                        .get("name")
                        .and_then(|value| value.as_str())
                        .unwrap_or("")
                        .to_string();
                    let display_name = tool_value
                        .get("title")
                        .and_then(|value| value.as_str())
                        .unwrap_or(&name)
                        .to_string();
                    let description = tool_value
                        .get("description")
                        .and_then(|value| value.as_str())
                        .unwrap_or("")
                        .to_string();
                    let input_schema = tool_value.get("inputSchema").cloned();

                    all_tools.push(McpListedTool {
                        name,
                        display_name,
                        description,
                        input_schema,
                    });
                }
            }

            cursor = result
                .get("nextCursor")
                .and_then(|value| value.as_str())
                .map(|value| value.to_string());

            if cursor.is_none() {
                break;
            }
        }

        Ok(all_tools)
    }

    pub async fn call_tool(
        &mut self,
        name: &str,
        arguments: serde_json::Value,
        timeout_ms: Option<u64>,
    ) -> Result<McpToolCallResult, ApiError> {
        let id = self.id_gen.next();
        let request = JsonRpcRequest {
            jsonrpc: "2.0",
            id,
            method: "tools/call".to_string(),
            params: Some(serde_json::json!({
                "name": name,
                "arguments": arguments
            })),
        };

        let _timeout = timeout_ms.unwrap_or(60_000);
        let response = self.transport.send_request(request).await?;
        let result = extract_jsonrpc_result(response)?;

        let is_error = result
            .get("isError")
            .and_then(|value| value.as_bool())
            .unwrap_or(false);

        let content_array = result
            .get("content")
            .and_then(|value| value.as_array())
            .cloned()
            .unwrap_or_default();

        let mut content = Vec::new();
        for item in content_array {
            let content_type = item
                .get("type")
                .and_then(|value| value.as_str())
                .unwrap_or("text")
                .to_string();
            let text = item
                .get("text")
                .and_then(|value| value.as_str())
                .map(|value| value.to_string());
            let resource = item.get("resource").cloned();

            content.push(McpContent {
                content_type,
                text,
                resource,
            });
        }

        Ok(McpToolCallResult { content, is_error })
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn extract_jsonrpc_result(response: JsonRpcResponse) -> Result<serde_json::Value, ApiError> {
    if let Some(error) = response.error {
        return Err(ApiError::bad_gateway(format!(
            "MCP server returned error: {}",
            error.message
        )));
    }
    response
        .result
        .ok_or_else(|| ApiError::bad_gateway("MCP server returned neither result nor error"))
}

fn parse_jsonrpc_response_str(raw: &str) -> Result<JsonRpcResponse, ApiError> {
    serde_json::from_str::<JsonRpcResponse>(raw).map_err(|error| {
        ApiError::bad_gateway(format!("failed to parse MCP JSON-RPC response: {error}"))
    })
}

fn parse_sse_response_for_jsonrpc(sse_text: &str) -> Result<JsonRpcResponse, ApiError> {
    for event in parse_sse_events(sse_text) {
        if event.event_type.as_deref() == Some("message") || event.event_type.is_none() {
            if !event.data.is_empty() {
                if let Ok(response) = serde_json::from_str::<JsonRpcResponse>(&event.data) {
                    return Ok(response);
                }
            }
        }
    }
    Err(ApiError::bad_gateway(
        "no JSON-RPC response found in MCP SSE stream",
    ))
}

struct SseEvent {
    event_type: Option<String>,
    data: String,
}

fn parse_sse_events(text: &str) -> Vec<SseEvent> {
    let mut events = Vec::new();
    let mut current_event: Option<String> = None;
    let mut current_data = String::new();

    for line in text.lines() {
        if line.is_empty() {
            if !current_data.is_empty() {
                events.push(SseEvent {
                    event_type: current_event.take(),
                    data: current_data.clone(),
                });
                current_data.clear();
            }
            continue;
        }

        if let Some(value) = line.strip_prefix("event:") {
            current_event = Some(value.trim().to_string());
        } else if let Some(value) = line.strip_prefix("data:") {
            if !current_data.is_empty() {
                current_data.push('\n');
            }
            current_data.push_str(value.trim());
        }
    }

    if !current_data.is_empty() {
        events.push(SseEvent {
            event_type: current_event.take(),
            data: current_data,
        });
    }

    events
}
