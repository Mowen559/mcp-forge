use ai_service_repository_core::{
    HttpMethod, HttpServiceConfig, HttpToolConfig, ServiceDefinition, ToolDefinition,
};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method};
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::{Request, Uri};
use hyper_util::{
    client::legacy::{connect::HttpConnector, Client},
    rt::TokioExecutor,
};
use serde::{Deserialize, Serialize};
use tracing::warn;
use url::Url;

use crate::types::ApiError;

#[derive(Debug, Deserialize, Serialize)]
pub struct InvokeToolRequest {
    #[serde(default)]
    pub path_params: serde_json::Value,
    #[serde(default)]
    pub query: serde_json::Value,
    #[serde(default)]
    pub headers: serde_json::Value,
    #[serde(default)]
    pub body: Option<serde_json::Value>,
    pub timeout_ms: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct InvokeToolResponse {
    pub tool_name: String,
    pub service_name: String,
    pub request: HttpInvocationRequestPayload,
    pub response: HttpInvocationResponsePayload,
}

#[derive(Debug, Serialize)]
pub struct HttpInvocationRequestPayload {
    pub url: String,
    pub method: HttpMethod,
    pub headers: serde_json::Value,
    pub body: Option<serde_json::Value>,
}

#[derive(Debug, Serialize)]
pub struct HttpInvocationResponsePayload {
    pub status: u16,
    pub headers: serde_json::Value,
    pub body: serde_json::Value,
    pub extracted: Option<serde_json::Value>,
}

pub async fn invoke_http_tool_runtime(
    service: &ServiceDefinition,
    tool: &ToolDefinition,
    service_config: &HttpServiceConfig,
    tool_config: &HttpToolConfig,
    request: InvokeToolRequest,
) -> Result<InvokeToolResponse, ApiError> {
    validate_invoke_tool_request(&request)?;

    let resolved_path = interpolate_path(&tool_config.path, &request.path_params)?;
    let mut url = compose_url(&service_config.base_url, &resolved_path)?;
    apply_query_parameters(&mut url, &request.query)?;

    let effective_timeout_ms = request
        .timeout_ms
        .map(|value| value as i64)
        .or(service_config.default_timeout_ms)
        .unwrap_or(30_000);
    if !(1..=300_000).contains(&effective_timeout_ms) {
        return Err(ApiError::bad_request(
            "timeout_ms must be between 1 and 300000",
        ));
    }

    let effective_headers = merge_headers(
        service_config.default_headers_json.as_deref(),
        &request.headers,
        request.body.is_some(),
    )?;
    let request_headers_json = header_map_to_json(&effective_headers);

    let connector = HttpConnector::new();
    let client: Client<HttpConnector, Full<Bytes>> =
        Client::builder(TokioExecutor::new()).build(connector);

    let request_body = match request.body.clone() {
        Some(body) => Full::new(Bytes::from(
            serde_json::to_vec(&body).map_err(ApiError::internal)?,
        )),
        None => Full::new(Bytes::new()),
    };

    let mut request_builder = Request::builder()
        .method(to_http_method(&tool_config.method))
        .uri(to_uri(&url)?);
    if let Some(headers_mut) = request_builder.headers_mut() {
        headers_mut.extend(effective_headers.clone());
    }
    let outbound_request = request_builder
        .body(request_body)
        .map_err(ApiError::internal)?;

    let raw_response = tokio::time::timeout(
        std::time::Duration::from_millis(effective_timeout_ms as u64),
        client.request(outbound_request),
    )
    .await
    .map_err(|_| ApiError::bad_gateway("upstream http request timed out"))?
    .map_err(|error| {
        warn!(
            tool_name = tool.tool_name,
            service_name = service.name,
            error = %error,
            "http tool invocation failed"
        );
        ApiError::bad_gateway(format!("failed to invoke upstream http service: {error}"))
    })?;

    let status = raw_response.status().as_u16();
    let response_headers = headers_to_json(raw_response.headers());
    let response_bytes = raw_response
        .into_body()
        .collect()
        .await
        .map_err(|error| {
            ApiError::bad_gateway(format!("failed to read upstream response body: {error}"))
        })?
        .to_bytes();
    let response_body = parse_http_response_body(&response_bytes);
    let extracted = match &tool_config.response_extract_path {
        Some(path) if !path.trim().is_empty() => {
            Some(extract_json_path(&response_body, path).ok_or_else(|| {
                ApiError::bad_gateway(format!(
                    "response_extract_path `{path}` did not match the upstream response body"
                ))
            })?)
        }
        _ => None,
    };

    Ok(InvokeToolResponse {
        tool_name: tool.tool_name.clone(),
        service_name: service.name.clone(),
        request: HttpInvocationRequestPayload {
            url: url.to_string(),
            method: tool_config.method.clone(),
            headers: request_headers_json,
            body: request.body,
        },
        response: HttpInvocationResponsePayload {
            status,
            headers: response_headers,
            body: response_body,
            extracted,
        },
    })
}

pub fn parse_json_field(value: Option<String>) -> serde_json::Value {
    match value {
        Some(raw) => serde_json::from_str::<serde_json::Value>(&raw)
            .unwrap_or_else(|_| serde_json::json!({ "raw": raw })),
        None => serde_json::json!({}),
    }
}

fn validate_invoke_tool_request(request: &InvokeToolRequest) -> Result<(), ApiError> {
    ensure_json_object("path_params", &request.path_params)?;
    ensure_json_object("query", &request.query)?;
    ensure_json_object("headers", &request.headers)?;
    Ok(())
}

fn ensure_json_object(field_name: &str, value: &serde_json::Value) -> Result<(), ApiError> {
    if matches!(value, serde_json::Value::Object(_)) {
        Ok(())
    } else {
        Err(ApiError::bad_request(format!(
            "{field_name} must be a JSON object"
        )))
    }
}

fn interpolate_path(template: &str, path_params: &serde_json::Value) -> Result<String, ApiError> {
    let mut resolved = template.to_string();
    let params = path_params
        .as_object()
        .ok_or_else(|| ApiError::bad_request("path_params must be a JSON object"))?;

    for (key, value) in params {
        let placeholder = format!("{{{key}}}");
        let replacement = json_scalar_to_string(value).ok_or_else(|| {
            ApiError::bad_request(format!("path_params.{key} must be a scalar value"))
        })?;
        resolved = resolved.replace(&placeholder, &replacement);
    }

    if resolved.contains('{') || resolved.contains('}') {
        return Err(ApiError::bad_request(format!(
            "path `{template}` contains unresolved path parameters"
        )));
    }

    Ok(resolved)
}

fn compose_url(base_url: &str, path: &str) -> Result<Url, ApiError> {
    let base = base_url.trim_end_matches('/');
    let suffix = path.trim_start_matches('/');
    let full_url = format!("{base}/{suffix}");
    Url::parse(&full_url).map_err(|error| {
        ApiError::bad_request(format!("invalid composed url `{full_url}`: {error}"))
    })
}

fn apply_query_parameters(url: &mut Url, query: &serde_json::Value) -> Result<(), ApiError> {
    let query_map = query
        .as_object()
        .ok_or_else(|| ApiError::bad_request("query must be a JSON object"))?;
    if query_map.is_empty() {
        return Ok(());
    }

    let mut pairs = url.query_pairs_mut();
    for (key, value) in query_map {
        append_query_value(&mut pairs, key, value)?;
    }
    drop(pairs);
    Ok(())
}

fn append_query_value(
    pairs: &mut url::form_urlencoded::Serializer<'_, url::UrlQuery<'_>>,
    key: &str,
    value: &serde_json::Value,
) -> Result<(), ApiError> {
    match value {
        serde_json::Value::Null => Ok(()),
        serde_json::Value::Array(values) => {
            for item in values {
                let rendered = json_scalar_to_string(item).ok_or_else(|| {
                    ApiError::bad_request(format!("query.{key} array items must be scalar values"))
                })?;
                pairs.append_pair(key, &rendered);
            }
            Ok(())
        }
        _ => {
            let rendered = json_scalar_to_string(value).ok_or_else(|| {
                ApiError::bad_request(format!("query.{key} must be a scalar or scalar array"))
            })?;
            pairs.append_pair(key, &rendered);
            Ok(())
        }
    }
}

fn to_uri(url: &Url) -> Result<Uri, ApiError> {
    url.as_str()
        .parse::<Uri>()
        .map_err(|error| ApiError::bad_request(format!("invalid request uri `{url}`: {error}")))
}

fn merge_headers(
    default_headers_json: Option<&str>,
    request_headers: &serde_json::Value,
    include_json_content_type: bool,
) -> Result<HeaderMap, ApiError> {
    let mut headers = HeaderMap::new();

    if let Some(raw) = default_headers_json {
        let parsed: serde_json::Value = serde_json::from_str(raw).map_err(|error| {
            ApiError::bad_request(format!("default_headers_json is not valid JSON: {error}"))
        })?;
        extend_header_map(&mut headers, &parsed, "default_headers_json")?;
    }

    extend_header_map(&mut headers, request_headers, "headers")?;

    if include_json_content_type && !headers.contains_key(HeaderName::from_static("content-type")) {
        headers.insert(
            HeaderName::from_static("content-type"),
            HeaderValue::from_static("application/json"),
        );
    }

    Ok(headers)
}

fn extend_header_map(
    headers: &mut HeaderMap,
    source: &serde_json::Value,
    field_name: &str,
) -> Result<(), ApiError> {
    let values = source
        .as_object()
        .ok_or_else(|| ApiError::bad_request(format!("{field_name} must be a JSON object")))?;

    for (key, value) in values {
        let Some(rendered) = json_scalar_to_string(value) else {
            return Err(ApiError::bad_request(format!(
                "{field_name}.{key} must be a scalar value"
            )));
        };
        let header_name = HeaderName::from_bytes(key.as_bytes()).map_err(|error| {
            ApiError::bad_request(format!("invalid header name `{key}`: {error}"))
        })?;
        let header_value = HeaderValue::from_str(&rendered).map_err(|error| {
            ApiError::bad_request(format!("invalid header value for `{key}`: {error}"))
        })?;
        headers.insert(header_name, header_value);
    }

    Ok(())
}

fn header_map_to_json(headers: &HeaderMap) -> serde_json::Value {
    let mut payload = serde_json::Map::new();
    for (key, value) in headers {
        let rendered = value.to_str().unwrap_or_default().to_string();
        payload.insert(key.to_string(), serde_json::Value::String(rendered));
    }
    serde_json::Value::Object(payload)
}

fn headers_to_json(headers: &HeaderMap) -> serde_json::Value {
    header_map_to_json(headers)
}

fn parse_http_response_body(bytes: &[u8]) -> serde_json::Value {
    if bytes.is_empty() {
        return serde_json::Value::Null;
    }

    match serde_json::from_slice::<serde_json::Value>(bytes) {
        Ok(value) => value,
        Err(_) => serde_json::Value::String(String::from_utf8_lossy(bytes).to_string()),
    }
}

fn extract_json_path(value: &serde_json::Value, path: &str) -> Option<serde_json::Value> {
    let mut current = value;
    for segment in path.split('.').filter(|segment| !segment.trim().is_empty()) {
        if let Ok(index) = segment.parse::<usize>() {
            current = current.get(index)?;
        } else {
            current = current.get(segment)?;
        }
    }
    Some(current.clone())
}

fn json_scalar_to_string(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::Null => None,
        serde_json::Value::Bool(inner) => Some(inner.to_string()),
        serde_json::Value::Number(inner) => Some(inner.to_string()),
        serde_json::Value::String(inner) => Some(inner.clone()),
        _ => None,
    }
}

fn to_http_method(method: &HttpMethod) -> Method {
    match method {
        HttpMethod::Get => Method::GET,
        HttpMethod::Post => Method::POST,
        HttpMethod::Put => Method::PUT,
        HttpMethod::Patch => Method::PATCH,
        HttpMethod::Delete => Method::DELETE,
    }
}
