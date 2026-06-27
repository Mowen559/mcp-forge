use ai_service_repository_core::{
    AuthConfig, AuthType, ConnectorExportSnapshot, EnvironmentScope, GrpcServiceConfig,
    HttpMethod, HttpRegistrationMode, HttpServiceConfig, HttpToolConfig, McpServiceConfig,
    McpServiceMode, McpToolConfig, McpTransport, OpenApiSourceType, RunnerNodeDefinition,
    RunnerNodeStatus, RunnerNodeType, RuntimeInstanceDefinition, RuntimeInstanceStatus,
    RuntimeSpecDefinition, SchemaRecord, ServiceDefinition, ServiceStatus, ServiceType,
    SkillServiceConfig, SkillSource, ToolDefinition, ToolStatus,
};
use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use crate::types::ApiError;

pub fn load_services(connection: &Connection) -> Result<Vec<ServiceDefinition>, ApiError> {
    let mut statement = connection
        .prepare(
            "select id, tenant_id, project_id, environment, service_type, name, display_name, description, status, category, tags_json, version,
                    owner_subject_type, owner_subject_id, deleted_at
             from airepo_services
             where deleted_at is null
             order by name asc",
        )
        .map_err(ApiError::internal)?;
    let rows = statement
        .query_map([], map_service_row)
        .map_err(ApiError::internal)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(ApiError::internal)
}

pub fn load_all_tools(connection: &Connection) -> Result<Vec<ToolDefinition>, ApiError> {
    let mut statement = connection
        .prepare(
            "select id, service_id, tool_name, display_name, description, status,
                    adapter_kind, timeout_ms, input_schema_id, output_schema_id, tags_json
             from airepo_tools
             order by tool_name asc",
        )
        .map_err(ApiError::internal)?;
    let rows = statement
        .query_map([], map_tool_row)
        .map_err(ApiError::internal)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(ApiError::internal)
}

pub fn load_tools_for_service(
    connection: &Connection,
    service_id: &str,
) -> Result<Vec<ToolDefinition>, ApiError> {
    let mut statement = connection
        .prepare(
            "select id, service_id, tool_name, display_name, description, status,
                    adapter_kind, timeout_ms, input_schema_id, output_schema_id, tags_json
             from airepo_tools
             where service_id = ?1
             order by tool_name asc",
        )
        .map_err(ApiError::internal)?;
    let rows = statement
        .query_map([service_id], map_tool_row)
        .map_err(ApiError::internal)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(ApiError::internal)
}

pub fn find_service_by_id(
    connection: &Connection,
    service_id: &str,
) -> Result<Option<ServiceDefinition>, ApiError> {
    connection
        .query_row(
            "select id, tenant_id, project_id, environment, service_type, name, display_name, description, status, category, tags_json, version,
                    owner_subject_type, owner_subject_id, deleted_at
             from airepo_services
             where id = ?1",
            [service_id],
            map_service_row,
        )
        .optional()
        .map_err(ApiError::internal)
}

pub fn find_service_by_scope_name(
    connection: &Connection,
    tenant_id: &str,
    project_id: Option<&str>,
    environment: Option<&str>,
    name: &str,
) -> Result<Option<ServiceDefinition>, ApiError> {
    connection
        .query_row(
            "select id, tenant_id, project_id, environment, service_type, name, display_name, description, status, category, tags_json, version,
                    owner_subject_type, owner_subject_id, deleted_at
             from airepo_services
             where tenant_id = ?1
               and ifnull(project_id, '') = ifnull(?2, '')
               and ifnull(environment, '') = ifnull(?3, '')
               and lower(name) = lower(?4)",
            params![tenant_id, project_id, environment, name],
            map_service_row,
        )
        .optional()
        .map_err(ApiError::internal)
}

pub fn hard_delete_service_by_id(
    connection: &Connection,
    service_id: &str,
) -> Result<(), ApiError> {
    // Delete associated tools first (due to foreign key constraints)
    connection
        .execute("delete from airepo_tools where service_id = ?1", [service_id])
        .map_err(ApiError::internal)?;
    // Delete associated configs
    connection
        .execute("delete from airepo_service_http_configs where service_id = ?1", [service_id])
        .map_err(ApiError::internal)?;
    connection
        .execute("delete from airepo_service_mcp_configs where service_id = ?1", [service_id])
        .map_err(ApiError::internal)?;
    connection
        .execute("delete from airepo_service_skill_configs where service_id = ?1", [service_id])
        .map_err(ApiError::internal)?;
    connection
        .execute("delete from airepo_service_grpc_configs where service_id = ?1", [service_id])
        .map_err(ApiError::internal)?;
    // Delete the service itself
    connection
        .execute("delete from airepo_services where id = ?1", [service_id])
        .map_err(ApiError::internal)?;
    Ok(())
}

pub fn soft_delete_service_by_id(
    connection: &Connection,
    service_id: &str,
) -> Result<(), ApiError> {
    connection
        .execute("update airepo_services set deleted_at = current_timestamp where id = ?1", [service_id])
        .map_err(ApiError::internal)?;
    Ok(())
}

pub fn restore_service_by_id(
    connection: &Connection,
    service_id: &str,
) -> Result<(), ApiError> {
    connection
        .execute("update airepo_services set deleted_at = null where id = ?1", [service_id])
        .map_err(ApiError::internal)?;
    Ok(())
}

pub fn load_deleted_services(connection: &Connection) -> Result<Vec<ServiceDefinition>, ApiError> {
    let mut statement = connection
        .prepare(
            "select id, tenant_id, project_id, environment, service_type, name, display_name, description, status, category, tags_json, version,
                    owner_subject_type, owner_subject_id, deleted_at
             from airepo_services
             where deleted_at is not null
             order by deleted_at desc",
        )
        .map_err(ApiError::internal)?;
    let rows = statement
        .query_map([], map_service_row)
        .map_err(ApiError::internal)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(ApiError::internal)
}

pub fn find_tool_by_name(
    connection: &Connection,
    tool_name: &str,
) -> Result<Option<ToolDefinition>, ApiError> {
    connection
        .query_row(
            "select id, service_id, tool_name, display_name, description, status,
                    adapter_kind, timeout_ms, input_schema_id, output_schema_id, tags_json
             from airepo_tools
             where tool_name = ?1",
            [tool_name],
            map_tool_row,
        )
        .optional()
        .map_err(ApiError::internal)
}

pub fn find_tool_by_service_name(
    connection: &Connection,
    service_id: &str,
    tool_name: &str,
) -> Result<Option<ToolDefinition>, ApiError> {
    connection
        .query_row(
            "select id, service_id, tool_name, display_name, description, status,
                    adapter_kind, timeout_ms, input_schema_id, output_schema_id
             from airepo_tools
             where service_id = ?1 and lower(tool_name) = lower(?2)",
            params![service_id, tool_name],
            map_tool_row,
        )
        .optional()
        .map_err(ApiError::internal)
}

pub fn find_http_service_config(
    connection: &Connection,
    service_id: &str,
) -> Result<Option<HttpServiceConfig>, ApiError> {
    connection
        .query_row(
            "select service_id, base_url, registration_mode, openapi_source_type, openapi_source_value,
                    default_headers_json, default_timeout_ms, auth_config_id
             from airepo_service_http_configs
             where service_id = ?1",
            [service_id],
            map_http_service_config_row,
        )
        .optional()
        .map_err(ApiError::internal)
}

pub fn find_http_tool_config(
    connection: &Connection,
    tool_id: &str,
) -> Result<Option<HttpToolConfig>, ApiError> {
    connection
        .query_row(
            "select tool_id, path, method, query_schema_json, header_schema_json, body_schema_json, response_extract_path, response_schema_json
             from airepo_tool_http_configs
             where tool_id = ?1",
            [tool_id],
            map_http_tool_config_row,
        )
        .optional()
        .map_err(ApiError::internal)
}

pub fn update_tool_record(
    connection: &Connection,
    tool_id: &str,
    draft: &ToolDefinition,
) -> Result<(), ApiError> {
    let tags_json = serde_json::to_string(&draft.tags).unwrap_or_else(|_| "[]".to_string());
    connection
        .execute(
            "update airepo_tools
             set display_name = ?2,
                 description = ?3,
                 status = ?4,
                 adapter_kind = ?5,
                 timeout_ms = ?6,
                 tags_json = ?7,
                 updated_at = current_timestamp
             where id = ?1",
            params![
                tool_id,
                draft.display_name,
                draft.description,
                encode_tool_status(&draft.status),
                draft.adapter_kind,
                draft.timeout_ms.map(|v| v as i64),
                tags_json,
            ],
        )
        .map(|_| ())
        .map_err(ApiError::internal)
}

pub fn update_tool_tags(
    connection: &Connection,
    tool_id: &str,
    tags: &[String],
) -> Result<(), ApiError> {
    let tags_json = serde_json::to_string(tags).unwrap_or_else(|_| "[]".to_string());
    connection
        .execute(
            "update airepo_tools
             set tags_json = ?2,
                 updated_at = current_timestamp
             where id = ?1",
            params![tool_id, tags_json],
        )
        .map(|_| ())
        .map_err(ApiError::internal)
}

pub fn update_service_tags(
    connection: &Connection,
    service_id: &str,
    tags: &[String],
) -> Result<(), ApiError> {
    let tags_json = serde_json::to_string(tags).unwrap_or_else(|_| "[]".to_string());
    connection
        .execute(
            "update airepo_services
             set tags_json = ?2,
                 updated_at = current_timestamp
             where id = ?1",
            params![service_id, tags_json],
        )
        .map(|_| ())
        .map_err(ApiError::internal)
}

pub fn insert_service_record(
    connection: &Connection,
    service: &ServiceDefinition,
) -> Result<(), ApiError> {
    let tags_json = serde_json::to_string(&service.tags).unwrap_or_else(|_| "[]".to_string());
    connection
        .execute(
            "insert into airepo_services
              (id, tenant_id, project_id, environment, service_type, name, display_name, description, status, category, tags_json, version,
               owner_subject_type, owner_subject_id)
             values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                service.id,
                service.scope.tenant_id,
                service.scope.project_id,
                service.scope.environment,
                encode_service_type(&service.service_type),
                service.name,
                service.display_name,
                service.description,
                encode_service_status(&service.status),
                service.category,
                tags_json,
                service.version,
                service.owner_subject_type,
                service.owner_subject_id,
            ],
        )
        .map(|_| ())
        .map_err(ApiError::internal)
}

pub fn upsert_http_service_config_record(
    connection: &Connection,
    config: &HttpServiceConfig,
) -> Result<(), ApiError> {
    connection
        .execute(
            "insert into airepo_service_http_configs
              (service_id, base_url, registration_mode, openapi_source_type, openapi_source_value, default_headers_json, default_timeout_ms, auth_config_id, updated_at)
             values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, current_timestamp)
             on conflict(service_id) do update set
               base_url = excluded.base_url,
               registration_mode = excluded.registration_mode,
               openapi_source_type = excluded.openapi_source_type,
               openapi_source_value = excluded.openapi_source_value,
               default_headers_json = excluded.default_headers_json,
               default_timeout_ms = excluded.default_timeout_ms,
               auth_config_id = excluded.auth_config_id,
               updated_at = current_timestamp",
            params![
                config.service_id,
                config.base_url,
                encode_http_registration_mode(&config.registration_mode),
                encode_openapi_source_type(&config.openapi_source_type),
                config.openapi_source_value,
                config.default_headers_json,
                config.default_timeout_ms,
                config.auth_config_id,
            ],
        )
        .map(|_| ())
        .map_err(ApiError::internal)
}

pub fn upsert_http_tool_config_record(
    connection: &Connection,
    config: &HttpToolConfig,
) -> Result<(), ApiError> {
    connection
        .execute(
            "insert into airepo_tool_http_configs
              (tool_id, path, method, query_schema_json, header_schema_json, body_schema_json, response_extract_path, response_schema_json, updated_at)
             values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, current_timestamp)
             on conflict(tool_id) do update set
               path = excluded.path,
               method = excluded.method,
               query_schema_json = excluded.query_schema_json,
               header_schema_json = excluded.header_schema_json,
               body_schema_json = excluded.body_schema_json,
               response_extract_path = excluded.response_extract_path,
               response_schema_json = excluded.response_schema_json,
               updated_at = current_timestamp",
            params![
                config.tool_id,
                config.path,
                encode_http_method(&config.method),
                config.query_schema_json,
                config.header_schema_json,
                config.body_schema_json,
                config.response_extract_path,
                config.response_schema_json,
            ],
        )
        .map(|_| ())
        .map_err(ApiError::internal)
}

pub fn insert_tool_record(connection: &Connection, tool: &ToolDefinition) -> Result<(), ApiError> {
    let tags_json = serde_json::to_string(&tool.tags).unwrap_or_else(|_| "[]".to_string());
    connection
        .execute(
            "insert into airepo_tools
              (id, service_id, tool_name, display_name, description, status, adapter_kind, timeout_ms, input_schema_id, output_schema_id, tags_json)
             values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                tool.id,
                tool.service_id,
                tool.tool_name,
                tool.display_name,
                tool.description,
                encode_tool_status(&tool.status),
                tool.adapter_kind,
                tool.timeout_ms.map(|v| v as i64),
                tool.input_schema_id,
                tool.output_schema_id,
                tags_json,
            ],
        )
        .map(|_| ())
        .map_err(ApiError::internal)
}

pub fn insert_invocation_record(
    connection: &Connection,
    service_id: &str,
    tool_id: &str,
    request_snapshot: &str,
    response_snapshot: Option<&str>,
    success: bool,
    error_code: Option<&str>,
    duration_ms: Option<i64>,
) -> Result<(), ApiError> {
    connection
        .execute(
            "insert into airepo_invocation_records
              (id, trace_id, service_id, tool_id, invoker_subject_type, invoker_subject_id, request_snapshot, response_snapshot, success, error_code, duration_ms)
             values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                format!("inv-{}", Uuid::new_v4().simple()),
                Uuid::new_v4().to_string(),
                service_id,
                tool_id,
                "user",
                Option::<&str>::None,
                request_snapshot,
                response_snapshot,
                if success { 1 } else { 0 },
                error_code,
                duration_ms,
            ],
        )
        .map(|_| ())
        .map_err(ApiError::internal)
}

pub fn ensure_service_exists(connection: &Connection, service_id: &str) -> Result<(), ApiError> {
    let exists: Option<String> = connection
        .query_row(
            "select id from airepo_services where id = ?1",
            [service_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(ApiError::internal)?;
    if exists.is_some() {
        Ok(())
    } else {
        Err(ApiError::not_found(format!(
            "service `{service_id}` was not found"
        )))
    }
}

pub fn require_service(
    connection: &Connection,
    service_id: &str,
) -> Result<ServiceDefinition, ApiError> {
    find_service_by_id(connection, service_id)?
        .ok_or_else(|| ApiError::not_found(format!("service `{service_id}` was not found")))
}

pub fn require_tool(connection: &Connection, tool_id: &str) -> Result<ToolDefinition, ApiError> {
    connection
        .query_row(
            "select id, service_id, tool_name, display_name, description, status,
                    adapter_kind, timeout_ms, input_schema_id, output_schema_id, tags_json
             from airepo_tools
             where id = ?1",
            [tool_id],
            map_tool_row,
        )
        .optional()
        .map_err(ApiError::internal)?
        .ok_or_else(|| ApiError::not_found(format!("tool `{tool_id}` was not found")))
}

fn map_service_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ServiceDefinition> {
    let tags_json: Option<String> = row.get(10)?;
    let tags: Vec<String> = tags_json
        .as_deref()
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    Ok(ServiceDefinition {
        id: row.get(0)?,
        scope: EnvironmentScope {
            tenant_id: row.get(1)?,
            project_id: row.get(2)?,
            environment: row.get(3)?,
        },
        service_type: decode_service_type(&row.get::<_, String>(4)?),
        name: row.get(5)?,
        display_name: row.get(6)?,
        description: row.get(7)?,
        status: decode_service_status(&row.get::<_, String>(8)?),
        category: row.get(9)?,
        tags,
        version: row.get(11)?,
        owner_subject_type: row.get(12)?,
        owner_subject_id: row.get(13)?,
        deleted_at: row.get(14)?,
    })
}

fn map_tool_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ToolDefinition> {
    let timeout_ms_raw: Option<i64> = row.get(7)?;
    let tags_json: Option<String> = row.get(10)?;
    let tags: Vec<String> = tags_json
        .as_deref()
        .and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default();
    Ok(ToolDefinition {
        id: row.get(0)?,
        service_id: row.get(1)?,
        tool_name: row.get(2)?,
        display_name: row.get(3)?,
        description: row.get(4)?,
        status: decode_tool_status(&row.get::<_, String>(5)?),
        adapter_kind: row.get(6)?,
        timeout_ms: timeout_ms_raw.map(|v| v as u64),
        input_schema_id: row.get(8)?,
        output_schema_id: row.get(9)?,
        tags,
    })
}

fn map_http_service_config_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<HttpServiceConfig> {
    Ok(HttpServiceConfig {
        service_id: row.get(0)?,
        base_url: row.get(1)?,
        registration_mode: decode_http_registration_mode(&row.get::<_, String>(2)?),
        openapi_source_type: decode_openapi_source_type(&row.get::<_, String>(3)?),
        openapi_source_value: row.get(4)?,
        default_headers_json: row.get(5)?,
        default_timeout_ms: row.get(6)?,
        auth_config_id: row.get(7)?,
    })
}

fn map_http_tool_config_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<HttpToolConfig> {
    Ok(HttpToolConfig {
        tool_id: row.get(0)?,
        path: row.get(1)?,
        method: decode_http_method(&row.get::<_, String>(2)?),
        query_schema_json: row.get(3)?,
        header_schema_json: row.get(4)?,
        body_schema_json: row.get(5)?,
        response_extract_path: row.get(6)?,
        response_schema_json: row.get(7)?,
    })
}

// ---------------------------------------------------------------------------
// Auth configs
// ---------------------------------------------------------------------------

pub fn find_auth_config(
    connection: &Connection,
    service_id: &str,
) -> Result<Option<AuthConfig>, ApiError> {
    connection
        .query_row(
            "select id, service_id, auth_type, config_json
             from airepo_auth_configs
             where service_id = ?1",
            [service_id],
            map_auth_config_row,
        )
        .optional()
        .map_err(ApiError::internal)
}

pub fn upsert_auth_config(
    connection: &Connection,
    config: &AuthConfig,
) -> Result<(), ApiError> {
    connection
        .execute(
            "insert into airepo_auth_configs
              (id, service_id, auth_type, config_json, updated_at)
             values (?1, ?2, ?3, ?4, current_timestamp)
             on conflict(service_id) do update set
               auth_type = excluded.auth_type,
               config_json = excluded.config_json,
               updated_at = current_timestamp",
            params![
                config.id,
                config.service_id,
                encode_auth_type(&config.auth_type),
                config.config_json,
            ],
        )
        .map(|_| ())
        .map_err(ApiError::internal)
}

pub fn delete_auth_config(
    connection: &Connection,
    service_id: &str,
) -> Result<(), ApiError> {
    connection
        .execute(
            "delete from airepo_auth_configs where service_id = ?1",
            [service_id],
        )
        .map(|_| ())
        .map_err(ApiError::internal)
}

fn map_auth_config_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<AuthConfig> {
    Ok(AuthConfig {
        id: row.get(0)?,
        service_id: row.get(1)?,
        auth_type: decode_auth_type(&row.get::<_, String>(2)?),
        config_json: row.get(3)?,
    })
}

fn encode_auth_type(value: &AuthType) -> &'static str {
    match value {
        AuthType::None => "none",
        AuthType::ApiKey => "api_key",
        AuthType::BearerToken => "bearer_token",
        AuthType::OAuth2 => "oauth2",
        AuthType::BasicAuth => "basic_auth",
        AuthType::CustomHeader => "custom_header",
        AuthType::EnvVarRef => "env_var_ref",
    }
}

fn decode_auth_type(value: &str) -> AuthType {
    match value {
        "api_key" => AuthType::ApiKey,
        "bearer_token" => AuthType::BearerToken,
        "oauth2" => AuthType::OAuth2,
        "basic_auth" => AuthType::BasicAuth,
        "custom_header" => AuthType::CustomHeader,
        "env_var_ref" => AuthType::EnvVarRef,
        _ => AuthType::None,
    }
}

// ---------------------------------------------------------------------------
// Skill configs
// ---------------------------------------------------------------------------

pub fn find_skill_config(
    connection: &Connection,
    service_id: &str,
) -> Result<Option<SkillServiceConfig>, ApiError> {
    connection
        .query_row(
            "select service_id, source_type, git_url, git_ref, package_name, package_manager, entry_point, params_schema_json, local_dir
             from airepo_service_skill_configs
             where service_id = ?1",
            [service_id],
            map_skill_config_row,
        )
        .optional()
        .map_err(ApiError::internal)
}

pub fn upsert_skill_config(
    connection: &Connection,
    config: &SkillServiceConfig,
) -> Result<(), ApiError> {
    connection
        .execute(
            "insert into airepo_service_skill_configs
              (service_id, source_type, git_url, git_ref, package_name, package_manager, entry_point, params_schema_json, local_dir, updated_at)
             values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, current_timestamp)
             on conflict(service_id) do update set
               source_type = excluded.source_type,
               git_url = excluded.git_url,
               git_ref = excluded.git_ref,
               package_name = excluded.package_name,
               package_manager = excluded.package_manager,
               entry_point = excluded.entry_point,
               params_schema_json = excluded.params_schema_json,
               local_dir = excluded.local_dir,
               updated_at = current_timestamp",
            params![
                config.service_id,
                encode_skill_source(&config.source_type),
                config.git_url,
                config.git_ref,
                config.package_name,
                config.package_manager,
                config.entry_point,
                config.params_schema_json,
                config.local_dir,
            ],
        )
        .map(|_| ())
        .map_err(ApiError::internal)
}

fn map_skill_config_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SkillServiceConfig> {
    Ok(SkillServiceConfig {
        service_id: row.get(0)?,
        source_type: decode_skill_source(&row.get::<_, String>(1)?),
        git_url: row.get(2)?,
        git_ref: row.get(3)?,
        package_name: row.get(4)?,
        package_manager: row.get(5)?,
        entry_point: row.get(6)?,
        params_schema_json: row.get(7)?,
        local_dir: row.get(8)?,
    })
}

fn encode_skill_source(value: &SkillSource) -> &'static str {
    match value {
        SkillSource::GitRepo => "git_repo",
        SkillSource::NpmPackage => "npm_package",
        SkillSource::PipPackage => "pip_package",
        SkillSource::LocalDir => "local_dir",
    }
}

fn decode_skill_source(value: &str) -> SkillSource {
    match value {
        "npm_package" => SkillSource::NpmPackage,
        "pip_package" => SkillSource::PipPackage,
        "local_dir" => SkillSource::LocalDir,
        _ => SkillSource::GitRepo,
    }
}

// ---------------------------------------------------------------------------
// gRPC configs
// ---------------------------------------------------------------------------

pub fn find_grpc_config(
    connection: &Connection,
    service_id: &str,
) -> Result<Option<GrpcServiceConfig>, ApiError> {
    connection
        .query_row(
            "select service_id, proto_file, service_name, method_name, request_schema_json, response_schema_json, endpoint
             from airepo_service_grpc_configs
             where service_id = ?1",
            [service_id],
            map_grpc_config_row,
        )
        .optional()
        .map_err(ApiError::internal)
}

pub fn upsert_grpc_config(
    connection: &Connection,
    config: &GrpcServiceConfig,
) -> Result<(), ApiError> {
    connection
        .execute(
            "insert into airepo_service_grpc_configs
              (service_id, proto_file, service_name, method_name, request_schema_json, response_schema_json, endpoint, updated_at)
             values (?1, ?2, ?3, ?4, ?5, ?6, ?7, current_timestamp)
             on conflict(service_id) do update set
               proto_file = excluded.proto_file,
               service_name = excluded.service_name,
               method_name = excluded.method_name,
               request_schema_json = excluded.request_schema_json,
               response_schema_json = excluded.response_schema_json,
               endpoint = excluded.endpoint,
               updated_at = current_timestamp",
            params![
                config.service_id,
                config.proto_file,
                config.service_name,
                config.method_name,
                config.request_schema_json,
                config.response_schema_json,
                config.endpoint,
            ],
        )
        .map(|_| ())
        .map_err(ApiError::internal)
}

fn map_grpc_config_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<GrpcServiceConfig> {
    Ok(GrpcServiceConfig {
        service_id: row.get(0)?,
        proto_file: row.get(1)?,
        service_name: row.get(2)?,
        method_name: row.get(3)?,
        request_schema_json: row.get(4)?,
        response_schema_json: row.get(5)?,
        endpoint: row.get(6)?,
    })
}

fn encode_service_type(value: &ServiceType) -> &'static str {
    match value {
        ServiceType::Http => "http",
        ServiceType::Mcp => "mcp",
        ServiceType::Skills => "skills",
        ServiceType::Grpc => "grpc",
    }
}

fn decode_service_type(value: &str) -> ServiceType {
    match value {
        "mcp" => ServiceType::Mcp,
        "skills" => ServiceType::Skills,
        "grpc" => ServiceType::Grpc,
        _ => ServiceType::Http,
    }
}

fn encode_service_status(value: &ServiceStatus) -> &'static str {
    match value {
        ServiceStatus::Draft => "draft",
        ServiceStatus::Active => "active",
        ServiceStatus::Disabled => "disabled",
    }
}

fn decode_service_status(value: &str) -> ServiceStatus {
    match value {
        "draft" => ServiceStatus::Draft,
        "disabled" => ServiceStatus::Disabled,
        _ => ServiceStatus::Active,
    }
}

fn encode_tool_status(value: &ToolStatus) -> &'static str {
    match value {
        ToolStatus::Draft => "draft",
        ToolStatus::Active => "active",
        ToolStatus::Disabled => "disabled",
    }
}

fn decode_tool_status(value: &str) -> ToolStatus {
    match value {
        "draft" => ToolStatus::Draft,
        "disabled" => ToolStatus::Disabled,
        _ => ToolStatus::Active,
    }
}

fn encode_http_registration_mode(value: &HttpRegistrationMode) -> &'static str {
    match value {
        HttpRegistrationMode::Manual => "manual",
        HttpRegistrationMode::OpenapiImport => "openapi_import",
    }
}

fn decode_http_registration_mode(value: &str) -> HttpRegistrationMode {
    match value {
        "openapi_import" => HttpRegistrationMode::OpenapiImport,
        _ => HttpRegistrationMode::Manual,
    }
}

fn encode_openapi_source_type(value: &OpenApiSourceType) -> &'static str {
    match value {
        OpenApiSourceType::None => "none",
        OpenApiSourceType::Url => "url",
        OpenApiSourceType::File => "file",
    }
}

fn decode_openapi_source_type(value: &str) -> OpenApiSourceType {
    match value {
        "url" => OpenApiSourceType::Url,
        "file" => OpenApiSourceType::File,
        _ => OpenApiSourceType::None,
    }
}

fn encode_http_method(value: &HttpMethod) -> &'static str {
    match value {
        HttpMethod::Get => "GET",
        HttpMethod::Post => "POST",
        HttpMethod::Put => "PUT",
        HttpMethod::Patch => "PATCH",
        HttpMethod::Delete => "DELETE",
    }
}

fn decode_http_method(value: &str) -> HttpMethod {
    match value {
        "POST" => HttpMethod::Post,
        "PUT" => HttpMethod::Put,
        "PATCH" => HttpMethod::Patch,
        "DELETE" => HttpMethod::Delete,
        _ => HttpMethod::Get,
    }
}

// ---------------------------------------------------------------------------
// MCP service config
// ---------------------------------------------------------------------------

pub fn find_mcp_service_config(
    connection: &Connection,
    service_id: &str,
) -> Result<Option<McpServiceConfig>, ApiError> {
    connection
        .query_row(
            "select service_id, mode, transport, endpoint, command, args_json, env_json,
                    working_dir, default_timeout_ms, runner_node_id, initialize_policy, sync_policy,
                    source_type, package_name, git_url, git_ref
             from airepo_service_mcp_configs
             where service_id = ?1",
            [service_id],
            map_mcp_service_config_row,
        )
        .optional()
        .map_err(ApiError::internal)
}

pub fn upsert_mcp_service_config_record(
    connection: &Connection,
    config: &McpServiceConfig,
) -> Result<(), ApiError> {
    connection
        .execute(
            "insert into airepo_service_mcp_configs
              (service_id, mode, transport, endpoint, command, args_json, env_json,
               working_dir, default_timeout_ms, runner_node_id, initialize_policy, sync_policy,
               source_type, package_name, git_url, git_ref, updated_at)
             values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, current_timestamp)
             on conflict(service_id) do update set
               mode = excluded.mode,
               transport = excluded.transport,
               endpoint = excluded.endpoint,
               command = excluded.command,
               args_json = excluded.args_json,
               env_json = excluded.env_json,
               working_dir = excluded.working_dir,
               default_timeout_ms = excluded.default_timeout_ms,
               runner_node_id = excluded.runner_node_id,
               initialize_policy = excluded.initialize_policy,
               sync_policy = excluded.sync_policy,
               source_type = excluded.source_type,
               package_name = excluded.package_name,
               git_url = excluded.git_url,
               git_ref = excluded.git_ref,
               updated_at = current_timestamp",
            params![
                config.service_id,
                encode_mcp_service_mode(&config.mode),
                encode_mcp_transport(&config.transport),
                config.endpoint,
                config.command,
                config.args_json,
                config.env_json,
                config.working_dir,
                config.default_timeout_ms.map(|v| v as i64),
                config.runner_node_id,
                config.initialize_policy,
                config.sync_policy,
                config.source_type,
                config.package_name,
                config.git_url,
                config.git_ref,
            ],
        )
        .map(|_| ())
        .map_err(ApiError::internal)
}

// ---------------------------------------------------------------------------
// MCP tool config
// ---------------------------------------------------------------------------

pub fn find_mcp_tool_config(
    connection: &Connection,
    tool_id: &str,
) -> Result<Option<McpToolConfig>, ApiError> {
    connection
        .query_row(
            "select tool_id, remote_tool_name, mcp_input_schema_json, last_synced_at, sync_source_hash
             from airepo_tool_mcp_configs
             where tool_id = ?1",
            [tool_id],
            map_mcp_tool_config_row,
        )
        .optional()
        .map_err(ApiError::internal)
}

pub fn upsert_mcp_tool_config_record(
    connection: &Connection,
    config: &McpToolConfig,
) -> Result<(), ApiError> {
    connection
        .execute(
            "insert into airepo_tool_mcp_configs
              (tool_id, remote_tool_name, mcp_input_schema_json, last_synced_at, sync_source_hash, updated_at)
             values (?1, ?2, ?3, ?4, ?5, current_timestamp)
             on conflict(tool_id) do update set
               remote_tool_name = excluded.remote_tool_name,
               mcp_input_schema_json = excluded.mcp_input_schema_json,
               last_synced_at = excluded.last_synced_at,
               sync_source_hash = excluded.sync_source_hash,
               updated_at = current_timestamp",
            params![
                config.tool_id,
                config.remote_tool_name,
                config.mcp_input_schema_json,
                config.last_synced_at,
                config.sync_source_hash,
            ],
        )
        .map(|_| ())
        .map_err(ApiError::internal)
}

#[allow(dead_code)]
pub fn load_mcp_tool_configs_for_service(
    connection: &Connection,
    service_id: &str,
) -> Result<Vec<(ToolDefinition, McpToolConfig)>, ApiError> {
    let mut statement = connection
        .prepare(
            "select t.id, t.service_id, t.tool_name, t.display_name, t.description, t.status,
                    m.tool_id, m.remote_tool_name, m.mcp_input_schema_json, m.last_synced_at, m.sync_source_hash
             from airepo_tools t
             inner join airepo_tool_mcp_configs m on m.tool_id = t.id
             where t.service_id = ?1
             order by t.tool_name asc",
        )
        .map_err(ApiError::internal)?;
    let rows = statement
        .query_map([service_id], |row| {
            let tool = map_tool_row(row)?;
            let mcp_config = McpToolConfig {
                tool_id: row.get(6)?,
                remote_tool_name: row.get(7)?,
                mcp_input_schema_json: row.get(8)?,
                last_synced_at: row.get(9)?,
                sync_source_hash: row.get(10)?,
            };
            Ok((tool, mcp_config))
        })
        .map_err(ApiError::internal)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(ApiError::internal)
}

pub fn delete_tools_by_service_id(
    connection: &Connection,
    service_id: &str,
) -> Result<usize, ApiError> {
    let mut statement = connection
        .prepare("select id from airepo_tools where service_id = ?1")
        .map_err(ApiError::internal)?;
    let rows = statement
        .query_map([service_id], |row| row.get::<_, String>(0))
        .map_err(ApiError::internal)?;
    let mut tool_ids = Vec::new();
    for row in rows {
        tool_ids.push(row.map_err(ApiError::internal)?);
    }

    let mut removed = 0usize;
    for tool_id in &tool_ids {
        connection
            .execute(
                "delete from airepo_tool_mcp_configs where tool_id = ?1",
                [tool_id],
            )
            .map_err(ApiError::internal)?;
        connection
            .execute(
                "delete from airepo_tool_http_configs where tool_id = ?1",
                [tool_id],
            )
            .map_err(ApiError::internal)?;
        removed += connection
            .execute("delete from airepo_tools where id = ?1", [tool_id])
            .map_err(ApiError::internal)?;
    }
    Ok(removed)
}

pub fn delete_tool(
    connection: &Connection,
    tool_id: &str,
) -> Result<(), ApiError> {
    connection
        .execute(
            "delete from airepo_tool_mcp_configs where tool_id = ?1",
            [tool_id],
        )
        .map_err(ApiError::internal)?;
    connection
        .execute(
            "delete from airepo_tool_http_configs where tool_id = ?1",
            [tool_id],
        )
        .map_err(ApiError::internal)?;
    connection
        .execute("delete from airepo_tools where id = ?1", [tool_id])
        .map_err(ApiError::internal)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// MCP row mappers
// ---------------------------------------------------------------------------

fn map_mcp_service_config_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<McpServiceConfig> {
    Ok(McpServiceConfig {
        service_id: row.get(0)?,
        mode: decode_mcp_service_mode(&row.get::<_, String>(1)?),
        transport: decode_mcp_transport(&row.get::<_, String>(2)?),
        endpoint: row.get(3)?,
        command: row.get(4)?,
        args_json: row.get(5)?,
        env_json: row.get(6)?,
        working_dir: row.get(7)?,
        default_timeout_ms: row.get(8)?,
        runner_node_id: row.get(9)?,
        initialize_policy: row.get(10)?,
        sync_policy: row.get(11)?,
        source_type: row.get(12)?,
        package_name: row.get(13)?,
        git_url: row.get(14)?,
        git_ref: row.get(15)?,
    })
}

fn map_mcp_tool_config_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<McpToolConfig> {
    Ok(McpToolConfig {
        tool_id: row.get(0)?,
        remote_tool_name: row.get(1)?,
        mcp_input_schema_json: row.get(2)?,
        last_synced_at: row.get(3)?,
        sync_source_hash: row.get(4)?,
    })
}

// ---------------------------------------------------------------------------
// MCP encode / decode
// ---------------------------------------------------------------------------

fn encode_mcp_transport(value: &McpTransport) -> &'static str {
    match value {
        McpTransport::Stdio => "stdio",
        McpTransport::Sse => "sse",
        McpTransport::StreamableHttp => "streamable_http",
    }
}

fn decode_mcp_transport(value: &str) -> McpTransport {
    match value {
        "sse" => McpTransport::Sse,
        "streamable_http" => McpTransport::StreamableHttp,
        _ => McpTransport::Stdio,
    }
}

fn encode_mcp_service_mode(value: &McpServiceMode) -> &'static str {
    match value {
        McpServiceMode::External => "external",
        McpServiceMode::ManagedLocal => "managed_local",
        McpServiceMode::ManagedRemote => "managed_remote",
    }
}

fn decode_mcp_service_mode(value: &str) -> McpServiceMode {
    match value {
        "managed_local" => McpServiceMode::ManagedLocal,
        "managed_remote" => McpServiceMode::ManagedRemote,
        _ => McpServiceMode::External,
    }
}

// ---------------------------------------------------------------------------
// Runner nodes
// ---------------------------------------------------------------------------

pub fn register_runner_node(
    connection: &Connection,
    node: &RunnerNodeDefinition,
) -> Result<(), ApiError> {
    connection
        .execute(
            "insert into airepo_runner_nodes
              (id, node_name, node_type, host_label, base_url, status, capabilities_json, last_seen_version)
             values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             on conflict(node_name) do update set
               base_url = excluded.base_url,
               status = excluded.status,
               capabilities_json = excluded.capabilities_json,
               last_seen_version = excluded.last_seen_version,
               updated_at = current_timestamp",
            params![
                node.id,
                node.node_name,
                encode_runner_node_type(&node.node_type),
                node.host_label,
                node.base_url,
                encode_runner_node_status(&node.status),
                node.capabilities_json,
                node.last_seen_version,
            ],
        )
        .map(|_| ())
        .map_err(ApiError::internal)
}

pub fn find_runner_node_by_id(
    connection: &Connection,
    runner_node_id: &str,
) -> Result<Option<RunnerNodeDefinition>, ApiError> {
    connection
        .query_row(
            "select id, node_name, node_type, host_label, base_url, status,
                    capabilities_json, last_heartbeat_at, last_seen_version
             from airepo_runner_nodes
             where id = ?1",
            [runner_node_id],
            map_runner_node_row,
        )
        .optional()
        .map_err(ApiError::internal)
}

pub fn find_runner_node_by_name(
    connection: &Connection,
    node_name: &str,
) -> Result<Option<RunnerNodeDefinition>, ApiError> {
    connection
        .query_row(
            "select id, node_name, node_type, host_label, base_url, status,
                    capabilities_json, last_heartbeat_at, last_seen_version
             from airepo_runner_nodes
             where node_name = ?1",
            [node_name],
            map_runner_node_row,
        )
        .optional()
        .map_err(ApiError::internal)
}

pub fn load_runner_nodes(connection: &Connection) -> Result<Vec<RunnerNodeDefinition>, ApiError> {
    let mut statement = connection
        .prepare(
            "select id, node_name, node_type, host_label, base_url, status,
                    capabilities_json, last_heartbeat_at, last_seen_version
             from airepo_runner_nodes
             order by node_name asc",
        )
        .map_err(ApiError::internal)?;
    let rows = statement
        .query_map([], map_runner_node_row)
        .map_err(ApiError::internal)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(ApiError::internal)
}

pub fn update_runner_heartbeat(
    connection: &Connection,
    runner_node_id: &str,
    _active_instances: usize,
    runner_version: Option<&str>,
) -> Result<(), ApiError> {
    connection
        .execute(
            "update airepo_runner_nodes
             set last_heartbeat_at = current_timestamp,
                 last_seen_version = coalesce(?2, last_seen_version),
                 status = 'online',
                 updated_at = current_timestamp
             where id = ?1",
            params![runner_node_id, runner_version],
        )
        .map(|_| ())
        .map_err(ApiError::internal)
}

#[allow(dead_code)]
pub fn update_runner_node_status(
    connection: &Connection,
    runner_node_id: &str,
    status: &RunnerNodeStatus,
) -> Result<(), ApiError> {
    connection
        .execute(
            "update airepo_runner_nodes
             set status = ?2, updated_at = current_timestamp
             where id = ?1",
            params![runner_node_id, encode_runner_node_status(status)],
        )
        .map(|_| ())
        .map_err(ApiError::internal)
}

// ---------------------------------------------------------------------------
// Runtime specs
// ---------------------------------------------------------------------------

pub fn upsert_runtime_spec(
    connection: &Connection,
    spec: &RuntimeSpecDefinition,
) -> Result<(), ApiError> {
    connection
        .execute(
            "insert into airepo_runtime_specs
              (id, service_id, runner_node_id, command, args_json, env_json, working_dir,
               transport, endpoint_hint, healthcheck_type, healthcheck_config_json, launch_mode,
               restart_policy, startup_timeout_ms, shutdown_timeout_ms)
             values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
             on conflict(id) do update set
               command = excluded.command,
               args_json = excluded.args_json,
               env_json = excluded.env_json,
               working_dir = excluded.working_dir,
               transport = excluded.transport,
               endpoint_hint = excluded.endpoint_hint,
               healthcheck_type = excluded.healthcheck_type,
               healthcheck_config_json = excluded.healthcheck_config_json,
               launch_mode = excluded.launch_mode,
               restart_policy = excluded.restart_policy,
               startup_timeout_ms = excluded.startup_timeout_ms,
               shutdown_timeout_ms = excluded.shutdown_timeout_ms,
               updated_at = current_timestamp",
            params![
                spec.id,
                spec.service_id,
                spec.runner_node_id,
                spec.command,
                spec.args_json,
                spec.env_json,
                spec.working_dir,
                encode_mcp_transport(&spec.transport),
                spec.endpoint_hint,
                spec.healthcheck_type,
                spec.healthcheck_config_json,
                spec.launch_mode,
                spec.restart_policy,
                spec.startup_timeout_ms,
                spec.shutdown_timeout_ms,
            ],
        )
        .map(|_| ())
        .map_err(ApiError::internal)
}

#[allow(dead_code)]
pub fn find_runtime_spec_by_id(
    connection: &Connection,
    spec_id: &str,
) -> Result<Option<RuntimeSpecDefinition>, ApiError> {
    connection
        .query_row(
            "select id, service_id, runner_node_id, command, args_json, env_json, working_dir,
                    transport, endpoint_hint, healthcheck_type, healthcheck_config_json, launch_mode,
                    restart_policy, startup_timeout_ms, shutdown_timeout_ms
             from airepo_runtime_specs
             where id = ?1",
            [spec_id],
            map_runtime_spec_row,
        )
        .optional()
        .map_err(ApiError::internal)
}

#[allow(dead_code)]
pub fn find_runtime_spec_by_service(
    connection: &Connection,
    service_id: &str,
) -> Result<Option<RuntimeSpecDefinition>, ApiError> {
    connection
        .query_row(
            "select id, service_id, runner_node_id, command, args_json, env_json, working_dir,
                    transport, endpoint_hint, healthcheck_type, healthcheck_config_json, launch_mode,
                    restart_policy, startup_timeout_ms, shutdown_timeout_ms
             from airepo_runtime_specs
             where service_id = ?1
             order by created_at desc
             limit 1",
            [service_id],
            map_runtime_spec_row,
        )
        .optional()
        .map_err(ApiError::internal)
}

// ---------------------------------------------------------------------------
// Runtime instances
// ---------------------------------------------------------------------------

pub fn insert_runtime_instance(
    connection: &Connection,
    instance: &RuntimeInstanceDefinition,
) -> Result<(), ApiError> {
    connection
        .execute(
            "insert into airepo_runtime_instances
              (id, runtime_spec_id, service_id, runner_node_id, status, process_ref,
               resolved_endpoint, started_at, last_error, metadata_json)
             values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                instance.id,
                instance.runtime_spec_id,
                instance.service_id,
                instance.runner_node_id,
                encode_runtime_instance_status(&instance.status),
                instance.process_ref,
                instance.resolved_endpoint,
                instance.started_at,
                instance.last_error,
                instance.metadata_json,
            ],
        )
        .map(|_| ())
        .map_err(ApiError::internal)
}

pub fn update_runtime_instance_status(
    connection: &Connection,
    instance_id: &str,
    status: &RuntimeInstanceStatus,
    resolved_endpoint: Option<&str>,
    last_error: Option<&str>,
) -> Result<(), ApiError> {
    connection
        .execute(
            "update airepo_runtime_instances
             set status = ?2,
                 resolved_endpoint = coalesce(?3, resolved_endpoint),
                 last_error = ?4,
                 updated_at = current_timestamp
             where id = ?1",
            params![
                instance_id,
                encode_runtime_instance_status(status),
                resolved_endpoint,
                last_error,
            ],
        )
        .map(|_| ())
        .map_err(ApiError::internal)
}

pub fn find_runtime_instance_by_id(
    connection: &Connection,
    instance_id: &str,
) -> Result<Option<RuntimeInstanceDefinition>, ApiError> {
    connection
        .query_row(
            "select id, runtime_spec_id, service_id, runner_node_id, status, process_ref,
                    resolved_endpoint, started_at, last_heartbeat_at, last_error, metadata_json
             from airepo_runtime_instances
             where id = ?1",
            [instance_id],
            map_runtime_instance_row,
        )
        .optional()
        .map_err(ApiError::internal)
}

pub fn load_runtime_instances_for_service(
    connection: &Connection,
    service_id: &str,
) -> Result<Vec<RuntimeInstanceDefinition>, ApiError> {
    let mut statement = connection
        .prepare(
            "select id, runtime_spec_id, service_id, runner_node_id, status, process_ref,
                    resolved_endpoint, started_at, last_heartbeat_at, last_error, metadata_json
             from airepo_runtime_instances
             where service_id = ?1
             order by created_at desc",
        )
        .map_err(ApiError::internal)?;
    let rows = statement
        .query_map([service_id], map_runtime_instance_row)
        .map_err(ApiError::internal)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(ApiError::internal)
}

pub fn find_active_instance_for_service(
    connection: &Connection,
    service_id: &str,
) -> Result<Option<RuntimeInstanceDefinition>, ApiError> {
    connection
        .query_row(
            "select id, runtime_spec_id, service_id, runner_node_id, status, process_ref,
                    resolved_endpoint, started_at, last_heartbeat_at, last_error, metadata_json
             from airepo_runtime_instances
             where service_id = ?1 and status in ('starting', 'running', 'degraded')
             order by created_at desc
             limit 1",
            [service_id],
            map_runtime_instance_row,
        )
        .optional()
        .map_err(ApiError::internal)
}

pub fn delete_runtime_instances_for_service(
    connection: &Connection,
    service_id: &str,
) -> Result<(), ApiError> {
    let mut statement = connection
        .prepare("delete from airepo_runtime_instances where service_id = ?1")
        .map_err(ApiError::internal)?;
    statement.execute([service_id]).map_err(ApiError::internal)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Runner row mappers
// ---------------------------------------------------------------------------

fn map_runner_node_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<RunnerNodeDefinition> {
    Ok(RunnerNodeDefinition {
        id: row.get(0)?,
        node_name: row.get(1)?,
        node_type: decode_runner_node_type(&row.get::<_, String>(2)?),
        host_label: row.get(3)?,
        base_url: row.get(4)?,
        status: decode_runner_node_status(&row.get::<_, String>(5)?),
        capabilities_json: row.get(6)?,
        last_heartbeat_at: row.get(7)?,
        last_seen_version: row.get(8)?,
    })
}

#[allow(dead_code)]
fn map_runtime_spec_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<RuntimeSpecDefinition> {
    Ok(RuntimeSpecDefinition {
        id: row.get(0)?,
        service_id: row.get(1)?,
        runner_node_id: row.get(2)?,
        command: row.get(3)?,
        args_json: row.get(4)?,
        env_json: row.get(5)?,
        working_dir: row.get(6)?,
        transport: decode_mcp_transport(&row.get::<_, String>(7)?),
        endpoint_hint: row.get(8)?,
        healthcheck_type: row.get(9)?,
        healthcheck_config_json: row.get(10)?,
        launch_mode: row.get(11)?,
        restart_policy: row.get(12)?,
        startup_timeout_ms: row.get(13)?,
        shutdown_timeout_ms: row.get(14)?,
    })
}

fn map_runtime_instance_row(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<RuntimeInstanceDefinition> {
    Ok(RuntimeInstanceDefinition {
        id: row.get(0)?,
        runtime_spec_id: row.get(1)?,
        service_id: row.get(2)?,
        runner_node_id: row.get(3)?,
        status: decode_runtime_instance_status(&row.get::<_, String>(4)?),
        process_ref: row.get(5)?,
        resolved_endpoint: row.get(6)?,
        started_at: row.get(7)?,
        last_heartbeat_at: row.get(8)?,
        last_error: row.get(9)?,
        metadata_json: row.get(10)?,
    })
}

// ---------------------------------------------------------------------------
// Runner encode / decode
// ---------------------------------------------------------------------------

fn encode_runner_node_type(value: &RunnerNodeType) -> &'static str {
    match value {
        RunnerNodeType::Local => "local",
        RunnerNodeType::Remote => "remote",
    }
}

fn decode_runner_node_type(value: &str) -> RunnerNodeType {
    match value {
        "remote" => RunnerNodeType::Remote,
        _ => RunnerNodeType::Local,
    }
}

fn encode_runner_node_status(value: &RunnerNodeStatus) -> &'static str {
    match value {
        RunnerNodeStatus::Online => "online",
        RunnerNodeStatus::Offline => "offline",
        RunnerNodeStatus::Degraded => "degraded",
    }
}

fn decode_runner_node_status(value: &str) -> RunnerNodeStatus {
    match value {
        "offline" => RunnerNodeStatus::Offline,
        "degraded" => RunnerNodeStatus::Degraded,
        _ => RunnerNodeStatus::Online,
    }
}

fn encode_runtime_instance_status(value: &RuntimeInstanceStatus) -> &'static str {
    match value {
        RuntimeInstanceStatus::Pending => "pending",
        RuntimeInstanceStatus::Starting => "starting",
        RuntimeInstanceStatus::Running => "running",
        RuntimeInstanceStatus::Degraded => "degraded",
        RuntimeInstanceStatus::Stopped => "stopped",
        RuntimeInstanceStatus::Failed => "failed",
    }
}

fn decode_runtime_instance_status(value: &str) -> RuntimeInstanceStatus {
    match value {
        "starting" => RuntimeInstanceStatus::Starting,
        "running" => RuntimeInstanceStatus::Running,
        "degraded" => RuntimeInstanceStatus::Degraded,
        "stopped" => RuntimeInstanceStatus::Stopped,
        "failed" => RuntimeInstanceStatus::Failed,
        _ => RuntimeInstanceStatus::Pending,
    }
}

// ---------------------------------------------------------------------------
// Schema CRUD
// ---------------------------------------------------------------------------

pub fn insert_schema(
    connection: &Connection,
    schema: &SchemaRecord,
) -> Result<(), ApiError> {
    connection
        .execute(
            "insert into airepo_schemas
              (id, schema_kind, format, content, content_hash, source_type, source_ref)
             values (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                schema.id,
                schema.schema_kind,
                schema.format,
                schema.content,
                schema.content_hash,
                schema.source_type,
                schema.source_ref,
            ],
        )
        .map(|_| ())
        .map_err(ApiError::internal)
}

pub fn find_schema_by_id(
    connection: &Connection,
    schema_id: &str,
) -> Result<Option<SchemaRecord>, ApiError> {
    connection
        .query_row(
            "select id, schema_kind, format, content, content_hash, source_type, source_ref, created_at
             from airepo_schemas
             where id = ?1",
            [schema_id],
            map_schema_row,
        )
        .optional()
        .map_err(ApiError::internal)
}

pub fn find_schema_by_hash(
    connection: &Connection,
    content_hash: &str,
) -> Result<Option<SchemaRecord>, ApiError> {
    connection
        .query_row(
            "select id, schema_kind, format, content, content_hash, source_type, source_ref, created_at
             from airepo_schemas
             where content_hash = ?1
             limit 1",
            [content_hash],
            map_schema_row,
        )
        .optional()
        .map_err(ApiError::internal)
}

fn map_schema_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SchemaRecord> {
    Ok(SchemaRecord {
        id: row.get(0)?,
        schema_kind: row.get(1)?,
        format: row.get(2)?,
        content: row.get(3)?,
        content_hash: row.get(4)?,
        source_type: row.get(5)?,
        source_ref: row.get(6)?,
        created_at: row.get(7)?,
    })
}

// ---------------------------------------------------------------------------
// Connector Export Snapshot CRUD
// ---------------------------------------------------------------------------

pub fn insert_connector_export_snapshot(
    connection: &Connection,
    snapshot: &ConnectorExportSnapshot,
) -> Result<(), ApiError> {
    connection
        .execute(
            "insert into airepo_connector_export_snapshots
              (id, tenant_id, connector_type, scope_type, scope_id, payload_format, payload_content, generated_by, generated_at)
             values (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                snapshot.id,
                snapshot.tenant_id,
                snapshot.connector_type,
                snapshot.scope_type,
                snapshot.scope_id,
                snapshot.payload_format,
                snapshot.payload_content,
                snapshot.generated_by,
                snapshot.generated_at,
            ],
        )
        .map(|_| ())
        .map_err(ApiError::internal)
}

pub fn list_connector_export_snapshots(
    connection: &Connection,
    tenant_id: &str,
) -> Result<Vec<ConnectorExportSnapshot>, ApiError> {
    let mut statement = connection
        .prepare(
            "select id, tenant_id, connector_type, scope_type, scope_id, payload_format, payload_content, generated_by, generated_at
             from airepo_connector_export_snapshots
             where tenant_id = ?1
             order by generated_at desc",
        )
        .map_err(ApiError::internal)?;
    let rows = statement
        .query_map([tenant_id], map_connector_export_snapshot_row)
        .map_err(ApiError::internal)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(ApiError::internal)
}

pub fn find_connector_export_snapshot(
    connection: &Connection,
    snapshot_id: &str,
) -> Result<Option<ConnectorExportSnapshot>, ApiError> {
    connection
        .query_row(
            "select id, tenant_id, connector_type, scope_type, scope_id, payload_format, payload_content, generated_by, generated_at
             from airepo_connector_export_snapshots
             where id = ?1",
            [snapshot_id],
            map_connector_export_snapshot_row,
        )
        .optional()
        .map_err(ApiError::internal)
}

fn map_connector_export_snapshot_row(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<ConnectorExportSnapshot> {
    Ok(ConnectorExportSnapshot {
        id: row.get(0)?,
        tenant_id: row.get(1)?,
        connector_type: row.get(2)?,
        scope_type: row.get(3)?,
        scope_id: row.get(4)?,
        payload_format: row.get(5)?,
        payload_content: row.get(6)?,
        generated_by: row.get(7)?,
        generated_at: row.get(8)?,
    })
}

