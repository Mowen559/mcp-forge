// ---------------------------------------------------------------------------
// airepo:* permission strings
// ---------------------------------------------------------------------------
//
// These define the platform permission namespace borrowed from the Parent
// permission model.  In Phase-1 single-user mode every check passes;
// the strings exist so that team deployments can mount them into
// Parent menus / roles without a later model change.

/// Service: browse the service list
pub const SERVICE_LIST: &str = "airepo:service:list";
/// Service: view a single service definition
pub const SERVICE_VIEW: &str = "airepo:service:view";
/// Service: register a new service
pub const SERVICE_ADD: &str = "airepo:service:add";
/// Service: edit service metadata or configuration
pub const SERVICE_EDIT: &str = "airepo:service:edit";
/// Service: delete a service
pub const SERVICE_REMOVE: &str = "airepo:service:remove";
/// Service: trigger capability sync (OpenAPI import / MCP sync)
pub const SERVICE_SYNC: &str = "airepo:service:sync";

/// Tool: view tool metadata
pub const TOOL_VIEW: &str = "airepo:tool:view";
/// Tool: invoke from runtime API
pub const TOOL_INVOKE: &str = "airepo:tool:invoke";
/// Tool: test from console UI
pub const TOOL_TEST: &str = "airepo:tool:test";

/// Connector: export connector payloads
pub const CONNECTOR_EXPORT: &str = "airepo:connector:export";

/// MCP: view MCP runtime state
pub const MCP_VIEW: &str = "airepo:mcp:view";
/// MCP: manage MCP runtime lifecycle
pub const MCP_MANAGE: &str = "airepo:mcp:manage";

/// Runner: view runner nodes
pub const RUNNER_VIEW: &str = "airepo:runner:view";
/// Runner: manage runner nodes
pub const RUNNER_MANAGE: &str = "airepo:runner:manage";

// ---------------------------------------------------------------------------
// Resource identifier helpers
// ---------------------------------------------------------------------------

/// Build a resource id for a service, e.g. `airepo.service.svc-xxx`.
pub fn service_resource_id(service_id: &str) -> String {
    format!("airepo.service.{service_id}")
}

/// Build a resource id for a tool, e.g. `airepo.tool.tool-xxx`.
pub fn tool_resource_id(tool_id: &str) -> String {
    format!("airepo.tool.{tool_id}")
}

// ---------------------------------------------------------------------------
// User context (identity layer)
// ---------------------------------------------------------------------------

/// Represents an authenticated caller.
///
/// Phase-1 single-user mode uses the `default_admin()` constructor.
/// Team deployments obtain this from the `Parent` identity shell
/// (JWT / OAuth2 token introspection / upstream headers).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct UserContext {
    /// Unique user identifier
    pub user_id: String,
    /// Human-readable username
    pub username: String,
    /// Assigned role identifiers
    pub roles: Vec<String>,
    /// Effective permission strings (already resolved from roles)
    pub permissions: Vec<String>,
    /// Tenant / workspace
    pub tenant_id: String,
    /// Project scope (may be empty for platform-wide access)
    pub project_id: Option<String>,
    /// Whether the caller has unrestricted admin access
    pub is_admin: bool,
}

impl UserContext {
    /// Create the default admin context for Phase-1 single-user mode.
    ///
    /// Every permission check returns `true` for this context.
    pub fn default_admin() -> Self {
        Self {
            user_id: "admin".to_string(),
            username: "admin".to_string(),
            roles: vec!["admin".to_string()],
            permissions: vec![
                SERVICE_LIST.to_string(),
                SERVICE_VIEW.to_string(),
                SERVICE_ADD.to_string(),
                SERVICE_EDIT.to_string(),
                SERVICE_REMOVE.to_string(),
                SERVICE_SYNC.to_string(),
                TOOL_VIEW.to_string(),
                TOOL_INVOKE.to_string(),
                TOOL_TEST.to_string(),
                CONNECTOR_EXPORT.to_string(),
                MCP_VIEW.to_string(),
                MCP_MANAGE.to_string(),
                RUNNER_VIEW.to_string(),
                RUNNER_MANAGE.to_string(),
            ],
            tenant_id: "default".to_string(),
            project_id: Some("default".to_string()),
            is_admin: true,
        }
    }

    /// Check whether the caller holds a specific permission string.
    ///
    /// Admin callers always pass.
    pub fn has_permission(&self, permission: &str) -> bool {
        self.is_admin || self.permissions.iter().any(|p| p == permission)
    }

    /// Quick permission guard – returns an error when the caller lacks the
    /// required permission.
    pub fn require_permission(
        &self,
        permission: &str,
    ) -> Result<(), AuthorizationError> {
        if self.has_permission(permission) {
            Ok(())
        } else {
            Err(AuthorizationError::MissingPermission {
                user_id: self.user_id.clone(),
                required: permission.to_string(),
            })
        }
    }
}

// ---------------------------------------------------------------------------
// Authorization error
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, serde::Serialize)]
pub enum AuthorizationError {
    /// The caller does not hold the required permission.
    MissingPermission {
        user_id: String,
        required: String,
    },
    /// No authentication context was provided.
    NotAuthenticated,
}

impl std::fmt::Display for AuthorizationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingPermission { user_id, required } => {
                write!(f, "user `{user_id}` lacks required permission `{required}`")
            }
            Self::NotAuthenticated => write!(f, "not authenticated"),
        }
    }
}

impl std::error::Error for AuthorizationError {}
