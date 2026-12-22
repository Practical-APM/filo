use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};

use crate::settings::UserIdentity;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OAuthCapabilities {
    pub github_configured: bool,
    pub google_configured: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCodePrompt {
    pub provider: String,
    pub user_code: String,
    pub verification_uri: String,
}

fn github_client_id() -> Option<String> {
    std::env::var("FILO_GITHUB_CLIENT_ID")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| option_env!("FILO_GITHUB_CLIENT_ID").map(str::to_string))
}

fn google_client_id() -> Option<String> {
    std::env::var("FILO_GOOGLE_CLIENT_ID")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .or_else(|| option_env!("FILO_GOOGLE_CLIENT_ID").map(str::to_string))
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

pub fn oauth_capabilities() -> OAuthCapabilities {
    OAuthCapabilities {
        github_configured: github_client_id().is_some(),
        google_configured: google_client_id().is_some(),
    }
}

pub fn open_external_url(url: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    let status = std::process::Command::new("open").arg(url).spawn();
    #[cfg(target_os = "windows")]
    let status = std::process::Command::new("cmd")
        .args(["/C", "start", url])
        .spawn();
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let status = std::process::Command::new("xdg-open").arg(url).spawn();
    status.map(|_| ()).map_err(|e| e.to_string())
}

pub fn sign_in_local_profile(name: &str, email: Option<&str>) -> Result<UserIdentity, String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err("Display name cannot be empty".to_string());
    }
    let clean_email = email
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let identity = UserIdentity {
        provider: "local".to_string(),
        name: trimmed.to_string(),
        email: clean_email,
        handle: Some(
            trimmed
                .to_ascii_lowercase()
                .chars()
                .filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_')
                .collect(),
        ),
        avatar_url: None,
        signed_in_at: now_secs(),
    };
    Ok(identity)
}

pub fn run_oauth_flow(app: &AppHandle, provider: &str) -> Result<UserIdentity, String> {
    match provider {
        "github" => run_github_device_flow(app),
        "google" => run_google_loopback_pkce(),
        other => Err(format!("Unsupported OAuth provider: {other}")),
    }
}

#[derive(Deserialize)]
struct GithubDeviceResponse {
    device_code: String,
    user_code: String,
    verification_uri: String,
    interval: Option<u64>,
    expires_in: Option<u64>,
}

#[derive(Deserialize)]
struct GithubTokenResponse {
    access_token: Option<String>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct GithubUserResponse {
    login: String,
    name: Option<String>,
    email: Option<String>,
    avatar_url: Option<String>,
}

fn run_github_device_flow(app: &AppHandle) -> Result<UserIdentity, String> {
    let client_id = github_client_id().ok_or_else(|| {
        "GitHub OAuth requires FILO_GITHUB_CLIENT_ID. Use Local Profile sign-in for offline testing.".to_string()
    })?;

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("Fi/o-Desktop/0.2")
        .build()
        .map_err(|e| e.to_string())?;

    let device: GithubDeviceResponse = client
        .post("https://github.com/login/device/code")
        .header("Accept", "application/json")
        .form(&[
            ("client_id", client_id.as_str()),
            ("scope", "read:user user:email"),
        ])
        .send()
        .map_err(|e| e.to_string())?
        .json()
        .map_err(|e| e.to_string())?;

    let _ = app.emit(
        "auth:device-code",
        DeviceCodePrompt {
            provider: "github".to_string(),
            user_code: device.user_code.clone(),
            verification_uri: device.verification_uri.clone(),
        },
    );
    open_external_url(&device.verification_uri)?;

    let poll_secs = device.interval.unwrap_or(5).max(5);
    let max_polls = (device.expires_in.unwrap_or(180) / poll_secs).max(12);
    let mut token = None;

    for _ in 0..max_polls {
        std::thread::sleep(Duration::from_secs(poll_secs));
        let res: GithubTokenResponse = client
            .post("https://github.com/login/oauth/access_token")
            .header("Accept", "application/json")
            .form(&[
                ("client_id", client_id.as_str()),
                ("device_code", device.device_code.as_str()),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ])
            .send()
            .map_err(|e| e.to_string())?
            .json()
            .map_err(|e| e.to_string())?;

        if let Some(tok) = res.access_token {
            token = Some(tok);
            break;
        }
        if res.error.as_deref() == Some("access_denied")
            || res.error.as_deref() == Some("expired_token")
        {
            return Err("GitHub sign-in was cancelled or expired".to_string());
        }
    }

    let access_token =
        token.ok_or_else(|| "Timed out waiting for GitHub authorization".to_string())?;
    let user: GithubUserResponse = client
        .get("https://api.github.com/user")
        .header("Accept", "application/json")
        .bearer_auth(&access_token)
        .send()
        .map_err(|e| e.to_string())?
        .json()
        .map_err(|e| e.to_string())?;

    let identity = UserIdentity {
        provider: "github".to_string(),
        name: user.name.unwrap_or_else(|| user.login.clone()),
        email: user.email,
        handle: Some(user.login),
        avatar_url: user.avatar_url,
        signed_in_at: now_secs(),
    };
    Ok(identity)
}

#[derive(Deserialize)]
struct GoogleTokenResponse {
    access_token: String,
}

#[derive(Deserialize)]
struct GoogleUserInfo {
    name: Option<String>,
    email: Option<String>,
    picture: Option<String>,
}

fn run_google_loopback_pkce() -> Result<UserIdentity, String> {
    let client_id = google_client_id().ok_or_else(|| {
        "Google OAuth requires FILO_GOOGLE_CLIENT_ID. Use Local Profile sign-in for offline testing.".to_string()
    })?;

    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let redirect_uri = format!("http://127.0.0.1:{port}/callback");

    let verifier_seed = format!("{}-{}-filo", filo_core::db::new_file_id(), now_secs());
    let verifier = URL_SAFE_NO_PAD.encode(verifier_seed.as_bytes());
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let state_tok = filo_core::db::new_file_id();

    let auth_url = format!(
        "https://accounts.google.com/o/oauth2/v2/auth?client_id={}&redirect_uri={}&response_type=code&scope=openid%20email%20profile&code_challenge={}&code_challenge_method=S256&state={}",
        urlencoding(&client_id),
        urlencoding(&redirect_uri),
        urlencoding(&challenge),
        urlencoding(&state_tok),
    );
    open_external_url(&auth_url)?;

    let (mut stream, _) = listener.accept().map_err(|e| e.to_string())?;
    let mut buf = [0u8; 4096];
    let n = stream.read(&mut buf).map_err(|e| e.to_string())?;
    let req_line = String::from_utf8_lossy(&buf[..n]);
    let path_and_query = req_line
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .unwrap_or("");

    let code = extract_query_param(path_and_query, "code")
        .ok_or_else(|| "Google sign-in did not return an authorization code".to_string())?;
    let returned_state = extract_query_param(path_and_query, "state").unwrap_or_default();
    if returned_state != state_tok {
        return Err("Google sign-in state mismatch — please try again".to_string());
    }

    let html = "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n\r\n<html><body style=\"font-family:-apple-system,sans-serif;background:#FAF8F5;color:#141413;padding:48px;text-align:center\"><h2>Signed in to Fi/o</h2><p>You can close this browser tab and return to Fi/o.</p></body></html>";
    let _ = stream.write_all(html.as_bytes());

    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;

    let tok: GoogleTokenResponse = client
        .post("https://oauth2.googleapis.com/token")
        .form(&[
            ("client_id", client_id.as_str()),
            ("code", code.as_str()),
            ("code_verifier", verifier.as_str()),
            ("redirect_uri", redirect_uri.as_str()),
            ("grant_type", "authorization_code"),
        ])
        .send()
        .map_err(|e| e.to_string())?
        .json()
        .map_err(|e| e.to_string())?;

    let info: GoogleUserInfo = client
        .get("https://openidconnect.googleapis.com/v1/userinfo")
        .bearer_auth(&tok.access_token)
        .send()
        .map_err(|e| e.to_string())?
        .json()
        .map_err(|e| e.to_string())?;

    let fallback_name = info
        .email
        .clone()
        .unwrap_or_else(|| "Google User".to_string());
    let identity = UserIdentity {
        provider: "google".to_string(),
        name: info.name.unwrap_or(fallback_name),
        email: info.email,
        handle: None,
        avatar_url: info.picture,
        signed_in_at: now_secs(),
    };
    Ok(identity)
}

fn urlencoding(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for b in raw.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                out.push('%');
                out.push_str(&format!("{b:02X}"));
            }
        }
    }
    out
}

fn extract_query_param(path: &str, key: &str) -> Option<String> {
    let query = path.split_once('?')?.1;
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=')?;
        if k == key {
            return Some(v.to_string());
        }
    }
    None
}
