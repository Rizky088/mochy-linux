use crate::models::{SourceProvider, ThemePalette, Track};
use crate::theme;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tokio::process::Command;

pub const DEFAULT_STORE_URL: &str = "https://mochy-ext-store.prabandaririzky.workers.dev";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ModuleKind {
    Theme,
    Source,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreFeedModule {
    pub id: String,
    pub name: String,
    pub module_id: Option<String>,
    pub version: Option<String>,
    pub author: Option<String>,
    pub description: String,
    pub kind: String,
    pub tags: Vec<String>,
    pub paid: bool,
    pub locked: bool,
    pub icon: Option<String>,
    pub banner: Option<String>,
    pub previews: Vec<String>,
    pub install: String, // "zip" | "link" | "web" | "pack"
    pub zip_url: Option<String>,
    pub link: Option<String>,
    pub size: Option<u64>,
    pub updated: Option<u64>,
    pub downloads: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreCatalog {
    pub categories: Vec<String>,
    pub chart: Vec<String>,
    pub modules: Vec<StoreFeedModule>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ThemeModuleSpec {
    pub palette: Option<ThemePalette>,
    pub font_family: Option<String>,
    pub font_file: Option<String>,
    pub custom_css: Option<String>,
    pub wallpaper_url: Option<String>,
    pub wallpaper_file: Option<String>,
    pub corner_radius_px: Option<f32>,
    pub blur_strength_px: Option<f32>,
    #[serde(default)]
    pub has_player: bool,
    pub module_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModulePlayerBundle {
    pub module_dir: String,
    pub player: Value,
    pub settings: Value,
    pub shaders: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SourceFieldMap {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_secs: Option<String>,
    pub thumbnail_url: Option<String>,
    pub stream_url: Option<String>,
    pub page_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SourceModuleSpec {
    pub badge: Option<String>,
    /// True when this module follows the official Mochy WebModule HTTP spec (`$base/search`, `$base/stream/{id}`, `$base/lyrics`)
    #[serde(default)]
    pub mochy_web_protocol: bool,
    /// Base URL for Mochy WebModule protocol (e.g. `https://nct.s1ncx.site`)
    pub base_url: Option<String>,
    /// True if the Mochy WebModule manifest advertises `"lyrics"` in `resources`
    #[serde(default)]
    pub has_lyrics: bool,
    /// Custom JSON-mapped source URL template containing `{query}`
    #[serde(default)]
    pub search_url_template: String,
    pub items_path: Option<String>,
    #[serde(default)]
    pub fields: SourceFieldMap,
    pub stream_url_template: Option<String>,
    pub stream_json_path: Option<String>,
    pub headers: Option<HashMap<String, String>>,
    pub use_yt_dlp: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MochyModule {
    pub id: String,
    pub name: String,
    pub author: String,
    pub version: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub banner: Option<String>,
    pub kind: ModuleKind,
    pub source_link: Option<String>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// True if the zip contained an Android `.apk` code module (cannot execute Android DEX on Linux)
    #[serde(default)]
    pub android_only_code: bool,
    pub theme: Option<ThemeModuleSpec>,
    pub source: Option<SourceModuleSpec>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct ModuleStoreFile {
    modules: Vec<MochyModule>,
    active_theme_id: Option<String>,
}

pub struct ModuleManager {
    base_dir: PathBuf,
    store_path: PathBuf,
    data: Mutex<ModuleStoreFile>,
}

impl ModuleManager {
    pub fn open() -> Result<Self, String> {
        let base_dir = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("mochy-linux");
        std::fs::create_dir_all(base_dir.join("modules")).map_err(|e| e.to_string())?;
        let store_path = base_dir.join("modules.json");
        let data = if store_path.exists() {
            let raw = std::fs::read_to_string(&store_path).unwrap_or_default();
            serde_json::from_str::<ModuleStoreFile>(&raw).unwrap_or_default()
        } else {
            ModuleStoreFile::default()
        };
        Ok(Self {
            base_dir,
            store_path,
            data: Mutex::new(data),
        })
    }

    fn persist(&self, store: &ModuleStoreFile) -> Result<(), String> {
        let json = serde_json::to_string_pretty(store).map_err(|e| e.to_string())?;
        std::fs::write(&self.store_path, json).map_err(|e| e.to_string())
    }

    fn save_module(&self, module: MochyModule) -> Result<MochyModule, String> {
        let mut guard = self.data.lock().map_err(|e| e.to_string())?;
        if let Some(existing) = guard.modules.iter_mut().find(|m| m.id == module.id) {
            *existing = module.clone();
        } else {
            guard.modules.push(module.clone());
        }
        self.persist(&guard)?;
        Ok(module)
    }

    pub fn list(&self) -> Vec<MochyModule> {
        self.data
            .lock()
            .map(|d| d.modules.clone())
            .unwrap_or_default()
    }

    pub fn get(&self, id: &str) -> Option<MochyModule> {
        self.data
            .lock()
            .ok()?
            .modules
            .iter()
            .find(|m| m.id == id)
            .cloned()
    }

    pub fn get_active_theme(&self) -> Option<MochyModule> {
        let guard = self.data.lock().ok()?;
        let active_id = guard.active_theme_id.as_deref()?;
        guard
            .modules
            .iter()
            .find(|m| m.id == active_id && m.kind == ModuleKind::Theme && m.enabled)
            .cloned()
    }

    pub fn activate_theme(&self, id: Option<String>) -> Result<Option<MochyModule>, String> {
        let mut guard = self.data.lock().map_err(|e| e.to_string())?;
        if let Some(ref target) = id {
            let exists = guard
                .modules
                .iter()
                .any(|m| m.id == *target && m.kind == ModuleKind::Theme);
            if !exists {
                return Err(format!("Theme module '{target}' not found"));
            }
        }
        guard.active_theme_id = id;
        self.persist(&guard)?;
        let active = guard.active_theme_id.as_deref().and_then(|aid| {
            guard
                .modules
                .iter()
                .find(|m| m.id == aid && m.kind == ModuleKind::Theme)
                .cloned()
        });
        Ok(active)
    }

    /// Fetch the live Mochy Ext Module Store catalog + live download counts from Cloudflare Workers.
    pub async fn fetch_store_catalog(&self, store_base: Option<&str>) -> Result<StoreCatalog, String> {
        let base = store_base
            .unwrap_or(DEFAULT_STORE_URL)
            .trim()
            .trim_end_matches('/');
        validate_remote_url(base)?;

        let client = Client::builder()
            .user_agent("MochyLinux/0.1.0")
            .build()
            .map_err(|e| e.to_string())?;

        let feed_url = format!("{base}/modules.json");
        let resp = client
            .get(&feed_url)
            .header("Cache-Control", "no-cache")
            .send()
            .await
            .map_err(|e| format!("Failed to reach Module Store: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Module Store returned HTTP {}", resp.status()));
        }
        let body: Value = resp
            .json()
            .await
            .map_err(|e| format!("Invalid Module Store JSON: {e}"))?;

        // Best-effort live download counts from `/counts`
        let counts = fetch_live_counts(&client, base).await.unwrap_or_default();

        let categories = body
            .get("categories")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();

        let chart = body
            .get("chart")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default();

        let mut modules = Vec::new();
        if let Some(arr) = body.get("modules").and_then(|v| v.as_array()) {
            for item in arr {
                if item.get("hidden").and_then(|v| v.as_bool()).unwrap_or(false) {
                    continue;
                }
                let Some(id) = item.get("id").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) else {
                    continue;
                };
                let name = item
                    .get("name")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .unwrap_or(id)
                    .to_string();
                let dl = counts
                    .get(id)
                    .copied()
                    .or_else(|| item.get("downloads").and_then(|v| v.as_u64()))
                    .unwrap_or(0);

                let str_opt = |k: &str| {
                    item.get(k)
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                        .map(String::from)
                };
                let url_opt = |k: &str| {
                    str_opt(k).filter(|u| u.starts_with("https://") || u.starts_with("http://"))
                };

                modules.push(StoreFeedModule {
                    id: id.to_string(),
                    name,
                    module_id: str_opt("moduleId"),
                    version: str_opt("version"),
                    author: str_opt("author"),
                    description: item
                        .get("description")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string(),
                    kind: item
                        .get("kind")
                        .and_then(|v| v.as_str())
                        .unwrap_or("other")
                        .to_string(),
                    tags: item
                        .get("tags")
                        .and_then(|v| v.as_array())
                        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                        .unwrap_or_default(),
                    paid: item.get("paid").and_then(|v| v.as_bool()).unwrap_or(false),
                    locked: item.get("locked").and_then(|v| v.as_bool()).unwrap_or(false),
                    icon: url_opt("icon"),
                    banner: url_opt("banner"),
                    previews: item
                        .get("previews")
                        .and_then(|v| v.as_array())
                        .map(|a| {
                            a.iter()
                                .filter_map(|x| x.as_str())
                                .filter(|u| u.starts_with("https://"))
                                .map(String::from)
                                .collect()
                        })
                        .unwrap_or_default(),
                    install: item
                        .get("install")
                        .and_then(|v| v.as_str())
                        .unwrap_or("zip")
                        .to_string(),
                    zip_url: url_opt("zipUrl"),
                    link: url_opt("link"),
                    size: item.get("size").and_then(|v| v.as_u64()),
                    updated: item.get("updated").and_then(|v| v.as_u64()),
                    downloads: dl,
                });
            }
        }

        Ok(StoreCatalog {
            categories,
            chart,
            modules,
        })
    }

    /// Install a module directly from the Mochy Ext Module Store (handles both `install: "link"` WebModules and `install: "zip"` Theme/Look/Source zips!).
    pub async fn install_store_module(
        &self,
        item: &StoreFeedModule,
        store_base: Option<&str>,
    ) -> Result<MochyModule, String> {
        let base = store_base
            .unwrap_or(DEFAULT_STORE_URL)
            .trim()
            .trim_end_matches('/');

        let installed = match item.install.as_str() {
            "link" => {
                let link = item
                    .link
                    .as_deref()
                    .ok_or_else(|| "Store module is missing its link URL".to_string())?;
                self.install_from_url(link).await?
            }
            "zip" => {
                let zip_url = item
                    .zip_url
                    .clone()
                    .unwrap_or_else(|| format!("{base}/zips/{}.zip", item.id));
                self.install_zip_from_url(&zip_url, Some(item)).await?
            }
            other => {
                return Err(format!(
                    "Module install type '{other}' is not supported directly yet."
                ));
            }
        };

        // Best-effort download counter hit on Cloudflare Worker
        let hit_url = format!("{base}/hit/{}", item.id);
        tokio::spawn(async move {
            let _ = Client::new().post(&hit_url).send().await;
        });

        Ok(installed)
    }

    /// Install from any URL:
    /// - `.zip` URL -> downloads & extracts Mochy module zip (`manifest.json` + fonts/wallpapers/look)
    /// - Mochy WebModule base URL or `/manifest.json` (e.g. `https://nct.s1ncx.site`) -> installs using Mochy WebModule protocol
    /// - Custom Mochy Linux module `.json` URL -> installs directly
    pub async fn install_from_url(&self, url: &str) -> Result<MochyModule, String> {
        let trimmed = url.trim().trim_end_matches('/');
        validate_remote_url(trimmed)?;

        if trimmed.to_lowercase().ends_with(".zip") {
            return self.install_zip_from_url(trimmed, None).await;
        }

        let client = Client::builder()
            .user_agent("Mochy")
            .build()
            .map_err(|e| e.to_string())?;

        // If user pasted a bare Mochy WebModule base URL (like https://nct.s1ncx.site), fetch `/manifest.json`
        let (fetch_url, base_url) = if trimmed.ends_with(".json") {
            let base = trimmed
                .rsplit_once('/')
                .map(|(b, _)| b.to_string())
                .unwrap_or_else(|| trimmed.to_string());
            (trimmed.to_string(), base)
        } else {
            (format!("{trimmed}/manifest.json"), trimmed.to_string())
        };

        let resp = client
            .get(&fetch_url)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| format!("Failed to fetch module manifest: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Module URL returned HTTP {}", resp.status()));
        }
        let body = resp.text().await.map_err(|e| e.to_string())?;

        // 1. Try native Mochy Linux JSON format first (has explicit `"kind": "theme" | "source"`)
        if let Ok(parsed) = serde_json::from_str::<MochyModule>(&body) {
            if parsed.theme.is_some() || parsed.source.is_some() {
                return self.install_json(&body, Some(trimmed.to_string()));
            }
        }

        // 2. Otherwise parse as an official Mochy `WebModuleManifest` (`manifest.json`)
        let v: Value =
            serde_json::from_str(&body).map_err(|e| format!("Invalid manifest.json: {e}"))?;
        let module = parse_mochy_manifest(&v, Some(&base_url), None, None)?;
        self.save_module(module)
    }

    pub async fn install_zip_from_url(
        &self,
        zip_url: &str,
        store_meta: Option<&StoreFeedModule>,
    ) -> Result<MochyModule, String> {
        validate_remote_url(zip_url)?;
        let client = Client::builder()
            .user_agent("MochyLinux/0.1.0")
            .build()
            .map_err(|e| e.to_string())?;

        let resp = client
            .get(zip_url)
            .send()
            .await
            .map_err(|e| format!("Failed to download module zip: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Zip download returned HTTP {}", resp.status()));
        }
        let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
        self.install_zip_bytes(&bytes, Some(zip_url), store_meta)
    }

    pub fn install_from_file(&self, path: &str) -> Result<MochyModule, String> {
        if path.to_lowercase().ends_with(".zip") {
            let bytes = std::fs::read(path).map_err(|e| format!("Failed to read zip: {e}"))?;
            return self.install_zip_bytes(&bytes, Some(path), None);
        }
        let raw = std::fs::read_to_string(path)
            .map_err(|e| format!("Failed to read module file: {e}"))?;
        if let Ok(parsed) = serde_json::from_str::<MochyModule>(&raw) {
            if parsed.theme.is_some() || parsed.source.is_some() {
                return self.install_json(&raw, Some(path.to_string()));
            }
        }
        let v: Value = serde_json::from_str(&raw).map_err(|e| format!("Invalid JSON: {e}"))?;
        let module = parse_mochy_manifest(&v, None, None, None)?;
        self.save_module(module)
    }

    pub fn load_player_bundle(&self, module_id: &str) -> Result<ModulePlayerBundle, String> {
        let dir = {
            let store = self.data.lock().unwrap();
            store
                .modules
                .iter()
                .find(|m| m.id == module_id)
                .and_then(|m| m.theme.as_ref())
                .and_then(|t| t.module_dir.clone())
                .map(PathBuf::from)
                .unwrap_or_else(|| {
                    let safe: String = module_id
                        .chars()
                        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
                        .collect();
                    self.base_dir.join(safe)
                })
        };
        if !dir.is_dir() {
            return Err(format!("Module directory not found for '{}'", module_id));
        }

        // Locate manifest.json (either at root or one level deep)
        let manifest_path = find_manifest_json(&dir)
            .ok_or_else(|| format!("manifest.json not found in module '{}'", module_id))?;
        let base_dir = manifest_path.parent().unwrap_or(&dir).to_path_buf();
        let raw = std::fs::read_to_string(&manifest_path)
            .map_err(|e| format!("Failed to read manifest.json: {e}"))?;
        let manifest: Value = serde_json::from_str(&raw)
            .map_err(|e| format!("Invalid manifest.json: {e}"))?;

        let player = manifest
            .get("player")
            .cloned()
            .ok_or_else(|| "This module does not define a custom player layout".to_string())?;
        let settings = manifest
            .get("settings")
            .cloned()
            .unwrap_or(Value::Array(vec![]));

        let mut shaders = HashMap::new();
        collect_agsl_shaders(&base_dir, &base_dir, &mut shaders);

        Ok(ModulePlayerBundle {
            module_dir: base_dir.to_string_lossy().to_string(),
            player,
            settings,
            shaders,
        })
    }

    fn install_zip_bytes(
        &self,
        bytes: &[u8],
        origin: Option<&str>,
        store_meta: Option<&StoreFeedModule>,
    ) -> Result<MochyModule, String> {
        let cursor = std::io::Cursor::new(bytes);
        let mut archive =
            zip::ZipArchive::new(cursor).map_err(|e| format!("Invalid zip archive: {e}"))?;

        // Find manifest.json inside zip
        let mut manifest_text: Option<String> = None;
        for i in 0..archive.len() {
            let mut file = archive.by_index(i).map_err(|e| e.to_string())?;
            let name = file.name().trim_start_matches("./").to_string();
            if name == "manifest.json" || name.ends_with("/manifest.json") {
                let mut s = String::new();
                file.read_to_string(&mut s).map_err(|e| e.to_string())?;
                manifest_text = Some(s);
                break;
            }
        }

        let manifest_raw =
            manifest_text.ok_or_else(|| "Zip does not contain manifest.json".to_string())?;
        let manifest_val: Value = serde_json::from_str(&manifest_raw)
            .map_err(|e| format!("Invalid manifest.json in zip: {e}"))?;

        let raw_id = manifest_val
            .get("id")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .or_else(|| store_meta.map(|m| m.id.as_str()))
            .unwrap_or("zip-module");
        let safe_id: String = raw_id
            .chars()
            .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' || c == '.' { c } else { '-' })
            .collect();

        let extract_dir = self.base_dir.join("modules").join(&safe_id);
        let _ = std::fs::remove_dir_all(&extract_dir);
        std::fs::create_dir_all(&extract_dir).map_err(|e| e.to_string())?;

        // Safely extract files (prevent path traversal)
        for i in 0..archive.len() {
            let mut file = archive.by_index(i).map_err(|e| e.to_string())?;
            let Some(enclosed) = file.enclosed_name().map(|p| p.to_path_buf()) else {
                continue;
            };
            let out_path = extract_dir.join(enclosed);
            if file.is_dir() {
                let _ = std::fs::create_dir_all(&out_path);
            } else {
                if let Some(parent) = out_path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let mut out_file = std::fs::File::create(&out_path).map_err(|e| e.to_string())?;
                std::io::copy(&mut file, &mut out_file).map_err(|e| e.to_string())?;
            }
        }

        let mut module =
            parse_mochy_manifest(&manifest_val, None, Some(&extract_dir), store_meta)?;
        if module.source_link.is_none() {
            module.source_link = origin.map(String::from);
        }
        self.save_module(module)
    }

    pub fn install_json(
        &self,
        raw_json: &str,
        origin_link: Option<String>,
    ) -> Result<MochyModule, String> {
        let mut module: MochyModule =
            serde_json::from_str(raw_json).map_err(|e| format!("Invalid module JSON: {e}"))?;

        if module.id.trim().is_empty() || module.name.trim().is_empty() {
            return Err("Module must have non-empty 'id' and 'name'".into());
        }
        match module.kind {
            ModuleKind::Theme => {
                if module.theme.is_none() {
                    return Err("Theme module is missing 'theme' object".into());
                }
            }
            ModuleKind::Source => {
                let spec = module
                    .source
                    .as_ref()
                    .ok_or_else(|| "Source module is missing 'source' object".to_string())?;
                if !spec.mochy_web_protocol {
                    validate_remote_url(&spec.search_url_template.replace("{query}", "test"))?;
                    if let Some(ref st) = spec.stream_url_template {
                        validate_remote_url(&st.replace("{id}", "test"))?;
                    }
                }
            }
        }

        if module.source_link.is_none() {
            module.source_link = origin_link;
        }
        module.enabled = true;
        self.save_module(module)
    }

    pub fn toggle(&self, id: &str, enabled: bool) -> Result<Vec<MochyModule>, String> {
        let mut guard = self.data.lock().map_err(|e| e.to_string())?;
        if let Some(m) = guard.modules.iter_mut().find(|m| m.id == id) {
            m.enabled = enabled;
        }
        if !enabled && guard.active_theme_id.as_deref() == Some(id) {
            guard.active_theme_id = None;
        }
        self.persist(&guard)?;
        Ok(guard.modules.clone())
    }

    pub fn remove(&self, id: &str) -> Result<Vec<MochyModule>, String> {
        let mut guard = self.data.lock().map_err(|e| e.to_string())?;
        guard.modules.retain(|m| m.id != id);
        if guard.active_theme_id.as_deref() == Some(id) {
            guard.active_theme_id = None;
        }
        let dir = self.base_dir.join("modules").join(id);
        if dir.exists() {
            let _ = std::fs::remove_dir_all(dir);
        }
        self.persist(&guard)?;
        Ok(guard.modules.clone())
    }
}

async fn fetch_live_counts(client: &Client, base: &str) -> Option<HashMap<String, u64>> {
    let resp = client
        .get(format!("{base}/counts"))
        .header("Cache-Control", "no-cache")
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let val: Value = resp.json().await.ok()?;
    let obj = val.as_object()?;
    let mut map = HashMap::new();
    for (k, v) in obj {
        if let Some(n) = v.as_u64() {
            map.insert(k.clone(), n);
        }
    }
    Some(map)
}

/// Parse an official Mochy `manifest.json` (from a WebModule URL or a Module Store `.zip`) into a `MochyModule`.
fn parse_mochy_manifest(
    v: &Value,
    base_url: Option<&str>,
    extracted_dir: Option<&Path>,
    store_meta: Option<&StoreFeedModule>,
) -> Result<MochyModule, String> {
    let id = v
        .get("id")
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| store_meta.map(|m| m.id.as_str()))
        .unwrap_or("mochy-module")
        .to_string();
    let name = v
        .get("name")
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| store_meta.map(|m| m.name.as_str()))
        .unwrap_or(&id)
        .to_string();
    let version = v
        .get("version")
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| store_meta.and_then(|m| m.version.as_deref()))
        .unwrap_or("1.0")
        .to_string();
    let author = v
        .get("author")
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty())
        .or_else(|| store_meta.and_then(|m| m.author.as_deref()))
        .unwrap_or("Mochy Community")
        .to_string();
    let description = v
        .get("description")
        .and_then(|x| x.as_str())
        .filter(|s| !s.is_empty())
        .map(String::from)
        .or_else(|| store_meta.map(|m| m.description.clone()));

    let has_code_apk = v
        .get("code")
        .and_then(|x| x.as_str())
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);

    let service_base = base_url
        .map(String::from)
        .or_else(|| {
            v.get("url")
                .and_then(|x| x.as_str())
                .filter(|s| s.starts_with("http://") || s.starts_with("https://"))
                .map(|s| s.trim_end_matches('/').to_string())
        });

    let resources: Vec<String> = v
        .get("resources")
        .and_then(|x| x.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|el| {
                    el.as_str()
                        .or_else(|| el.get("name").and_then(|n| n.as_str()))
                        .map(|s| s.to_lowercase())
                })
                .collect()
        })
        .unwrap_or_default();

    let has_look_keys = v.get("look").and_then(|x| x.as_object()).map(|o| !o.is_empty()).unwrap_or(false)
        || v.get("player").is_some()
        || v.get("players").is_some()
        || v.get("font").is_some()
        || v.get("background").is_some()
        || v.get("appBackground").is_some()
        || v.get("glass").is_some();

    let plays_songs = service_base.is_some()
        && (resources.iter().any(|r| r == "search" || r == "stream")
            || (resources.is_empty() && !has_look_keys));
    let has_lyrics = service_base.is_some() && resources.iter().any(|r| r == "lyrics");

    let icon = store_meta
        .and_then(|m| m.icon.clone())
        .or_else(|| v.get("icon").and_then(|x| x.as_str()).filter(|u| u.starts_with("https://")).map(String::from));
    let banner = store_meta
        .and_then(|m| m.banner.clone())
        .or_else(|| v.get("banner").and_then(|x| x.as_str()).filter(|u| u.starts_with("https://")).map(String::from));

    if plays_songs {
        let base = service_base.unwrap();
        validate_remote_url(&base)?;
        return Ok(MochyModule {
            id,
            name,
            author,
            version,
            description,
            icon,
            banner,
            kind: ModuleKind::Source,
            source_link: Some(base.clone()),
            enabled: true,
            android_only_code: has_code_apk,
            theme: None,
            source: Some(SourceModuleSpec {
                badge: Some("Mochy".into()),
                mochy_web_protocol: true,
                base_url: Some(base),
                has_lyrics,
                ..Default::default()
            }),
        });
    }

    // Build ThemeModuleSpec from Mochy's `look`, `font`, `background`/`appBackground`, or zip assets
    let mut theme_spec = ThemeModuleSpec::default();
    let mut palette = ThemePalette::default();
    let mut palette_customized = false;

    if let Some(look_obj) = v.get("look").and_then(|x| x.as_object()) {
        if let Some(hex) = look_obj
            .get("selected_theme_color")
            .or_else(|| look_obj.get("accent"))
            .or_else(|| look_obj.get("theme_color"))
            .and_then(|x| x.as_str())
        {
            if let Some((r, g, b)) = parse_hex_rgb(hex) {
                palette.accent = format!("#{:02x}{:02x}{:02x}", r, g, b);
                palette.accent_soft = format!("rgba({r}, {g}, {b}, 0.24)");
                palette.border = format!("rgba({r}, {g}, {b}, 0.24)");
                palette_customized = true;
            }
        }
        if look_obj
            .get("pure_black")
            .and_then(|x| x.as_bool().or_else(|| x.as_str().map(|s| s == "true")))
            .unwrap_or(false)
        {
            palette.bg_primary = "#000000".into();
            palette.surface = "rgba(10, 10, 14, 0.84)".into();
            palette.surface_alt = "rgba(20, 20, 26, 0.78)".into();
            palette_customized = true;
        }
        if let Some(radius) = look_obj
            .get("thumbnail_corner_radius")
            .and_then(|x| x.as_f64().or_else(|| x.as_str().and_then(|s| s.parse().ok())))
        {
            theme_spec.corner_radius_px = Some(radius as f32);
        }
        if let Some(blur) = look_obj
            .get("blur_strength_px")
            .and_then(|x| x.as_f64().or_else(|| x.as_str().and_then(|s| s.parse().ok())))
        {
            theme_spec.blur_strength_px = Some(blur as f32);
        }
    }

    // Scan extracted zip directory for bundled font (.ttf/.otf) and background image/video
    theme_spec.has_player = v.get("player").is_some();
    if let Some(dir) = extracted_dir {
        theme_spec.module_dir = Some(dir.to_string_lossy().to_string());
        if let Some(font_path) = find_first_asset(dir, &["ttf", "otf", "woff2"]) {
            theme_spec.font_file = Some(font_path.to_string_lossy().to_string());
        }
        if let Some(bg_path) = find_background_asset(dir, v) {
            let bg_str = bg_path.to_string_lossy().to_string();
            if !palette_customized && !is_video_ext(&bg_str) {
                if let Ok(extracted) = theme::extract_palette_from_file(&bg_str) {
                    palette = extracted;
                    palette_customized = true;
                }
            }
            theme_spec.wallpaper_file = Some(bg_str);
        }
    }

    // Fallback: if the store module has a remote banner and no local wallpaper, use banner as backdrop
    if theme_spec.wallpaper_file.is_none() {
        if let Some(ref b) = banner {
            theme_spec.wallpaper_url = Some(b.clone());
        }
    }

    let mut css_bits = Vec::new();
    if let Some(r) = theme_spec.corner_radius_px {
        css_bits.push(format!(
            ".track-thumb, .cover-frame-1x1, .cover-frame-3x4 {{ border-radius: {r}px !important; }}"
        ));
    }
    if let Some(b) = theme_spec.blur_strength_px {
        css_bits.push(format!(
            ".glass, .sidebar, .card, .player-bar {{ backdrop-filter: blur({b}px) saturate(1.3) !important; }}"
        ));
    }
    if !css_bits.is_empty() {
        theme_spec.custom_css = Some(css_bits.join("\n"));
    }
    if palette_customized {
        theme_spec.palette = Some(palette);
    }

    Ok(MochyModule {
        id,
        name,
        author,
        version,
        description,
        icon,
        banner,
        kind: ModuleKind::Theme,
        source_link: service_base,
        enabled: true,
        android_only_code: has_code_apk,
        theme: Some(theme_spec),
        source: None,
    })
}

fn parse_hex_rgb(raw: &str) -> Option<(u8, u8, u8)> {
    let hex = raw.trim().trim_start_matches('#');
    let rgb_hex = match hex.len() {
        6 => hex,
        8 => &hex[2..8], // ARGB -> RGB
        _ => return None,
    };
    let r = u8::from_str_radix(&rgb_hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&rgb_hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&rgb_hex[4..6], 16).ok()?;
    Some((r, g, b))
}

fn is_video_ext(path: &str) -> bool {
    let lower = path.to_lowercase();
    lower.ends_with(".mp4") || lower.ends_with(".webm") || lower.ends_with(".mov")
}

fn find_manifest_json(dir: &Path) -> Option<PathBuf> {
    let direct = dir.join("manifest.json");
    if direct.is_file() {
        return Some(direct);
    }
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                let nested = p.join("manifest.json");
                if nested.is_file() {
                    return Some(nested);
                }
            }
        }
    }
    None
}

fn collect_agsl_shaders(base: &Path, current: &Path, out: &mut HashMap<String, String>) {
    let Ok(entries) = std::fs::read_dir(current) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_agsl_shaders(base, &p, out);
        } else if p.is_file() {
            let ext = p
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();
            if ext == "agsl" || ext == "glsl" || ext == "frag" {
                if let (Ok(rel), Ok(src)) = (p.strip_prefix(base), std::fs::read_to_string(&p)) {
                    let key = rel.to_string_lossy().replace('\\', "/");
                    out.insert(key, src);
                }
            }
        }
    }
}

fn find_first_asset(dir: &Path, exts: &[&str]) -> Option<PathBuf> {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(cur) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&cur) else { continue };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                if exts.iter().any(|wanted| ext.eq_ignore_ascii_case(wanted)) {
                    return Some(p);
                }
            }
        }
    }
    None
}

fn find_background_asset(dir: &Path, manifest: &Value) -> Option<PathBuf> {
    // 1. Check explicit manifest fields (`appBackground`, `background`, `banner`)
    for key in ["appBackground", "background", "banner"] {
        if let Some(rel) = manifest
            .get(key)
            .and_then(|x| x.as_str().or_else(|| x.get("image").or_else(|| x.get("video")).and_then(|s| s.as_str())))
        {
            if !rel.starts_with("http") {
                let candidate = dir.join(rel.trim_start_matches("./"));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    // 2. Otherwise look for a file named *bg* / *background* / *wallpaper* / *banner*
    let mut stack = vec![dir.to_path_buf()];
    while let Some(cur) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&cur) else { continue };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                let low = name.to_lowercase();
                if (low.contains("bg") || low.contains("background") || low.contains("wallpaper") || low.contains("banner"))
                    && (low.ends_with(".png") || low.ends_with(".jpg") || low.ends_with(".jpeg") || low.ends_with(".webp") || low.ends_with(".mp4") || low.ends_with(".webm"))
                {
                    return Some(p);
                }
            }
        }
    }
    None
}

/// Basic SSRF guard: only allow public https:// (or http://) module endpoints; block loopback/LAN/file://.
pub fn validate_remote_url(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err("Only http:// and https:// URLs are allowed for modules".into());
    }
    let after_scheme = trimmed.split_once("://").map(|(_, r)| r).unwrap_or("");
    let host_port = after_scheme.split('/').next().unwrap_or("");
    let host = host_port
        .split('@')
        .last()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .to_lowercase();

    if host.is_empty()
        || host == "localhost"
        || host.ends_with(".local")
        || host == "127.0.0.1"
        || host == "::1"
        || host == "0.0.0.0"
        || host.starts_with("10.")
        || host.starts_with("192.168.")
        || host.starts_with("169.254.")
    {
        return Err(format!("Blocked private/local module host: {host}"));
    }
    if let Some(rest) = host.strip_prefix("172.") {
        if let Some(second) = rest.split('.').next().and_then(|n| n.parse::<u8>().ok()) {
            if (16..=31).contains(&second) {
                return Err(format!("Blocked private module host: {host}"));
            }
        }
    }
    Ok(())
}

fn json_dot_get<'a>(val: &'a Value, path: &str) -> Option<&'a Value> {
    if path.trim().is_empty() {
        return Some(val);
    }
    let mut cur = val;
    for part in path.split('.') {
        if let Ok(idx) = part.parse::<usize>() {
            cur = cur.get(idx)?;
        } else {
            cur = cur.get(part)?;
        }
    }
    Some(cur)
}

fn json_string_at(val: &Value, path: &str) -> Option<String> {
    let v = json_dot_get(val, path)?;
    v.as_str()
        .map(String::from)
        .or_else(|| v.as_i64().map(|n| n.to_string()))
        .or_else(|| v.as_u64().map(|n| n.to_string()))
}

pub async fn search_custom_source(
    module: &MochyModule,
    query: &str,
) -> Result<Vec<Track>, String> {
    let spec = module
        .source
        .as_ref()
        .ok_or_else(|| format!("Module '{}' is not a source provider", module.name))?;

    // Official Mochy WebModule HTTP protocol (`$base/search?q=...&quality=LOSSLESS`)
    if spec.mochy_web_protocol {
        let base = spec
            .base_url
            .as_deref()
            .ok_or_else(|| "Missing WebModule base URL".to_string())?
            .trim_end_matches('/');
        let url = format!("{base}/search?q={}&quality=LOSSLESS", urlencoding::encode(query));
        validate_remote_url(&url)?;

        let client = Client::builder()
            .user_agent("Mochy")
            .build()
            .map_err(|e| e.to_string())?;
        let resp = client
            .get(&url)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| format!("{} search failed: {e}", module.name))?;
        if !resp.status().is_success() {
            return Err(format!("{} HTTP {}", module.name, resp.status()));
        }
        let body: Value = resp.json().await.map_err(|e| e.to_string())?;
        let arr = body
            .get("tracks")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        let mut tracks = Vec::new();
        for item in arr {
            let Some(raw_id) = item
                .get("id")
                .and_then(|v| v.as_str().map(String::from).or_else(|| v.as_i64().map(|n| n.to_string())))
            else {
                continue;
            };
            let title = item
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("Unknown")
                .to_string();
            let artist = item
                .get("artist")
                .and_then(|v| v.as_str())
                .unwrap_or("Unknown Artist")
                .to_string();
            let album = item.get("album").and_then(|v| v.as_str()).map(String::from);
            let dur_raw = item.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let duration_secs = if dur_raw > 10_000.0 {
                (dur_raw / 1000.0) as u64
            } else {
                dur_raw as u64
            };
            let thumbnail_url = item
                .get("cover")
                .or_else(|| item.get("coverUrl"))
                .or_else(|| item.get("thumbnail"))
                .or_else(|| item.get("artwork"))
                .and_then(|v| v.as_str())
                .map(String::from);
            let direct_stream = item
                .get("streamURL")
                .or_else(|| item.get("streamUrl"))
                .and_then(|v| v.as_str())
                .map(String::from);

            tracks.push(Track {
                id: format!("mod:{}:{}", module.id, raw_id),
                title,
                artist,
                album,
                duration_secs,
                thumbnail_url,
                source: SourceProvider::Custom(module.id.clone()),
                source_url: direct_stream,
                local_path: None,
                custom_cover_1x1: None,
                custom_cover_3x4: None,
            });
        }
        return Ok(tracks);
    }

    // Declarative JSON-mapped source module
    let url = spec
        .search_url_template
        .replace("{query}", &urlencoding::encode(query));
    validate_remote_url(&url)?;

    let client = Client::builder()
        .user_agent("MochyLinux/0.1.0")
        .build()
        .map_err(|e| e.to_string())?;
    let mut req = client.get(&url);
    if let Some(ref headers) = spec.headers {
        for (k, v) in headers {
            req = req.header(k, v);
        }
    }

    let resp = req
        .send()
        .await
        .map_err(|e| format!("{} search failed: {e}", module.name))?;
    if !resp.status().is_success() {
        return Err(format!("{} HTTP {}", module.name, resp.status()));
    }

    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("{} JSON error: {e}", module.name))?;

    let arr = spec
        .items_path
        .as_deref()
        .and_then(|p| json_dot_get(&body, p))
        .unwrap_or(&body)
        .as_array()
        .cloned()
        .unwrap_or_default();

    let mut tracks = Vec::new();
    for item in arr {
        let Some(raw_id) = json_string_at(&item, &spec.fields.id) else {
            continue;
        };
        let title = json_string_at(&item, &spec.fields.title).unwrap_or_else(|| "Unknown".into());
        let artist =
            json_string_at(&item, &spec.fields.artist).unwrap_or_else(|| "Unknown Artist".into());
        let album = spec
            .fields
            .album
            .as_deref()
            .and_then(|p| json_string_at(&item, p));
        let duration_secs = spec
            .fields
            .duration_secs
            .as_deref()
            .and_then(|p| json_dot_get(&item, p))
            .and_then(|v| v.as_u64().or_else(|| v.as_f64().map(|f| f as u64)))
            .unwrap_or(0);
        let thumbnail_url = spec
            .fields
            .thumbnail_url
            .as_deref()
            .and_then(|p| json_string_at(&item, p));
        let direct_stream = spec
            .fields
            .stream_url
            .as_deref()
            .and_then(|p| json_string_at(&item, p));
        let page_url = spec
            .fields
            .page_url
            .as_deref()
            .and_then(|p| json_string_at(&item, p));

        tracks.push(Track {
            id: format!("mod:{}:{}", module.id, raw_id),
            title,
            artist,
            album,
            duration_secs,
            thumbnail_url,
            source: SourceProvider::Custom(module.id.clone()),
            source_url: direct_stream.or(page_url),
            local_path: None,
            custom_cover_1x1: None,
            custom_cover_3x4: None,
        });
    }

    Ok(tracks)
}

pub async fn resolve_custom_stream(module: &MochyModule, track: &Track) -> Result<String, String> {
    let spec = module
        .source
        .as_ref()
        .ok_or_else(|| format!("Module '{}' is not a source provider", module.name))?;

    let prefix = format!("mod:{}:", module.id);
    let raw_id = track.id.strip_prefix(&prefix).unwrap_or(&track.id);

    // Official Mochy WebModule HTTP protocol (`$base/stream/{id}?quality=LOSSLESS`)
    if spec.mochy_web_protocol {
        if let Some(ref direct) = track.source_url {
            if validate_remote_url(direct).is_ok() {
                return Ok(direct.clone());
            }
        }
        let base = spec
            .base_url
            .as_deref()
            .ok_or_else(|| "Missing WebModule base URL".to_string())?
            .trim_end_matches('/');
        let url = format!(
            "{base}/stream/{}?quality=LOSSLESS",
            urlencoding::encode(raw_id)
        );
        validate_remote_url(&url)?;
        let client = Client::builder()
            .user_agent("Mochy")
            .build()
            .map_err(|e| e.to_string())?;
        let resp = client
            .get(&url)
            .header("Accept", "application/json")
            .send()
            .await
            .map_err(|e| format!("{} stream error: {e}", module.name))?;
        if !resp.status().is_success() {
            return Err(format!("{} stream HTTP {}", module.name, resp.status()));
        }
        let answer: Value = resp.json().await.map_err(|e| e.to_string())?;
        if answer
            .get("encrypted")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        {
            return Err(format!("{} returned an encrypted stream", module.name));
        }
        let stream = answer
            .get("url")
            .and_then(|v| v.as_str())
            .ok_or_else(|| format!("{} returned no stream url", module.name))?;
        validate_remote_url(stream)?;
        return Ok(stream.to_string());
    }

    // Declarative JSON-mapped source module
    if let Some(ref tpl) = spec.stream_url_template {
        let url = tpl.replace("{id}", &urlencoding::encode(raw_id));
        validate_remote_url(&url)?;

        if let Some(ref json_path) = spec.stream_json_path {
            let client = Client::builder()
                .user_agent("MochyLinux/0.1.0")
                .build()
                .map_err(|e| e.to_string())?;
            let mut req = client.get(&url);
            if let Some(ref headers) = spec.headers {
                for (k, v) in headers {
                    req = req.header(k, v);
                }
            }
            let resp = req.send().await.map_err(|e| e.to_string())?;
            if !resp.status().is_success() {
                return Err(format!("{} stream HTTP {}", module.name, resp.status()));
            }
            let body: Value = resp.json().await.map_err(|e| e.to_string())?;
            let stream = json_string_at(&body, json_path)
                .ok_or_else(|| format!("Missing stream URL at path '{json_path}'"))?;
            validate_remote_url(&stream)?;
            return Ok(stream);
        } else {
            return Ok(url);
        }
    }

    let src_url = track
        .source_url
        .as_deref()
        .ok_or_else(|| format!("No stream/page URL for track in module '{}'", module.name))?;
    validate_remote_url(src_url)?;

    if spec.use_yt_dlp.unwrap_or(false) {
        let out = Command::new("yt-dlp")
            .args(["-f", "bestaudio", "-g", "--no-warnings", src_url])
            .output()
            .await
            .map_err(|e| format!("yt-dlp failed: {e}"))?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        let resolved = String::from_utf8_lossy(&out.stdout)
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        if resolved.is_empty() {
            return Err("yt-dlp returned empty stream URL".into());
        }
        return Ok(resolved);
    }

    Ok(src_url.to_string())
}

/// Fetch lyrics from any enabled Mochy WebModule that advertises `"lyrics"` in `resources`.
pub async fn fetch_web_module_lyrics(
    modules: &ModuleManager,
    track: &Track,
) -> Option<(String, String)> {
    let client = Client::builder().user_agent("Mochy").build().ok()?;
    for m in modules.list() {
        if !m.enabled {
            continue;
        }
        let Some(ref src) = m.source else { continue };
        if !src.mochy_web_protocol || !src.has_lyrics {
            continue;
        }
        let Some(ref base) = src.base_url else { continue };
        let url = format!(
            "{}/lyrics?title={}&artist={}",
            base.trim_end_matches('/'),
            urlencoding::encode(&track.title),
            urlencoding::encode(&track.artist)
        );
        if validate_remote_url(&url).is_err() {
            continue;
        }
        let Ok(resp) = client
            .get(&url)
            .header("Accept", "application/json")
            .send()
            .await
        else {
            continue;
        };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(text) = resp.text().await else { continue };
        if let Ok(obj) = serde_json::from_str::<Value>(&text) {
            for k in ["syncedLyrics", "lrc", "lyrics", "plainLyrics"] {
                if let Some(s) = obj.get(k).and_then(|v| v.as_str()).filter(|s| !s.trim().is_empty()) {
                    return Some((m.name.clone(), s.to_string()));
                }
            }
        } else if !text.trim().is_empty() && !text.trim_start().starts_with('{') {
            return Some((m.name.clone(), text));
        }
    }
    None
}
