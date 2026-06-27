use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ServiceType {
    Http,
    Mcp,
    Skills,
    Grpc,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ServiceStatus {
    Draft,
    Active,
    Disabled,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ToolStatus {
    Draft,
    Active,
    Disabled,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum McpServiceMode {
    External,
    ManagedLocal,
    ManagedRemote,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RunnerNodeType {
    Local,
    Remote,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ConnectorType {
    Codex,
    Claude,
    Cursor,
    Openai,
    Gemini,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum HttpRegistrationMode {
    Manual,
    OpenapiImport,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OpenApiSourceType {
    None,
    Url,
    File,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct EnvironmentScope {
    pub tenant_id: String,
    pub project_id: Option<String>,
    pub environment: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ServiceDefinition {
    pub id: String,
    pub scope: EnvironmentScope,
    pub service_type: ServiceType,
    pub name: String,
    pub display_name: String,
    pub description: String,
    pub status: ServiceStatus,
    pub category: Option<String>,
    pub tags: Vec<String>,
    pub version: Option<String>,
    pub owner_subject_type: Option<String>,
    pub owner_subject_id: Option<String>,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ToolDefinition {
    pub id: String,
    pub service_id: String,
    pub tool_name: String,
    pub display_name: String,
    pub description: String,
    pub status: ToolStatus,
    pub adapter_kind: Option<String>,
    pub timeout_ms: Option<u64>,
    pub input_schema_id: Option<String>,
    pub output_schema_id: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CreateServiceRequest {
    pub tenant_id: String,
    pub project_id: Option<String>,
    pub environment: Option<String>,
    pub service_type: ServiceType,
    pub name: String,
    pub display_name: String,
    pub description: String,
    pub category: Option<String>,
    pub tags: Vec<String>,
    pub version: Option<String>,
    pub owner_subject_type: Option<String>,
    pub owner_subject_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpdateServiceTagsRequest {
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CreateToolRequest {
    pub tool_name: String,
    pub display_name: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HttpServiceConfig {
    pub service_id: String,
    pub base_url: String,
    pub registration_mode: HttpRegistrationMode,
    pub openapi_source_type: OpenApiSourceType,
    pub openapi_source_value: Option<String>,
    pub default_headers_json: Option<String>,
    pub default_timeout_ms: Option<i64>,
    pub auth_config_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpsertHttpServiceConfigRequest {
    pub base_url: String,
    pub registration_mode: HttpRegistrationMode,
    pub openapi_source_type: OpenApiSourceType,
    pub openapi_source_value: Option<String>,
    pub default_headers_json: Option<String>,
    pub default_timeout_ms: Option<i64>,
    pub auth_config_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum HttpMethod {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HttpToolConfig {
    pub tool_id: String,
    pub path: String,
    pub method: HttpMethod,
    pub query_schema_json: Option<String>,
    pub header_schema_json: Option<String>,
    pub body_schema_json: Option<String>,
    pub response_extract_path: Option<String>,
    pub response_schema_json: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpsertHttpToolConfigRequest {
    pub path: String,
    pub method: HttpMethod,
    pub query_schema_json: Option<String>,
    pub header_schema_json: Option<String>,
    pub body_schema_json: Option<String>,
    pub response_extract_path: Option<String>,
    pub response_schema_json: Option<String>,
}

// ---------------------------------------------------------------------------
// MCP transport
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum McpTransport {
    Stdio,
    Sse,
    StreamableHttp,
}

// ---------------------------------------------------------------------------
// MCP service config
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct McpServiceConfig {
    pub service_id: String,
    pub mode: McpServiceMode,
    pub transport: McpTransport,
    pub endpoint: Option<String>,
    pub command: Option<String>,
    pub args_json: Option<String>,
    pub env_json: Option<String>,
    pub working_dir: Option<String>,
    pub default_timeout_ms: Option<i64>,
    pub runner_node_id: Option<String>,
    pub initialize_policy: Option<String>,
    pub sync_policy: Option<String>,
    pub source_type: Option<String>,
    pub package_name: Option<String>,
    pub git_url: Option<String>,
    pub git_ref: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CreateMcpServiceRequest {
    pub tenant_id: String,
    pub project_id: Option<String>,
    pub environment: Option<String>,
    pub name: String,
    pub display_name: String,
    pub description: String,
    pub mode: McpServiceMode,
    pub transport: McpTransport,
    pub endpoint: Option<String>,
    pub command: Option<String>,
    pub args_json: Option<String>,
    pub env_json: Option<String>,
    pub working_dir: Option<String>,
    pub default_timeout_ms: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpsertMcpServiceConfigRequest {
    pub mode: McpServiceMode,
    pub transport: McpTransport,
    pub endpoint: Option<String>,
    pub command: Option<String>,
    pub args_json: Option<String>,
    pub env_json: Option<String>,
    pub working_dir: Option<String>,
    pub default_timeout_ms: Option<i64>,
    pub runner_node_id: Option<String>,
    pub initialize_policy: Option<String>,
    pub sync_policy: Option<String>,
    pub source_type: Option<String>,
    pub package_name: Option<String>,
    pub git_url: Option<String>,
    pub git_ref: Option<String>,
}

// ---------------------------------------------------------------------------
// MCP tool config
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct McpToolConfig {
    pub tool_id: String,
    pub remote_tool_name: String,
    pub mcp_input_schema_json: Option<String>,
    pub last_synced_at: Option<String>,
    pub sync_source_hash: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpsertMcpToolConfigRequest {
    pub mcp_input_schema_json: Option<String>,
}

// ---------------------------------------------------------------------------
// MCP sync result
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
pub struct McpSyncResult {
    pub service_id: String,
    pub created_count: usize,
    pub updated_count: usize,
    pub removed_count: usize,
    pub tools: Vec<McpSyncedToolPayload>,
}

#[derive(Debug, Serialize)]
pub struct McpSyncedToolPayload {
    pub tool_id: String,
    pub tool_name: String,
    pub remote_tool_name: String,
}

// ---------------------------------------------------------------------------
// MCP gateway types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpGatewayRequest {
    pub method: String,
    #[serde(default)]
    pub params: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpToolCallRequest {
    pub tool_name: String,
    #[serde(default)]
    pub arguments: serde_json::Value,
    pub timeout_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct McpToolCallResponse {
    pub tool_name: String,
    pub content: Vec<McpContent>,
    pub is_error: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpContent {
    #[serde(rename = "type")]
    pub content_type: String,
    pub text: Option<String>,
    pub resource: Option<serde_json::Value>,
}

// ---------------------------------------------------------------------------
// MCP client internal types (used by mcp_client and mcp_sync)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct McpListedTool {
    pub name: String,
    pub display_name: String,
    pub description: String,
    pub input_schema: Option<serde_json::Value>,
}

#[derive(Debug, Clone)]
pub struct McpToolCallResult {
    pub content: Vec<McpContent>,
    pub is_error: bool,
}

// ---------------------------------------------------------------------------
// Runner protocol types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RunnerNodeStatus {
    Online,
    Offline,
    Degraded,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RunnerNodeDefinition {
    pub id: String,
    pub node_name: String,
    pub node_type: RunnerNodeType,
    pub host_label: Option<String>,
    pub base_url: String,
    pub status: RunnerNodeStatus,
    pub capabilities_json: Option<String>,
    pub last_heartbeat_at: Option<String>,
    pub last_seen_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunnerRegistrationRequest {
    pub node_name: String,
    pub node_type: RunnerNodeType,
    pub host_label: Option<String>,
    pub base_url: String,
    pub capabilities: Vec<String>,
    pub runner_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunnerRegistrationResponse {
    pub runner_node_id: String,
    pub status: RunnerNodeStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunnerHeartbeatRequest {
    pub runner_node_id: String,
    pub active_instances: usize,
    pub runner_version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeInstanceStatus {
    Pending,
    Starting,
    Running,
    Degraded,
    Stopped,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeSpecDefinition {
    pub id: String,
    pub service_id: String,
    pub runner_node_id: String,
    pub command: String,
    pub args_json: Option<String>,
    pub env_json: Option<String>,
    pub working_dir: Option<String>,
    pub transport: McpTransport,
    pub endpoint_hint: Option<String>,
    pub healthcheck_type: Option<String>,
    pub healthcheck_config_json: Option<String>,
    pub launch_mode: Option<String>,
    pub restart_policy: String,
    pub startup_timeout_ms: i64,
    pub shutdown_timeout_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeInstanceDefinition {
    pub id: String,
    pub runtime_spec_id: String,
    pub service_id: String,
    pub runner_node_id: String,
    pub status: RuntimeInstanceStatus,
    pub process_ref: Option<String>,
    pub resolved_endpoint: Option<String>,
    pub started_at: Option<String>,
    pub last_heartbeat_at: Option<String>,
    pub last_error: Option<String>,
    pub metadata_json: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeStartRequest {
    pub instance_id: String,
    pub runtime_spec_id: String,
    pub service_id: String,
    pub service_type: ServiceType,
    pub command: String,
    pub args: Vec<String>,
    pub env: std::collections::HashMap<String, String>,
    pub working_dir: Option<String>,
    pub transport: McpTransport,
    pub endpoint_hint: Option<String>,
    pub restart_policy: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeStopRequest {
    pub instance_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeInstanceResponse {
    pub instance_id: String,
    pub status: RuntimeInstanceStatus,
    pub resolved_endpoint: Option<String>,
    pub started_at: Option<String>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunnerLogResponse {
    pub instance_id: String,
    pub logs: String,
}

// ---------------------------------------------------------------------------
// Runner deploy / delete protocol
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeDeployRequest {
    pub service_id: String,
    pub service_type: ServiceType,
    pub source_type: Option<String>,
    pub source_url: Option<String>,
    pub package_name: Option<String>,
    pub target_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeDeployResponse {
    pub service_id: String,
    pub deployed_dir: String,
    pub status: String,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeDeleteRequest {
    pub instance_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeDeleteResponse {
    pub instance_id: String,
    pub status: RuntimeInstanceStatus,
}

// ---------------------------------------------------------------------------
// Runner MCP proxy types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunnerMcpCallRequest {
    pub tool_name: String,
    #[serde(default)]
    pub arguments: serde_json::Value,
    pub timeout_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunnerMcpCallResponse {
    pub content: Vec<McpContent>,
    pub is_error: bool,
}

// ---------------------------------------------------------------------------
// Auth config
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AuthType {
    None,
    ApiKey,
    BearerToken,
    OAuth2,
    BasicAuth,
    CustomHeader,
    EnvVarRef,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuthConfig {
    pub id: String,
    pub service_id: String,
    pub auth_type: AuthType,
    pub config_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpsertAuthConfigRequest {
    pub auth_type: AuthType,
    pub config_json: String,
}

// ---------------------------------------------------------------------------
// Skill service config
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SkillSource {
    GitRepo,
    NpmPackage,
    PipPackage,
    LocalDir,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SkillServiceConfig {
    pub service_id: String,
    pub source_type: SkillSource,
    pub git_url: Option<String>,
    pub git_ref: Option<String>,
    pub package_name: Option<String>,
    pub package_manager: Option<String>,
    pub entry_point: Option<String>,
    pub params_schema_json: Option<String>,
    pub local_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpsertSkillServiceConfigRequest {
    pub source_type: SkillSource,
    pub git_url: Option<String>,
    pub git_ref: Option<String>,
    pub package_name: Option<String>,
    pub package_manager: Option<String>,
    pub entry_point: Option<String>,
    pub params_schema_json: Option<String>,
    pub local_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillDeployRequest {
    pub service_id: String,
    pub target_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillDeployResult {
    pub service_id: String,
    pub deployed_dir: String,
    pub source_type: SkillSource,
    pub parsed_schema: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillSchemaPayload {
    pub tool_name: String,
    pub description: String,
    pub input_schema: Option<serde_json::Value>,
    pub output_schema: Option<serde_json::Value>,
    pub entry_point: Option<String>,
}

// ---------------------------------------------------------------------------
// Connector export snapshot
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorExportSnapshot {
    pub id: String,
    pub tenant_id: String,
    pub connector_type: String,
    pub scope_type: String,
    pub scope_id: String,
    pub payload_format: String,
    pub payload_content: String,
    pub generated_by: String,
    pub generated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerateConnectorExportRequest {
    pub connector_type: String,
    pub scope_type: Option<String>,
    pub scope_id: Option<String>,
    pub payload_format: Option<String>,
}

// ---------------------------------------------------------------------------
// Schema record (normalized input/output definitions)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SchemaRecord {
    pub id: String,
    pub schema_kind: String,
    pub format: String,
    pub content: String,
    pub content_hash: String,
    pub source_type: Option<String>,
    pub source_ref: Option<String>,
    pub created_at: String,
}

// ---------------------------------------------------------------------------
// gRPC service config
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GrpcServiceConfig {
    pub service_id: String,
    pub proto_file: Option<String>,
    pub service_name: Option<String>,
    pub method_name: Option<String>,
    pub request_schema_json: Option<String>,
    pub response_schema_json: Option<String>,
    pub endpoint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct UpsertGrpcServiceConfigRequest {
    pub proto_file: Option<String>,
    pub service_name: Option<String>,
    pub method_name: Option<String>,
    pub request_schema_json: Option<String>,
    pub response_schema_json: Option<String>,
    pub endpoint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrpcParseResult {
    pub services: Vec<GrpcServiceInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrpcServiceInfo {
    pub service_name: String,
    pub methods: Vec<GrpcMethodInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrpcMethodInfo {
    pub method_name: String,
    pub request_type: String,
    pub response_type: String,
    pub request_schema: Option<serde_json::Value>,
    pub response_schema: Option<serde_json::Value>,
}

// ---------------------------------------------------------------------------
// Service overview (aggregated detail for service detail page)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceOverviewPayload {
    pub service: ServiceDefinition,
    pub tools: Vec<ToolDefinition>,
    pub tool_count: usize,
    pub active_tool_count: usize,
    pub mcp_config: Option<McpServiceConfig>,
    pub http_config: Option<HttpServiceConfig>,
    pub skill_config: Option<SkillServiceConfig>,
    pub grpc_config: Option<GrpcServiceConfig>,
    pub auth_config: Option<AuthConfig>,
    pub runtime_instances: Vec<RuntimeInstanceDefinition>,
}

// ---------------------------------------------------------------------------
// Invocation record query types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvocationRecord {
    pub id: String,
    pub trace_id: String,
    pub service_id: String,
    pub tool_id: String,
    pub invoker_subject_type: Option<String>,
    pub invoker_subject_id: Option<String>,
    pub request_snapshot: String,
    pub response_snapshot: Option<String>,
    pub success: bool,
    pub error_code: Option<String>,
    pub duration_ms: Option<i64>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvocationRecordPage {
    pub records: Vec<InvocationRecord>,
    pub total: usize,
    pub page: u32,
    pub page_size: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvocationStats {
    pub total_calls: u64,
    pub success_calls: u64,
    pub failed_calls: u64,
    pub success_rate: f64,
    pub avg_duration_ms: f64,
    pub p50_duration_ms: Option<i64>,
    pub p95_duration_ms: Option<i64>,
    pub p99_duration_ms: Option<i64>,
    pub period: String,
    pub hourly_buckets: Vec<HourlyBucket>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HourlyBucket {
    pub hour: String,
    pub total: u64,
    pub success: u64,
    pub avg_duration_ms: f64,
}

// ---------------------------------------------------------------------------
// Marketplace types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MarketplaceSource {
    Smithery,
    McpRegistry,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketplaceServer {
    pub source: MarketplaceSource,
    pub external_id: String,
    pub name: String,
    pub display_name: String,
    pub description: String,
    pub icon_url: Option<String>,
    pub homepage: Option<String>,
    pub repository_url: Option<String>,
    pub is_remote: bool,
    pub is_deployed: bool,
    pub verified: bool,
    pub use_count: Option<u64>,
    pub transport: Option<String>,
    pub install_command: Option<String>,
    pub endpoint_url: Option<String>,
    pub package_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketplaceSearchResponse {
    pub servers: Vec<MarketplaceServer>,
    pub total_count: u64,
    pub current_page: u32,
    pub total_pages: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportFromMarketplaceRequest {
    pub source: String,
    pub external_id: String,
    pub service_name: Option<String>,
    pub tenant_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportFromMarketplaceResponse {
    pub service_id: String,
    pub service_name: String,
    pub tools_discovered: usize,
    pub mode: String,
}

// ---------------------------------------------------------------------------
// GitHub MCP Parser types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum McpSourceType {
    Npm,
    Pip,
    Docker,
    Git,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpGithubParseResult {
    pub name: String,
    pub description: Option<String>,
    pub source_type: McpSourceType,
    pub install_command: Option<String>,
    pub run_command: String,
    pub env_keys: Vec<String>,
    pub suggested_config: serde_json::Value,
}
