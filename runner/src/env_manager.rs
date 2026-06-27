use std::env;
use std::path::PathBuf;

pub struct EnvManager {
    cache_dir: PathBuf,
}

impl EnvManager {
    pub fn new() -> Self {
        let mut cache_dir = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        cache_dir.push(".ai-service-repository");
        cache_dir.push("runner-cache");
        Self { cache_dir }
    }

    pub async fn ensure_node(&self) -> Result<(PathBuf, PathBuf, PathBuf), String> {
        let npm_cmd = if cfg!(target_os = "windows") { "npm.cmd" } else { "npm" };
        let npx_cmd = if cfg!(target_os = "windows") { "npx.cmd" } else { "npx" };
        let node_path = which("node");
        let npm_path = which(npm_cmd);
        let npx_path = which(npx_cmd);
        if let (Ok(node), Ok(npm), Ok(npx)) = (node_path, npm_path, npx_path) {
            return Ok((node, npm, npx));
        }
        
        let node_dir = self.cache_dir.join("node-env");
        if !node_dir.exists() {
            tokio::fs::create_dir_all(&node_dir).await.map_err(|e| e.to_string())?;
            self.download_node_js(&node_dir).await?;
        }
        
        #[cfg(target_os = "windows")]
        let node_bin = node_dir.join("node.exe");
        #[cfg(not(target_os = "windows"))]
        let node_bin = node_dir.join("bin").join("node");

        #[cfg(target_os = "windows")]
        let npm_bin = node_dir.join("npm.cmd");
        #[cfg(not(target_os = "windows"))]
        let npm_bin = node_dir.join("bin").join("npm");

        #[cfg(target_os = "windows")]
        let npx_bin = node_dir.join("npx.cmd");
        #[cfg(not(target_os = "windows"))]
        let npx_bin = node_dir.join("bin").join("npx");

        Ok((node_bin, npm_bin, npx_bin))
    }

    pub async fn ensure_python(&self) -> Result<PathBuf, String> {
        if let Ok(python_path) = which("python3").or_else(|_| which("python")) {
            return Ok(python_path);
        }
        
        let py_dir = self.cache_dir.join("python-env");
        if !py_dir.exists() {
            tokio::fs::create_dir_all(&py_dir).await.map_err(|e| e.to_string())?;
            self.download_python(&py_dir).await?;
        }

        #[cfg(target_os = "windows")]
        let python_bin = py_dir.join("python.exe");
        #[cfg(not(target_os = "windows"))]
        let python_bin = py_dir.join("bin").join("python3");

        Ok(python_bin)
    }

    async fn download_node_js(&self, _target_dir: &PathBuf) -> Result<(), String> {
        Err("Node.js standalone downloading is partially implemented. Please ensure Node is installed for this build.".into())
    }

    async fn download_python(&self, _target_dir: &PathBuf) -> Result<(), String> {
        Err("Python standalone downloading is partially implemented. Please ensure Python is installed for this build.".into())
    }
}

fn which(cmd: &str) -> Result<PathBuf, String> {
    if let Ok(path) = which::which(cmd) {
        Ok(path)
    } else {
        Err(format!("{} not found", cmd))
    }
}
