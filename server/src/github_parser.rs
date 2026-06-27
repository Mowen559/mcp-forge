use std::env;
use anyhow::{Result, Context};
use reqwest::header::{HeaderMap, HeaderValue, USER_AGENT, AUTHORIZATION, ACCEPT};
use regex::Regex;
use ai_service_repository_core::{McpGithubParseResult, McpSourceType};
use serde_json::Value;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct GithubRepoMeta {
    name: String,
    description: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GithubContentMeta {
    name: String,
    download_url: Option<String>,
    content: Option<String>,
    encoding: Option<String>,
}

fn create_github_client() -> Result<reqwest::Client> {
    let mut headers = HeaderMap::new();
    headers.insert(USER_AGENT, HeaderValue::from_static("ai-service-repository"));
    headers.insert(ACCEPT, HeaderValue::from_static("application/vnd.github.v3+json"));

    if let Ok(token) = env::var("GITHUB_TOKEN") {
        if let Ok(auth_val) = HeaderValue::from_str(&format!("Bearer {}", token)) {
            headers.insert(AUTHORIZATION, auth_val);
        }
    }

    reqwest::Client::builder()
        .default_headers(headers)
        .build()
        .context("Failed to build reqwest client")
}

pub async fn parse_github_mcp(url: &str) -> Result<McpGithubParseResult> {
    let client = create_github_client()?;

    // Parse owner and repo from url (e.g. https://github.com/owner/repo)
    let re = Regex::new(r"github\.com/([^/]+)/([^/]+)")?;
    let captures = re.captures(url).context("Invalid GitHub URL")?;
    let owner = captures.get(1).map_or("", |m| m.as_str());
    let mut repo = captures.get(2).map_or("", |m| m.as_str());
    if repo.ends_with(".git") {
        repo = &repo[..repo.len() - 4];
    }

    // 1. Fetch Repo Meta
    let meta_url = format!("https://api.github.com/repos/{}/{}", owner, repo);
    let meta_resp = client.get(&meta_url).send().await?;
    let description = if meta_resp.status().is_success() {
        let meta: GithubRepoMeta = meta_resp.json().await?;
        meta.description
    } else {
        None
    };

    // 2. Fetch package.json (to detect NPM)
    let pkg_url = format!("https://api.github.com/repos/{}/{}/contents/package.json", owner, repo);
    let mut source_type = McpSourceType::Unknown;
    let mut install_command = None;
    let mut run_command = String::new();

    let pkg_resp = client.get(&pkg_url).send().await?;
    if pkg_resp.status().is_success() {
        let content_meta: GithubContentMeta = pkg_resp.json().await?;
        if let Some(download_url) = content_meta.download_url {
            let pkg_content = client.get(&download_url).send().await?.text().await?;
            if let Ok(pkg_json) = serde_json::from_str::<Value>(&pkg_content) {
                source_type = McpSourceType::Npm;
                install_command = Some("npm install".to_string());
                
                // Determine run command
                let package_name = pkg_json["name"].as_str().unwrap_or(repo);
                
                // If it has bin, it's likely meant to be run via npx
                if pkg_json.get("bin").is_some() {
                    run_command = format!("npx -y {}", package_name);
                } else if pkg_json.get("scripts").and_then(|s| s.get("start")).is_some() {
                    run_command = "npm start".to_string();
                } else {
                    run_command = format!("npx -y {}", package_name);
                }
            }
        }
    }

    // 3. If not NPM, check for pyproject.toml / requirements.txt (Python)
    if source_type == McpSourceType::Unknown {
        let py_url = format!("https://api.github.com/repos/{}/{}/contents/pyproject.toml", owner, repo);
        let py_resp = client.get(&py_url).send().await?;
        if py_resp.status().is_success() {
            source_type = McpSourceType::Pip;
            
            // Try to extract uvx command or default to python
            run_command = format!("uvx {}", repo); 
        }
    }

    // 4. Fetch README.md to extract env vars and refine commands
    let readme_url = format!("https://api.github.com/repos/{}/{}/readme", owner, repo);
    let readme_resp = client.get(&readme_url).send().await?;
    let mut env_keys = Vec::new();
    
    if readme_resp.status().is_success() {
        let content_meta: GithubContentMeta = readme_resp.json().await?;
        if let Some(download_url) = content_meta.download_url {
            let readme_content = client.get(&download_url).send().await?.text().await?;
            
            // Extract typical env vars: [A-Z0-9_]+_API_KEY
            let env_re = Regex::new(r"([A-Z0-9_]+_API_KEY|[A-Z0-9_]+_TOKEN|[A-Z0-9_]+_SECRET|[A-Z0-9_]+_URL)")?;
            for cap in env_re.captures_iter(&readme_content) {
                let key = cap[1].to_string();
                if !env_keys.contains(&key) {
                    env_keys.push(key);
                }
            }
            
            // Try to find npx, docker, uvx, go, or pip in README
            // Allow this to overwrite previous package.json guessed command
            // because README typically specifies the correct run method for the final application.
            if let Some(npx_match) = Regex::new(r"npx\s+(?:-y\s+)?@?[\w\-/\.]+").unwrap().find(&readme_content) {
                source_type = McpSourceType::Npm;
                run_command = npx_match.as_str().to_string();
            } else if let Some(docker_match) = Regex::new(r"docker\s+run\s+.*").unwrap().find(&readme_content) {
                source_type = McpSourceType::Docker;
                run_command = docker_match.as_str().to_string();
            } else if let Some(uvx_match) = Regex::new(r"uvx\s+[\w\-]+").unwrap().find(&readme_content) {
                source_type = McpSourceType::Pip;
                run_command = uvx_match.as_str().to_string();
            } else if let Some(go_match) = Regex::new(r"go\s+run\s+.*").unwrap().find(&readme_content) {
                source_type = McpSourceType::Git;
                run_command = go_match.as_str().to_string();
            } else if Regex::new(r"go\s+build").unwrap().is_match(&readme_content) {
                source_type = McpSourceType::Git;
                install_command = Some("go build".to_string());
                run_command = format!("./{}", repo);
            } else if let Some(pip_match) = Regex::new(r"pip\s+install\s+.*").unwrap().find(&readme_content) {
                source_type = McpSourceType::Pip;
                install_command = Some(pip_match.as_str().to_string());
                run_command = "python -m mcp_server".to_string(); // fallback
            } else if source_type == McpSourceType::Unknown {
                source_type = McpSourceType::Git;
                run_command = "npm start".to_string(); // Ultimate fallback
            }
        }
    }
    
    // If we still don't have a source type, default to Git
    if source_type == McpSourceType::Unknown {
        source_type = McpSourceType::Git;
        run_command = "npm start".to_string();
    }

    Ok(McpGithubParseResult {
        name: repo.to_string(),
        description,
        source_type,
        install_command,
        run_command,
        env_keys,
        suggested_config: serde_json::json!({}),
    })
}
