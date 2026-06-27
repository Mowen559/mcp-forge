use serde::{Deserialize, Serialize};
use std::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolchainStatus {
    pub name: String,
    pub installed: bool,
    pub version: Option<String>,
    pub path: Option<String>,
    #[serde(rename = "type")]
    pub tool_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnvStatusResponse {
    pub tools: Vec<ToolchainStatus>,
}

pub fn check_toolchains() -> EnvStatusResponse {
    let mut tools = Vec::new();
    
    tools.push(check_tool("python"));
    tools.push(check_tool("go"));
    tools.push(check_tool("npm"));
    tools.push(check_tool("npx"));
    tools.push(check_tool("git"));
    tools.push(check_tool("cargo"));

    EnvStatusResponse { tools }
}

fn check_tool(name: &str) -> ToolchainStatus {
    let path = which::which(name).ok().map(|p| p.to_string_lossy().into_owned());
    let installed = path.is_some();
    let version = if installed {
        // Try to get version
        let arg = if name == "go" || name == "python" || name == "cargo" { "--version" } else { "--version" };
        if let Ok(output) = Command::new(name).arg(arg).output() {
            if output.status.success() {
                let v = String::from_utf8_lossy(&output.stdout).trim().to_string();
                if !v.is_empty() {
                    Some(v)
                } else {
                    let v2 = String::from_utf8_lossy(&output.stderr).trim().to_string();
                    if !v2.is_empty() { Some(v2) } else { None }
                }
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };

    let tool_type = match name {
        "python" => "runtime",
        "go" => "runtime",
        "npm" | "npx" | "cargo" => "package manager",
        "git" => "vcs",
        _ => "tool",
    }.to_string();

    ToolchainStatus {
        name: name.to_string(),
        installed,
        version,
        path,
        tool_type,
    }
}

pub fn install_toolchain(name: &str) -> Result<String, String> {
    // This is a naive implementation for Windows using winget where applicable,
    // or just instructing the user. 
    // A robust version would download the official installers or portable zips.
    let cmd_str = match name {
        "python" => "winget install Python.Python.3.11",
        "go" => "winget install GoLang.Go",
        "npm" | "npx" => "winget install OpenJS.NodeJS",
        "git" => "winget install Git.Git",
        _ => return Err(format!("Automated install for {} is not supported yet.", name)),
    };

    Ok(format!("To install {}, please run this command in your terminal: {}", name, cmd_str))
}
