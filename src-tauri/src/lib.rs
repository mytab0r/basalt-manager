use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State, tray::TrayIconBuilder, menu::{Menu, MenuItem}, image::Image};
use tokio::process::{Child, Command};
use serde::{Deserialize, Serialize};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState {
            basalt: Arc::new(Mutex::new(BasaltState::default())),
            tunnel: Arc::new(Mutex::new(TunnelState::default())),
        })
        .invoke_handler(tauri::generate_handler![
            start_basalt,
            stop_basalt,
            get_basalt_status,
            start_tunnel,
            stop_tunnel,
            get_tunnel_status,
            search_models,
            get_model_info,
            download_model,
            list_local_models,
            select_model,
            get_selected_model,
            check_update,
            get_settings,
            save_settings,
            list_ssh_hosts,
            browse_models,
        ])
        .setup(|app| {
            // Create tray menu
            let show_item = MenuItem::with_id(app, "show", "Показать", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

            // Load initial tray icon (stopped = red)
            let tray_icon = load_tray_image("tray-stopped").expect("failed to load tray icon");

            // Build tray icon
            let _tray = TrayIconBuilder::with_id("main-tray")
                .icon(tray_icon)
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(window) = app.get_webview_window("main") {
                            window.show().unwrap();
                            window.set_focus().unwrap();
                        }
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .build(app)?;

            // Hide window on close instead of quitting
            if let Some(window) = app.get_webview_window("main") {
                let window_clone = window.clone();
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = window_clone.hide();
                    }
                });
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[derive(Default)]
struct BasaltState {
    child: Option<Child>,
    manually_stopped: bool,
    started_at: Option<Instant>,
    restart_count: u32,
}

#[derive(Default)]
struct TunnelState {
    child: Option<Child>,
    started_at: Option<Instant>,
}

struct AppState {
    basalt: Arc<Mutex<BasaltState>>,
    tunnel: Arc<Mutex<TunnelState>>,
}

#[tauri::command]
async fn start_basalt(app: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    let config = load_config();
    let exe = config
        .get("basalt_path")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("basalt-server");
    let config_dir = config
        .get("basalt_config_dir")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty());

    let mut basalt = state.basalt.lock().unwrap();

    if basalt.child.is_some() {
        return Err("Basalt уже запущен".to_string());
    }

    basalt.manually_stopped = false;

    let mut cmd = Command::new(exe);
    cmd.stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    if let Some(dir) = config_dir {
        cmd.current_dir(dir);
    }

    let child = cmd
        .spawn()
        .map_err(|e| format!("Не удалось запустить Basalt ({}): {}", exe, e))?;

    let pid = child.id();
    basalt.child = Some(child);
    basalt.started_at = Some(Instant::now());

    // Update tray icon to running (green)
    update_tray_icon(&app, "tray-running").ok();

    // Monitor process in background
    let basalt_clone = Arc::clone(&state.basalt);
    let app_clone = app.clone();

    tokio::spawn(async move {
        let mut child = {
            let mut guard = basalt_clone.lock().unwrap();
            match guard.child.take() {
                Some(c) => c,
                None => return,
            }
        };
        let status = child.wait().await;

        let should_restart = {
            let mut basalt = basalt_clone.lock().unwrap();
            basalt.child = None;
            basalt.started_at = None;

            match status {
                Ok(exit_status) => {
                    if !basalt.manually_stopped {
                        basalt.restart_count += 1;
                        eprintln!("Basalt crashed (exit code: {:?}), restart #{}", exit_status.code(), basalt.restart_count);
                        app_clone.emit("basalt-crashed", format!("Process crashed with code {:?}", exit_status.code())).ok();
                        true
                    } else {
                        basalt.restart_count = 0;
                        false
                    }
                }
                Err(e) => {
                    if !basalt.manually_stopped {
                        eprintln!("Basalt error: {}", e);
                        app_clone.emit("basalt-crashed", format!("Process error: {}", e)).ok();
                        true
                    } else {
                        false
                    }
                }
            }
        }; // basalt guard dropped here

        // Update tray icon
        update_tray_icon(&app_clone, if should_restart { "tray-restarting" } else { "tray-stopped" }).ok();

        // Auto-restart with exponential backoff
        if should_restart {
            let mut delay = 1;
            let max_delay = 60;
            let mut attempts = 0;

            while attempts < 10 {
                tokio::time::sleep(Duration::from_secs(delay)).await;

                match Command::new("basalt-server")
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::piped())
                    .spawn()
                {
                    Ok(new_child) => {
                        let mut b = basalt_clone.lock().unwrap();
                        b.child = Some(new_child);
                        b.started_at = Some(Instant::now());
                        b.restart_count = 0;
                        eprintln!("Basalt restarted successfully after {} attempts", attempts + 1);
                        update_tray_icon(&app_clone, "tray-running").ok();
                        app_clone.emit("basalt-restarted", "").ok();
                        break;
                    }
                    Err(e) => {
                        eprintln!("Restart attempt {} failed: {}", attempts + 1, e);
                        attempts += 1;
                        delay = (delay * 2).min(max_delay);
                    }
                }
            }

            if attempts >= 10 {
                eprintln!("Basalt: max restart attempts reached");
                update_tray_icon(&app_clone, "tray-stopped").ok();
                app_clone.emit("basalt-restart-failed", "Max restart attempts reached").ok();
            }
        }
    });

    Ok(format!("Basalt запущен (PID: {})", pid.unwrap_or(0)))
}

#[tauri::command]
async fn stop_basalt(state: State<'_, AppState>) -> Result<String, String> {
    let child = state.basalt.lock().unwrap().child.take();
    state.basalt.lock().unwrap().manually_stopped = true;

    if let Some(mut child) = child {
        // Try graceful shutdown first
        let _ = child.kill().await;

        Ok("Basalt остановлен".to_string())
    } else {
        Err("Basalt не запущен".to_string())
    }
}

#[tauri::command]
async fn get_basalt_status(app: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    // Real health check: is the basalt HTTP endpoint actually answering?
    let config = load_config();
    let url = config
        .get("basalt_url")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("http://127.0.0.1:8080/health");

    let running = {
        let basalt = state.basalt.lock().unwrap();
        basalt.child.is_some()
    };

    if !running {
        return Ok("stopped".to_string());
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(3))
        .build()
        .map_err(|e| e.to_string())?;

    let uptime = state
        .basalt
        .lock()
        .unwrap()
        .started_at
        .map(|t| t.elapsed().as_secs())
        .unwrap_or(0);

    match client.get(url).send().await {
        Ok(resp) if resp.status().is_success() => {
            let _ = app;
            Ok(format!("online:{}s", uptime))
        }
        _ => Ok(format!("offline:{}s", uptime)),
    }
}

#[tauri::command]
async fn start_tunnel(app: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    let config = load_config();

    let mut tunnel = state.tunnel.lock().unwrap();
    if tunnel.child.is_some() {
        return Err("Туннель уже запущен".to_string());
    }

    // Reverse SSH tunnel, same shape as the user's script:
    // ssh -N -T -p PORT -o BatchMode=yes ... -R REMOTE_SPEC user@host
    let host = config
        .get("tunnel")
        .and_then(|t| t.get("ssh_host"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or("Укажите SSH-хост туннеля в настройках")?;
    let port = config
        .get("tunnel")
        .and_then(|t| t.get("ssh_port"))
        .and_then(|v| v.as_u64())
        .unwrap_or(22);
    let remote = config
        .get("tunnel")
        .and_then(|t| t.get("remote_spec"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or("Укажите remote spec туннеля в настройках")?;
    let keepalive = config
        .get("tunnel")
        .and_then(|t| t.get("keepalive_secs"))
        .and_then(|v| v.as_u64())
        .unwrap_or(30);

    let mut cmd = Command::new("ssh");
    cmd.args(["-N", "-T", "-p", &port.to_string()])
        .args([
            "-o", "BatchMode=yes",
            "-o", &format!("ServerAliveInterval={}", keepalive),
            "-o", "ServerAliveCountMax=3",
            "-o", "ExitOnForwardFailure=yes",
            "-o", "StrictHostKeyChecking=accept-new",
            "-R", &remote,
        ])
        .arg(host)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());

    let child = cmd
        .spawn()
        .map_err(|e| format!("Не удалось запустить ssh: {}", e))?;

    let pid = child.id();
    tunnel.child = Some(child);
    tunnel.started_at = Some(Instant::now());
    drop(tunnel);

    // Keepalive supervisor: restart ssh on drop, like the user's PowerShell loop
    let tunnel_clone = Arc::clone(&state.tunnel);
    let app_clone = app.clone();
    tokio::spawn(async move {
        loop {
            let exited = {
                let mut guard = tunnel_clone.lock().unwrap();
                match guard.child.as_mut() {
                    Some(c) => {
                        // try_wait equivalent: poll via child id is not portable, use try_wait
                        match c.try_wait() {
                            Ok(Some(_)) => {
                                guard.child = None;
                                true
                            }
                            Ok(None) => false,
                            Err(_) => {
                                guard.child = None;
                                true
                            }
                        }
                    }
                    None => true, // stopped manually
                }
            };
            if !exited {
                tokio::time::sleep(Duration::from_secs(5)).await;
                continue;
            }
            // Child gone: manual stop or crash
            {
                let guard = tunnel_clone.lock().unwrap();
                if guard.child.is_none() && guard.started_at.is_none() {
                    break;
                }
            }
            // Crash: wait and relaunch
            tokio::time::sleep(Duration::from_secs(10)).await;
            app_clone.emit("tunnel-restarting", "").ok();
            let config = load_config();
            let host = config.get("tunnel").and_then(|t| t.get("ssh_host")).and_then(|v| v.as_str()).unwrap_or("").to_string();
            let remote = config.get("tunnel").and_then(|t| t.get("remote_spec")).and_then(|v| v.as_str()).unwrap_or("").to_string();
            let port = config.get("tunnel").and_then(|t| t.get("ssh_port")).and_then(|v| v.as_u64()).unwrap_or(22);
            if host.is_empty() || remote.is_empty() {
                break;
            }
            let mut cmd = Command::new("ssh");
            let new_child = cmd
                .args(["-N", "-T", "-p", &port.to_string()])
                .args(["-o", "BatchMode=yes", "-o", "ExitOnForwardFailure=yes", "-o", "StrictHostKeyChecking=accept-new", "-R", &remote])
                .arg(&host)
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn();
            match new_child {
                Ok(c) => {
                    let mut guard = tunnel_clone.lock().unwrap();
                    guard.child = Some(c);
                }
                Err(e) => {
                    eprintln!("Tunnel relaunch failed: {}", e);
                    break;
                }
            }
        }
        update_tray_icon(&app_clone, "tray-stopped").ok();
    });

    Ok(format!("Туннель запущен (PID: {})", pid.unwrap_or(0)))
}

#[tauri::command]
async fn stop_tunnel(state: State<'_, AppState>) -> Result<String, String> {
    let child = {
        let mut guard = state.tunnel.lock().unwrap();
        let child = guard.child.take();
        if child.is_some() {
            guard.started_at = None; // signal supervisor to exit
        }
        child
    }; // guard dropped before await

    if let Some(mut child) = child {
        let _ = child.kill().await;
        Ok("Туннель остановлен".to_string())
    } else {
        Err("Туннель не запущен".to_string())
    }
}

#[tauri::command]
fn get_tunnel_status(state: State<'_, AppState>) -> Result<String, String> {
    let tunnel = state.tunnel.lock().unwrap();

    if tunnel.child.is_some() {
        let uptime = tunnel.started_at.map(|t| t.elapsed().as_secs()).unwrap_or(0);
        Ok(format!("running:{}s", uptime))
    } else {
        Ok("stopped".to_string())
    }
}

fn load_tray_image(name: &str) -> Result<Image<'static>, String> {
    let bytes: &[u8] = match name {
        "tray-running" => include_bytes!("../icons/tray/tray-running.png"),
        "tray-stopped" => include_bytes!("../icons/tray/tray-stopped.png"),
        "tray-restarting" => include_bytes!("../icons/tray/tray-restarting.png"),
        _ => return Err("Unknown icon".to_string()),
    };
    let img = image::load_from_memory(bytes).map_err(|e| e.to_string())?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    Ok(Image::new_owned(rgba.into_raw(), w, h))
}

fn update_tray_icon(app: &AppHandle, icon_name: &str) -> Result<(), String> {
    let image = load_tray_image(icon_name)?;

    if let Some(tray) = app.tray_by_id("main-tray") {
        tray.set_icon(Some(image)).map_err(|e| e.to_string())?;
    }

    Ok(())
}

// ==================== Auto-update ====================

#[tauri::command]
async fn check_update(app: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_updater::UpdaterExt;

    let updater = app.updater().map_err(|e| e.to_string())?;
    match updater.check().await.map_err(|e| e.to_string())? {
        Some(update) => {
            let version = update.version.clone();
            let current = update.current_version.clone();

            update
                .download_and_install(|_, _| {}, || {})
                .await
                .map_err(|e| e.to_string())?;

            Ok(Some(format!(
                "Обновление {} -> {} установлено, приложение перезапустится",
                current, version
            )))
        }
        None => Ok(None),
    }
}
// ==================== Model Management ====================

#[derive(Serialize, Deserialize, Clone)]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub downloads: u64,
    pub likes: u64,
    pub pipeline_tag: Option<String>,
    pub description: Option<String>,
}

/// One family of GGUF variants (e.g. "Qwen/Qwen4-35B-A3B") with all the
/// user-uploaded quants grouped under it.
#[derive(Serialize, Clone)]
pub struct ModelGroup {
    pub family: String,
    pub downloads: u64,
    pub models: Vec<ModelInfo>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct DownloadProgress {
    pub model_id: String,
    pub downloaded: u64,
    pub total: u64,
    pub percent: f64,
}

fn family_key(id: &str, tags: &[serde_json::Value]) -> String {
    // Prefer the explicit base_model tag the uploader set.
    if let Some(bm) = tags.iter().filter_map(|t| t.as_str()).find(|t| t.starts_with("base_model:")) {
        return bm["base_model:".len()..].to_string();
    }
    // Fallback: repo name minus GGUF/quantization suffix.
    let name = id.split('/').next_back().unwrap_or(id);
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in name.chars() {
        if ch.is_uppercase() && !out.is_empty() && out.chars().last().map(|c| c.is_lowercase()).unwrap_or(false) {
            // start of a suffix word like "GGUF" or "Instruct"
            break;
        }
        if ch == '-' || ch == '_' || ch == '.' {
            prev_dash = true;
            out.push(ch);
            continue;
        }
        prev_dash = false;
        out.push(ch);
    }
    // Trim trailing separators and quant tokens (Q4_K_M, 7B, etc.)
    let trimmed = out
        .trim_end_matches(['-', '_', '.'])
        .split_whitespace()
        .next_back()
        .unwrap_or("")
        .to_string();
    if trimmed.is_empty() {
        name.to_string()
    } else {
        trimmed
    }
}

/// Browse popular GGUF text models, grouped by base model family.
#[tauri::command]
async fn browse_models(limit: Option<u32>) -> Result<Vec<ModelGroup>, String> {
    let url = format!(
        "https://huggingface.co/api/models?pipeline_tag=text-generation&sort=downloads&direction=-1&limit={}",
        limit.unwrap_or(100)
    );

    let client = reqwest::Client::new();
    let response = client
        .get(&url)
        .header("User-Agent", "basalt-manager")
        .send()
        .await
        .map_err(|e| format!("HuggingFace API error: {}", e))?;

    if !response.status().is_success() {
        return Err(format!("HuggingFace API returned {}", response.status()));
    }

    let models: Vec<serde_json::Value> = response
        .json()
        .await
        .map_err(|e| format!("Failed to parse response: {}", e))?;

    let mut groups: Vec<(String, u64, Vec<ModelInfo>)> = vec![];

    for m in models {
        let tags: Vec<serde_json::Value> = m
            .get("tags")
            .and_then(|t| t.as_array())
            .cloned()
            .unwrap_or_default();
        let is_gguf = tags.iter().any(|t| t.as_str() == Some("gguf"));
        if !is_gguf {
            continue;
        }
        let id = match m.get("id").and_then(|v| v.as_str()) {
            Some(id) => id.to_string(),
            None => continue,
        };
        let info = ModelInfo {
            id: id.clone(),
            name: id.clone(),
            downloads: m.get("downloads").and_then(|v| v.as_u64()).unwrap_or(0),
            likes: m.get("likes").and_then(|v| v.as_u64()).unwrap_or(0),
            pipeline_tag: m.get("pipeline_tag").and_then(|v| v.as_str()).map(|s| s.to_string()),
            description: None,
        };
        let key = family_key(&id, &tags);
        match groups.iter_mut().find(|(k, _, _)| *k == key) {
            Some((_, total, list)) => {
                *total += info.downloads;
                list.push(info);
            }
            None => groups.push((key, info.downloads, vec![info])),
        }
    }

    groups.sort_by(|a, b| b.1.cmp(&a.1));

    Ok(groups
        .into_iter()
        .map(|(family, downloads, mut models)| {
            models.sort_by(|a, b| b.downloads.cmp(&a.downloads));
            ModelGroup { family, downloads, models }
        })
        .collect())
}

#[tauri::command]
async fn search_models(query: String, limit: Option<u32>) -> Result<Vec<ModelInfo>, String> {
    let url = format!(
        "https://huggingface.co/api/models?search={}&pipeline_tag=text-generation&sort=downloads&direction=-1&limit={}",
        urlencoding::encode(&query),
        limit.unwrap_or(20) * 3
    );

    let client = reqwest::Client::new();
    let response = client
        .get(&url)
        .header("User-Agent", "basalt-manager")
        .send()
        .await
        .map_err(|e| format!("HuggingFace API error: {}", e))?;

    if !response.status().is_success() {
        return Err(format!("HuggingFace API returned {}", response.status()));
    }

    let models: Vec<serde_json::Value> = response
        .json()
        .await
        .map_err(|e| format!("Failed to parse response: {}", e))?;

    // Basalt runs llama.cpp, so only GGUF repos are usable.
    let result: Vec<ModelInfo> = models
        .into_iter()
        .filter(|m| {
            m.get("tags")
                .and_then(|t| t.as_array())
                .map(|tags| tags.iter().any(|t| t.as_str() == Some("gguf")))
                .unwrap_or(false)
        })
        .filter_map(|m| {
            let id = m.get("id")?.as_str()?.to_string();
            let downloads = m.get("downloads").and_then(|v| v.as_u64()).unwrap_or(0);
            let likes = m.get("likes").and_then(|v| v.as_u64()).unwrap_or(0);
            let pipeline_tag = m.get("pipeline_tag").and_then(|v| v.as_str()).map(|s| s.to_string());

            Some(ModelInfo {
                id: id.clone(),
                name: id,
                downloads,
                likes,
                pipeline_tag,
                description: None,
            })
        })
        .take(limit.unwrap_or(20) as usize)
        .collect();

    Ok(result)
}

#[tauri::command]
async fn get_model_info(model_id: String) -> Result<serde_json::Value, String> {
    let url = format!("https://huggingface.co/api/models/{}", urlencoding::encode(&model_id));

    let client = reqwest::Client::new();
    let response = client
        .get(&url)
        .header("User-Agent", "basalt-manager")
        .send()
        .await
        .map_err(|e| format!("HuggingFace API error: {}", e))?;

    if !response.status().is_success() {
        return Err(format!("Model not found: {}", model_id));
    }

    let info: serde_json::Value = response
        .json()
        .await
        .map_err(|e| format!("Failed to parse: {}", e))?;

    Ok(info)
}

#[tauri::command]
async fn download_model(app: AppHandle, model_id: String) -> Result<String, String> {
    let models_dir = dirs::download_dir()
        .ok_or("Could not find downloads directory")?
        .join("basalt-models");

    std::fs::create_dir_all(&models_dir)
        .map_err(|e| format!("Failed to create models dir: {}", e))?;

    let file_path = models_dir.join(format!("{}.gguf", model_id.replace('/', "_")));

    // Use huggingface-cli or direct download
    let download_url = format!(
        "https://huggingface.co/{}/resolve/main/{}",
        model_id,
        model_id.split('/').last().unwrap_or("model.bin")
    );

    let client = reqwest::Client::new();
    let response = client
        .get(&download_url)
        .header("User-Agent", "basalt-manager")
        .send()
        .await
        .map_err(|e| format!("Download failed: {}", e))?;

    if !response.status().is_success() {
        return Err(format!("Download failed with status {}", response.status()));
    }

    let total = response.content_length().unwrap_or(0);
    let mut downloaded = 0u64;
    let mut file = std::fs::File::create(&file_path)
        .map_err(|e| format!("Failed to create file: {}", e))?;

    let mut stream = response.bytes_stream();
    use futures_util::StreamExt;

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("Stream error: {}", e))?;
        std::io::Write::write_all(&mut file, &chunk)
            .map_err(|e| format!("Write error: {}", e))?;
        downloaded += chunk.len() as u64;

        if total > 0 {
            let percent = (downloaded as f64 / total as f64) * 100.0;
            app.emit(
                "download-progress",
                DownloadProgress {
                    model_id: model_id.clone(),
                    downloaded,
                    total,
                    percent,
                },
            )
            .ok();
        }
    }

    Ok(format!("Model downloaded to {:?}", file_path))
}

#[tauri::command]
fn list_local_models() -> Result<Vec<String>, String> {
    let models_dir = dirs::download_dir()
        .ok_or("Could not find downloads directory")?
        .join("basalt-models");

    if !models_dir.exists() {
        return Ok(vec![]);
    }

    let models: Vec<String> = std::fs::read_dir(&models_dir)
        .map_err(|e| format!("Failed to read models dir: {}", e))?
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("gguf") {
                path.file_stem().and_then(|s| s.to_str()).map(|s| s.to_string())
            } else {
                None
            }
        })
        .collect();

    Ok(models)
}

#[tauri::command]
fn select_model(model_id: String) -> Result<String, String> {
    let mut config = load_config();
    config["selected_model"] = serde_json::json!(model_id);
    save_config(&config)?;

    Ok(format!("Model selected: {}", model_id))
}

#[tauri::command]
fn get_selected_model() -> Result<Option<String>, String> {
    let config = load_config();
    Ok(config.get("selected_model").and_then(|v| v.as_str()).map(|s| s.to_string()))
}

// ==================== Settings (app config) ====================

fn config_path() -> Result<std::path::PathBuf, String> {
    dirs::config_dir()
        .ok_or_else(|| "Could not find config directory".to_string())
        .map(|d| d.join("basalt-manager").join("config.json"))
}

fn load_config() -> serde_json::Value {
    config_path()
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| serde_json::json!({}))
}

fn save_config(config: &serde_json::Value) -> Result<(), String> {
    let path = config_path()?;
    std::fs::create_dir_all(path.parent().unwrap())
        .map_err(|e| format!("Failed to create config dir: {}", e))?;
    std::fs::write(&path, serde_json::to_string_pretty(config).unwrap())
        .map_err(|e| format!("Failed to write config: {}", e))?;
    Ok(())
}

#[tauri::command]
fn get_settings() -> Result<serde_json::Value, String> {
    Ok(load_config())
}

#[tauri::command]
fn save_settings(settings: serde_json::Value) -> Result<(), String> {
    // Merge, not replace: keep selected_model etc.
    let mut config = load_config();
    if let serde_json::Value::Object(map) = settings {
        for (k, v) in map {
            config[k] = v;
        }
    }
    save_config(&config)
}

// ==================== SSH host discovery ====================

#[derive(Serialize, Clone)]
pub struct SshHost {
    pub name: String,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub user: Option<String>,
}

#[tauri::command]
fn list_ssh_hosts() -> Result<Vec<SshHost>, String> {
    let config_path = dirs::home_dir()
        .map(|h| h.join(".ssh").join("config"))
        .ok_or("Could not find home directory")?;

    if !config_path.exists() {
        return Ok(vec![]);
    }

    let content = std::fs::read_to_string(&config_path)
        .map_err(|e| format!("Failed to read ssh config: {}", e))?;

    let mut hosts: Vec<SshHost> = vec![];
    let mut current: Option<SshHost> = None;

    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = match line.split_once(char::is_whitespace) {
            Some((k, v)) => (k.to_lowercase(), v.trim().to_string()),
            None => continue,
        };
        match key.as_str() {
            "host" => {
                if let Some(h) = current.take() {
                    hosts.push(h);
                }
                // Skip wildcard hosts
                for name in value.split_whitespace() {
                    if !name.contains('*') && !name.contains('?') {
                        current = Some(SshHost {
                            name: name.to_string(),
                            host: None,
                            port: None,
                            user: None,
                        });
                        break;
                    }
                }
                if current.is_none() {
                    current = Some(SshHost { name: String::new(), host: None, port: None, user: None });
                }
            }
            "hostname" => {
                if let Some(h) = current.as_mut() {
                    h.host = Some(value);
                }
            }
            "port" => {
                if let Some(h) = current.as_mut() {
                    h.port = value.parse().ok();
                }
            }
            "user" => {
                if let Some(h) = current.as_mut() {
                    h.user = Some(value);
                }
            }
            _ => {}
        }
    }
    if let Some(h) = current.take() {
        hosts.push(h);
    }

    hosts.retain(|h| !h.name.is_empty());
    Ok(hosts)
}
