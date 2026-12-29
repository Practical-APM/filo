/// Safe external URL launcher (`https://`, `http://`, `mailto:` only).
pub fn open_external_url(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://")
        || trimmed.starts_with("http://")
        || trimmed.starts_with("mailto:"))
    {
        return Err("Unsupported link scheme".to_string());
    }
    #[cfg(target_os = "macos")]
    let status = std::process::Command::new("open").arg(trimmed).spawn();
    #[cfg(target_os = "windows")]
    let status = std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", trimmed])
        .spawn();
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let status = std::process::Command::new("xdg-open").arg(trimmed).spawn();
    status.map(|_| ()).map_err(|e| e.to_string())
}
