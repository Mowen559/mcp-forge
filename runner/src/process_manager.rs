use std::collections::HashMap;
use std::process::Stdio;
use std::sync::Arc;

use ai_service_repository_core::{
    McpContent, McpTransport, RunnerMcpCallResponse, RuntimeInstanceStatus,
};
use tokio::process::{Child, Command};
use tokio::sync::Mutex;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RestartPolicy {
    Never,
    OnFailure,
    Always,
}

impl RestartPolicy {
    pub fn from_str(s: Option<&str>) -> Self {
        match s {
            Some("always") => RestartPolicy::Always,
            Some("on_failure") => RestartPolicy::OnFailure,
            _ => RestartPolicy::Never,
        }
    }

    pub fn should_restart(&self, exit_code: Option<i32>) -> bool {
        match self {
            RestartPolicy::Never => false,
            RestartPolicy::OnFailure => exit_code.map(|c| c != 0).unwrap_or(true),
            RestartPolicy::Always => true,
        }
    }
}

pub struct ProcessInstance {
    pub instance_id: String,
    #[allow(dead_code)]
    pub runtime_spec_id: String,
    #[allow(dead_code)]
    pub service_id: String,
    pub child: Option<Child>,
    pub status: RuntimeInstanceStatus,
    pub resolved_endpoint: Option<String>,
    pub started_at: Option<String>,
    pub last_error: Option<String>,
    pub logs: String,
    pub transport: McpTransport,
    pub command: String,
    pub args: Vec<String>,
    pub env: HashMap<String, String>,
    pub working_dir: Option<String>,
    pub restart_policy: RestartPolicy,
}

pub struct ProcessManager {
    instances: Arc<Mutex<HashMap<String, ProcessInstance>>>,
    env_manager: crate::env_manager::EnvManager,
    git_manager: crate::git_manager::GitManager,
}

impl ProcessManager {
    pub fn new() -> Self {
        Self {
            instances: Arc::new(Mutex::new(HashMap::new())),
            env_manager: crate::env_manager::EnvManager::new(),
            git_manager: crate::git_manager::GitManager::new(),
        }
    }

    pub async fn start_process(
        &self,
        instance_id: String,
        runtime_spec_id: String,
        service_id: String,
        command: String,
        args: Vec<String>,
        env: HashMap<String, String>,
        working_dir: Option<String>,
        _transport: McpTransport,
        endpoint_hint: Option<String>,
        restart_policy: RestartPolicy,
    ) -> Result<ProcessStartResult, String> {
        let mut resolved_command = match command.as_str() {
            "node" => self.env_manager.ensure_node().await?.0.to_string_lossy().to_string(),
            "npm" => self.env_manager.ensure_node().await?.1.to_string_lossy().to_string(),
            "npx" => self.env_manager.ensure_node().await?.2.to_string_lossy().to_string(),
            "python" | "python3" => self.env_manager.ensure_python().await?.to_string_lossy().to_string(),
            _ => command.clone(),
        };

        if let Ok(path) = which::which(&resolved_command) {
            resolved_command = path.to_string_lossy().to_string();
        }

        let mut cmd = if cfg!(target_os = "windows") && (resolved_command.ends_with(".cmd") || resolved_command.ends_with(".bat")) {
            let mut c = Command::new("cmd");
            c.arg("/c").arg(&resolved_command);
            c
        } else {
            Command::new(&resolved_command)
        };
        cmd.args(&args);

        for (key, value) in &env {
            cmd.env(key, value);
        }

        // Force UTF-8 on Windows
        cmd.env("PYTHONIOENCODING", "utf-8");
        cmd.env("LANG", "en_US.UTF-8");
        cmd.env("LC_ALL", "en_US.UTF-8");

        if let Some(dir) = &working_dir {
            cmd.current_dir(dir);
        }

        cmd.stdin(Stdio::piped());
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());

        let child = cmd
            .spawn()
            .map_err(|error| format!("failed to spawn process: {error}"))?;

        let started_at = chrono_now();
        let resolved_endpoint = endpoint_hint.clone();

        let mut instance = ProcessInstance {
            instance_id: instance_id.clone(),
            runtime_spec_id,
            service_id,
            child: Some(child),
            status: RuntimeInstanceStatus::Starting,
            resolved_endpoint: resolved_endpoint.clone(),
            started_at: Some(started_at),
            last_error: None,
            logs: String::new(),
            transport: _transport,
            command,
            args,
            env,
            working_dir,
            restart_policy: restart_policy.clone(),
        };

        // Capture stderr in background
        if let Some(stderr) = instance.child.as_mut().and_then(|c| c.stderr.take()) {
            let instance_id_clone = instance_id.clone();
            let instances_ref = Arc::clone(&self.instances);
            tokio::spawn(async move {
                use tokio::io::AsyncBufReadExt;
                let mut reader = tokio::io::BufReader::new(stderr);
                let mut buf = Vec::new();
                while let Ok(bytes_read) = reader.read_until(b'\n', &mut buf).await {
                    if bytes_read == 0 { break; }
                    let line = match String::from_utf8(buf.clone()) {
                        Ok(s) => s,
                        Err(_) => {
                            let (cow, _, _) = encoding_rs::GBK.decode(&buf);
                            cow.into_owned()
                        }
                    };
                    let mut instances = instances_ref.lock().await;
                    if let Some(inst) = instances.get_mut(&instance_id_clone) {
                        if inst.logs.len() < 100_000 {
                            inst.logs.push_str(&line);
                        }
                    }
                    buf.clear();
                }
            });
        }

        // Monitor process exit in background with restart policy
        if let Some(mut child_inner) = instance.child.take() {
            let instance_id_clone = instance_id.clone();
            let instances_ref = Arc::clone(&self.instances);
            let restart_policy_clone = restart_policy.clone();
            let command_clone = instance.command.clone();
            let args_clone = instance.args.clone();
            let env_clone = instance.env.clone();
            let working_dir_clone = instance.working_dir.clone();
            tokio::spawn(async move {
                let status = child_inner.wait().await;
                let mut instances = instances_ref.lock().await;
                if let Some(inst) = instances.get_mut(&instance_id_clone) {
                    match status {
                        Ok(exit_status) => {
                            let exit_code = exit_status.code();
                            if exit_status.success() {
                                inst.status = RuntimeInstanceStatus::Stopped;
                            } else {
                                inst.status = RuntimeInstanceStatus::Failed;
                                inst.last_error = Some(format!(
                                    "process exited with code {:?}",
                                    exit_code
                                ));
                            }
                            // Check restart policy
                            if restart_policy_clone.should_restart(exit_code) {
                                tracing::info!(
                                    instance_id = %instance_id_clone,
                                    ?exit_code,
                                    "restart policy triggered, restarting process"
                                );
                                // Spawn new process
                                let mut cmd = Command::new(&command_clone);
                                cmd.args(&args_clone);
                                for (key, value) in &env_clone {
                                    cmd.env(key, value);
                                }
                                if let Some(dir) = &working_dir_clone {
                                    cmd.current_dir(dir);
                                }
                                cmd.stdin(std::process::Stdio::piped());
                                cmd.stdout(std::process::Stdio::piped());
                                cmd.stderr(std::process::Stdio::piped());
                                match cmd.spawn() {
                                    Ok(new_child) => {
                                        inst.child = Some(new_child);
                                        inst.status = RuntimeInstanceStatus::Running;
                                        inst.last_error = None;
                                        inst.started_at = Some(chrono_now());
                                    }
                                    Err(e) => {
                                        inst.last_error = Some(format!("restart failed: {e}"));
                                    }
                                }
                            }
                        }
                        Err(error) => {
                            inst.status = RuntimeInstanceStatus::Failed;
                            inst.last_error = Some(format!("process wait error: {error}"));
                        }
                    }
                }
            });
        }

        // Transition to running after brief startup period
        instance.status = RuntimeInstanceStatus::Running;

        let result = ProcessStartResult {
            instance_id: instance.instance_id.clone(),
            status: instance.status.clone(),
            resolved_endpoint: instance.resolved_endpoint.clone(),
            started_at: instance.started_at.clone(),
        };

        self.instances
            .lock()
            .await
            .insert(instance_id.clone(), instance);

        Ok(result)
    }

    pub async fn stop_process(&self, instance_id: &str) -> Result<(), String> {
        let mut instances = self.instances.lock().await;
        if let Some(instance) = instances.get_mut(instance_id) {
            if let Some(mut child) = instance.child.take() {
                let _ = child.kill().await;
            }
            instance.status = RuntimeInstanceStatus::Stopped;
            Ok(())
        } else {
            Err(format!("instance `{instance_id}` not found"))
        }
    }

    pub async fn get_instance_status(
        &self,
        instance_id: &str,
    ) -> Result<ProcessStatusResult, String> {
        let instances = self.instances.lock().await;
        if let Some(instance) = instances.get(instance_id) {
            Ok(ProcessStatusResult {
                instance_id: instance.instance_id.clone(),
                status: instance.status.clone(),
                resolved_endpoint: instance.resolved_endpoint.clone(),
                started_at: instance.started_at.clone(),
                last_error: instance.last_error.clone(),
            })
        } else {
            Err(format!("instance `{instance_id}` not found"))
        }
    }

    pub async fn get_instance_logs(&self, instance_id: &str) -> Result<String, String> {
        let instances = self.instances.lock().await;
        if let Some(instance) = instances.get(instance_id) {
            Ok(instance.logs.clone())
        } else {
            Err(format!("instance `{instance_id}` not found"))
        }
    }

    pub async fn mcp_call_tool(
        &self,
        instance_id: &str,
        tool_name: &str,
        arguments: serde_json::Value,
        _timeout_ms: Option<u64>,
    ) -> Result<RunnerMcpCallResponse, String> {
        let instances = self.instances.lock().await;
        let instance = instances
            .get(instance_id)
            .ok_or_else(|| format!("instance `{instance_id}` not found"))?;

        // For stdio transport, spawn a fresh process for the call
        // (the long-lived process is managed separately)
        if matches!(instance.transport, McpTransport::Stdio) {
            drop(instances);
            return self.mcp_call_stdio(instance_id, tool_name, arguments).await;
        }

        // For SSE/StreamableHTTP, use the resolved endpoint
        let endpoint = instance
            .resolved_endpoint
            .clone()
            .ok_or_else(|| "no resolved endpoint for this instance".to_string())?;

        drop(instances);
        self.mcp_call_http(&endpoint, tool_name, arguments).await
    }

    async fn mcp_call_stdio(
        &self,
        instance_id: &str,
        tool_name: &str,
        arguments: serde_json::Value,
    ) -> Result<RunnerMcpCallResponse, String> {
        let (command, args, env, working_dir) = {
            let instances = self.instances.lock().await;
            let instance = instances
                .get(instance_id)
                .ok_or_else(|| format!("instance `{instance_id}` not found"))?;
            (
                instance.command.clone(),
                instance.args.clone(),
                instance.env.clone(),
                instance.working_dir.clone(),
            )
        };

        let mut cmd = Command::new(&command);
        cmd.args(&args);
        for (key, value) in &env {
            cmd.env(key, value);
        }
        if let Some(dir) = &working_dir {
            cmd.current_dir(dir);
        }
        cmd.stdin(Stdio::piped());
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());

        let mut child = cmd
            .spawn()
            .map_err(|error| format!("failed to spawn MCP process: {error}"))?;

        let mut stdin = child.stdin.take().ok_or("failed to take stdin")?;
        let mut stdout = child.stdout.take().ok_or("failed to take stdout")?;

        // Send initialize
        let init_request = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-03-26",
                "capabilities": {},
                "clientInfo": { "name": "ai-service-runner", "version": "0.1.0" }
            }
        });

        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

        let init_bytes = serde_json::to_vec(&init_request).map_err(|e| e.to_string())?;
        stdin
            .write_all(&init_bytes)
            .await
            .map_err(|e| e.to_string())?;
        stdin.write_all(b"\n").await.map_err(|e| e.to_string())?;
        stdin.flush().await.map_err(|e| e.to_string())?;

        // Read initialize response
        let mut reader = BufReader::new(&mut stdout);
        let mut line = String::new();
        reader
            .read_line(&mut line)
            .await
            .map_err(|e| format!("failed to read initialize response: {e}"))?;

        // Send initialized notification
        let notification = serde_json::json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        });
        let notif_bytes = serde_json::to_vec(&notification).map_err(|e| e.to_string())?;
        stdin
            .write_all(&notif_bytes)
            .await
            .map_err(|e| e.to_string())?;
        stdin.write_all(b"\n").await.map_err(|e| e.to_string())?;
        stdin.flush().await.map_err(|e| e.to_string())?;

        // Send tools/call
        let call_request = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": tool_name,
                "arguments": arguments
            }
        });
        let call_bytes = serde_json::to_vec(&call_request).map_err(|e| e.to_string())?;
        stdin
            .write_all(&call_bytes)
            .await
            .map_err(|e| e.to_string())?;
        stdin.write_all(b"\n").await.map_err(|e| e.to_string())?;
        stdin.flush().await.map_err(|e| e.to_string())?;

        // Read tools/call response
        let mut response_line = String::new();
        let mut reader2 = BufReader::new(&mut stdout);
        reader2
            .read_line(&mut response_line)
            .await
            .map_err(|e| format!("failed to read tools/call response: {e}"))?;

        // Kill the temporary process
        let _ = child.kill().await;

        // Parse response
        let response: serde_json::Value =
            serde_json::from_str(response_line.trim()).map_err(|e| {
                format!(
                    "failed to parse MCP response: {e}, raw: {}",
                    response_line.trim()
                )
            })?;

        if let Some(error) = response.get("error") {
            return Ok(RunnerMcpCallResponse {
                content: vec![McpContent {
                    content_type: "text".to_string(),
                    text: Some(format!(
                        "MCP error: {}",
                        error
                            .get("message")
                            .and_then(|m| m.as_str())
                            .unwrap_or("unknown")
                    )),
                    resource: None,
                }],
                is_error: true,
            });
        }

        let result = response
            .get("result")
            .cloned()
            .unwrap_or(serde_json::json!({}));
        let content_array = result
            .get("content")
            .and_then(|c| c.as_array())
            .cloned()
            .unwrap_or_default();

        let content: Vec<McpContent> = content_array
            .iter()
            .map(|item| McpContent {
                content_type: item
                    .get("type")
                    .and_then(|t| t.as_str())
                    .unwrap_or("text")
                    .to_string(),
                text: item.get("text").and_then(|t| t.as_str()).map(String::from),
                resource: item.get("resource").cloned(),
            })
            .collect();

        let is_error = result
            .get("isError")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        Ok(RunnerMcpCallResponse { content, is_error })
    }

    async fn mcp_call_http(
        &self,
        endpoint: &str,
        tool_name: &str,
        arguments: serde_json::Value,
    ) -> Result<RunnerMcpCallResponse, String> {
        // For SSE/StreamableHTTP, use the same approach as mcp_client
        let client = reqwest::Client::new();

        // Initialize
        let init_request = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-03-26",
                "capabilities": {},
                "clientInfo": { "name": "ai-service-runner", "version": "0.1.0" }
            }
        });

        let init_response: serde_json::Value = client
            .post(endpoint)
            .json(&init_request)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| format!("failed to connect to MCP endpoint: {e}"))?
            .json()
            .await
            .map_err(|e| format!("failed to parse initialize response: {e}"))?;

        if init_response.get("error").is_some() {
            return Err(format!(
                "MCP initialize failed: {}",
                init_response
                    .get("error")
                    .and_then(|e| e.get("message"))
                    .and_then(|m| m.as_str())
                    .unwrap_or("unknown")
            ));
        }

        // tools/call
        let call_request = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": tool_name,
                "arguments": arguments
            }
        });

        let call_response: serde_json::Value = client
            .post(endpoint)
            .json(&call_request)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| format!("failed to call tool: {e}"))?
            .json()
            .await
            .map_err(|e| format!("failed to parse tools/call response: {e}"))?;

        if let Some(error) = call_response.get("error") {
            return Ok(RunnerMcpCallResponse {
                content: vec![McpContent {
                    content_type: "text".to_string(),
                    text: Some(format!(
                        "MCP error: {}",
                        error
                            .get("message")
                            .and_then(|m| m.as_str())
                            .unwrap_or("unknown")
                    )),
                    resource: None,
                }],
                is_error: true,
            });
        }

        let result = call_response
            .get("result")
            .cloned()
            .unwrap_or(serde_json::json!({}));
        let content_array = result
            .get("content")
            .and_then(|c| c.as_array())
            .cloned()
            .unwrap_or_default();

        let content: Vec<McpContent> = content_array
            .iter()
            .map(|item| McpContent {
                content_type: item
                    .get("type")
                    .and_then(|t| t.as_str())
                    .unwrap_or("text")
                    .to_string(),
                text: item.get("text").and_then(|t| t.as_str()).map(String::from),
                resource: item.get("resource").cloned(),
            })
            .collect();

        let is_error = result
            .get("isError")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        Ok(RunnerMcpCallResponse { content, is_error })
    }

    #[allow(dead_code)]
    pub async fn active_instance_count(&self) -> usize {
        let instances = self.instances.lock().await;
        instances
            .values()
            .filter(|inst| {
                matches!(
                    inst.status,
                    RuntimeInstanceStatus::Starting | RuntimeInstanceStatus::Running
                )
            })
            .count()
    }

    /// Deploy a skill or service by cloning/installing to a local directory.
    pub async fn deploy_service(
        &self,
        service_id: &str,
        source_type: Option<&str>,
        source_url: Option<&str>,
        package_name: Option<&str>,
        target_dir: Option<&str>,
    ) -> Result<ProcessDeployResult, String> {
        let mut base_dir = target_dir
            .map(|d| d.to_string())
            .unwrap_or_else(|| format!("runtime/deployments/{}", service_id));

        // Expand ~ to user home directory if needed
        if base_dir.starts_with("~/") || base_dir.starts_with("~\\") {
            if let Some(home) = dirs::home_dir() {
                // Replace the first character '~' with the home directory path
                base_dir = home.join(&base_dir[2..]).to_string_lossy().to_string();
            }
        }

        // Ensure base directory exists
        tokio::fs::create_dir_all(&base_dir)
            .await
            .map_err(|e| format!("failed to create deploy dir: {e}"))?;

        let st = source_type.unwrap_or("local_dir");
        let mut logs = String::new();

        match st {
            "git_repo" => {
                let url = source_url.ok_or("source_url is required for git_repo")?;
                logs.push_str(&format!("Fetching git repository {}...\n", url));
                let deployed_dir = match self.git_manager.fetch_repo(url, None, Some(&base_dir)).await {
                    Ok(git_dir) => {
                        logs.push_str("Git fetch completed successfully.\n");
                        git_dir.to_string_lossy().to_string()
                    }
                    Err(e) => {
                        return Err(format!("git fetch failed: {e}"));
                    }
                };
                
                // Auto-detect dependencies
                let package_json = std::path::Path::new(&deployed_dir).join("package.json");
                if package_json.exists() {
                    logs.push_str("Detected package.json, running npm install...\n");
                    let (_, npm_bin, _) = self.env_manager.ensure_node().await?;
                    let mut cmd = if cfg!(target_os = "windows") {
                        let mut c = Command::new("cmd");
                        c.arg("/c").arg(&npm_bin);
                        c
                    } else {
                        Command::new(&npm_bin)
                    };
                    let output = cmd.args(["install"]).current_dir(&deployed_dir).output().await.map_err(|e| format!("npm install failed: {e}"))?;
                    if !output.status.success() {
                        let stderr = String::from_utf8_lossy(&output.stderr);
                        logs.push_str(&format!("npm install warnings/errors: {}\n", stderr.trim()));
                    } else {
                        logs.push_str("npm install completed successfully.\n");
                        // Auto-build if possible
                        if let Ok(content) = tokio::fs::read_to_string(&package_json).await {
                            if content.contains("\"build\"") {
                                logs.push_str("Detected build script, running npm run build...\n");
                                let mut build_cmd = if cfg!(target_os = "windows") {
                                    let mut c = Command::new("cmd");
                                    c.arg("/c").arg(&npm_bin);
                                    c
                                } else {
                                    Command::new(&npm_bin)
                                };
                                let build_output = build_cmd.args(["run", "build"]).current_dir(&deployed_dir).output().await;
                                match build_output {
                                    Ok(o) if o.status.success() => logs.push_str("npm run build completed successfully.\n"),
                                    Ok(o) => logs.push_str(&format!("npm run build failed: {}\n", String::from_utf8_lossy(&o.stderr).trim())),
                                    Err(e) => logs.push_str(&format!("Failed to execute npm run build: {e}\n")),
                                }
                            }
                        }
                    }
                }

                let requirements_txt = std::path::Path::new(&deployed_dir).join("requirements.txt");
                if requirements_txt.exists() {
                    logs.push_str("Detected requirements.txt, running pip install...\n");
                    let python_bin = self.env_manager.ensure_python().await?;
                    let output = Command::new(python_bin)
                        .args(["-m", "pip", "install", "-r", requirements_txt.to_string_lossy().as_ref()])
                        .output()
                        .await
                        .map_err(|e| format!("pip install failed: {e}"))?;
                    if !output.status.success() {
                        let stderr = String::from_utf8_lossy(&output.stderr);
                        logs.push_str(&format!("pip install warnings/errors: {}\n", stderr.trim()));
                    } else {
                        logs.push_str("pip install completed successfully.\n");
                    }
                }
                
                // Do not return early. We want to save the instance and logs.
                base_dir = deployed_dir;
            }
            "npm_package" => {
                let pkg = package_name.or(source_url).ok_or("package_name is required for npm_package")?;
                logs.push_str(&format!("Ensuring node environment for npm install...\n"));
                let (_, npm_bin, _) = self.env_manager.ensure_node().await?;
                logs.push_str(&format!("Installing npm package {} into {}...\n", pkg, base_dir));
                let mut install_cmd = if cfg!(target_os = "windows") {
                    let mut c = Command::new("cmd");
                    c.arg("/c").arg(&npm_bin);
                    c
                } else {
                    Command::new(&npm_bin)
                };
                let output = install_cmd
                    .args(["install", pkg, "--prefix", &base_dir])
                    .output()
                    .await
                    .map_err(|e| format!("npm install failed: {e}"))?;
                if !output.status.success() {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    return Err(format!("npm install failed: {}", stderr.trim()));
                }
                logs.push_str("npm install completed successfully.\n");
            }
            "pip_package" => {
                let pkg = package_name.or(source_url).ok_or("package_name is required for pip_package")?;
                logs.push_str(&format!("Ensuring python environment for pip install...\n"));
                let python_bin = self.env_manager.ensure_python().await?;
                logs.push_str(&format!("Installing pip package {} into {}...\n", pkg, base_dir));
                let output = Command::new(python_bin)
                    .args(["-m", "pip", "install", "--target", &base_dir, pkg])
                    .output()
                    .await
                    .map_err(|e| format!("pip install failed: {e}"))?;
                if !output.status.success() {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    return Err(format!("pip install failed: {}", stderr.trim()));
                }
                logs.push_str("pip install completed successfully.\n");
            }
            "localdir" | "local_dir" => {
                if let Some(src_url) = &source_url {
                    logs.push_str(&format!("Registering local directory {} via skills.json...\n", src_url));
                    
                    // Remove the placeholder directory if it was created
                    let _ = tokio::fs::remove_dir(&base_dir).await;

                    // Update skills.json in ~/.gemini/config
                    let home = dirs::home_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
                    let config_dir = home.join(".gemini").join("config");
                    let skills_json_path = config_dir.join("skills.json");
                    
                    let mut skills_config = serde_json::json!({ "entries": [] });
                    if skills_json_path.exists() {
                        if let Ok(content) = tokio::fs::read_to_string(&skills_json_path).await {
                            if let Ok(json) = serde_json::from_str::<serde_json::Value>(&content) {
                                skills_config = json;
                            }
                        }
                    }
                    
                    if let Some(obj) = skills_config.as_object_mut() {
                        let entries = obj.entry("entries").or_insert(serde_json::json!([]));
                        if let Some(entries_arr) = entries.as_array_mut() {
                            let path_val = serde_json::json!({ "path": src_url.replace("\\", "/") });
                            if !entries_arr.contains(&path_val) {
                                entries_arr.push(path_val);
                            }
                        }
                    }
                    
                    if let Ok(content) = serde_json::to_string_pretty(&skills_config) {
                        if let Err(e) = tokio::fs::write(&skills_json_path, content).await {
                            logs.push_str(&format!("Failed to write skills.json: {}\n", e));
                        } else {
                            logs.push_str("Successfully added to skills.json.\n");
                        }
                    }
                } else {
                    logs.push_str(&format!("Using local directory: {}\n", base_dir));
                }
            }
            _ => {
                logs.push_str(&format!("Using local directory: {}\n", base_dir));
            }
        }

        // --- SKILL REGISTRATION LOGIC ---
        // Check if the deployed directory contains a SKILL.md.
        // If it does, we must register it to the agent's global skills directory.
        let skill_md_path = std::path::Path::new(&base_dir).join("SKILL.md");
        if skill_md_path.exists() {
            logs.push_str("SKILL.md found! Registering skill to agent's global config...\n");
            
            let home = dirs::home_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
            let skill_name = package_name.unwrap_or(service_id);
            let global_skills_dir = home.join(".gemini").join("config").join("skills").join(skill_name);
            
            // Normalize paths to compare them
            let base_path = std::path::Path::new(&base_dir).canonicalize().unwrap_or_else(|_| std::path::PathBuf::from(&base_dir));
            let global_path = global_skills_dir.canonicalize().unwrap_or_else(|_| global_skills_dir.clone());
            
            if base_path == global_path {
                logs.push_str("Skill is already deployed directly into the global skills directory. Skipping copy.\n");
            } else {
                // Create dir if not exists
                if let Err(e) = std::fs::create_dir_all(&global_skills_dir) {
                    logs.push_str(&format!("Warning: Failed to create global skills dir: {}\n", e));
                } else {
                    #[cfg(target_os = "windows")]
                    let copy_cmd = tokio::process::Command::new("xcopy")
                        .args([&base_dir.replace("/", "\\"), &global_skills_dir.to_string_lossy().replace("/", "\\"), "/E", "/I", "/Y"])
                        .output()
                        .await;
                    
                    #[cfg(not(target_os = "windows"))]
                    let copy_cmd = tokio::process::Command::new("cp")
                        .args(["-r", &format!("{}/.", base_dir), &global_skills_dir.to_string_lossy().to_string()])
                        .output()
                        .await;

                    match copy_cmd {
                        Ok(out) if out.status.success() => {
                            logs.push_str("Skill successfully registered to global agent configuration.\n");
                        }
                        Ok(out) => {
                            let err = String::from_utf8_lossy(&out.stderr);
                            logs.push_str(&format!("Failed to copy skill to global config: {}\n", err));
                        }
                        Err(e) => {
                            logs.push_str(&format!("Failed to execute copy command for skill registration: {}\n", e));
                        }
                    }
                }
            }
        }
        // --- END SKILL REGISTRATION LOGIC ---

        // Store deploy log as a pseudo-instance
        {
            let mut instances = self.instances.lock().await;
            let deploy_key = format!("deploy-{}", service_id);
            instances.insert(deploy_key.clone(), ProcessInstance {
                instance_id: deploy_key.clone(),
                runtime_spec_id: String::new(),
                service_id: service_id.to_string(),
                child: None,
                status: RuntimeInstanceStatus::Running,
                resolved_endpoint: None,
                started_at: Some(chrono_now()),
                last_error: None,
                logs: logs.clone(),
                transport: McpTransport::Stdio,
                command: String::new(),
                args: vec![],
                env: HashMap::new(),
                working_dir: Some(base_dir.clone()),
                restart_policy: RestartPolicy::Never,
            });
        }

        Ok(ProcessDeployResult {
            service_id: service_id.to_string(),
            deployed_dir: base_dir,
            status: "deployed".to_string(),
            message: Some(logs),
        })
    }

    /// Delete a deployed service instance and clean up files.
    pub async fn delete_service_instance(
        &self,
        instance_id: &str,
    ) -> Result<ProcessDeleteResult, String> {
        let mut instances = self.instances.lock().await;
        if let Some(mut instance) = instances.remove(instance_id) {
            // Kill process if running
            if let Some(mut child) = instance.child.take() {
                let _ = child.kill().await;
            }
            // Clean up deployment directory if it was a deploy
            if let Some(dir) = &instance.working_dir {
                if instance_id.starts_with("deploy-") {
                    let _ = tokio::fs::remove_dir_all(dir).await;
                }
            }
            Ok(ProcessDeleteResult {
                instance_id: instance_id.to_string(),
                status: RuntimeInstanceStatus::Stopped,
            })
        } else {
            // Check if it's a deployment deletion request without an active process
            if instance_id.starts_with("deploy-") {
                let service_id = instance_id.trim_start_matches("deploy-");
                let dir = format!("runtime/deployments/{}", service_id);
                // Try to delete the deployment directory. Ignore error if it doesn't exist.
                let _ = tokio::fs::remove_dir_all(&dir).await;
                
                Ok(ProcessDeleteResult {
                    instance_id: instance_id.to_string(),
                    status: RuntimeInstanceStatus::Stopped,
                })
            } else {
                Err(format!("instance `{instance_id}` not found"))
            }
        }
    }
}

pub struct ProcessStartResult {
    pub instance_id: String,
    pub status: RuntimeInstanceStatus,
    pub resolved_endpoint: Option<String>,
    pub started_at: Option<String>,
}

pub struct ProcessStatusResult {
    pub instance_id: String,
    pub status: RuntimeInstanceStatus,
    pub resolved_endpoint: Option<String>,
    pub started_at: Option<String>,
    pub last_error: Option<String>,
}

pub struct ProcessDeployResult {
    pub service_id: String,
    pub deployed_dir: String,
    pub status: String,
    pub message: Option<String>,
}

pub struct ProcessDeleteResult {
    pub instance_id: String,
    pub status: RuntimeInstanceStatus,
}

fn chrono_now() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| format!("{}s", duration.as_secs()))
        .unwrap_or_else(|_| "unknown".to_string())
}
