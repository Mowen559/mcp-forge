// ---------------------------------------------------------------------------
// Resource registration data types
// ---------------------------------------------------------------------------
//
// These types describe the payload exchanged with permission-center-service
// when registering / unregistering service and tool resources.
//
// The actual async trait and implementations live in the server crate
// (server/src/resource_registry.rs).

use std::collections::HashMap;

use crate::permission::{service_resource_id, tool_resource_id};

/// Platform identifier used in permission-center-service resource records.
pub const AIREPO_PLATFORM: &str = "airepo";

/// Resource type constants understood by permission-center-service.
pub mod resource_type {
    pub const SERVICE: &str = "airepo_service";
    pub const TOOL: &str = "airepo_tool";
}

/// Visibility scope for a resource.
pub mod visibility_scope {
    pub const PRIVATE: &str = "PRIVATE";
    pub const TEAM: &str = "TEAM";
    pub const PUBLIC: &str = "PUBLIC";
}

/// Payload for registering (upserting) a resource with permission-center-service.
///
/// Maps to `ResourceUpsertRequest` in the Java permission-center-service.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ResourceRegisterPayload {
    pub resource_id: String,
    pub platform: String,
    pub external_id: String,
    pub resource_type: String,
    pub title: String,
    pub owner_user_id: String,
    pub owner_team_id: String,
    pub visibility_scope: String,
    pub attrs: HashMap<String, serde_json::Value>,
}

impl ResourceRegisterPayload {
    /// Build a payload for a service resource.
    pub fn for_service(service_id: &str, name: &str, owner: &str) -> Self {
        Self {
            resource_id: service_resource_id(service_id),
            platform: AIREPO_PLATFORM.to_string(),
            external_id: service_id.to_string(),
            resource_type: resource_type::SERVICE.to_string(),
            title: name.to_string(),
            owner_user_id: owner.to_string(),
            owner_team_id: String::new(),
            visibility_scope: visibility_scope::PRIVATE.to_string(),
            attrs: HashMap::new(),
        }
    }

    /// Build a payload for a tool resource.
    pub fn for_tool(tool_id: &str, tool_name: &str, service_id: &str, owner: &str) -> Self {
        let mut attrs = HashMap::new();
        attrs.insert(
            "service_id".to_string(),
            serde_json::Value::String(service_id.to_string()),
        );
        Self {
            resource_id: tool_resource_id(tool_id),
            platform: AIREPO_PLATFORM.to_string(),
            external_id: tool_id.to_string(),
            resource_type: resource_type::TOOL.to_string(),
            title: tool_name.to_string(),
            owner_user_id: owner.to_string(),
            owner_team_id: String::new(),
            visibility_scope: visibility_scope::PRIVATE.to_string(),
            attrs,
        }
    }
}
