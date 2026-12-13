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
    let mut basalt = state.basalt.lock().unwrap();

    if basalt.child.is_some() {
        return Err("Basalt уже запущен".to_string());
    }

    basalt.manually_stopped = false;

    let child = Command::new("basalt-server")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("Не удалось запустить Basalt: {}", e))?;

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
fn get_basalt_status(state: State<'_, AppState>) -> Result<String, String> {
    let basalt = state.basalt.lock().unwrap();

    if basalt.child.is_some() {
        let uptime = basalt.started_at.map(|t| t.elapsed().as_secs()).unwrap_or(0);
        Ok(format!("running:{}s", uptime))
    } else {
        Ok("stopped".to_string())
    }
}

#[tauri::command]
async fn start_tunnel(_app: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    let mut tunnel = state.tunnel.lock().unwrap();

    if tunnel.child.is_some() {
        return Err("Туннель уже запущен".to_string());
    }

    // Placeholder for 9router tunnel command
    let child = Command::new("echo")
        .arg("Tunnel started")
        .stdout(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("Не удалось запустить туннель: {}", e))?;

    let pid = child.id();
    tunnel.child = Some(child);
    tunnel.started_at = Some(Instant::now());

    Ok(format!("Туннель запущен (PID: {})", pid.unwrap_or(0)))
}

#[tauri::command]
async fn stop_tunnel(state: State<'_, AppState>) -> Result<String, String> {
    let child = state.tunnel.lock().unwrap().child.take();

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

#[derive(Serialize, Deserialize, Clone)]
pub struct DownloadProgress {
    pub model_id: String,
    pub downloaded: u64,
    pub total: u64,
    pub percent: f64,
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
    let config_path = dirs::config_dir()
        .ok_or("Could not find config directory")?
        .join("basalt-manager")
        .join("config.json");

    std::fs::create_dir_all(config_path.parent().unwrap())
        .map_err(|e| format!("Failed to create config dir: {}", e))?;

    let config = serde_json::json!({
        "selected_model": model_id
    });

    std::fs::write(&config_path, serde_json::to_string_pretty(&config).unwrap())
        .map_err(|e| format!("Failed to write config: {}", e))?;

    Ok(format!("Model selected: {}", model_id))
}

#[tauri::command]
fn get_selected_model() -> Result<Option<String>, String> {
    let config_path = dirs::config_dir()
        .ok_or("Could not find config directory")?
        .join("basalt-manager")
        .join("config.json");

    if !config_path.exists() {
        return Ok(None);
    }

    let content = std::fs::read_to_string(&config_path)
        .map_err(|e| format!("Failed to read config: {}", e))?;

    let config: serde_json::Value = serde_json::from_str(&content)
        .map_err(|e| format!("Failed to parse config: {}", e))?;

    Ok(config.get("selected_model").and_then(|v| v.as_str()).map(|s| s.to_string()))
}
