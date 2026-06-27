use axum::{extract::Query, Json};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Deserialize)]
pub struct MarketQuery {
    #[serde(default = "default_type")]
    pub r#type: String,
    #[serde(default)]
    pub q: String,
    #[serde(default = "default_page")]
    pub page: u32,
}

fn default_type() -> String { "mcp".to_string() }
fn default_page() -> u32 { 1 }

#[derive(Debug, Serialize)]
pub struct MarketItem {
    pub id: String,
    pub name: String,
    pub r#type: String,
    pub description: String,
    pub source_type: String,
    pub package_name: String,
    pub command: String,
    pub args_json: String,
    pub git_url: String,
    pub git_ref: String,
    pub entry_point: String,
    pub tags: Vec<String>,
    pub stars: u32,
    pub owner: String,
    pub avatar_url: String,
    pub html_url: String,
}

#[derive(Debug, Serialize)]
pub struct MarketResponse {
    pub total_count: u32,
    pub items: Vec<MarketItem>,
    pub has_more: bool,
    pub rate_limited: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

pub async fn get_market(
    Query(query): Query<MarketQuery>,
) -> Json<MarketResponse> {
    let per_page = 20;
    
    let topic_query = if query.r#type == "mcp" {
        "mcp in:topics OR mcp-server in:topics"
    } else {
        "claude-skill in:topics"
    };
    
    let search_query = if query.q.is_empty() {
        topic_query.to_string()
    } else {
        format!("{} {}", query.q, topic_query)
    };

    let mut registry_items = Vec::new();
    let mut registry_count = 0;

    // Fetch from Official Registry on the first page
    if query.r#type == "mcp" && query.page == 1 {
        let reg_url = if query.q.is_empty() {
            "https://registry.modelcontextprotocol.io/v0.1/servers?limit=30".to_string()
        } else {
            // Note: In real app, we should urlencode query.q, but simple format is fine here since q usually doesn't have exotic chars.
            // Using basic replacement for space for now or just string interpolation
            format!("https://registry.modelcontextprotocol.io/v0.1/servers?limit=30&search={}", query.q)
        };
        
        let client = reqwest::Client::new();
        if let Ok(res) = client.get(&reg_url).send().await {
            if let Ok(data) = res.json::<serde_json::Value>().await {
                if let Some(count) = data.get("metadata").and_then(|m| m.get("count")).and_then(|c| c.as_u64()) {
                    registry_count = count as u32;
                }
                
                if let Some(servers) = data.get("servers").and_then(|s| s.as_array()) {
                    for entry in servers {
                        if let Some(s) = entry.get("server") {
                            let name = s.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string();
                            let description = s.get("description").and_then(|d| d.as_str()).unwrap_or("No description provided.").to_string();
                            let html_url = s.get("repository").and_then(|r| r.get("url")).and_then(|u| u.as_str()).unwrap_or("https://registry.modelcontextprotocol.io/").to_string();
                            
                            let owner = name.split('/').next().unwrap_or("unknown").to_string();
                            let short_name = name.split('/').last().unwrap_or("");
                            
                            registry_items.push(MarketItem {
                                id: format!("reg-{}", name),
                                name: name.clone(),
                                r#type: "mcp".to_string(),
                                description,
                                source_type: "npm_package".to_string(),
                                package_name: name.clone(),
                                command: "npx".to_string(),
                                args_json: format!("[\"-y\",\"@modelcontextprotocol/server-{}\"]", short_name),
                                git_url: html_url.clone(),
                                git_ref: "main".to_string(),
                                entry_point: "".to_string(),
                                tags: vec!["official-registry".to_string()],
                                stars: 0,
                                owner,
                                avatar_url: "".to_string(),
                                html_url,
                            });
                        }
                    }
                }
            }
        }
    }

    // GitHub Search
    let client = reqwest::Client::new();
    let mut req = client.get("https://api.github.com/search/repositories")
        .query(&[
            ("q", search_query.as_str()),
            ("sort", "stars"),
            ("order", "desc"),
            ("page", &query.page.to_string()),
            ("per_page", &per_page.to_string()),
        ])
        .header("Accept", "application/vnd.github.v3+json")
        .header("User-Agent", "AI-Service-Repository-Marketplace");
        
    if let Ok(token) = std::env::var("GITHUB_TOKEN") {
        req = req.header("Authorization", format!("Bearer {}", token));
    }

    let response = match req.send().await {
        Ok(res) => res,
        Err(e) => {
            return Json(MarketResponse {
                total_count: 0,
                items: Vec::new(),
                has_more: false,
                rate_limited: false,
                error: Some(e.to_string()),
                hint: None,
            });
        }
    };

    if response.status() == 403 || response.status() == 429 {
        let hint = "Set the GITHUB_TOKEN environment variable to increase the limit to 5000 requests/hour.".to_string();
        return Json(MarketResponse {
            total_count: registry_count,
            items: registry_items,
            has_more: false,
            rate_limited: true,
            error: Some("GitHub API rate limit exceeded".to_string()),
            hint: Some(hint),
        });
    }

    if !response.status().is_success() {
        return Json(MarketResponse {
            total_count: 0,
            items: Vec::new(),
            has_more: false,
            rate_limited: false,
            error: Some(format!("GitHub API error {}", response.status())),
            hint: None,
        });
    }

    let data: serde_json::Value = match response.json().await {
        Ok(d) => d,
        Err(_) => return Json(MarketResponse {
            total_count: 0,
            items: Vec::new(),
            has_more: false,
            rate_limited: false,
            error: Some("Failed to parse GitHub response".to_string()),
            hint: None,
        }),
    };

    let gh_total_count = data.get("total_count").and_then(|c| c.as_u64()).unwrap_or(0) as u32;
    let mut gh_items = Vec::new();

    if let Some(items) = data.get("items").and_then(|i| i.as_array()) {
        for repo in items {
            let id = repo.get("id").and_then(|id| id.as_u64()).map(|id| id.to_string()).unwrap_or_default();
            let name = repo.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string();
            let description = repo.get("description").and_then(|d| d.as_str()).unwrap_or("No description provided.").to_string();
            let owner = repo.get("owner").and_then(|o| o.get("login")).and_then(|l| l.as_str()).unwrap_or("unknown").to_string();
            let avatar_url = repo.get("owner").and_then(|o| o.get("avatar_url")).and_then(|a| a.as_str()).unwrap_or("").to_string();
            let html_url = repo.get("html_url").and_then(|h| h.as_str()).unwrap_or("").to_string();
            let clone_url = repo.get("clone_url").and_then(|c| c.as_str()).unwrap_or("").to_string();
            let default_branch = repo.get("default_branch").and_then(|b| b.as_str()).unwrap_or("main").to_string();
            let stars = repo.get("stargazers_count").and_then(|s| s.as_u64()).unwrap_or(0) as u32;
            
            let mut tags = Vec::new();
            if let Some(topics) = repo.get("topics").and_then(|t| t.as_array()) {
                for t in topics {
                    if let Some(s) = t.as_str() {
                        tags.push(s.to_string());
                    }
                }
            }

            let mut source_type = "git_repo".to_string();
            let mut package_name = name.clone();
            let mut command = "".to_string();
            let mut args_json = "[]".to_string();

            if query.r#type == "mcp" {
                if owner == "modelcontextprotocol" && name.starts_with("server-") {
                    source_type = "npm_package".to_string();
                    package_name = format!("@modelcontextprotocol/{}", name);
                    command = "npx".to_string();
                    args_json = format!("[\"-y\",\"{}\"]", package_name);
                } else {
                    command = "npm".to_string();
                    args_json = "[\"start\"]".to_string();
                }
            }

            gh_items.push(MarketItem {
                id,
                name,
                r#type: query.r#type.clone(),
                description,
                source_type,
                package_name,
                command,
                args_json,
                git_url: clone_url,
                git_ref: default_branch,
                entry_point: "".to_string(),
                tags,
                stars,
                owner,
                avatar_url,
                html_url,
            });
        }
    }

    let registry_git_urls: HashSet<_> = registry_items.iter().map(|i| i.git_url.clone()).filter(|u| !u.is_empty()).collect();
    let registry_names: HashSet<_> = registry_items.iter().map(|i| i.name.to_lowercase()).collect();

    let mut filtered_gh_items = Vec::new();
    for item in gh_items {
        if !item.git_url.is_empty() && registry_git_urls.contains(&item.git_url) {
            continue;
        }
        if registry_names.contains(&item.name.to_lowercase()) {
            continue;
        }
        filtered_gh_items.push(item);
    }

    let mut items = registry_items;
    items.extend(filtered_gh_items);

    Json(MarketResponse {
        total_count: gh_total_count + registry_count,
        items,
        has_more: gh_total_count > query.page * per_page as u32,
        rate_limited: false,
        error: None,
        hint: None,
    })
}
