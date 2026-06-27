use std::path::PathBuf;

pub struct GitManager {
    cache_dir: PathBuf,
}

impl GitManager {
    pub fn new() -> Self {
        let mut cache_dir = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        cache_dir.push(".ai-service-repository");
        cache_dir.push("runner-cache");
        cache_dir.push("git-repos");
        Self { cache_dir }
    }

    pub async fn fetch_repo(&self, url: &str, _git_ref: Option<&str>, target_dir_override: Option<&str>) -> Result<PathBuf, String> {
        let target_dir = match target_dir_override {
            Some(dir) => PathBuf::from(dir),
            None => {
                let repo_name = url.split('/').last().unwrap_or("repo").trim_end_matches(".git");
                // Hash url to avoid collision
                let hash = format!("{:x}", md5::compute(url));
                self.cache_dir.join(format!("{}-{}", repo_name, hash))
            }
        };

        if !target_dir.join(".git").exists() {
            let is_empty = match std::fs::read_dir(&target_dir) {
                Ok(mut iter) => iter.next().is_none(),
                Err(_) => true,
            };

            if is_empty {
                if !target_dir.exists() {
                    tokio::fs::create_dir_all(&target_dir).await.map_err(|e| e.to_string())?;
                }
                
                // For MVP fallback to system git if gix fails or is incomplete
                let output = tokio::process::Command::new("git")
                    .arg("clone")
                    .arg(url)
                    .arg(&target_dir)
                    .output()
                    .await
                    .map_err(|e| e.to_string())?;
                
                if !output.status.success() {
                    return Err(format!("Git clone failed: {}", String::from_utf8_lossy(&output.stderr)));
                }
            } else {
                // Directory exists and has files but no .git.
                // We assume it's pre-populated.
                tracing::info!("Directory {} is not empty and has no .git, skipping clone", target_dir.display());
            }
        } else {
            // A real implementation would fetch and checkout
            let output = tokio::process::Command::new("git")
                .arg("pull")
                .current_dir(&target_dir)
                .output()
                .await
                .map_err(|e| e.to_string())?;

            if !output.status.success() {
                return Err(format!("Git pull failed: {}", String::from_utf8_lossy(&output.stderr)));
            }
        }

        Ok(target_dir)
    }
}
