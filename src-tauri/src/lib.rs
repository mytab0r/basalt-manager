use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State, tray::TrayIconBuilder, menu::{Menu, MenuItem}, image::Image};
use tokio::process::{Child, Command};
use tokio::io::{AsyncBufReadExt, BufReader};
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
            stderr_buffer: Arc::new(Mutex::new(VecDeque::new())),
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
                        // Kill spawned children first so they don't orphan.
                        if let Some(state) = app.try_state::<AppState>() {
                            if let Some(mut child) = state.basalt.lock().unwrap().child.take() {
                                let _ = child.start_kill();
                            }
                            if let Some(mut child) = state.tunnel.lock().unwrap().child.take() {
                                let _ = child.start_kill();
                            }
                        }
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
    stderr_buffer: Arc<Mutex<VecDeque<String>>>,
}

/// Redact secrets/hosts from a stderr line before it is logged or buffered.
fn redact_stderr_line(line: &str) -> String {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        regex::Regex::new(
            r#"(?i)\b(password|passwd|authorization|token|secret|api-key|apikey|auth|bearer|session|cookie)\b["']?\s*[:=]\s*["']?(?:bearer\s+["']?)?[^\s"',}]+|\bbearer\s+[^\s"',}]+|[\w.-]+@[\w.-]+:\d+|(\d{1,3}\.){3}\d{1,3}"#,
        )
        .unwrap()
    });
    re.replace_all(line, "[REDACTED]").into_owned()
}

/// Spawn a task to drain child stderr to eprintln (redacted) and ring buffer (cap 200).
fn spawn_stderr_drain(child: &mut Child, app: Option<AppHandle>, buffer: Arc<Mutex<VecDeque<String>>>) {
    if let Some(stderr) = child.stderr.take() {
        let reader = BufReader::new(stderr).lines();
        tokio::spawn(async move {
            let mut lines = reader;
            while let Ok(Some(line)) = lines.next_line().await {
                let redacted = redact_stderr_line(&line);
                eprintln!("{}", redacted);
                let mut buf = buffer.lock().unwrap();
                buf.push_back(redacted);
                if buf.len() > 200 {
                    buf.pop_front();
                }
            }
        });
    }
}

#[tauri::command]
async fn start_basalt(app: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    let config = load_config();
    let (exe, config_dir) = resolve_basalt_launch(&config);
    let config_dir = config_dir.as_deref();

    // Validate basalt_url before any request (SSRF mitigation)
    let url = config
        .get("basalt_url")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("http://127.0.0.1:8080/health");
    validate_basalt_url(url)?;

    // Health check BEFORE spawn: if external basalt is healthy, reject double-start
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(2))
        .build()
        .map_err(|e| e.to_string())?;
    let healthy = matches!(client.get(url).send().await, Ok(resp) if resp.status().is_success());
    if healthy {
        return Err(format!("Basalt уже отвечает на {}: запущен вне приложения, сначала остановите его", url));
    }

    let args = build_basalt_args(&config);

    let mut basalt = state.basalt.lock().unwrap();

    if basalt.child.is_some() {
        return Err("Basalt уже запущен".to_string());
    }

    basalt.manually_stopped = false;

    let mut cmd = Command::new(&exe);
    cmd.args(&args)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped());
    if let Some(dir) = config_dir {
        cmd.current_dir(dir);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Не удалось запустить Basalt ({}): {}", exe, e))?;

    // Drain stderr to eprintln + ring buffer
    spawn_stderr_drain(&mut child, Some(app.clone()), state.stderr_buffer.clone());

    let pid = child.id();
    basalt.child = Some(child);
    basalt.started_at = Some(Instant::now());

    // Update tray icon to running (green)
    update_tray_icon(&app, "tray-running").ok();

    // Monitor process in background
    let basalt_clone = Arc::clone(&state.basalt);
    let app_clone = app.clone();
    let restart_exe = exe.clone();
    let restart_dir = config_dir.map(String::from);
    let restart_args = args.clone();
    let restart_buffer = state.stderr_buffer.clone();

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

                let mut restart_cmd = Command::new(&restart_exe);
                restart_cmd.args(&restart_args)
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::piped());
                if let Some(dir) = &restart_dir {
                    restart_cmd.current_dir(dir);
                }
                match restart_cmd.spawn()
                {
                    Ok(mut new_child) => {
                        spawn_stderr_drain(&mut new_child, Some(app_clone.clone()), restart_buffer.clone());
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

/// Validate basalt_url allows only localhost/127.0.0.1/::1 or private ranges per RFC1918/RFC4193.
/// Blocks non-HTTP(S) schemes and non-local hosts in production.
fn validate_basalt_url(url: &str) -> Result<(), String> {
    let parsed = reqwest::Url::parse(url).map_err(|e| format!("Invalid URL: {}", e))?;
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("basalt_url must not contain username or password".to_string());
    }
    let scheme = parsed.scheme();
    if scheme != "http" && scheme != "https" {
        return Err(format!("basalt_url must use http or https, got {}", scheme));
    }
    // Host must be localhost/127.0.0.1/::1 or private range (10/8, 172.16/12, 192.168/16, fc00::/7)
    let host = parsed.host_str().ok_or("URL missing host")?;
    if host == "localhost" || host == "127.0.0.1" || host == "::1" || host == "[::1]" {
        return Ok(());
    }
    // Check private IPv4 ranges
    if let Ok(ip) = host.parse::<std::net::Ipv4Addr>() {
        let octets = ip.octets();
        if octets[0] == 10
            || (octets[0] == 172 && (16..=31).contains(&octets[1]))
            || (octets[0] == 192 && octets[1] == 168) {
            return Ok(());
        }
    }
    // Check private IPv6 (ULA fc00::/7)
    if let Ok(ip) = host.parse::<std::net::Ipv6Addr>() {
        let segments = ip.segments();
        if (segments[0] & 0xfe00) == 0xfc00 {
            return Ok(());
        }
    }
    Err(format!("basalt_url host '{}' not allowed (only localhost or private ranges)", host))
}

async fn basalt_health_ok(url: &str) -> bool {
    if validate_basalt_url(url).is_err() {
        return false;
    }
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(3))
        .build();
    match client {
        Ok(client) => matches!(client.get(url).send().await, Ok(resp) if resp.status().is_success()),
        Err(_) => false,
    }
}

#[tauri::command]
async fn get_basalt_status(app: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    // Status distinguishes spawned vs external via health check.
    let _ = app;
    let config = load_config();
    let url = config
        .get("basalt_url")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("http://127.0.0.1:8080/health");

    let spawned = state.basalt.lock().unwrap().child.is_some();
    let health_ok = basalt_health_ok(url).await;

    match (spawned, health_ok) {
        (true, true) => {
            let uptime = state
                .basalt
                .lock()
                .unwrap()
                .started_at
                .map(|t| t.elapsed().as_secs())
                .unwrap_or(0);
            Ok(format!("online:{}s", uptime))
        }
        (false, true) => Ok("online-ext:0s".to_string()),
        (true, false) => Ok("offline:0s".to_string()),
        (false, false) => Ok("stopped".to_string()),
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
    validate_remote_spec(remote)?;
    validate_port(port)?;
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
            "--",
        ])
        .arg(host)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Не удалось запустить ssh: {}", e))?;

    spawn_stderr_drain(&mut child, Some(app.clone()), state.stderr_buffer.clone());

    let pid = child.id();
    tunnel.child = Some(child);
    tunnel.started_at = Some(Instant::now());
    drop(tunnel);

    // Keepalive supervisor: restart ssh on drop, like the user's PowerShell loop.
    // Bounded attempts + visible failure event, no silent infinite loop.
    let tunnel_clone = Arc::clone(&state.tunnel);
    let app_clone = app.clone();
    let supervisor_buffer = state.stderr_buffer.clone();
    tokio::spawn(async move {
        let mut attempts: u32 = 0;
        loop {
            let exited = {
                let mut guard = tunnel_clone.lock().unwrap();
                match guard.child.as_mut() {
                    Some(c) => match c.try_wait() {
                        Ok(Some(_)) => {
                            guard.child = None;
                            true
                        }
                        Ok(None) => false,
                        Err(_) => {
                            guard.child = None;
                            true
                        }
                    },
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
            attempts += 1;
            if attempts >= 10 {
                app_clone.emit("tunnel-restart-failed", "Туннель не восстанавливается (10 попыток)").ok();
                break;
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
            let keepalive = config.get("tunnel").and_then(|t| t.get("keepalive_secs")).and_then(|v| v.as_u64()).unwrap_or(30);
            if let Err(e) = validate_remote_spec(&remote).and_then(|_| validate_port(port)) {
                eprintln!("Tunnel relaunch aborted: {}", e);
                app_clone.emit("tunnel-restart-failed", format!("Неверная конфигурация туннеля: {}", e)).ok();
                break;
            }
            let mut cmd = Command::new("ssh");
            let new_child = cmd
                .args(["-N", "-T", "-p", &port.to_string()])
                .args(["-o", "BatchMode=yes", "-o", &format!("ServerAliveInterval={}", keepalive), "-o", "ServerAliveCountMax=3", "-o", "ExitOnForwardFailure=yes", "-o", "StrictHostKeyChecking=accept-new", "-R", &remote, "--"])
                .arg(&host)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::piped())
                .spawn();
            match new_child {
                Ok(mut c) => {
                    spawn_stderr_drain(&mut c, Some(app_clone.clone()), supervisor_buffer.clone());
                    let mut guard = tunnel_clone.lock().unwrap();
                    guard.child = Some(c);
                    break; // back to polling; reset attempts on success below
                }
                Err(e) => {
                    eprintln!("Tunnel relaunch failed: {}", e);
                    tokio::time::sleep(Duration::from_secs(5)).await;
                    continue;
                }
            }
        }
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
    pub file_name: String,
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
    let mut trimmed = out.trim_end_matches(['-', '_', '.']);
    // Remove trailing quant tokens like GGUF, Q4_K_M, 7B, A3B, etc.
    let quant_regex = regex::Regex::new(r"(?i)(?:GGUF|Q[0-9][A-Z0-9_]*|[0-9]+B(?:-A[0-9]+B)?|Instruct|Base|Uncensored|Abliterated|Heretic|GSQ|RCO|MLX|Exllama|Awq|Gptq)$").unwrap();
    if let Some(mat) = quant_regex.find(trimmed) {
        trimmed = &trimmed[..mat.start()].trim_end_matches(['-', '_', '.']);
    }
    let parts: Vec<&str> = trimmed.split_whitespace().collect();
    let result = parts.last().copied().unwrap_or("").to_string();
    if result.is_empty() {
        name.to_string()
    } else {
        result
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

    let base_name = format!("{}.gguf", model_id.replace('/', "_"));

    // List actual GGUF files in the repo and pick the largest quant,
    // instead of guessing <repo-name>.gguf which 404s on multi-quant repos.
    let files_url = format!(
        "https://huggingface.co/api/models/{}",
        urlencoding::encode(&model_id)
    );
    let client = reqwest::Client::new();
    let repo = client
        .get(&files_url)
        .header("User-Agent", "basalt-manager")
        .send()
        .await
        .map_err(|e| format!("Download failed: {}", e))?;

    let mut gguf_file: Option<(String, u64)> = None;
    if repo.status().is_success() {
        if let Ok(info) = repo.json::<serde_json::Value>().await {
            if let Some(files) = info.get("siblings").and_then(|s| s.as_array()) {
                for f in files {
                    if let (Some(path), Some(size)) = (f.get("rfilename").and_then(|v| v.as_str()), f.get("size").and_then(|v| v.as_u64())) {
                        if path.to_lowercase().ends_with(".gguf") {
                            match gguf_file {
                                Some((_, cur)) if cur >= size => {}
                                _ => gguf_file = Some((path.to_string(), size)),
                            }
                        }
                    }
                }
            }
        }
    }

    let file_name = match gguf_file {
        Some((ref path, _)) => path.replace('/', "_"),
        None => base_name, // fallback: repo-name guess
    };
    let download_url_path = gguf_file.as_ref().map(|(p, _)| p.as_str()).unwrap_or(file_name.as_str()).to_string();
    let file_path = models_dir.join(&file_name);
    let part_path = models_dir.join(format!("{}.part", file_name));

    let download_url = format!(
        "https://huggingface.co/{}/resolve/main/{}",
        model_id,
        urlencoding::encode(&download_url_path)
    );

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
    // Download to .part first; rename only on success so a broken stream
    // never leaves a half-file that list_local_models would show as a model.
    let mut file = std::fs::File::create(&part_path)
        .map_err(|e| format!("Failed to create file: {}", e))?;

    let mut stream = response.bytes_stream();
    use futures_util::StreamExt;

    let result: Result<(), String> = async {
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|e| format!("Stream error: {}", e))?;
            std::io::Write::write_all(&mut file, &chunk)
                .map_err(|e| format!("Write error: {}", e))?;
            downloaded += chunk.len() as u64;

            let percent = if total > 0 { (downloaded as f64 / total as f64) * 100.0 } else { 0.0 };
            app.emit(
                "download-progress",
                DownloadProgress {
                    model_id: model_id.clone(),
                    downloaded,
                    total,
                    percent,
                    file_name: file_name.clone(),
                },
            )
            .ok();
        }
        Ok(())
    }.await;

    drop(file);

    if let Err(e) = result {
        let _ = std::fs::remove_file(&part_path);
        return Err(e);
    }

    std::fs::rename(&part_path, &file_path)
        .map_err(|e| format!("Failed to finalize file: {}", e))?;

    // Final event: must contain file_name (frontend reads it on completion)
    app.emit(
        "download-progress",
        DownloadProgress {
            model_id: model_id.clone(),
            downloaded,
            total: downloaded.max(total),
            percent: 100.0,
            file_name: file_name.clone(),
        },
    )
    .ok();

    Ok(format!("Model downloaded to {:?}", file_path))
}

#[derive(Serialize, Clone)]
pub struct LocalModelInfo {
    pub name: String,
    pub size_bytes: u64,
}

#[tauri::command]
fn list_local_models() -> Result<Vec<LocalModelInfo>, String> {
    let models_dir = dirs::download_dir()
        .ok_or("Could not find downloads directory")?
        .join("basalt-models");

    if !models_dir.exists() {
        return Ok(vec![]);
    }

    let models: Vec<LocalModelInfo> = std::fs::read_dir(&models_dir)
        .map_err(|e| format!("Failed to read models dir: {}", e))?
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let path = entry.path();
            if !path.is_file() {
                return None;
            }
            if path.extension().and_then(|s| s.to_str()) != Some("gguf") {
                return None;
            }
            let name = path.file_stem().and_then(|s| s.to_str())?.to_string();
            let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
            Some(LocalModelInfo { name, size_bytes })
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

fn resolve_basalt_launch(config: &serde_json::Value) -> (String, Option<String>) {
    let exe = config.get("basalt_path").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).unwrap_or("basalt-server").to_string();
    let dir = config.get("basalt_config_dir").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(String::from);
    (exe, dir)
}

/// Split basalt_extra_args by whitespace. Empty/none -> empty vec.
fn build_basalt_args(config: &serde_json::Value) -> Vec<String> {
    config
        .get("basalt_extra_args")
        .and_then(|v| v.as_str())
        .map(|s| s.split_whitespace().map(str::to_string).collect())
        .unwrap_or_default()
}

fn load_config() -> serde_json::Value {
    let Some(path) = config_path().ok() else { return serde_json::json!({}) };
    let Ok(content) = std::fs::read_to_string(&path) else { return serde_json::json!({}) };
    match serde_json::from_str(&content) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("load_config: parse error in {}: {}", path.display(), e);
            serde_json::json!({})
        }
    }
}

fn save_config(config: &serde_json::Value) -> Result<(), String> {
    let path = config_path()?;
    std::fs::create_dir_all(path.parent().unwrap())
        .map_err(|e| format!("Failed to create config dir: {}", e))?;
    // If existing file is unparseable, back it up before overwriting.
    if path.exists() {
        if let Ok(existing) = std::fs::read_to_string(&path) {
            if serde_json::from_str::<serde_json::Value>(&existing).is_err() {
                let bak = path.with_extension("json.bak");
                let _ = std::fs::copy(&path, &bak);
                eprintln!("save_config: backed up corrupted {} to {}", path.display(), bak.display());
            }
        }
    }
    std::fs::write(&path, serde_json::to_string_pretty(config).unwrap())
        .map_err(|e| format!("Failed to write config: {}", e))?;
    Ok(())
}

fn merge_settings(config: &mut serde_json::Value, settings: serde_json::Value) {
    if let serde_json::Value::Object(map) = settings {
        for (k, v) in map {
            config[k] = v;
        }
    }
}

fn validate_keepalive(config: &serde_json::Value) -> Result<(), String> {
    let Some(keepalive) = config.get("tunnel").and_then(|t| t.get("keepalive_secs")) else {
        return Ok(());
    };
    let Some(secs) = keepalive.as_u64() else {
        return Err("Некорректное значение keepalive_secs: ожидалось целое число от 0 до 3600".to_string());
    };
    if secs > 3600 {
        return Err(format!("Некорректное значение keepalive_secs: {} (должно быть от 0 до 3600)", secs));
    }
    Ok(())
}

#[tauri::command]
fn get_settings() -> Result<serde_json::Value, String> {
    Ok(load_config())
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: serde_json::Value) -> Result<(), String> {
    // Check for corrupted source before loading.
    // Decision: do not fail save on corrupted source. Back up to .bak, eprintln, emit
    // "config-corrupted", and continue with {} as base + merge. This preserves
    // the corrupted file for recovery while letting the user save fresh settings.
    let mut config = serde_json::json!({});
    if let Ok(path) = config_path() {
        if path.exists() {
            match std::fs::read_to_string(&path) {
                Ok(content) => match serde_json::from_str::<serde_json::Value>(&content) {
                    Ok(v) => config = v,
                    Err(e) => {
                        eprintln!("save_settings: corrupted config {}: {}", path.display(), e);
                        let bak = path.with_extension("json.bak");
                        let _ = std::fs::copy(&path, &bak);
                        app.emit("config-corrupted", format!("Конфиг повреждён: {}. Резервная копия: {}", path.display(), bak.display())).ok();
                        config = serde_json::json!({});
                    }
                },
                Err(_) => {}
            }
        }
    }

    // Merge, not replace: keep selected_model etc. Empty strings are written
    // as-is (loaded=true on frontend means user explicitly cleared a field;
    // resolution to default happens at read time, not here).
    merge_settings(&mut config, settings);

    // Validate tunnel fields at save time, not at start time.
    if let Some(t) = config.get("tunnel").and_then(|t| t.as_object()) {
        if let Some(spec) = t.get("remote_spec").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) {
            validate_remote_spec(spec)?;
        }
        if let Some(port) = t.get("ssh_port").and_then(|v| v.as_u64()) {
            validate_port(port)?;
        }
    }
    validate_keepalive(&config)?;

    save_config(&config)
}

/// remote_spec format (ssh -R): [bind:]remote_port:host:hostport
/// The user's known shape is 4 parts: 172.19.0.1:8090:127.0.0.1:8080
fn validate_remote_spec(spec: &str) -> Result<(), String> {
    let parts: Vec<&str> = spec.split(':').collect();
    if parts.len() != 4 || parts.iter().any(|p| p.is_empty()) {
        return Err(format!(
            "Неверный remote spec: '{}'. Ожидается формат remote_ip:remote_port:local_ip:local_port (например 172.19.0.1:8090:127.0.0.1:8080)",
            spec
        ));
    }
    // Parts 1, 3 (remote_port, local_port) must be valid non-zero ports.
    for i in [1, 3] {
        match parts[i].parse::<u16>() {
            Ok(0) | Err(_) => {
                return Err(format!("Неверный remote spec: '{}' - '{}' не порт", spec, parts[i]));
            }
            _ => {}
        }
    }
    // Parts 0, 2 should be IPs or hostnames (ssh accepts both); non-empty checked above.
    Ok(())
}

fn validate_port(port: u64) -> Result<(), String> {
    if port == 0 || port > 65535 {
        return Err(format!("Неверный SSH порт: {}", port));
    }
    Ok(())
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

    Ok(parse_ssh_config(&content))
}

fn parse_ssh_config(content: &str) -> Vec<SshHost> {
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
    hosts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_remote_spec_accepts_user_shape() {
        assert!(validate_remote_spec("172.19.0.1:8090:127.0.0.1:8080").is_ok());
    }

    #[test]
    fn validate_remote_spec_rejects_bad() {
        assert!(validate_remote_spec("a:b:c:d").is_err());
        assert!(validate_remote_spec("1:2").is_err());
        assert!(validate_remote_spec("1:2:3").is_err());
        assert!(validate_remote_spec("").is_err());
        assert!(validate_remote_spec("h:99999:h:80").is_err());
        assert!(validate_remote_spec("h:0:h:80").is_err());
    }

    #[test]
    fn validate_port_range() {
        assert!(validate_port(1).is_ok());
        assert!(validate_port(65535).is_ok());
        assert!(validate_port(0).is_err());
        assert!(validate_port(65536).is_err());
    }

    #[test]
    fn family_key_uses_base_model_tag() {
        let tags = vec![serde_json::json!("base_model:Qwen/Qwen3-30B"), serde_json::json!("gguf")];
        assert_eq!(family_key("someuser/Qwen3-30B-GGUF", &tags), "Qwen/Qwen3-30B");
    }

    #[test]
    fn family_key_fallback_strips_quant_suffix() {
        let tags: Vec<serde_json::Value> = vec![serde_json::json!("gguf")];
        let key = family_key("Baiyunbuche/Qwen3-30B-A3B-GGUF", &tags);
        assert!(key.contains("Qwen3"), "unexpected key: {}", key);
        assert!(!key.contains("GGUF"));
    }

    #[test]
    fn parse_ssh_config_basic() {
        let cfg = "\
# comment

Host myserver
  HostName 10.0.0.5
  Port 2222
  User root
Host *.internal
  HostName skip.me
Host other
  HostName 10.0.0.6
";
        let hosts = parse_ssh_config(cfg);
        assert_eq!(hosts.len(), 2);
        assert_eq!(hosts[0].name, "myserver");
        assert_eq!(hosts[0].host.as_deref(), Some("10.0.0.5"));
        assert_eq!(hosts[0].port, Some(2222));
        assert_eq!(hosts[0].user.as_deref(), Some("root"));
        assert_eq!(hosts[1].name, "other");
    }

    #[test]
    fn parse_ssh_config_empty() {
        assert!(parse_ssh_config("").is_empty());
    }

    #[test]
    fn resolve_basalt_launch_uses_custom_path() {
        let cfg = serde_json::json!({"basalt_path": "/custom/basalt-server", "basalt_config_dir": "/custom/dir"});
        assert_eq!(resolve_basalt_launch(&cfg), ("/custom/basalt-server".to_string(), Some("/custom/dir".to_string())));
    }

    #[test]
    fn resolve_basalt_launch_defaults() {
        assert_eq!(resolve_basalt_launch(&serde_json::json!({})), ("basalt-server".to_string(), None));
        assert_eq!(resolve_basalt_launch(&serde_json::json!({"basalt_path": ""})), ("basalt-server".to_string(), None));
        assert_eq!(resolve_basalt_launch(&serde_json::json!({"basalt_path": "x"})), ("x".to_string(), None));
    }

    #[test]
    fn build_basalt_args_empty() {
        assert!(build_basalt_args(&serde_json::json!({})).is_empty());
        assert!(build_basalt_args(&serde_json::json!({"basalt_extra_args": ""})).is_empty());
    }

    #[test]
    fn build_basalt_args_multiple() {
        let cfg = serde_json::json!({"basalt_extra_args": "--ctx-size 8192 --threads 8"});
        assert_eq!(build_basalt_args(&cfg), vec!["--ctx-size", "8192", "--threads", "8"]);
    }

    #[test]
    fn build_basalt_args_extra_whitespace() {
        let cfg = serde_json::json!({"basalt_extra_args": "  --a 1   --b 2  "});
        assert_eq!(build_basalt_args(&cfg), vec!["--a", "1", "--b", "2"]);
    }

    #[test]
    fn validate_keepalive_ok() {
        assert!(validate_keepalive(&serde_json::json!({"tunnel": {"keepalive_secs": 30}})).is_ok());
        assert!(validate_keepalive(&serde_json::json!({"tunnel": {"keepalive_secs": 0}})).is_ok());
        assert!(validate_keepalive(&serde_json::json!({"tunnel": {"keepalive_secs": 3600}})).is_ok());
        assert!(validate_keepalive(&serde_json::json!({})).is_ok());
    }

    #[test]
    fn validate_keepalive_rejects_bad() {
        assert!(validate_keepalive(&serde_json::json!({"tunnel": {"keepalive_secs": 3601}})).is_err());
        assert!(validate_keepalive(&serde_json::json!({"tunnel": {"keepalive_secs": -1}})).is_err());
        assert!(validate_keepalive(&serde_json::json!({"tunnel": {"keepalive_secs": "abc"}})).is_err());
    }

    #[test]
    fn merge_settings_empty_string_dirty_key() {
        let mut config = serde_json::json!({"basalt_path": "/old", "selected_model": "m1"});
        merge_settings(&mut config, serde_json::json!({"basalt_path": ""}));
        assert_eq!(config["basalt_path"], "");
        assert_eq!(config["selected_model"], "m1");
    }

    #[test]
    fn merge_settings_extra_args() {
        let mut config = serde_json::json!({"basalt_path": "/old", "selected_model": "m1"});
        merge_settings(&mut config, serde_json::json!({"basalt_extra_args": "--ctx-size 8192"}));
        assert_eq!(config["basalt_extra_args"], "--ctx-size 8192");
        assert_eq!(config["basalt_path"], "/old");
        assert_eq!(config["selected_model"], "m1");
    }

    #[test]
    fn redact_authorization_bearer() {
        let out = redact_stderr_line("Authorization: Bearer abc123xyz");
        assert!(out.contains("REDACTED"), "unexpected: {}", out);
        assert!(!out.contains("abc123xyz"), "secret leaked: {}", out);
    }

    #[test]
    fn redact_json_password() {
        let out = redact_stderr_line(r#"{"password": "hunter2"}"#);
        assert!(!out.contains("hunter2"), "secret leaked: {}", out);
    }

    #[test]
    fn redact_ipv4() {
        let out = redact_stderr_line("connecting to 192.168.1.50:8080");
        assert!(!out.contains("192.168.1.50"), "ip leaked: {}", out);
    }

    #[test]
    fn redact_no_false_positive_llama() {
        let line = "llama_model_load: n_ctx = 8192, n_token = 32000";
        assert_eq!(redact_stderr_line(line), line);
    }

    #[test]
    fn redact_empty() {
        assert_eq!(redact_stderr_line(""), "");
    }

    #[test]
    fn validate_basalt_url_userinfo_and_public_host() {
        assert!(validate_basalt_url("http://user:pass@127.0.0.1:8080/health").is_err());
        assert!(validate_basalt_url("http://127.0.0.1:8080/health").is_ok());
        assert!(validate_basalt_url("https://8.8.8.8/health").is_err());
    }
}
