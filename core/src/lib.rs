pub mod model;
pub mod permission;
pub mod resource_registry;

pub use model::{
    AuthConfig, AuthType, ConnectorExportSnapshot, ConnectorType, CreateMcpServiceRequest,
    CreateServiceRequest, CreateToolRequest, EnvironmentScope, GenerateConnectorExportRequest,
    GrpcMethodInfo, GrpcParseResult, GrpcServiceConfig, GrpcServiceInfo, HttpMethod,
    HttpRegistrationMode, HttpServiceConfig, HttpToolConfig, McpContent, McpGatewayRequest,
    McpListedTool, McpServiceConfig, McpServiceMode, McpSyncResult, McpSyncedToolPayload,
    McpToolCallRequest, McpToolCallResponse, McpToolCallResult, McpToolConfig, UpsertMcpToolConfigRequest, McpTransport,
    McpSourceType, McpGithubParseResult,
    OpenApiSourceType, RunnerHeartbeatRequest, RunnerLogResponse, RunnerMcpCallRequest,
    RunnerMcpCallResponse, RunnerNodeDefinition, RunnerNodeStatus, RunnerNodeType,
    RunnerRegistrationRequest, RunnerRegistrationResponse, RuntimeDeleteRequest,
    RuntimeDeleteResponse, RuntimeDeployRequest, RuntimeDeployResponse,
    RuntimeInstanceDefinition, RuntimeInstanceResponse, RuntimeInstanceStatus,
    RuntimeSpecDefinition, RuntimeStartRequest, RuntimeStopRequest, SchemaRecord,
    ServiceDefinition, ServiceStatus, ServiceType, SkillDeployRequest, SkillDeployResult,
    SkillSchemaPayload, SkillServiceConfig, SkillSource, ToolDefinition, ToolStatus,
    UpsertAuthConfigRequest, UpsertGrpcServiceConfigRequest, UpsertHttpServiceConfigRequest,
    UpsertHttpToolConfigRequest, UpsertMcpServiceConfigRequest, UpsertSkillServiceConfigRequest,
    UpdateServiceTagsRequest,
};

pub use permission::{
    service_resource_id, tool_resource_id, AuthorizationError, UserContext,
    CONNECTOR_EXPORT, MCP_MANAGE, MCP_VIEW, RUNNER_MANAGE, RUNNER_VIEW,
    SERVICE_ADD, SERVICE_EDIT, SERVICE_LIST, SERVICE_REMOVE, SERVICE_SYNC, SERVICE_VIEW,
    TOOL_INVOKE, TOOL_TEST, TOOL_VIEW,
};

pub use resource_registry::{
    visibility_scope, ResourceRegisterPayload, AIREPO_PLATFORM,
};
