const fs = require('fs');
async function run() {
  const baseUrl = 'http://127.0.0.1:18180';

  const runnersRes = await fetch(`${baseUrl}/admin/runners`);
  const runners = await runnersRes.json();
  const runnerId = runners[0].id;
  
  // Try to find if mock-mcp exists
  let services = [];
  try {
     const svcsRes = await fetch(`${baseUrl}/admin/services`);
     services = await svcsRes.json();
  } catch(e) {}
  let svc = services.find(s => s.name === 'mock-mcp-2');
  
  if (!svc) {
      console.log("Creating service...");
      let res = await fetch(`${baseUrl}/admin/services`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          tenant_id: 'default',
          project_id: 'default',
          environment: 'dev',
          service_type: 'mcp',
          name: 'mock-mcp-2',
          display_name: 'mock-mcp',
          description: 'Mock MCP Server',
          tags: ['mock']
        })
      });
      if (!res.ok) throw new Error(await res.text());
      svc = await res.json();
  }
  console.log("Service ID:", svc.id);

  console.log("Upserting config...");
  let res = await fetch(`${baseUrl}/admin/services/${svc.id}/mcp-config`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      mode: 'managed_local',
      transport: 'stdio',
      source_type: 'local',
      package_name: '',
      command: 'node',
      args_json: JSON.stringify([require('path').resolve('./mock-mcp.js')]),
      runner_node_id: runnerId
    })
  });
  if (!res.ok) throw new Error(await res.text());

  console.log("Deploying...");
  res = await fetch(`${baseUrl}/admin/services/${svc.id}/runtime/deploy`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      service_id: svc.id,
      service_type: 'mcp',
      source_type: 'local'
    })
  });
  if (!res.ok) throw new Error(await res.text());
  
  setTimeout(async () => {
    console.log("Starting...");
    await fetch(`${baseUrl}/admin/services/${svc.id}/runtime/start`, { method: 'POST' });
    
    setTimeout(async () => {
       console.log("Syncing tools...");
       await fetch(`${baseUrl}/admin/services/${svc.id}/mcp-sync`, { method: 'POST' });
       console.log("Tools synced! Now invoking...");
       
       res = await fetch(`${baseUrl}/ai/tools/hello_world/invoke`, {
         method: 'POST',
         headers: { 'Content-Type': 'application/json' },
         body: JSON.stringify({ name: 'User' })
       });
       console.log("Invoke result:", await res.text());
    }, 2000);
  }, 2000);
}
run().catch(console.error);
