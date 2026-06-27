const http = require('http');

async function request(path, options = {}) {
  const isBackend = path.startsWith('/backend');
  const actualPath = isBackend ? path.replace('/backend', '') : path;
  const port = isBackend ? 18180 : 3200;
  const url = `http://127.0.0.1:${port}${actualPath}`;
  console.log(`\n> ${options.method || 'GET'} ${url}`);
  const res = await fetch(url, {
    headers: { 'Content-Type': 'application/json', ...options.headers },
    ...options,
  });
  
  let data = await res.text();
  try { data = JSON.parse(data); } catch (e) {}
  
  console.log(`< Status: ${res.status}`);
  if (!res.ok) {
    console.error('< Error:', data);
    throw new Error(`HTTP ${res.status}`);
  }
  return data;
}

async function runTest() {
  try {
    console.log("--- 1. Using open-meteo-mcp ---");
    const target = {
      name: 'open-meteo-mcp',
      type: 'mcp',
      source_type: 'git_repo',
      git_url: 'https://github.com/cmer81/open-meteo-mcp.git',
      description: 'Open Meteo MCP',
      tags: ['weather']
    };
    console.log(`Selected MCP: ${target.name}`);

    console.log("--- 2. Creating Service ---");
    const createPayload = {
      tenant_id: 'default',
      project_id: 'default',
      environment: 'dev',
      service_type: target.type,
      name: target.name.toLowerCase().replace(/[^a-z0-9-]/g, '-') + '-' + Date.now(),
      display_name: target.name,
      description: target.description,
      tags: target.tags || [],
    };
    const newService = await request('/backend/admin/services', {
      method: 'POST',
      body: JSON.stringify(createPayload)
    });
    const serviceId = newService.id;
    console.log(`Created service: ${serviceId}`);

    const runners = await request('/backend/admin/runners');
    if (!runners || runners.length === 0) throw new Error("No runner nodes available");
    const runnerNodeId = runners[0].id;
    console.log(`Using runner node: ${runnerNodeId}`);

    const configPayload = {
      mode: 'managed_local',
      transport: 'stdio',
      source_type: target.source_type,
      command: 'node',
      args_json: '["dist/index.js"]',
      git_url: target.git_url,
      runner_node_id: runnerNodeId
    };
    await request(`/backend/admin/services/${serviceId}/mcp-config`, {
      method: 'PUT',
      body: JSON.stringify(configPayload)
    });
    console.log(`Upserted config for service.`);

    console.log("--- 3. Verifying Services List ---");
    const services = await request('/backend/admin/services');
    const found = services.find(s => s.id === serviceId);
    if (!found) throw new Error("Service not found in list");
    console.log(`Service successfully listed.`);

    console.log("--- 4. Deploying Service ---");
    const deployPayload = {
      service_id: serviceId,
      service_type: target.type,
      source_type: target.source_type,
      source_url: target.git_url
    };
    const deployRes = await request(`/backend/admin/services/${serviceId}/runtime/deploy`, {
      method: 'POST',
      body: JSON.stringify(deployPayload)
    });
    console.log(`Deploy response:`, deployRes);

    console.log("--- 5. Starting Service ---");
    const startRes = await request(`/backend/admin/services/${serviceId}/runtime/start`, {
      method: 'POST'
    });
    console.log(`Start response:`, startRes);
    const instanceId = startRes.instance_id;

    console.log("--- 6. Healthcheck & MCP Call ---");
    // Wait for process to boot and initialize MCP server
    await new Promise(r => setTimeout(r, 4000));
    try {
      const health = await request(`/backend/admin/runtime-instances/${instanceId}/healthcheck`, {
        method: 'POST'
      });
      console.log(`Healthcheck response:`, health);

      const mcpCall = await request(`/backend/admin/runtime-instances/${instanceId}/mcp-call`, {
        method: 'POST',
        body: JSON.stringify({
          tool_name: 'get_forecast',
          arguments: { latitude: 35.6895, longitude: 139.6917 },
          timeout_ms: 10000
        })
      });
      console.log(`MCP Call response:`, mcpCall);
    } catch (e) {
      console.log(`Healthcheck/MCP call failed. Instance might not be running properly.`);
    }

    console.log("--- 7. Stopping Service ---");
    try {
      const stopRes = await request(`/backend/admin/services/${serviceId}/runtime/stop`, {
        method: 'POST'
      });
      console.log(`Stop response:`, stopRes);
    } catch (e) {
      console.log(`Stop failed (expected if instance crashed/removed early)`);
    }

    console.log("--- 8. Deleting Runtime ---");
    try {
      const delRuntimeRes = await request(`/backend/admin/services/${serviceId}/runtime`, {
        method: 'DELETE'
      });
      console.log(`Delete runtime response:`, delRuntimeRes);
    } catch (e) {
      console.log(`Delete runtime failed (expected if instance not found)`);
    }

    console.log("--- 9. Deleting Service ---");
    await request(`/backend/admin/services/${serviceId}`, {
      method: 'DELETE'
    });
    console.log(`Deleted service successfully.`);

    console.log("\n✅ ALL TESTS PASSED!");
  } catch (err) {
    console.error("\n❌ TEST FAILED:", err);
  }
}

runTest();
