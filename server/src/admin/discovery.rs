use std::{collections::HashMap, path::PathBuf};

use axum::{extract::State, Json};
use serde::{Deserialize, Serialize};

use crate::{
    auth::{require_permission, AuthUser},
    connectors,
    types::{ApiError, AppState},
};
use ai_service_repository_core::SERVICE_VIEW;

// ---------------------------------------------------------------------------
// Response Types
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize)]
pub struct DiscoveredMcp {
    pub source_agent: String,
    pub server_name: String,
    pub command: String,
    pub args: Vec<String>,
    pub env: HashMap<String, String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DiscoveredSkill {
    pub source: String,
    pub skill_name: String,
    pub local_dir: String,
    pub description: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DiscoveryResponse {
    pub discovered_mcps: Vec<DiscoveredMcp>,
    pub discovered_skills: Vec<DiscoveredSkill>,
}

// ---------------------------------------------------------------------------
// Handlers
// ---------------------------------------------------------------------------

pub async fn discover_local_services(
    user: AuthUser,
    State(_state): State<AppState>,
) -> Result<Json<DiscoveryResponse>, ApiError> {
    require_permission(&user.0, SERVICE_VIEW)?;

    let mut mcps = Vec::new();

    // 1. Scan Claude MCPs
    if let Some(mut parsed) = parse_mcp_config(&connectors::get_claude_config_path()) {
        for (name, val) in parsed.drain() {
            if name == "ai-service-repository" {
                continue;
            }
            if let Some(mcp) = extract_mcp(&name, "claude", &val) {
                mcps.push(mcp);
            }
        }
    }

    // 2. Scan Cursor MCPs
    if let Some(mut parsed) = parse_cursor_mcp_config(&connectors::get_cursor_config_path()) {
        for (name, val) in parsed.drain() {
            if name == "ai-service-repository" {
                continue;
            }
            if let Some(mcp) = extract_mcp(&name, "cursor", &val) {
                mcps.push(mcp);
            }
        }
    }

    // 3. Scan Gemini MCPs
    if let Some(mut parsed) = parse_mcp_config(&connectors::get_gemini_config_path()) {
        for (name, val) in parsed.drain() {
            if name == "ai-service-repository" {
                continue;
            }
            if let Some(mcp) = extract_mcp(&name, "gemini", &val) {
                mcps.push(mcp);
            }
        }
    }

    // 4. Scan local Skills
    let skills = scan_local_skills();

    Ok(Json(DiscoveryResponse {
        discovered_mcps: mcps,
        discovered_skills: skills,
    }))
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn parse_mcp_config(path: &PathBuf) -> Option<HashMap<String, serde_json::Value>> {
    if !path.exists() {
        return None;
    }
    let content = std::fs::read_to_string(path).ok()?;
    let json: serde_json::Value = serde_json::from_str(&content).ok()?;
    
    if let Some(servers) = json.get("mcpServers").and_then(|s| s.as_object()) {
        let mut map = HashMap::new();
        for (k, v) in servers {
            map.insert(k.clone(), v.clone());
        }
        return Some(map);
    }
    None
}

fn parse_cursor_mcp_config(path: &PathBuf) -> Option<HashMap<String, serde_json::Value>> {
    if !path.exists() {
        return None;
    }
    let content = std::fs::read_to_string(path).ok()?;
    let json: serde_json::Value = serde_json::from_str(&content).ok()?;
    
    // Cursor uses `mcp_servers` instead of `mcpServers`
    if let Some(servers) = json.get("mcp_servers").and_then(|s| s.as_object()) {
        let mut map = HashMap::new();
        for (k, v) in servers {
            map.insert(k.clone(), v.clone());
        }
        return Some(map);
    }
    None
}

fn extract_mcp(name: &str, source: &str, val: &serde_json::Value) -> Option<DiscoveredMcp> {
    let command = val.get("command")?.as_str()?.to_string();
    
    let mut args = Vec::new();
    if let Some(args_arr) = val.get("args").and_then(|a| a.as_array()) {
        for arg in args_arr {
            if let Some(s) = arg.as_str() {
                args.push(s.to_string());
            }
        }
    }

    let mut env = HashMap::new();
    if let Some(env_obj) = val.get("env").and_then(|e| e.as_object()) {
        for (k, v) in env_obj {
            if let Some(s) = v.as_str() {
                env.insert(k.clone(), s.to_string());
            }
        }
    }

    Some(DiscoveredMcp {
        source_agent: source.to_string(),
        server_name: name.to_string(),
        command,
        args,
        env,
    })
}

fn scan_local_skills() -> Vec<DiscoveredSkill> {
    let mut skills = Vec::new();
    
    // 1. Scan ~/.gemini/config/skills/
    let home = std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_else(|_| ".".to_string());
    
    let gemini_skills_dir = PathBuf::from(home).join(".gemini").join("config").join("skills");
    scan_skills_recursive(&gemini_skills_dir, &mut skills, 3);

    // 2. Scan ./skill/ (current project directory skills)
    let current_dir = std::env::current_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| ".".to_string());
    let local_skills_dir = PathBuf::from(current_dir).join("skill");
    scan_skills_recursive(&local_skills_dir, &mut skills, 4);

    skills
}

fn scan_skills_recursive(dir: &PathBuf, skills: &mut Vec<DiscoveredSkill>, depth: usize) {
    if depth == 0 || !dir.exists() || !dir.is_dir() {
        return;
    }
    
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                // If it contains a SKILL.md, it's a skill
                if path.join("SKILL.md").exists() {
                    if let Some(skill) = parse_skill_dir(&path) {
                        skills.push(skill);
                    }
                } else {
                    // Otherwise keep descending
                    scan_skills_recursive(&path, skills, depth - 1);
                }
            }
        }
    }
}

fn parse_skill_dir(dir: &PathBuf) -> Option<DiscoveredSkill> {
    let md_path = dir.join("SKILL.md");
    if !md_path.exists() {
        return None;
    }

    let content = std::fs::read_to_string(&md_path).ok()?;
    let mut name = String::new();
    let mut description = String::new();

    // Simple parser for YAML frontmatter
    let mut in_frontmatter = false;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed == "---" {
            if in_frontmatter {
                break; // End of frontmatter
            } else {
                in_frontmatter = true;
                continue;
            }
        }

        if in_frontmatter {
            if trimmed.starts_with("name:") {
                name = trimmed[5..].trim().trim_matches(|c| c == '"' || c == '\'').to_string();
            } else if trimmed.starts_with("description:") {
                description = trimmed[12..].trim().trim_matches(|c| c == '"' || c == '\'').to_string();
            }
        }
    }

    if name.is_empty() {
        name = dir.file_name()?.to_string_lossy().to_string();
    }

    Some(DiscoveredSkill {
        source: "antigravity".to_string(),
        skill_name: name,
        local_dir: dir.to_string_lossy().to_string(),
        description,
    })
}
