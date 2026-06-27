// Base is proxied by Next.js rewrites: /backend/* → AIREPO_BACKEND_URL
// In development: http://127.0.0.1:18180, in production: set AIREPO_BACKEND_URL env var
const API = '/backend';

async function request(path, options = {}) {
  const res = await fetch(`${API}${path}`, {
    headers: { 'Content-Type': 'application/json', ...options.headers },
    ...options,
  });
  if (!res.ok) {
    const text = await res.text().catch(() => '');
    throw new Error(`[${res.status}] ${text || res.statusText}`);
  }
  const ct = res.headers.get('content-type') || '';
  return ct.includes('json') ? res.json() : res.text();
}

export function getServices() {
  return request('/admin/services');
}

export function discoverLocalServices() {
  return request('/admin/discovery/local');
}

export function getService(id) {
  return request(`/admin/services/${id}`);
}

export function createService(body) {
  return request('/admin/services', { method: 'POST', body: JSON.stringify(body) });
}

export function getServiceTools(serviceId) {
  return request(`/admin/services/${serviceId}/tools`);
}

export function createTool(serviceId, body) {
  return request(`/admin/services/${serviceId}/tools`, { method: 'POST', body: JSON.stringify(body) });
}

export function getHttpServiceConfig(serviceId) {
  return request(`/admin/services/${serviceId}/http-config`);
}

export function upsertHttpServiceConfig(serviceId, body) {
  return request(`/admin/services/${serviceId}/http-config`, { method: 'PUT', body: JSON.stringify(body) });
}

export function getMcpServiceConfig(serviceId) {
  return request(`/admin/services/${serviceId}/mcp-config`);
}

export function upsertMcpServiceConfig(serviceId, body) {
  return request(`/admin/services/${serviceId}/mcp-config`, { method: 'PUT', body: JSON.stringify(body) });
}

export function parseGithubMcp(url) {
  return request('/admin/mcp/parse-github', { method: 'POST', body: JSON.stringify({ url }) });
}

export function getEnvironmentStatus() {
  return request('/admin/environment');
}

export function installEnvironmentTool(toolName) {
  return request('/admin/environment/install', { method: 'POST', body: JSON.stringify({ tool_name: toolName }) });
}

export function importHttpOpenapi(serviceId) {
  return request(`/admin/services/${serviceId}/http-import`, { method: 'POST' });
}

export function syncMcpTools(serviceId) {
  return request(`/admin/services/${serviceId}/mcp-sync`, { method: 'POST' });
}

export function getHttpToolConfig(toolId) {
  return request(`/admin/tools/${toolId}/http-config`);
}

export function upsertHttpToolConfig(toolId, body) {
  return request(`/admin/tools/${toolId}/http-config`, { method: 'PUT', body: JSON.stringify(body) });
}

export function getMcpToolConfig(toolId) {
  return request(`/admin/tools/${toolId}/mcp-config`);
}

export function upsertMcpToolConfig(toolId, body) {
  return request(`/admin/tools/${toolId}/mcp-config`, { method: 'PUT', body: JSON.stringify(body) });
}

export function listAllTools() {
  return request('/ai/tools');
}

export function deleteTool(toolId) {
  return request(`/admin/tools/${toolId}`, { method: 'DELETE' });
}

export function updateToolTags(toolId, tags) {
  return request(`/admin/tools/${toolId}/tags`, { method: 'PUT', body: JSON.stringify({ tags }) });
}

export function getToolSchema(toolName) {
  return request(`/ai/tools/${toolName}/schema`);
}

export function invokeTool(toolName, body) {
  return request(`/ai/tools/${toolName}/invoke`, { method: 'POST', body: JSON.stringify(body) });
}

export function getBootstrap() {
  return request('/admin/bootstrap');
}

export function getRunners() {
  return request('/admin/runners');
}

export function getRunner(id) {
  return request(`/admin/runners/${id}`);
}

export function registerRunner(body) {
  return request(`/runner/register`, { method: 'POST', body: JSON.stringify(body) });
}

export function getServiceRuntime(serviceId) {
  return request(`/admin/services/${serviceId}/runtime`);
}

export function startRuntime(serviceId) {
  return request(`/admin/services/${serviceId}/runtime/start`, { method: 'POST' });
}

export function stopRuntime(serviceId) {
  return request(`/admin/services/${serviceId}/runtime/stop`, { method: 'POST' });
}

export function deployRuntime(serviceId, body) {
  return request(`/admin/services/${serviceId}/runtime/deploy`, { method: 'POST', body: JSON.stringify(body) });
}

export function restartRuntime(serviceId) {
  return request(`/admin/services/${serviceId}/runtime/restart`, { method: 'POST' });
}

export function deleteRuntime(serviceId) {
  return request(`/admin/services/${serviceId}/runtime`, { method: 'DELETE' });
}

export function listRuntimeInstances(serviceId) {
  return request(`/admin/services/${serviceId}/runtime-instances`);
}

export function getRuntimeLogs(instanceId) {
  return request(`/admin/runtime-instances/${instanceId}/logs`);
}

export function invokeRuntimeMcp(instanceId, body) {
  return request(`/admin/runtime-instances/${instanceId}/mcp-call`, {
    method: 'POST',
    body: JSON.stringify(body),
  });
}

// Auth config
export function getAuthConfig(serviceId) {
  return request(`/admin/services/${serviceId}/auth-config`);
}

export function upsertAuthConfig(serviceId, body) {
  return request(`/admin/services/${serviceId}/auth-config`, { method: 'PUT', body: JSON.stringify(body) });
}

export function deleteAuthConfig(serviceId) {
  return request(`/admin/services/${serviceId}/auth-config`, { method: 'DELETE' });
}

// Skill config
export function getSkillConfig(serviceId) {
  return request(`/admin/services/${serviceId}/skill-config`);
}

export function upsertSkillConfig(serviceId, body) {
  return request(`/admin/services/${serviceId}/skill-config`, { method: 'PUT', body: JSON.stringify(body) });
}

export function deploySkill(serviceId, body) {
  return request(`/admin/services/${serviceId}/skill-deploy`, { method: 'POST', body: JSON.stringify(body) });
}

export function getSkillSchema(serviceId) {
  return request(`/admin/services/${serviceId}/skill-schema`);
}

// gRPC config
export function getGrpcConfig(serviceId) {
  return request(`/admin/services/${serviceId}/grpc-config`);
}

export function upsertGrpcConfig(serviceId, body) {
  return request(`/admin/services/${serviceId}/grpc-config`, { method: 'PUT', body: JSON.stringify(body) });
}

export function parseGrpcProto(serviceId, body) {
  return request(`/admin/services/${serviceId}/grpc-parse`, { method: 'POST', body: JSON.stringify(body) });
}

// Connector / agent detection
export function detectAgents() {
  return request('/connectors/detect');
}

export function getCodexConfig() {
  return request('/connectors/codex/config');
}

export function getClaudeConfig() {
  return request('/connectors/claude/config');
}

export function getCursorConfig() {
  return request('/connectors/cursor/config');
}

export function getOpenaiToolsSchema() {
  return request('/connectors/openai/tools-schema');
}

export function registerCodex() {
  return request('/connectors/codex/register', { method: 'POST' });
}

export function registerClaude() {
  return request('/connectors/claude/register', { method: 'POST' });
}

export function registerCursor() {
  return request('/connectors/cursor/register', { method: 'POST' });
}

export function getGeminiConfig() {
  return request('/connectors/gemini/config');
}

export function registerGemini() {
  return request('/connectors/gemini/register', { method: 'POST' });
}

export function uninstallSkill(agent, skillName) {
  return request(`/connectors/${agent}/uninstall-skill`, { method: 'POST', body: JSON.stringify({ skill_name: skillName }) });
}

// Service delete
export function deleteService(serviceId) {
  return request(`/admin/services/${serviceId}`, { method: 'DELETE' });
}

export function getDeletedServices() {
  return request('/admin/services/deleted');
}

export function restoreService(serviceId) {
  return request(`/admin/services/${serviceId}/restore`, { method: 'POST' });
}

export function deployServiceRuntime(serviceId, body) {
  return request(`/admin/services/${serviceId}/runtime/deploy`, { method: 'POST', body: JSON.stringify(body || {}) });
}

export function undeployServiceRuntime(serviceId) {
  return request(`/admin/services/${serviceId}/runtime/deploy`, { method: 'DELETE' });
}

export function forceDeleteService(serviceId) {
  return request(`/admin/services/${serviceId}/force`, { method: 'DELETE' });
}

export function updateServiceTags(serviceId, tags) {
  return request(`/admin/services/${serviceId}/tags`, { method: 'PUT', body: JSON.stringify({ tags }) });
}

// Instance health check
export function runInstanceHealthcheck(instanceId) {
  return request(`/admin/runtime-instances/${instanceId}/healthcheck`, { method: 'POST' });
}

// Connector export snapshots
export function listConnectorExports() {
  return request('/admin/connector-exports');
}

export function getConnectorExport(snapshotId) {
  return request(`/admin/connector-exports/${snapshotId}`);
}

export function generateConnectorExport(body) {
  return request('/admin/connector-exports/generate', { method: 'POST', body: JSON.stringify(body) });
}

export function getMarket(type, q, page) {
  const query = new URLSearchParams({ type, q, page: page.toString() }).toString();
  return request(`/admin/marketplace?${query}`);
}
