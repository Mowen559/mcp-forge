use axum::{extract::State, routing::{get, post}, Json, Router};
use serde::{Deserialize, Serialize};

use crate::{env_manager, types::AppState};

#[derive(Deserialize)]
pub struct InstallRequest {
    pub tool_name: String,
}

#[derive(Serialize)]
pub struct InstallResponse {
    pub success: bool,
    pub message: String,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(get_environment_status))
        .route("/install", post(install_tool))
}

async fn get_environment_status() -> Json<env_manager::EnvStatusResponse> {
    let status = env_manager::check_toolchains();
    Json(status)
}

async fn install_tool(Json(req): Json<InstallRequest>) -> Json<InstallResponse> {
    let tool = req.tool_name.to_lowercase();
    let id = match tool.as_str() {
        "python" => "Python.Python.3.11",
        "go" => "GoLang.Go",
        "npm" | "npx" | "node" => "OpenJS.NodeJS",
        "git" => "Git.Git",
        "cargo" | "rust" => "Rustlang.Rustup",
        _ => return Json(InstallResponse {
            success: false,
            message: format!("Unsupported tool: {}", tool),
        }),
    };

    // Run winget command
    let output = std::process::Command::new("winget")
        .args(["install", "-e", "--id", id, "--accept-package-agreements", "--accept-source-agreements"])
        .output();

    match output {
        Ok(out) => {
            if out.status.success() {
                Json(InstallResponse {
                    success: true,
                    message: "Installation complete".into(),
                })
            } else {
                let err_msg = String::from_utf8_lossy(&out.stderr);
                let out_msg = String::from_utf8_lossy(&out.stdout);
                Json(InstallResponse {
                    success: false,
                    message: format!("Failed to install: {}\n{}", err_msg, out_msg),
                })
            }
        },
        Err(e) => Json(InstallResponse {
            success: false,
            message: format!("Failed to execute winget: {}", e),
        })
    }
}
