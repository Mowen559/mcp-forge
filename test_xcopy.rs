use tokio::process::Command;

#[tokio::main]
async fn main() {
    let src_url = "D:\\cloud\\deepcloud\\platform\\ai-service-repository\\skill\\default\\guizang-social-card-skill";
    let base_dir = "C:\\Users\\24778\\.gemini\\config\\skills\\guizang-social-card-skill";
    let output = Command::new("xcopy")
        .args([&src_url, &base_dir, "/E", "/I", "/Y"])
        .output()
        .await
        .unwrap();
    println!("Status: {}", output.status);
    println!("Stdout: {}", String::from_utf8_lossy(&output.stdout));
    println!("Stderr: {}", String::from_utf8_lossy(&output.stderr));
}
