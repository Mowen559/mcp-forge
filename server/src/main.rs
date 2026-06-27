mod admin;
mod env_manager;
mod auth;
mod connectors;
mod gateway;
mod grpc_adapter;
mod health_checker;
mod http_runtime;
mod mcp_client;
mod mcp_sync;
mod github_parser;
mod openapi_import;
mod repository;
mod resource_registry;
mod runner_client;
mod runner_protocol;
mod runtime;
mod types;
mod validation;

use std::{env, fs, path::Path as FsPath, path::PathBuf};

use axum::{
    http::{header, StatusCode, Uri},
    response::IntoResponse,
    routing::get,
    Json, Router,
};
use rust_embed::RustEmbed;
use rusqlite::Connection;
use tower_http::cors::CorsLayer;
use tracing::info;

use crate::auth::AuthConfig;
use crate::resource_registry::NoopResourceRegistry;
use crate::types::{AdminBootstrapPayload, AppState, HealthPayload};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    bootstrap_tracing();

    let port = env::var("AIREPO_SERVER_PORT")
        .ok()
        .and_then(|value| value.parse::<u16>().ok())
        .unwrap_or(18180);
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let state = AppState {
        db: std::sync::Arc::new(std::sync::Mutex::new(open_database()?)),
        auth_config: AuthConfig::new_single_user(),
        resource_registry: std::sync::Arc::new(NoopResourceRegistry),
    };

    {
        let connection = state.db.lock().expect("database lock poisoned");
        initialize_schema(&connection)?;
        validation::seed_database(&connection)?;
    }

    let api_router = Router::new()
        .route("/health", get(health))
        .route("/admin/bootstrap", get(admin_bootstrap))
        // ---- Admin: services ----
        .nest("/admin/environment", admin::env::router())
        .route(
            "/admin/services",
            get(admin::services::list_services).post(admin::services::create_service),
        )
        .route("/admin/services/deleted", get(admin::services::list_deleted_services))
        .route("/admin/services/:service_id", get(admin::services::get_service).delete(admin::services::delete_service))
        .route("/admin/services/:service_id/restore", axum::routing::post(admin::services::restore_service))
        .route("/admin/services/:service_id/force", axum::routing::delete(admin::services::force_delete_service))
        .route("/admin/services/:service_id/tags", axum::routing::put(admin::services::update_service_tags))
        .route(
            "/admin/services/:service_id/http-config",
            get(admin::services::get_http_service_config)
                .put(admin::services::upsert_http_service_config),
        )
        .route(
            "/admin/services/:service_id/auth-config",
            get(admin::auth_configs::get_auth_config)
                .put(admin::auth_configs::upsert_auth_config)
                .delete(admin::auth_configs::delete_auth_config),
        )
        .route(
            "/admin/services/:service_id/http-import",
            axum::routing::post(admin::services::import_http_service_openapi),
        )
        // ---- Admin: tools ----
        .route(
            "/admin/services/:service_id/tools",
            get(admin::tools::list_service_tools).post(admin::tools::create_tool),
        )
        .route(
            "/admin/tools/:tool_id",
            axum::routing::delete(admin::tools::delete_tool),
        )
        .route(
            "/admin/tools/:tool_id/tags",
            axum::routing::put(admin::tools::update_tool_tags),
        )
        .route(
            "/admin/tools/:tool_id/http-config",
            get(admin::tools::get_http_tool_config).put(admin::tools::upsert_http_tool_config),
        )
        .route(
            "/admin/tools/:tool_id/mcp-config",
            get(admin::tools::get_mcp_tool_config).put(admin::tools::upsert_mcp_tool_config),
        )
        // ---- Admin: MCP ----
        .route(
            "/admin/services/:service_id/mcp-config",
            get(admin::mcp::get_mcp_service_config).put(admin::mcp::upsert_mcp_service_config),
        )
        .route(
            "/admin/services/:service_id/mcp-sync",
            axum::routing::post(admin::mcp::sync_mcp_service_tools_handler),
        )
        .route(
            "/admin/mcp/parse-github",
            axum::routing::post(admin::mcp::parse_github_mcp_handler),
        )
        // ---- Admin: Skills ----
        .route(
            "/admin/services/:service_id/skill-config",
            get(admin::skills::get_skill_config)
                .put(admin::skills::upsert_skill_config),
        )
        .route(
            "/admin/services/:service_id/skill-deploy",
            axum::routing::post(admin::skills::deploy_skill),
        )
        .route(
            "/admin/services/:service_id/skill-schema",
            get(admin::skills::get_skill_schema),
        )
        // ---- Admin: gRPC ----
        .route(
            "/admin/services/:service_id/grpc-config",
            get(admin::grpc::get_grpc_config)
                .put(admin::grpc::upsert_grpc_config),
        )
        .route(
            "/admin/services/:service_id/grpc-parse",
            axum::routing::post(admin::grpc::parse_proto),
        )
        // ---- Runtime ----
        .route("/ai/tools", get(runtime::list_tools))
        .route("/ai/tools/:tool_name/schema", get(runtime::get_tool_schema))
        .route(
            "/ai/tools/:tool_name/invoke",
            axum::routing::post(runtime::invoke_tool),
        )
        .route("/mcp", axum::routing::post(gateway::mcp_gateway))
        // ---- Runner protocol ----
        .route(
            "/runner/register",
            axum::routing::post(runner_protocol::runner_register),
        )
        .route(
            "/runner/heartbeat",
            axum::routing::post(runner_protocol::runner_heartbeat),
        )
        // ---- Admin: runners ----
        .route("/admin/runners", get(admin::runners::list_runners))
        .route(
            "/admin/runners/:runner_node_id",
            get(admin::runners::get_runner),
        )
        .route(
            "/admin/services/:service_id/runtime/start",
            axum::routing::post(admin::runners::start_managed_runtime),
        )
        .route(
            "/admin/services/:service_id/runtime/stop",
            axum::routing::post(admin::runners::stop_managed_runtime),
        )
        .route(
            "/admin/services/:service_id/runtime/deploy",
            axum::routing::post(admin::runners::deploy_service_runtime)
                .delete(admin::runners::undeploy_service_runtime),
        )
        .route(
            "/admin/services/:service_id/runtime/restart",
            axum::routing::post(admin::runners::restart_service_runtime),
        )
        .route(
            "/admin/services/:service_id/runtime",
            get(admin::runners::list_service_runtime_instances)
                .delete(admin::runners::delete_service_runtime),
        )
        .route(
            "/admin/runtime-instances/:instance_id/logs",
            get(admin::runners::get_runtime_instance_logs),
        )
        .route(
            "/admin/runtime-instances/:instance_id/mcp-call",
            axum::routing::post(admin::runners::mcp_call_managed_runtime),
        )
        .route(
            "/admin/runtime-instances/:instance_id/healthcheck",
            axum::routing::post(health_checker::run_instance_health_check),
        )
        // ---- Admin: connector exports ----
        .route(
            "/admin/connector-exports",
            get(admin::connector_exports::list_connector_exports),
        )
        .route(
            "/admin/connector-exports/:snapshot_id",
            get(admin::connector_exports::get_connector_export),
        )
        .route(
            "/admin/connector-exports/generate",
            axum::routing::post(admin::connector_exports::generate_connector_export),
        )
        .route("/admin/discovery/local", get(admin::discovery::discover_local_services))
        .route("/admin/marketplace", get(admin::marketplace::get_market))
        // ---- Connectors ----
        .route("/connectors/detect", get(connectors::detect_agents))
        .route("/connectors/codex/config", get(connectors::get_codex_config))
        .route("/connectors/claude/config", get(connectors::get_claude_config))
        .route("/connectors/cursor/config", get(connectors::get_cursor_config))
        .route("/connectors/gemini/config", get(connectors::get_gemini_config))
        .route("/connectors/openai/tools-schema", get(connectors::get_openai_tools_schema))
        .route(
            "/connectors/codex/register",
            axum::routing::post(connectors::register_codex),
        )
        .route(
            "/connectors/claude/register",
            axum::routing::post(connectors::register_claude),
        )
        .route(
            "/connectors/cursor/register",
            axum::routing::post(connectors::register_cursor),
        )
        .route(
            "/connectors/gemini/register",
            axum::routing::post(connectors::register_gemini),
        )
        .route(
            "/connectors/:agent/uninstall-skill",
            axum::routing::post(connectors::uninstall_skill),
        );

    let app = Router::new()
        .nest("/backend", api_router)
        .layer(CorsLayer::permissive())
        .with_state(state)
        .fallback(static_handler);

    info!("ai-service-repository-server listening on {addr}");
    let url = format!("http://127.0.0.1:{}", port);
    if let Err(e) = open::that(&url) {
        tracing::warn!("Failed to open browser: {}", e);
    }

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

fn bootstrap_tracing() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "ai_service_repository_server=info,tower_http=info".into()),
        )
        .with_target(false)
        .compact()
        .init();
}

fn open_database() -> anyhow::Result<Connection> {
    let db_path = env::var("AIREPO_DB_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|_| default_database_path());
    ensure_parent_dir(&db_path)?;
    let connection = Connection::open(db_path)?;
    connection.execute_batch("pragma foreign_keys = on;")?;
    Ok(connection)
}

fn default_database_path() -> PathBuf {
    PathBuf::from("runtime").join("airepo.db")
}

fn ensure_parent_dir(path: &FsPath) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    Ok(())
}

fn initialize_schema(connection: &Connection) -> anyhow::Result<()> {
    connection.execute_batch(include_str!("schema.sql"))?;
    
    // Add columns for MCP remote download if they don't exist
    let _ = connection.execute("alter table airepo_service_mcp_configs add column source_type text", []);
    let _ = connection.execute("alter table airepo_service_mcp_configs add column package_name text", []);
    let _ = connection.execute("alter table airepo_service_mcp_configs add column git_url text", []);
    let _ = connection.execute("alter table airepo_service_mcp_configs add column git_ref text", []);

    // Run migrations for existing databases (ignore errors for columns that already exist)
    let migrations = [
        "alter table airepo_services add column category text null",
        "alter table airepo_services add column tags_json text null default '[]'",
        "alter table airepo_services add column version text null",
        "alter table airepo_services add column deleted_at text null",
        "alter table airepo_service_http_configs add column auth_config_id text null",
        "alter table airepo_tool_http_configs add column response_schema_json text null",
        // Architecture-aligned field additions
        "alter table airepo_services add column owner_subject_type text null",
        "alter table airepo_services add column owner_subject_id text null",
        "alter table airepo_tools add column adapter_kind text null",
        "alter table airepo_tools add column timeout_ms integer null",
        "alter table airepo_tools add column input_schema_id text null",
        "alter table airepo_tools add column output_schema_id text null",
        "alter table airepo_service_mcp_configs add column initialize_policy text null",
        "alter table airepo_service_mcp_configs add column sync_policy text null",
        "alter table airepo_runtime_specs add column healthcheck_config_json text null",
        "alter table airepo_runtime_specs add column launch_mode text null",
        "alter table airepo_runtime_instances add column metadata_json text null",
        "alter table airepo_invocation_records add column invoker_subject_type text null default 'user'",
        "alter table airepo_invocation_records add column invoker_subject_id text null",
        "alter table airepo_tools add column tags_json text null default '[]'",
        // Data Migration: backfill tool tags from parent service tags if available
        "update airepo_tools set tags_json = (select tags_json from airepo_services where airepo_services.id = airepo_tools.service_id) where tags_json = '[]' or tags_json is null",
    ];
    for migration in &migrations {
        let _ = connection.execute_batch(migration);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Simple inline handlers (no module extraction needed)
// ---------------------------------------------------------------------------

async fn health() -> Json<HealthPayload> {
    Json(HealthPayload {
        service: "ai-service-repository-server",
        status: "up",
    })
}

async fn admin_bootstrap() -> Json<AdminBootstrapPayload> {
    Json(AdminBootstrapPayload {
        platform: "ai-service-repository",
        phase: "phase-1",
        supported_service_types: vec![
            ai_service_repository_core::ServiceType::Http,
            ai_service_repository_core::ServiceType::Mcp,
            ai_service_repository_core::ServiceType::Skills,
            ai_service_repository_core::ServiceType::Grpc,
        ],
        supported_mcp_modes: vec![
            ai_service_repository_core::McpServiceMode::External,
            ai_service_repository_core::McpServiceMode::ManagedLocal,
            ai_service_repository_core::McpServiceMode::ManagedRemote,
        ],
        supported_connectors: vec![
            ai_service_repository_core::ConnectorType::Codex,
            ai_service_repository_core::ConnectorType::Claude,
            ai_service_repository_core::ConnectorType::Cursor,
            ai_service_repository_core::ConnectorType::Openai,
            ai_service_repository_core::ConnectorType::Gemini,
        ],
    })
}

// ---------------------------------------------------------------------------
// Static File Hosting (Frontend)
// ---------------------------------------------------------------------------

#[derive(RustEmbed)]
#[folder = "../console/out"]
struct Assets;

async fn static_handler(uri: Uri) -> impl IntoResponse {
    let mut path = uri.path().trim_start_matches('/').to_string();

    if path.is_empty() {
        path = "index.html".to_string();
    }

    // Try to find the exact file
    match Assets::get(path.as_str()) {
        Some(content) => {
            let mime = mime_guess::from_path(path).first_or_octet_stream();
            ([(header::CONTENT_TYPE, mime.as_ref())], content.data).into_response()
        }
        None => {
            // Next.js static export generates .html files for routes.
            // If the user requests `/services`, it might be `services.html`
            let html_path = format!("{}.html", path);
            match Assets::get(html_path.as_str()) {
                Some(content) => {
                    let mime = mime_guess::from_path("index.html").first_or_octet_stream();
                    ([(header::CONTENT_TYPE, mime.as_ref())], content.data).into_response()
                }
                None => {
                    // Fallback to 404.html if it exists
                    match Assets::get("404.html") {
                        Some(content) => {
                            let mime = mime_guess::from_path("404.html").first_or_octet_stream();
                            (
                                StatusCode::NOT_FOUND,
                                [(header::CONTENT_TYPE, mime.as_ref())],
                                content.data,
                            ).into_response()
                        }
                        None => {
                            (StatusCode::NOT_FOUND, "404 Not Found").into_response()
                        }
                    }
                }
            }
        }
    }
}
