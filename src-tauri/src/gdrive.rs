use crate::db::Database;
use crate::models::AppSettings;
use chrono::Utc;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::process::Command;

const GOOGLE_AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const GOOGLE_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const GOOGLE_DRIVE_FILES_URL: &str = "https://www.googleapis.com/drive/v3/files";
const GOOGLE_DRIVE_UPLOAD_URL: &str = "https://www.googleapis.com/upload/drive/v3/files";
const GOOGLE_USERINFO_URL: &str = "https://www.googleapis.com/oauth2/v2/userinfo";
const BACKUP_FOLDER_NAME: &str = "Mochy Linux Backups";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveBackupItem {
    pub id: String,
    pub name: String,
    pub modified_time: String,
    pub size: u64,
}

fn data_dir() -> Result<PathBuf, String> {
    let dir = dirs::data_dir()
        .ok_or_else(|| "Could not locate XDG data dir".to_string())?
        .join("mochy-linux");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Interactive Google OAuth2 Desktop loopback sign-in.
/// Opens the system browser via `xdg-open`, listens on `127.0.0.1:<port>/callback`,
/// exchanges the auth code for access + refresh tokens, and saves them into AppSettings.
pub async fn sign_in_gdrive(db: &Database) -> Result<AppSettings, String> {
    let mut settings = db.load_settings();
    let client_id = settings.gdrive_client_id.trim().to_string();
    let client_secret = settings.gdrive_client_secret.trim().to_string();
    if client_id.is_empty() {
        return Err(
            "Enter your Google OAuth Desktop Client ID in Settings first (Google Cloud Console -> OAuth 2.0 Client ID -> Desktop app)."
                .into(),
        );
    }

    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| format!("Failed to bind local OAuth callback port: {e}"))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let redirect_uri = format!("http://127.0.0.1:{port}/callback");
    let state = format!("mochy-{}", now_secs());

    let scope = "https://www.googleapis.com/auth/drive.file https://www.googleapis.com/auth/userinfo.email";
    let auth_url = format!(
        "{GOOGLE_AUTH_URL}?client_id={}&redirect_uri={}&response_type=code&scope={}&access_type=offline&prompt=consent&state={}",
        urlencoding::encode(&client_id),
        urlencoding::encode(&redirect_uri),
        urlencoding::encode(scope),
        urlencoding::encode(&state),
    );

    // Open browser on Linux (xdg-open)
    let _ = Command::new("xdg-open").arg(&auth_url).spawn();

    // Wait up to 3 minutes for the browser redirect
    let (mut socket, _) = tokio::time::timeout(
        std::time::Duration::from_secs(180),
        listener.accept(),
    )
    .await
    .map_err(|_| "Timed out waiting for Google sign-in in browser".to_string())?
    .map_err(|e| e.to_string())?;

    let mut req_buf = vec![0u8; 4096];
    let n = socket.read(&mut req_buf).await.map_err(|e| e.to_string())?;
    let req_str = String::from_utf8_lossy(&req_buf[..n]);
    let first_line = req_str.lines().next().unwrap_or("");
    let path_and_query = first_line.split_whitespace().nth(1).unwrap_or("");

    let mut code = None;
    let mut returned_state = None;
    let mut err_msg = None;

    if let Some((_, query)) = path_and_query.split_once('?') {
        for pair in query.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                let decoded = urlencoding::decode(v).unwrap_or_default().to_string();
                match k {
                    "code" => code = Some(decoded),
                    "state" => returned_state = Some(decoded),
                    "error" => err_msg = Some(decoded),
                    _ => {}
                }
            }
        }
    }

    let html = if err_msg.is_some() || code.is_none() {
        "<html><body style='font-family:sans-serif;background:#111;color:#fff;padding:40px'><h2>Sign-in cancelled or failed</h2><p>You can close this tab and return to Mochy Linux.</p></body></html>"
    } else {
        "<html><body style='font-family:sans-serif;background:#111;color:#fff;padding:40px'><h2>Signed in to Mochy Linux!</h2><p>Google Drive backup is now connected. You can close this tab.</p></body></html>"
    };
    let http_resp = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        html.len(),
        html
    );
    let _ = socket.write_all(http_resp.as_bytes()).await;

    if let Some(err) = err_msg {
        return Err(format!("Google sign-in error: {err}"));
    }
    if returned_state.as_deref() != Some(state.as_str()) {
        return Err("OAuth state mismatch".into());
    }
    let code = code.ok_or_else(|| "No authorization code received".to_string())?;

    let client = Client::builder()
        .user_agent("MochyLinux/0.1.0")
        .build()
        .map_err(|e| e.to_string())?;

    let mut form = vec![
        ("code", code.as_str()),
        ("client_id", client_id.as_str()),
        ("redirect_uri", redirect_uri.as_str()),
        ("grant_type", "authorization_code"),
    ];
    if !client_secret.is_empty() {
        form.push(("client_secret", client_secret.as_str()));
    }

    let token_resp: Value = client
        .post(GOOGLE_TOKEN_URL)
        .form(&form)
        .send()
        .await
        .map_err(|e| format!("Token exchange failed: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Invalid token JSON: {e}"))?;

    let access_token = token_resp["access_token"]
        .as_str()
        .ok_or_else(|| format!("Google token error: {token_resp}"))?
        .to_string();
    let refresh_token = token_resp["refresh_token"]
        .as_str()
        .map(String::from)
        .unwrap_or_else(|| settings.gdrive_refresh_token.clone());
    let expires_in = token_resp["expires_in"].as_i64().unwrap_or(3600);

    // Fetch email for display
    let email = client
        .get(GOOGLE_USERINFO_URL)
        .bearer_auth(&access_token)
        .send()
        .await
        .ok()
        .and_then(|r| {
            // We'll parse below if needed
            Some(r)
        });
    let mut user_email = settings.gdrive_email.clone();
    if let Some(resp) = email {
        if let Ok(info) = resp.json::<Value>().await {
            if let Some(e) = info["email"].as_str() {
                user_email = e.to_string();
            }
        }
    }

    settings.gdrive_access_token = access_token;
    settings.gdrive_refresh_token = refresh_token;
    settings.gdrive_expires_at = now_secs() + expires_in;
    settings.gdrive_email = user_email;
    db.save_settings(&settings)?;
    Ok(settings)
}

async fn valid_access_token(db: &Database) -> Result<String, String> {
    let mut settings = db.load_settings();
    if settings.gdrive_access_token.is_empty() && settings.gdrive_refresh_token.is_empty() {
        return Err("Not signed in to Google Drive".into());
    }
    if !settings.gdrive_access_token.is_empty() && now_secs() < settings.gdrive_expires_at - 120 {
        return Ok(settings.gdrive_access_token);
    }
    if settings.gdrive_refresh_token.is_empty() || settings.gdrive_client_id.is_empty() {
        return Err("Google Drive session expired — please sign in again".into());
    }

    let client = Client::builder()
        .user_agent("MochyLinux/0.1.0")
        .build()
        .map_err(|e| e.to_string())?;

    let mut form = vec![
        ("client_id", settings.gdrive_client_id.as_str()),
        ("grant_type", "refresh_token"),
        ("refresh_token", settings.gdrive_refresh_token.as_str()),
    ];
    if !settings.gdrive_client_secret.is_empty() {
        form.push(("client_secret", settings.gdrive_client_secret.as_str()));
    }

    let resp: Value = client
        .post(GOOGLE_TOKEN_URL)
        .form(&form)
        .send()
        .await
        .map_err(|e| format!("Token refresh failed: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Invalid refresh JSON: {e}"))?;

    let access_token = resp["access_token"]
        .as_str()
        .ok_or_else(|| format!("Token refresh error: {resp}"))?
        .to_string();
    let expires_in = resp["expires_in"].as_i64().unwrap_or(3600);

    settings.gdrive_access_token = access_token.clone();
    settings.gdrive_expires_at = now_secs() + expires_in;
    db.save_settings(&settings)?;
    Ok(access_token)
}

async fn ensure_backup_folder(client: &Client, token: &str) -> Result<String, String> {
    let q = format!(
        "name = '{BACKUP_FOLDER_NAME}' and mimeType = 'application/vnd.google-apps.folder' and trashed = false"
    );
    let resp: Value = client
        .get(GOOGLE_DRIVE_FILES_URL)
        .bearer_auth(token)
        .query(&[("q", q.as_str()), ("fields", "files(id,name)")])
        .send()
        .await
        .map_err(|e| format!("Drive folder lookup failed: {e}"))?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    if let Some(id) = resp["files"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|f| f["id"].as_str())
    {
        return Ok(id.to_string());
    }

    let created: Value = client
        .post(GOOGLE_DRIVE_FILES_URL)
        .bearer_auth(token)
        .json(&json!({
            "name": BACKUP_FOLDER_NAME,
            "mimeType": "application/vnd.google-apps.folder"
        }))
        .send()
        .await
        .map_err(|e| format!("Failed to create Drive backup folder: {e}"))?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    created["id"]
        .as_str()
        .map(String::from)
        .ok_or_else(|| format!("Failed to create folder: {created}"))
}

pub fn create_local_backup_zip(target_path: Option<&str>) -> Result<(String, Vec<u8>), String> {
    let dir = data_dir()?;
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);

        for fname in ["mochy.db", "modules.json"] {
            let p = dir.join(fname);
            if p.is_file() {
                let bytes = std::fs::read(&p).map_err(|e| format!("Failed to read {fname}: {e}"))?;
                zip.start_file(fname, opts).map_err(|e| e.to_string())?;
                zip.write_all(&bytes).map_err(|e| e.to_string())?;
            }
        }
        zip.finish().map_err(|e| e.to_string())?;
    }

    let zip_bytes = buf.into_inner();
    let filename = format!("mochy-linux-backup-{}.zip", Utc::now().format("%Y%m%d-%H%M%S"));
    if let Some(path) = target_path {
        std::fs::write(path, &zip_bytes).map_err(|e| format!("Failed to write backup: {e}"))?;
        return Ok((path.to_string(), zip_bytes));
    }
    Ok((filename, zip_bytes))
}

pub fn restore_backup_zip_bytes(bytes: &[u8]) -> Result<String, String> {
    let dir = data_dir()?;
    let cursor = std::io::Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(cursor).map_err(|e| format!("Invalid backup zip: {e}"))?;

    let mut restored = Vec::new();
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|e| e.to_string())?;
        let name = file.name().trim_start_matches("./").to_string();
        if name == "mochy.db" || name == "modules.json" {
            let mut content = Vec::new();
            file.read_to_end(&mut content).map_err(|e| e.to_string())?;
            let dest = dir.join(&name);
            let tmp = dir.join(format!("{name}.restore.tmp"));
            std::fs::write(&tmp, &content).map_err(|e| e.to_string())?;
            std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
            restored.push(name);
        }
    }

    if restored.is_empty() {
        return Err("Backup archive did not contain mochy.db or modules.json".into());
    }
    Ok(format!(
        "Restored {} — restart Mochy Linux to reload the restored database.",
        restored.join(", ")
    ))
}

pub async fn backup_to_gdrive(db: &Database) -> Result<DriveBackupItem, String> {
    let token = valid_access_token(db).await?;
    let client = Client::builder()
        .user_agent("MochyLinux/0.1.0")
        .build()
        .map_err(|e| e.to_string())?;

    let folder_id = ensure_backup_folder(&client, &token).await?;
    let (filename, zip_bytes) = create_local_backup_zip(None)?;

    let boundary = format!("mochy_boundary_{}", now_secs());
    let metadata = json!({
        "name": filename,
        "parents": [folder_id],
        "mimeType": "application/zip"
    });

    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{}\r\n--{boundary}\r\nContent-Type: application/zip\r\n\r\n",
            metadata
        )
        .as_bytes(),
    );
    body.extend_from_slice(&zip_bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--").as_bytes());

    let resp = client
        .post(GOOGLE_DRIVE_UPLOAD_URL)
        .bearer_auth(&token)
        .query(&[
            ("uploadType", "multipart"),
            ("fields", "id,name,modifiedTime,size"),
        ])
        .header(
            "Content-Type",
            format!("multipart/related; boundary={boundary}"),
        )
        .body(body)
        .send()
        .await
        .map_err(|e| format!("Google Drive upload failed: {e}"))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(format!("Google Drive upload failed ({status}): {text}"));
    }

    let v: Value = resp.json().await.map_err(|e| e.to_string())?;
    Ok(DriveBackupItem {
        id: v["id"].as_str().unwrap_or_default().to_string(),
        name: v["name"].as_str().unwrap_or(&filename).to_string(),
        modified_time: v["modifiedTime"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
        size: v["size"]
            .as_str()
            .and_then(|s| s.parse().ok())
            .unwrap_or(zip_bytes.len() as u64),
    })
}

pub async fn list_gdrive_backups(db: &Database) -> Result<Vec<DriveBackupItem>, String> {
    let token = valid_access_token(db).await?;
    let client = Client::builder()
        .user_agent("MochyLinux/0.1.0")
        .build()
        .map_err(|e| e.to_string())?;

    let folder_id = ensure_backup_folder(&client, &token).await?;
    let q = format!("'{folder_id}' in parents and trashed = false");
    let resp: Value = client
        .get(GOOGLE_DRIVE_FILES_URL)
        .bearer_auth(&token)
        .query(&[
            ("q", q.as_str()),
            ("orderBy", "modifiedTime desc"),
            ("pageSize", "20"),
            ("fields", "files(id,name,modifiedTime,size)"),
        ])
        .send()
        .await
        .map_err(|e| format!("Failed to list Drive backups: {e}"))?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let mut items = Vec::new();
    if let Some(arr) = resp["files"].as_array() {
        for f in arr {
            items.push(DriveBackupItem {
                id: f["id"].as_str().unwrap_or_default().to_string(),
                name: f["name"].as_str().unwrap_or_default().to_string(),
                modified_time: f["modifiedTime"].as_str().unwrap_or_default().to_string(),
                size: f["size"].as_str().and_then(|s| s.parse().ok()).unwrap_or(0),
            });
        }
    }
    Ok(items)
}

pub async fn restore_from_gdrive(db: &Database, file_id: &str) -> Result<String, String> {
    let token = valid_access_token(db).await?;
    let client = Client::builder()
        .user_agent("MochyLinux/0.1.0")
        .build()
        .map_err(|e| e.to_string())?;

    let url = format!("{GOOGLE_DRIVE_FILES_URL}/{file_id}?alt=media");
    let resp = client
        .get(&url)
        .bearer_auth(&token)
        .send()
        .await
        .map_err(|e| format!("Failed to download backup: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("Drive download returned HTTP {}", resp.status()));
    }
    let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
    restore_backup_zip_bytes(&bytes)
}
