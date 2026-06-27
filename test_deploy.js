async function run() {
  const baseUrl = 'http://127.0.0.1:18180';

  // 0. Get runner ID
  const runnersRes = await fetch(`${baseUrl}/admin/runners`);
  const runners = await runnersRes.json();
  const runnerId = runners[0].id;
  console.log("Using runner:", runnerId);
  
  // 1. Create service
  console.log("Creating service...");
  let res = await fetch(`${baseUrl}/admin/services`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      tenant_id: 'default',
      project_id: 'default',
      environment: 'dev',
      service_type: 'mcp',
      name: 'sqlite-mcp-test',
      display_name: 'sqlite-mcp',
      description: 'SQLite MCP Server test',
      tags: ['test']
    })
  });
  if (!res.ok) throw new Error(await res.text());
  const svc = await res.json();
  console.log("Service created:", svc.id);

  // 2. Upsert config
  console.log("Upserting config...");
  res = await fetch(`${baseUrl}/admin/services/${svc.id}/mcp-config`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      mode: 'managed_local',
      transport: 'stdio',
      source_type: 'git',
      package_name: '',
      command: 'npm',
      args_json: '["run", "start"]',
      git_url: 'https://github.com/mzx1314/sqlite-mcp-server.git',
      git_ref: 'main',
      runner_node_id: runnerId
    })
  });
  if (!res.ok) throw new Error(await res.text());

  // 3. Deploy
  console.log("Deploying...");
  res = await fetch(`${baseUrl}/admin/services/${svc.id}/runtime/deploy`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      service_id: svc.id,
      service_type: 'mcp',
      source_type: 'git',
      source_url: 'https://github.com/mzx1314/sqlite-mcp-server.git',
      package_name: ''
    })
  });
  if (!res.ok) throw new Error(await res.text());
  console.log("Deploy triggered. Wait a bit for it to finish installing dependencies...");
  
  // Wait 15 seconds for git clone and npm install
  setTimeout(async () => {
    console.log("Starting service...");
    res = await fetch(`${baseUrl}/admin/services/${svc.id}/runtime/start`, {
      method: 'POST'
    });
    console.log("Started.");
    
    // Sync tools
    setTimeout(async () => {
       console.log("Syncing tools...");
       res = await fetch(`${baseUrl}/admin/services/${svc.id}/mcp-sync`, {
         method: 'POST'
       });
       console.log("Tools synced!");
    }, 5000);
  }, 20000);
}

run().catch(console.error);
