use std::{
    collections::{HashMap, HashSet},
    fs,
};

use ai_service_repository_core::{
    HttpMethod, HttpServiceConfig, HttpToolConfig, OpenApiSourceType, ServiceDefinition,
    ToolDefinition, ToolStatus,
};
use axum::http::Method;
use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::Request;
use hyper_util::{
    client::legacy::{connect::HttpConnector, Client},
    rt::TokioExecutor,
};
use serde::Serialize;
use url::Url;
use uuid::Uuid;

use crate::types::ApiError;

#[derive(Debug, Serialize)]
pub struct HttpImportPayload {
    pub service_id: String,
    pub service_name: String,
    pub source_type: OpenApiSourceType,
    pub source_value: Option<String>,
    pub created_count: usize,
    pub updated_count: usize,
    pub imported_tools: Vec<ImportedToolPayload>,
}

#[derive(Debug, Serialize)]
pub struct ImportedToolPayload {
    pub tool_id: String,
    pub tool_name: String,
    pub method: HttpMethod,
    pub path: String,
}

pub struct OpenApiImportPlan {
    pub tools: Vec<ImportedToolDraft>,
}

pub struct ImportedToolDraft {
    pub tool: ToolDefinition,
    pub http_config: HttpToolConfig,
}

pub async fn load_openapi_source(
    service_config: &HttpServiceConfig,
) -> Result<serde_json::Value, ApiError> {
    match service_config.openapi_source_type {
        OpenApiSourceType::File => {
            let path = service_config
                .openapi_source_value
                .as_deref()
                .ok_or_else(|| {
                    ApiError::bad_request("openapi_source_value is required for file source")
                })?;
            let content = fs::read_to_string(path).map_err(ApiError::internal)?;
            parse_openapi_document(&content, path)
        }
        OpenApiSourceType::Url => {
            let url = service_config
                .openapi_source_value
                .as_deref()
                .ok_or_else(|| {
                    ApiError::bad_request("openapi_source_value is required for url source")
                })?;
            let body = fetch_openapi_url(url).await?;
            parse_openapi_document(&body, url)
        }
        OpenApiSourceType::None => Err(ApiError::bad_request(
            "openapi_source_type must be url or file to import an OpenAPI document",
        )),
    }
}

pub fn build_openapi_import_plan(
    service: &ServiceDefinition,
    service_config: &HttpServiceConfig,
    document: &serde_json::Value,
) -> Result<OpenApiImportPlan, ApiError> {
    let paths = document
        .get("paths")
        .and_then(|value| value.as_object())
        .ok_or_else(|| ApiError::bad_request("OpenAPI document is missing `paths` object"))?;
    let mut drafts = Vec::new();
    let mut used_names = HashSet::new();

    for (path, path_item) in paths {
        let Some(path_object) = path_item.as_object() else {
            continue;
        };

        for (method_name, method) in supported_openapi_methods() {
            let Some(operation) = path_object
                .get(method_name)
                .and_then(|value| value.as_object())
            else {
                continue;
            };

            let tool_name = resolve_import_tool_name(
                operation,
                &service.name,
                method_name,
                path,
                &mut used_names,
            );
            let display_name = operation
                .get("summary")
                .and_then(|value| value.as_str())
                .filter(|value| !value.trim().is_empty())
                .unwrap_or(&tool_name)
                .trim()
                .to_string();
            let description = operation
                .get("description")
                .and_then(|value| value.as_str())
                .or_else(|| operation.get("summary").and_then(|value| value.as_str()))
                .unwrap_or("Imported from OpenAPI")
                .trim()
                .to_string();

            let tool_id = format!("tool-{}", Uuid::new_v4().simple());
            let (query_schema_json, header_schema_json) =
                build_parameter_schemas(path_object.get("parameters"), operation.get("parameters"));
            let body_schema_json = build_request_body_schema(operation.get("requestBody"));

            drafts.push(ImportedToolDraft {
                tool: ToolDefinition {
                    id: tool_id.clone(),
                    service_id: service.id.clone(),
                    tool_name,
                    display_name,
                    description,
                    status: ToolStatus::Active,
                    adapter_kind: Some("http_endpoint".to_string()),
                    timeout_ms: None,
                    input_schema_id: None,
                    output_schema_id: None,
                    tags: vec![],
                },
                http_config: HttpToolConfig {
                    tool_id,
                    path: path.clone(),
                    method: method.clone(),
                    query_schema_json,
                    header_schema_json,
                    body_schema_json,
                    response_extract_path: None,
                    response_schema_json: None,
                },
            });
        }
    }

    if drafts.is_empty() {
        return Err(ApiError::bad_request(format!(
            "no supported HTTP operations were found in the OpenAPI source for service `{}`",
            service_config.service_id
        )));
    }

    Ok(OpenApiImportPlan { tools: drafts })
}

fn parse_openapi_document(raw: &str, source_label: &str) -> Result<serde_json::Value, ApiError> {
    serde_json::from_str::<serde_json::Value>(raw).map_err(|error| {
        ApiError::bad_request(format!(
            "failed to parse OpenAPI source `{source_label}` as JSON: {error}"
        ))
    })
}

async fn fetch_openapi_url(url: &str) -> Result<String, ApiError> {
    let parsed_url = Url::parse(url)
        .map_err(|error| ApiError::bad_request(format!("invalid OpenAPI url `{url}`: {error}")))?;
    let connector = HttpConnector::new();
    let client: Client<HttpConnector, Full<Bytes>> =
        Client::builder(TokioExecutor::new()).build(connector);
    let request = Request::builder()
        .method(Method::GET)
        .uri(to_uri(&parsed_url)?)
        .body(Full::new(Bytes::new()))
        .map_err(ApiError::internal)?;
    let response =
        tokio::time::timeout(std::time::Duration::from_secs(30), client.request(request))
            .await
            .map_err(|_| ApiError::bad_gateway("OpenAPI url fetch timed out"))?
            .map_err(|error| {
                ApiError::bad_gateway(format!("failed to fetch OpenAPI url: {error}"))
            })?;

    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .map_err(|error| {
            ApiError::bad_gateway(format!("failed to read OpenAPI url body: {error}"))
        })?
        .to_bytes();
    if !status.is_success() {
        return Err(ApiError::bad_gateway(format!(
            "OpenAPI url returned non-success status {status}"
        )));
    }
    String::from_utf8(bytes.to_vec()).map_err(|error| {
        ApiError::bad_gateway(format!("OpenAPI url body is not valid UTF-8: {error}"))
    })
}

fn supported_openapi_methods() -> [(&'static str, HttpMethod); 5] {
    [
        ("get", HttpMethod::Get),
        ("post", HttpMethod::Post),
        ("put", HttpMethod::Put),
        ("patch", HttpMethod::Patch),
        ("delete", HttpMethod::Delete),
    ]
}

fn resolve_import_tool_name(
    operation: &serde_json::Map<String, serde_json::Value>,
    service_name: &str,
    method_name: &str,
    path: &str,
    used_names: &mut HashSet<String>,
) -> String {
    let preferred = operation
        .get("operationId")
        .and_then(|value| value.as_str())
        .map(sanitize_tool_name)
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| sanitize_tool_name(&format!("{service_name}_{method_name}_{path}")));

    let base_candidate = if preferred.is_empty() {
        "imported_tool".to_string()
    } else {
        preferred
    };
    let mut candidate = base_candidate.clone();
    let mut index = 2usize;
    while !used_names.insert(candidate.clone()) {
        candidate = format!("{base_candidate}_{index}");
        index += 1;
    }
    candidate
}

fn sanitize_tool_name(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    let mut previous_is_separator = false;
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() {
            output.push(ch.to_ascii_lowercase());
            previous_is_separator = false;
        } else if !previous_is_separator {
            output.push('_');
            previous_is_separator = true;
        }
    }
    output.trim_matches('_').to_string()
}

fn build_parameter_schemas(
    path_parameters: Option<&serde_json::Value>,
    operation_parameters: Option<&serde_json::Value>,
) -> (Option<String>, Option<String>) {
    let mut grouped: HashMap<&'static str, serde_json::Map<String, serde_json::Value>> =
        HashMap::new();
    let mut required: HashMap<&'static str, Vec<String>> = HashMap::new();

    for source in [path_parameters, operation_parameters]
        .into_iter()
        .flatten()
    {
        let Some(parameters) = source.as_array() else {
            continue;
        };
        for parameter in parameters {
            let Some(parameter_object) = parameter.as_object() else {
                continue;
            };
            let Some(name) = parameter_object
                .get("name")
                .and_then(|value| value.as_str())
            else {
                continue;
            };
            let location = parameter_object
                .get("in")
                .and_then(|value| value.as_str())
                .unwrap_or_default();
            let bucket = match location {
                "query" => "query",
                "header" => "header",
                _ => continue,
            };
            let schema = parameter_object
                .get("schema")
                .cloned()
                .unwrap_or_else(|| serde_json::json!({ "type": "string" }));
            grouped
                .entry(bucket)
                .or_default()
                .insert(name.to_string(), schema);
            if parameter_object
                .get("required")
                .and_then(|value| value.as_bool())
                .unwrap_or(false)
            {
                required.entry(bucket).or_default().push(name.to_string());
            }
        }
    }

    (
        build_object_schema_json(grouped.get("query"), required.get("query")),
        build_object_schema_json(grouped.get("header"), required.get("header")),
    )
}

fn build_object_schema_json(
    properties: Option<&serde_json::Map<String, serde_json::Value>>,
    required: Option<&Vec<String>>,
) -> Option<String> {
    let properties = properties?;
    if properties.is_empty() {
        return None;
    }

    let mut schema = serde_json::Map::new();
    schema.insert(
        "type".to_string(),
        serde_json::Value::String("object".to_string()),
    );
    schema.insert(
        "properties".to_string(),
        serde_json::Value::Object(properties.clone()),
    );
    if let Some(required_fields) = required.filter(|items| !items.is_empty()) {
        schema.insert("required".to_string(), serde_json::json!(required_fields));
    }
    Some(serde_json::Value::Object(schema).to_string())
}

fn build_request_body_schema(request_body: Option<&serde_json::Value>) -> Option<String> {
    let request_body = request_body?.as_object()?;
    let content = request_body.get("content")?.as_object()?;
    let preferred = content
        .get("application/json")
        .and_then(|value| value.get("schema"))
        .cloned()
        .or_else(|| {
            content
                .values()
                .find_map(|entry| entry.get("schema").cloned())
        })?;
    Some(preferred.to_string())
}

fn to_uri(url: &Url) -> Result<hyper::Uri, ApiError> {
    url.as_str()
        .parse::<hyper::Uri>()
        .map_err(|error| ApiError::bad_request(format!("invalid request uri `{url}`: {error}")))
}
