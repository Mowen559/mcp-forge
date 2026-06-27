// ---------------------------------------------------------------------------
// Resource Registry – trait + implementations for permission-center-service
// ---------------------------------------------------------------------------
//
// Phase-1 ships with a NoopResourceRegistry that logs registration events.
// A future phase will add an HttpResourceRegistry that posts to the
// Parent permission-center-service REST API.

use ai_service_repository_core::ResourceRegisterPayload;

// ---------------------------------------------------------------------------
// Async trait
// ---------------------------------------------------------------------------

/// Abstraction for registering / unregistering airepo resources with the
/// permission-center-service.
#[axum::async_trait]
pub trait ResourceRegistry: Send + Sync {
    /// Register (create or update) a resource.
    async fn register(&self, payload: &ResourceRegisterPayload);

    /// Unregister (soft-delete) a resource by its resource_id.
    async fn unregister(&self, resource_id: &str);
}

// ---------------------------------------------------------------------------
// No-op implementation (Phase-1 default)
// ---------------------------------------------------------------------------

/// Phase-1 no-op implementation that logs registration events but performs no
/// HTTP calls.  Suitable for single-user / standalone deployments.
#[derive(Clone, Debug)]
pub struct NoopResourceRegistry;

#[axum::async_trait]
impl ResourceRegistry for NoopResourceRegistry {
    async fn register(&self, payload: &ResourceRegisterPayload) {
        tracing::info!(
            resource_id = %payload.resource_id,
            resource_type = %payload.resource_type,
            title = %payload.title,
            "[resource-registry] register (no-op)"
        );
    }

    async fn unregister(&self, resource_id: &str) {
        tracing::info!(
            resource_id = %resource_id,
            "[resource-registry] unregister (no-op)"
        );
    }
}

// ---------------------------------------------------------------------------
// HTTP implementation (reserved for team deployment)
// ---------------------------------------------------------------------------

/// Resource registry that posts to the Parent permission-center-service REST
/// API.  Not yet wired — reserved for Phase 2.
#[allow(dead_code)]
pub struct HttpResourceRegistry {
    base_url: String,
    client: reqwest::Client,
}

#[allow(dead_code)]
impl HttpResourceRegistry {
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            client: reqwest::Client::new(),
        }
    }
}

// ---------------------------------------------------------------------------
// Helper – convenience methods that work with any registry impl
// ---------------------------------------------------------------------------

/// Register a service and all its tools with the permission-center-service.
pub async fn register_service_and_tools(
    registry: &dyn ResourceRegistry,
    service_id: &str,
    service_name: &str,
    owner: &str,
    tool_ids: &[(&str, &str)], // (tool_id, tool_name)
) {
    registry
        .register(&ResourceRegisterPayload::for_service(
            service_id,
            service_name,
            owner,
        ))
        .await;
    for (tool_id, tool_name) in tool_ids {
        registry
            .register(&ResourceRegisterPayload::for_tool(
                tool_id,
                tool_name,
                service_id,
                owner,
            ))
            .await;
    }
}

/// Unregister a service and all its tools.
pub async fn unregister_service_and_tools(
    registry: &dyn ResourceRegistry,
    service_id: &str,
    tool_ids: &[&str],
) {
    let service_resource_id = ai_service_repository_core::service_resource_id(service_id);
    registry.unregister(&service_resource_id).await;
    for tool_id in tool_ids {
        let tool_resource_id = ai_service_repository_core::tool_resource_id(tool_id);
        registry.unregister(&tool_resource_id).await;
    }
}
