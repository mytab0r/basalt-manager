use std::collections::{HashSet, VecDeque};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State, tray::TrayIconBuilder, menu::{Menu, MenuItem}, image::Image};
use tokio::process::{Child, Command};
use tokio::io::{AsyncBufReadExt, BufReader};
use serde::{Deserialize, Serialize};

// Only read on Windows (CREATE_NO_WINDOW); kept visible on every target.
#[allow(dead_code)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

trait HideConsole {
    fn hide_console(&mut self);
}

impl HideConsole for Command {
    fn hide_console(&mut self) {
        #[cfg(not(windows))]
        let _ = self;
        #[cfg(windows)]
        self.creation_flags(CREATE_NO_WINDOW);
    }
}

impl HideConsole for std::process::Command {
    fn hide_console(&mut self) {
        #[cfg(not(windows))]
        let _ = self;
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            self.creation_flags(CREATE_NO_WINDOW);
        }
    }
}

fn hide_console_window<T: HideConsole>(cmd: &mut T) {
    cmd.hide_console();
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let logs = Arc::new(Mutex::new(LogBuffer::new()));
    let secrets = Arc::new(RwLock::new(Vec::new()));
    let logger = Logger { logs: logs.clone(), secrets: secrets.clone() };
    let config_path = config_path().unwrap_or_else(|_| PathBuf::from("config.json"));
    let secret_path = secret_path_for_config(&config_path);
    let settings = SettingsStore::load(&config_path, &secret_path, &logger);
    let tunnel = Arc::new(Mutex::new(TunnelState::default()));

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState {
            basalt: Arc::new(Mutex::new(BasaltState::default())),
            tunnel: tunnel.clone(),
            tunnels: Arc::new(Mutex::new(TunnelRegistry::default())),
            logs,
            secrets,
            settings: Arc::new(Mutex::new(settings)),
            config_backups: Arc::new(Mutex::new(HashSet::new())),
        })
        .invoke_handler(tauri::generate_handler![
            start_basalt,
            stop_basalt,
            get_basalt_status,
            get_server_info,
            start_tunnel,
            stop_tunnel,
            get_tunnel_status,
            get_tunnel_state,
            list_tunnels,
            adopt_tunnel,
            start_managed_tunnel,
            stop_managed_tunnel,
            remove_managed_tunnel,
            set_tunnel_autostart,
            set_basalt_autostart,
            set_app_autostart,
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
            preview_basalt_launch,
            get_models_dir,
            get_hardware_profile,
            get_model_recommendations,
            read_basalt_config,
            write_basalt_config,
            list_model_files,
            get_logs,
            clear_logs,
            resolve_env_path_dir,
            submit_bug_report,
        ])
        .setup(|app| {
            if let Some(state) = app.try_state::<AppState>() {
                let corrupted = {
                    let store = state.settings.lock().unwrap();
                    store.corrupted_backup.as_ref().map(|bak| {
                        format!(
                            "Конфиг повреждён: {}. Резервная копия: {}",
                            store.config_path.display(),
                            bak.display()
                        )
                    })
                };
                if let Some(message) = corrupted {
                    app.emit("config-corrupted", message).ok();
                }
            }
            if let Some(base) = dirs::config_dir() {
                let run_dir = base.join("basalt-manager").join("run");
                cleanup_stale_key_files(&run_dir, SystemTime::now(), std::process::id());
                remove_key_file(Some(&run_dir.join(api_key_file_name(std::process::id()))));
            }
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
                            {
                                let mut b = state.basalt.lock().unwrap();
                                if let Some(mut child) = b.child.take() {
                                    let _ = child.start_kill();
                                }
                                take_and_cleanup_key_file(&mut b);
                            }
                            if let Some(mut child) = state.tunnel.lock().unwrap().child.take() {
                                let _ = child.start_kill();
                            }
                            let extra: Vec<_> = state
                                .tunnels
                                .lock()
                                .unwrap()
                                .extra
                                .iter()
                                .map(|t| t.state.clone())
                                .collect();
                            for t in extra {
                                if let Some(mut child) = t.lock().unwrap().child.take() {
                                    let _ = child.start_kill();
                                }
                            }
                            clear_secrets(&state.secrets);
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

            // Restore saved extra tunnels (preserving ids) and honour autostart flags.
            if let Some(state) = app.try_state::<AppState>() {
                let cfg = state.settings.lock().unwrap().config().clone();
                let logger = state.logger();
                restore_saved_tunnels(&mut state.tunnels.lock().unwrap(), &cfg, &logger);
                let (basalt_start, plan) = startup_tunnel_plan(&cfg);
                if basalt_start || !plan.is_empty() {
                    let handle = app.handle().clone();
                    tauri::async_runtime::spawn(async move {
                        if basalt_start {
                            if let Some(st) = handle.try_state::<AppState>() {
                                let logger = st.logger();
                                let h = handle.clone();
                                if let Err(e) =
                                    start_basalt_inner(h, st, serde_json::json!({})).await
                                {
                                    logger.app(
                                        "stderr",
                                        format!("Автозапуск Basalt: {}", e),
                                    );
                                }
                            }
                        }
                        for item in plan {
                            let id = match item {
                                StartupTunnel::Primary => 0,
                                StartupTunnel::Saved(id) => id,
                            };
                            if let Err(e) = start_managed_tunnel_inner(handle.clone(), id).await {
                                if let Some(st) = handle.try_state::<AppState>() {
                                    st.logger().app(
                                        "stderr",
                                        format!("Автозапуск туннеля {}: {}", id, e),
                                    );
                                }
                            }
                        }
                    });
                }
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
    /// True while spawned or waiting to auto-restart. The monitor owns writes;
    /// status reads this and never reaps, so polling cannot steal the exit.
    active: bool,
    /// Effective health-check URL from the launch config, kept for the poller
    /// so an unsaved `basalt_url` is not silently ignored.
    url: Option<String>,
    /// Per-PID api-key file written for the current launch, removed on cleanup.
    key_file: Option<PathBuf>,
    last_error: Option<String>,
}

#[derive(Clone, Debug)]
struct TunnelLaunch {
    host: String,
    port: u64,
    remote: String,
    keepalive: u64,
    delay_secs: u64,
    max_attempts: u64,
}

fn default_ssh_port() -> u64 { 22 }
fn default_keepalive_secs() -> u64 { 30 }
fn default_restart_delay_secs() -> u64 { 10 }

/// Primary tunnel config (`tunnel` object). Missing fields use the legacy
/// defaults; `autostart` defaults to false for configs written before it existed.
#[derive(Deserialize, Clone, Debug, PartialEq)]
struct TunnelConfig {
    #[serde(default)]
    ssh_host: String,
    #[serde(default = "default_ssh_port")]
    ssh_port: u64,
    #[serde(default)]
    remote_spec: String,
    #[serde(default = "default_keepalive_secs")]
    keepalive_secs: u64,
    #[serde(default = "default_restart_delay_secs")]
    restart_delay_secs: u64,
    #[serde(default)]
    restart_max_attempts: u64,
    #[serde(default)]
    autostart: bool,
}

impl Default for TunnelConfig {
    fn default() -> Self {
        TunnelConfig {
            ssh_host: String::new(),
            ssh_port: default_ssh_port(),
            remote_spec: String::new(),
            keepalive_secs: default_keepalive_secs(),
            restart_delay_secs: default_restart_delay_secs(),
            restart_max_attempts: 0,
            autostart: false,
        }
    }
}

/// Saved additional tunnel (`tunnels` array item).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct ManagedTunnel {
    #[serde(default)]
    id: u64,
    ssh_host: String,
    #[serde(default = "default_ssh_port")]
    ssh_port: u64,
    remote_spec: String,
    #[serde(default = "default_keepalive_secs")]
    keepalive_secs: u64,
    #[serde(default = "default_restart_delay_secs")]
    restart_delay_secs: u64,
    #[serde(default)]
    restart_max_attempts: u64,
    #[serde(default)]
    autostart: bool,
}

/// Top-level autostart flags with backward-compatible defaults.
#[derive(Deserialize, Default, Clone, Debug, PartialEq)]
struct AutostartFlags {
    #[serde(default)]
    basalt_autostart: bool,
    #[serde(default)]
    autostart_with_windows: bool,
}

fn config_tunnel(cfg: &serde_json::Value) -> TunnelConfig {
    cfg.get("tunnel")
        .cloned()
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
}

fn parse_saved_tunnel(v: &serde_json::Value) -> Option<ManagedTunnel> {
    serde_json::from_value::<ManagedTunnel>(v.clone())
        .ok()
        .filter(|t| t.id > 0)
}

fn saved_tunnels(cfg: &serde_json::Value) -> Vec<ManagedTunnel> {
    cfg.get("tunnels")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(parse_saved_tunnel).collect())
        .unwrap_or_default()
}

fn max_raw_tunnel_id(cfg: &serde_json::Value) -> u64 {
    cfg.get("tunnels")
        .and_then(|v| v.as_array())
        .and_then(|arr| {
            arr.iter()
                .filter_map(|t| t.get("id").and_then(|v| v.as_u64()))
                .max()
        })
        .unwrap_or(0)
}

fn tunnels_array_mut(cfg: &mut serde_json::Value) -> Result<&mut Vec<serde_json::Value>, String> {
    let obj = cfg.as_object_mut().ok_or("Конфиг повреждён")?;
    let v = obj
        .entry("tunnels".to_string())
        .or_insert_with(|| serde_json::json!([]));
    if !v.is_array() {
        *v = serde_json::json!([]);
    }
    Ok(v.as_array_mut().unwrap())
}

fn next_tunnel_id(cfg: &serde_json::Value, registry_next_id: u64) -> u64 {
    next_saved_tunnel_id(
        &saved_tunnels(cfg),
        registry_next_id.max(max_raw_tunnel_id(cfg)),
    )
}

fn primary_autostart(cfg: &serde_json::Value) -> bool {
    config_tunnel(cfg).autostart
}

fn validate_launch_limits(
    port: u64,
    remote: &str,
    keepalive: u64,
    delay_secs: u64,
    max_attempts: u64,
) -> Result<(), String> {
    if port == 0 || port > 65535 {
        return Err(format!("Неверный SSH порт: {}", port));
    }
    if keepalive > 3600 {
        return Err(format!("Некорректное значение keepalive_secs: {}", keepalive));
    }
    if delay_secs == 0 || delay_secs > 3600 {
        return Err(format!("Некорректное значение restart_delay_secs: {}", delay_secs));
    }
    if max_attempts > 1000 {
        return Err(format!("Некорректное значение restart_max_attempts: {}", max_attempts));
    }
    validate_remote_spec(remote)
}

fn saved_tunnel_launch(t: &ManagedTunnel) -> Result<TunnelLaunch, String> {
    if t.ssh_host.is_empty() {
        return Err("Укажите SSH-хост туннеля".to_string());
    }
    if t.ssh_host.starts_with('-') {
        return Err(format!("Некорректный SSH-хост туннеля: '{}'", t.ssh_host));
    }
    validate_launch_limits(
        t.ssh_port,
        &t.remote_spec,
        t.keepalive_secs,
        t.restart_delay_secs,
        t.restart_max_attempts,
    )?;
    Ok(TunnelLaunch {
        host: t.ssh_host.clone(),
        port: t.ssh_port,
        remote: t.remote_spec.clone(),
        keepalive: t.keepalive_secs,
        delay_secs: t.restart_delay_secs,
        max_attempts: t.restart_max_attempts,
    })
}

fn next_saved_tunnel_id(saved: &[ManagedTunnel], registry_next_id: u64) -> u64 {
    saved
        .iter()
        .map(|t| t.id)
        .chain(std::iter::once(registry_next_id))
        .max()
        .unwrap_or(0)
        .wrapping_add(1)
}

#[derive(Debug, PartialEq)]
enum AdoptTarget {
    Primary,
    Extra(u64),
    New,
}

fn adopt_target_for_remote(cfg: &serde_json::Value, found: &TunnelProcess) -> AdoptTarget {
    let key = remote_listen_key(&found.remote_spec);
    let primary_key = cfg
        .get("tunnel")
        .and_then(|t| t.get("remote_spec"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(remote_listen_key);
    if primary_key.as_deref() == Some(key.as_str()) && parse_tunnel_launch(cfg).is_ok() {
        return AdoptTarget::Primary;
    }
    if let Some(extra) = saved_tunnels(cfg)
        .into_iter()
        .find(|t| remote_listen_key(&t.remote_spec) == key && saved_tunnel_launch(t).is_ok())
    {
        return AdoptTarget::Extra(extra.id);
    }
    AdoptTarget::New
}

#[derive(Debug, PartialEq)]
enum StartupTunnel {
    Primary,
    Saved(u64),
}

fn startup_tunnel_plan(cfg: &serde_json::Value) -> (bool, Vec<StartupTunnel>) {
    let flags: AutostartFlags = serde_json::from_value(cfg.clone()).unwrap_or_default();
    let mut plan = Vec::new();
    if primary_autostart(cfg) && parse_tunnel_launch(cfg).is_ok() {
        plan.push(StartupTunnel::Primary);
    }
    for t in saved_tunnels(cfg) {
        if t.autostart && saved_tunnel_launch(&t).is_ok() {
            plan.push(StartupTunnel::Saved(t.id));
        }
    }
    (flags.basalt_autostart, plan)
}

#[derive(Default)]
struct TunnelState {
    child: Option<Child>,
    started_at: Option<Instant>,
    /// True from `start_tunnel` until stop/failure, including the restart backoff
    /// window. Guards a second supervisor and keeps Stop available.
    active: bool,
    /// True during the 2s probe window: status is read-only and reports "starting".
    starting: bool,
    /// Launch config captured at start; the supervisor relaunches from this,
    /// not from the (possibly unsaved) disk config.
    launch: Option<TunnelLaunch>,
    /// Generation id; incremented on start and stop. A stale supervisor exits
    /// when its id no longer matches, so Stop + immediate Start cannot race.
    session_id: u64,
    /// Current failure streak / attempt count in the active series.
    attempts: u32,
    /// When the supervisor will next retry (while restarting in delay).
    next_retry_at: Option<Instant>,
    /// Last redacted failure (spawn error or ssh stderr).
    last_error: Option<String>,
    /// Terminal failure: max restart attempts exhausted.
    failed: bool,
    /// External ssh process currently owned by the manager (not a Child handle).
    adopted_pid: Option<u32>,
    /// True when this entry was adopted from an external process, survives respawns.
    adopted_origin: bool,
}

/// A relaunch that dies sooner than this is a host-down flap, not a recovered
/// session. Counted as a consecutive failure; 60s is the healthy baseline.
const TUNNEL_HEALTHY_SESSION: Duration = Duration::from_secs(60);

/// Next consecutive-failure count for a session of `session` duration. A
/// healthy session (>= 60s) resets the streak to 0; anything shorter (or a
/// spawn error, session 0) extends it by one. `ssh` spawns fine against an
/// unreachable host, so a successful spawn alone proves nothing.
fn tunnel_next_attempt(attempts: u32, session: Duration) -> u32 {
    if session >= TUNNEL_HEALTHY_SESSION {
        0
    } else {
        attempts + 1
    }
}

/// A tunnel is running only while its ssh child is alive; a dead child is
/// cleared so it never reads as running. The supervisor owns relaunch.
fn tunnel_running(state: &mut TunnelState) -> bool {
    let adopted_alive = match state.adopted_pid {
        Some(pid) => {
            let alive = is_pid_alive(pid);
            if !alive {
                state.adopted_pid = None;
            }
            alive
        }
        None => false,
    };
    if state.starting {
        return state.child.is_some() || adopted_alive;
    }
    let alive = match state.child.as_mut() {
        Some(child) => matches!(child.try_wait(), Ok(None)),
        None => false,
    };
    if !alive {
        state.child = None;
    }
    alive || adopted_alive
}

fn tunnel_session_valid(state: &TunnelState, session_id: u64) -> bool {
    state.active && state.session_id == session_id
}

/// Adopt a freshly spawned child only for the current live session with no
/// existing child. On refusal returns the child so the caller can kill it.
fn tunnel_adopt_child(state: &mut TunnelState, session_id: u64, child: Child) -> Result<(), Child> {
    if !tunnel_session_valid(state, session_id) || state.child.is_some() {
        return Err(child);
    }
    state.child = Some(child);
    Ok(())
}

struct ManagedTunnelRuntime {
    id: u64,
    state: Arc<Mutex<TunnelState>>,
    launch: TunnelLaunch,
}

#[derive(Default)]
struct TunnelRegistry {
    next_id: u64,
    extra: Vec<ManagedTunnelRuntime>,
}

impl TunnelRegistry {
    fn add(&mut self, state: Arc<Mutex<TunnelState>>, launch: TunnelLaunch) -> u64 {
        self.next_id = self.next_id.wrapping_add(1);
        let id = self.next_id;
        self.extra.push(ManagedTunnelRuntime { id, state, launch });
        id
    }

    fn restore(&mut self, id: u64, state: Arc<Mutex<TunnelState>>, launch: TunnelLaunch) {
        if id == 0 || self.extra.iter().any(|t| t.id == id) {
            return;
        }
        self.next_id = self.next_id.max(id);
        self.extra.push(ManagedTunnelRuntime { id, state, launch });
    }

    fn add_with_id(&mut self, id: u64, state: Arc<Mutex<TunnelState>>, launch: TunnelLaunch) {
        if id == 0 {
            return;
        }
        if let Some(entry) = self.extra.iter_mut().find(|t| t.id == id) {
            entry.launch = launch;
            return;
        }
        self.next_id = self.next_id.max(id);
        self.extra.push(ManagedTunnelRuntime { id, state, launch });
    }
}

struct AppState {
    basalt: Arc<Mutex<BasaltState>>,
    tunnel: Arc<Mutex<TunnelState>>,
    tunnels: Arc<Mutex<TunnelRegistry>>,
    logs: Arc<Mutex<LogBuffer>>,
    /// Shared secret list for log redaction; drain reads it live.
    secrets: Arc<RwLock<Vec<String>>>,
    /// Single owner of config.json, secrets/api_key and migration state.
    settings: Arc<Mutex<SettingsStore>>,
    /// Canonical paths already backed up once this session (`.bak` per path).
    config_backups: Arc<Mutex<HashSet<PathBuf>>>,
}

impl AppState {
    fn logger(&self) -> Logger {
        Logger { logs: self.logs.clone(), secrets: self.secrets.clone() }
    }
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

const LOG_CAP: usize = 2000;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct LogLine {
    pub id: u64,
    pub seq: u64,
    pub timestamp: u64,
    pub source: String,
    pub stream: String,
    pub text: String,
    pub count: u64,
}

struct LogBuffer {
    next_seq: u64,
    lines: VecDeque<LogLine>,
}

impl LogBuffer {
    fn new() -> Self {
        LogBuffer { next_seq: 1, lines: VecDeque::new() }
    }

    fn push(&mut self, source: &str, stream: &str, text: String) {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);

        if let Some(tail) = self.lines.back_mut() {
            if tail.source == source && tail.stream == stream && tail.text == text {
                tail.count += 1;
                tail.seq = self.next_seq;
                self.next_seq += 1;
                return;
            }
        }
        let seq = self.next_seq;
        self.next_seq += 1;
        self.lines.push_back(LogLine {
            id: seq,
            seq,
            timestamp,
            source: source.to_string(),
            stream: stream.to_string(),
            text,
            count: 1,
        });
        while self.lines.len() > LOG_CAP {
            self.lines.pop_front();
        }
    }

    fn since(&self, since_seq: Option<u64>) -> Vec<LogLine> {
        match since_seq {
            Some(since) => self.lines.iter().filter(|l| l.seq > since).cloned().collect(),
            None => self.lines.iter().cloned().collect(),
        }
    }

    /// Clear lines without resetting seq, so polling clients keep their cursor.
    fn clear(&mut self) {
        self.lines.clear();
    }
}

/// Buffered logger: redacts against the live secret snapshot before pushing.
#[derive(Clone)]
struct Logger {
    logs: Arc<Mutex<LogBuffer>>,
    secrets: Arc<RwLock<Vec<String>>>,
}

impl Logger {
    fn line(&self, source: &str, stream: &str, text: &str) -> String {
        let snapshot = self.secrets.read().unwrap().clone();
        let redacted = redact_log_line(text, &snapshot);
        self.logs.lock().unwrap().push(source, stream, redacted.clone());
        redacted
    }

    fn app(&self, stream: &str, msg: impl AsRef<str>) {
        let redacted = self.line("app", stream, msg.as_ref());
        eprintln!("{}", redacted);
    }

    fn set_secrets(&self, values: Vec<String>) {
        *self.secrets.write().unwrap() = values;
    }
}

fn redact_text(logger: &Logger, text: &str) -> String {
    let snapshot = logger.secrets.read().unwrap().clone();
    redact_log_line(text, &snapshot)
}

/// Event sink: production forwards to the Tauri app, tests record.
#[derive(Clone)]
struct Events(Arc<dyn Fn(&str, serde_json::Value) + Send + Sync>);

impl Events {
    fn noop() -> Self {
        Events(Arc::new(|_, _| {}))
    }

    fn from_app(app: &AppHandle) -> Self {
        let app = app.clone();
        Events(Arc::new(move |event, payload| {
            if matches!(event, "tunnel-restart-failed" | "basalt-restart-failed") {
                spawn_auto_report(
                    &app,
                    &format!("event-{}", event),
                    format!("{}: {}", event, payload),
                );
            }
            app.emit(event, payload).ok();
        }))
    }

    fn emit(&self, event: &str, payload: serde_json::Value) {
        (self.0)(event, payload);
    }
}

/// Redact secrets from a log line: the built-in regex, `--api-key*` forms,
/// then literal secrets (>= 6 chars) raw and percent-encoded.
fn redact_log_line(line: &str, secrets: &[String]) -> String {
    static FLAG_RE: OnceLock<regex::Regex> = OnceLock::new();
    let flag_re = FLAG_RE.get_or_init(|| {
        regex::Regex::new(r#"(?i)(--api-key(?:-file)?)(\s*=\s*|\s+)("[^"]*"|'[^']*'|[^\s"']+)"#).unwrap()
    });
    let mut out = flag_re.replace_all(line, "$1$2[REDACTED]").into_owned();
    out = redact_stderr_line(&out);
    for secret in secrets {
        if secret.chars().count() < 6 {
            continue;
        }
        out = out.replace(secret.as_str(), "[REDACTED]");
        let encoded = urlencoding::encode(secret).into_owned();
        if encoded != *secret {
            out = out.replace(&encoded, "[REDACTED]");
        }
        let plus = encoded.replace("%20", "+");
        if plus != encoded {
            out = out.replace(&plus, "[REDACTED]");
        }
        let plus_raw = secret.replace(' ', "+");
        if plus_raw != *secret && plus_raw.chars().count() >= 6 {
            out = out.replace(&plus_raw, "[REDACTED]");
        }
    }
    out
}

async fn drain_stream<R>(
    reader: R,
    logger: Logger,
    source: &'static str,
    stream: &'static str,
    last_stderr: Option<Arc<Mutex<Option<String>>>>,
) where
    R: tokio::io::AsyncRead + Unpin,
{
    let mut lines = BufReader::new(reader).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        let redacted = logger.line(source, stream, &line);
        if stream == "stderr" {
            eprintln!("{}", redacted);
            if let Some(last) = &last_stderr {
                if !redacted.trim().is_empty() {
                    *last.lock().unwrap() = Some(redacted);
                }
            }
        }
    }
}

struct DrainHandles {
    stdout: Option<tokio::task::JoinHandle<()>>,
    stderr: Option<tokio::task::JoinHandle<()>>,
    last_stderr: Arc<Mutex<Option<String>>>,
}

/// Drain stdout+stderr of a child into the log ring buffer. Stderr also echoes
/// to eprintln; stdout only goes to the buffer. Source is "basalt" or "ssh".
fn spawn_log_drain_handles(child: &mut Child, logger: Logger, source: &'static str) -> DrainHandles {
    spawn_log_drain_handles_with(child, logger, source, Arc::new(Mutex::new(None)))
}

fn spawn_log_drain_handles_with(
    child: &mut Child,
    logger: Logger,
    source: &'static str,
    last_stderr: Arc<Mutex<Option<String>>>,
) -> DrainHandles {
    let stdout = child.stdout.take().map(|stdout| {
        let logger = logger.clone();
        tokio::spawn(async move {
            drain_stream(stdout, logger, source, "stdout", None).await;
        })
    });
    let stderr = child.stderr.take().map(|stderr| {
        let logger = logger.clone();
        let last = last_stderr.clone();
        tokio::spawn(async move {
            drain_stream(stderr, logger, source, "stderr", Some(last)).await;
        })
    });
    DrainHandles { stdout, stderr, last_stderr }
}

fn spawn_log_drain(child: &mut Child, logger: Logger, source: &'static str) {
    let _ = spawn_log_drain_handles(child, logger, source);
}

fn spawn_log_drain_shared(
    child: &mut Child,
    logger: Logger,
    source: &'static str,
    last_stderr: Arc<Mutex<Option<String>>>,
) -> DrainHandles {
    spawn_log_drain_handles_with(child, logger, source, last_stderr)
}

/// Refuse Start while a process runs or the supervisor is in restart backoff:
/// a second spawn would orphan the first child.
fn basalt_start_guard(state: &BasaltState) -> Result<(), String> {
    if state.active || state.child.is_some() {
        Err("Basalt уже запускается или перезапускается".to_string())
    } else {
        Ok(())
    }
}

/// Read-only status snapshot. The monitor is the only reaper; calling
/// `try_wait` here would consume the exit and lose the crash toast + restart.
fn basalt_status_snapshot(state: &BasaltState) -> (bool, u64) {
    (
        state.active,
        state.started_at.map(|t| t.elapsed().as_secs()).unwrap_or(0),
    )
}

/// Take the child's exit exactly once and clear it. Sole reaper for Basalt.
fn reap_basalt(state: &mut BasaltState) -> Option<std::io::Result<std::process::ExitStatus>> {
    let outcome = match state.child.as_mut()?.try_wait() {
        Ok(None) => return None,
        Ok(Some(status)) => Ok(status),
        Err(e) => Err(e),
    };
    state.child = None;
    state.started_at = None;
    Some(outcome)
}

#[tauri::command]
async fn start_basalt(app: AppHandle, state: State<'_, AppState>, config: serde_json::Value) -> Result<String, String> {
    let result = start_basalt_inner(app.clone(), state, config).await;
    if let Err(err) = &result {
        spawn_auto_report(
            &app,
            "basalt-start",
            format!("Не удалось запустить Basalt: {}", err),
        );
    }
    result
}

async fn start_basalt_inner(app: AppHandle, state: State<'_, AppState>, config: serde_json::Value) -> Result<String, String> {
    // Start and preview share launch_config: the argv/cwd shown is the argv/cwd spawned.
    let effective = state.settings.lock().unwrap().effective_config(&config);
    let launch = launch_config(&effective);
    reject_launch_model_args(&launch)?;
    validate_env_prefix_dirs(&launch.env_prefix)?;
    if cfg!(windows) {
        validate_env_dll_present(&launch.env_prefix)?;
    }
    let exe = launch.exe;
    let config_dir = launch.dir;
    let config_dir = config_dir.as_deref();
    let env_path = launch.env_path.clone();
    let logger = state.logger();

    // Validate basalt_url before any request (SSRF mitigation)
    let url = effective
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

    let args = launch.args;

    let mut basalt = state.basalt.lock().unwrap();

    basalt_start_guard(&basalt)?;

    // Write the API key to a 0600 per-PID file; its value never goes into argv.
    let key_file = if launch.needs_api_key_file {
        let path = api_key_run_path().ok_or("Не удалось определить каталог конфигурации")?;
        let key = launch.api_key.clone().unwrap_or_default();
        write_api_key_file(&path, &key)?;
        Some(path)
    } else {
        None
    };

    set_secrets_from_effective(&state.secrets, &effective);

    basalt.manually_stopped = false;
    basalt.last_error = None;
    basalt.url = Some(url.to_string());

    let mut cmd = Command::new(&exe);
    hide_console_window(&mut cmd);
    cmd.args(&args)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    if let Some(dir) = config_dir {
        cmd.current_dir(dir);
    }
    if let Some(path) = &env_path {
        cmd.env("PATH", path);
    }

    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(e) => {
            let msg = format!("Не удалось запустить Basalt ({}): {}", exe, e);
            basalt.last_error = Some(redact_text(&logger, &msg));
            drop(basalt);
            remove_key_file(key_file.as_deref());
            return Err(msg);
        }
    };

    // Drain stdout+stderr to the log ring buffer.
    spawn_log_drain(&mut child, logger.clone(), "basalt");

    let pid = child.id();
    basalt.child = Some(child);
    basalt.key_file = key_file;
    basalt.started_at = Some(Instant::now());
    basalt.active = true;

    // Update tray icon to running (green)
    update_tray_icon(&app, "tray-running").ok();

    // Monitor process in background
    let basalt_clone = Arc::clone(&state.basalt);
    let app_clone = app.clone();
    let restart_exe = exe.clone();
    let restart_dir = config_dir.map(String::from);
    let restart_args = args.clone();
    let restart_secrets = state.secrets.clone();
    let restart_secret_values = secrets_from_effective(&effective);
    let monitor_logger = logger.clone();

    tokio::spawn(async move {
        // Poll the shared child instead of taking it: stop/status/tray must still
        // find and kill the process. `None` means someone else took it (stop/quit).
        let status = loop {
            tokio::time::sleep(Duration::from_millis(500)).await;
            let mut guard = basalt_clone.lock().unwrap();
            if guard.child.is_none() {
                return;
            }
            if let Some(status) = reap_basalt(&mut guard) {
                break status;
            }
        };

        let should_restart = {
            let mut basalt = basalt_clone.lock().unwrap();

            match status {
                Ok(exit_status) => {
                    if !basalt.manually_stopped {
                        basalt.restart_count += 1;
                        monitor_logger.app("stderr", format!("Basalt crashed (exit code: {:?}), restart #{}", exit_status.code(), basalt.restart_count));
                        basalt.last_error = Some(redact_text(&monitor_logger, &format!("Process crashed with code {:?}", exit_status.code())));
                        let crash_msg = format!("Process crashed with code {:?}", exit_status.code());
                        app_clone.emit("basalt-crashed", crash_msg.clone()).ok();
                        spawn_auto_report(
                            &app_clone,
                            "basalt-crashed",
                            format!("Basalt упал: {}", crash_msg),
                        );
                        true
                    } else {
                        basalt.restart_count = 0;
                        basalt.active = false;
                        false
                    }
                }
                Err(e) => {
                    if !basalt.manually_stopped {
                        monitor_logger.app("stderr", format!("Basalt error: {}", e));
                        basalt.last_error = Some(redact_text(&monitor_logger, &format!("Process error: {}", e)));
                        let crash_msg = format!("Process error: {}", e);
                        app_clone.emit("basalt-crashed", crash_msg.clone()).ok();
                        spawn_auto_report(
                            &app_clone,
                            "basalt-crashed",
                            format!("Basalt упал: {}", crash_msg),
                        );
                        true
                    } else {
                        basalt.active = false;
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
                {
                    let b = basalt_clone.lock().unwrap();
                    // Stop clears `active`; a stale backoff must not resurrect it.
                    if !b.active || b.manually_stopped {
                        return;
                    }
                }

                *restart_secrets.write().unwrap() = restart_secret_values.clone();
                let mut restart_cmd = Command::new(&restart_exe);
                hide_console_window(&mut restart_cmd);
                restart_cmd.args(&restart_args)
                    .stdout(std::process::Stdio::piped())
                    .stderr(std::process::Stdio::piped());
                if let Some(dir) = &restart_dir {
                    restart_cmd.current_dir(dir);
                }
                if let Some(path) = &env_path {
                    restart_cmd.env("PATH", path);
                }
                match restart_cmd.spawn()
                {
                    Ok(mut new_child) => {
                        spawn_log_drain(&mut new_child, monitor_logger.clone(), "basalt");
                        let mut b = basalt_clone.lock().unwrap();
                        // A child already there means Stop+Start raced our spawn:
                        // kill ours and leave theirs (and its monitor) alone.
                        if !b.active || b.manually_stopped || b.child.is_some() {
                            drop(b);
                            let _ = new_child.start_kill();
                            return;
                        }
                        b.child = Some(new_child);
                        b.started_at = Some(Instant::now());
                        b.restart_count = 0;
                        b.last_error = None;
                        monitor_logger.app("stderr", format!("Basalt restarted successfully after {} attempts", attempts + 1));
                        update_tray_icon(&app_clone, "tray-running").ok();
                        app_clone.emit("basalt-restarted", "").ok();
                        break;
                    }
                    Err(e) => {
                        monitor_logger.app("stderr", format!("Restart attempt {} failed: {}", attempts + 1, e));
                        attempts += 1;
                        delay = (delay * 2).min(max_delay);
                    }
                }
            }

            if attempts >= 10 {
                monitor_logger.app("stderr", "Basalt: max restart attempts reached");
                {
                    let mut b = basalt_clone.lock().unwrap();
                    b.active = false;
                    b.last_error = Some("Max restart attempts reached".to_string());
                    take_and_cleanup_key_file(&mut b);
                }
                update_tray_icon(&app_clone, "tray-stopped").ok();
                app_clone.emit("basalt-restart-failed", "Max restart attempts reached").ok();
                spawn_auto_report(
                    &app_clone,
                    "basalt-restart-failed",
                    "Basalt: попытки автоперезапуска исчерпаны".to_string(),
                );
            }
        }
    });

    Ok(format!("Basalt запущен (PID: {})", pid.unwrap_or(0)))
}

#[tauri::command]
async fn stop_basalt(state: State<'_, AppState>) -> Result<String, String> {
    let (child, was_active, key_file) = {
        let mut basalt = state.basalt.lock().unwrap();
        // `active` also covers the restart-backoff window, where child is None.
        let was_active = basalt.active || basalt.child.is_some();
        basalt.active = false;
        basalt.manually_stopped = true;
        basalt.started_at = None;
        basalt.last_error = None;
        (basalt.child.take(), was_active, basalt.key_file.take())
    }; // guard dropped before await

    if let Some(mut child) = child {
        // Try graceful shutdown first
        let _ = child.kill().await;
    }
    remove_key_file(key_file.as_deref());
    clear_secrets(&state.secrets);
    if was_active {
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

/// Status of the app-spawned process, not the poll URL's guess.
fn basalt_status_line(spawned: bool, health_ok: bool, uptime: u64) -> String {
    match (spawned, health_ok) {
        (true, true) => format!("online:{}s", uptime),
        (false, true) => "online-ext:0s".to_string(),
        (true, false) => "offline:0s".to_string(),
        (false, false) => "stopped".to_string(),
    }
}

/// Saved launch URL wins over the disk config so an unsaved `basalt_url` still polls.
fn status_url(saved: Option<&str>, config: &serde_json::Value) -> String {
    saved
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or_else(|| {
            config
                .get("basalt_url")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        })
        .unwrap_or_else(|| "http://127.0.0.1:8080/health".to_string())
}

#[tauri::command]
async fn get_basalt_status(app: AppHandle, state: State<'_, AppState>) -> Result<String, String> {
    // Status distinguishes spawned vs external via health check.
    let _ = app;
    let saved_url = state.basalt.lock().unwrap().url.clone();
    let disk = if saved_url.is_none() {
        state.settings.lock().unwrap().config().clone()
    } else {
        serde_json::json!({})
    };
    let url = status_url(saved_url.as_deref(), &disk);

    let (spawned, uptime) = {
        // Read shared status only: the monitor is the sole reaper, so polling
        // can never steal the exit and lose the crash toast + auto-restart.
        let basalt = state.basalt.lock().unwrap();
        basalt_status_snapshot(&basalt)
    };
    let health_ok = basalt_health_ok(&url).await;

    Ok(basalt_status_line(spawned, health_ok, uptime))
}

fn build_server_info(
    spawned: bool,
    health_ok: bool,
    pid: Option<u32>,
    uptime_secs: u64,
    url: String,
    selected_model: Option<String>,
    last_error: Option<String>,
) -> serde_json::Value {
    let external = health_ok && !spawned;
    let state = if spawned && health_ok {
        "running"
    } else if external {
        "external"
    } else if spawned {
        "offline"
    } else {
        "stopped"
    };
    serde_json::json!({
        "state": state,
        "spawned": spawned,
        "external": external,
        "health_ok": health_ok,
        "pid": pid,
        "uptime_secs": uptime_secs,
        "url": url,
        "selected_model": selected_model,
        "logs_available": spawned,
        "last_error": last_error,
    })
}

#[tauri::command]
async fn get_server_info(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let (saved_url, spawned, uptime, pid, last_error) = {
        let b = state.basalt.lock().unwrap();
        let (spawned, uptime) = basalt_status_snapshot(&b);
        (
            b.url.clone(),
            spawned,
            uptime,
            b.child.as_ref().and_then(|c| c.id()),
            b.last_error.clone(),
        )
    };
    let config = state.settings.lock().unwrap().config().clone();
    let url = status_url(saved_url.as_deref(), &config);
    let selected_model = config
        .get("selected_model")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let health_ok = basalt_health_ok(&url).await;
    Ok(build_server_info(
        spawned,
        health_ok,
        pid,
        uptime,
        url,
        selected_model,
        last_error,
    ))
}

fn parse_u64_field(
    tunnel: Option<&serde_json::Value>,
    key: &str,
    default: u64,
    min: u64,
    max: u64,
    label: &str,
) -> Result<u64, String> {
    let Some(value) = tunnel.and_then(|t| t.get(key)) else {
        return Ok(default);
    };
    let Some(n) = value.as_u64() else {
        let suffix = if label.is_empty() { String::new() } else { format!(" ({})", label) };
        return Err(format!(
            "Некорректное значение {}: ожидалось целое число от {} до {}{}",
            key, min, max, suffix
        ));
    };
    if n < min || n > max {
        let suffix = if label.is_empty() { String::new() } else { format!(", {}", label) };
        return Err(format!(
            "Некорректное значение {}: {} (должно быть от {} до {}{})",
            key, n, min, max, suffix
        ));
    }
    Ok(n)
}

fn parse_tunnel_launch(config: &serde_json::Value) -> Result<TunnelLaunch, String> {
    let tunnel = config.get("tunnel");
    let host = tunnel
        .and_then(|t| t.get("ssh_host"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or("Укажите SSH-хост туннеля в настройках")?;
    if host.starts_with('-') {
        return Err(format!("Некорректный SSH-хост туннеля: '{}'", host));
    }
    let port = parse_u64_field(tunnel, "ssh_port", 22, 1, 65535, "порт SSH")?;
    let remote = tunnel
        .and_then(|t| t.get("remote_spec"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .ok_or("Укажите remote spec туннеля в настройках")?;
    validate_remote_spec(remote)?;
    validate_port(port)?;
    let keepalive = parse_u64_field(tunnel, "keepalive_secs", 30, 0, 3600, "сек")?;
    let delay_secs = parse_u64_field(tunnel, "restart_delay_secs", 10, 1, 3600, "сек")?;
    let max_attempts = parse_u64_field(tunnel, "restart_max_attempts", 0, 0, 1000, "попыток")?;
    Ok(TunnelLaunch { host: host.to_string(), port, remote: remote.to_string(), keepalive, delay_secs, max_attempts })
}

/// Exact ssh argv of tunnel-to-vps.ps1: no `--`, fixed flag order.
fn ssh_args(launch: &TunnelLaunch) -> Vec<String> {
    vec![
        "-N".to_string(),
        "-T".to_string(),
        "-p".to_string(),
        launch.port.to_string(),
        "-o".to_string(),
        "BatchMode=yes".to_string(),
        "-o".to_string(),
        format!("ServerAliveInterval={}", launch.keepalive),
        "-o".to_string(),
        "ServerAliveCountMax=3".to_string(),
        "-o".to_string(),
        "ExitOnForwardFailure=yes".to_string(),
        "-o".to_string(),
        "StrictHostKeyChecking=accept-new".to_string(),
        "-R".to_string(),
        launch.remote.clone(),
        launch.host.clone(),
    ]
}

fn spawn_ssh(launch: &TunnelLaunch) -> std::io::Result<Child> {
    let mut cmd = Command::new("ssh");
    hide_console_window(&mut cmd);
    cmd.args(ssh_args(launch))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    cmd.spawn()
}

const TUNNEL_START_PROBE: Duration = Duration::from_millis(2000);

fn tunnel_after_session(failures: u32, in_streak: bool, session: Duration) -> (u32, bool) {
    let failures = tunnel_next_attempt(failures, session);
    let in_streak = if session >= TUNNEL_HEALTHY_SESSION { false } else { in_streak };
    (failures, in_streak)
}

async fn tunnel_supervisor_with<F>(
    tunnel_clone: Arc<Mutex<TunnelState>>,
    my_session: u64,
    spawn_fn: F,
    launch: TunnelLaunch,
    logger: Logger,
    events: Events,
    spawn_instant: Instant,
    mut initial_stderr_handle: Option<tokio::task::JoinHandle<()>>,
    mut last_stderr: Arc<Mutex<Option<String>>>,
    poll: Duration,
) where
    F: Fn(&TunnelLaunch) -> std::io::Result<Child> + Send + Sync + 'static,
{
    let mut failures: u32 = 0;
    let mut in_streak = false;
    let mut stderr_handle: Option<tokio::task::JoinHandle<()>> = None;
    // Set on every successful spawn; only a long enough session resets the
    // failure streak (the spawn itself succeeds on an unreachable host).
    let mut spawned_at = Some(spawn_instant);
    // "Туннель восстановлен" is only meaningful after a "потеряно": a restart
    // of a session that never stabilized is not a restoration.
    let mut lost_seen = false;
    loop {
        // Wait for the current child to exit (or for Stop to be requested).
        // Sleep before the first check: a child that dies at once (port
        // conflict) must still be adopted once so its drain is joined.
        loop {
            tokio::time::sleep(poll).await;
            let mut guard = tunnel_clone.lock().unwrap();
            if !tunnel_session_valid(&guard, my_session) {
                return;
            }
            let exited = match guard.child.as_mut() {
                Some(c) => matches!(c.try_wait(), Ok(Some(_)) | Err(_)),
                None => match guard.adopted_pid {
                    Some(pid) => !is_pid_alive(pid),
                    None => true,
                },
            };
            if exited {
                guard.child = None;
                guard.adopted_pid = None;
                break;
            }
        }
        let session = spawned_at.map(|t| t.elapsed()).unwrap_or_default();
        // A drop shorter than a healthy session is a failed launch, not a lost
        // connection: it restarts silently, without the "потеряно" line.
        let stable = session >= TUNNEL_HEALTHY_SESSION;
        {
            let mut guard = tunnel_clone.lock().unwrap();
            if !tunnel_session_valid(&guard, my_session) {
                continue;
            }
            let (f, streak) = tunnel_after_session(failures, in_streak, session);
            failures = f;
            in_streak = streak;
            guard.attempts = failures;
            if stable {
                guard.next_retry_at = None;
                guard.last_error = None;
                guard.failed = false;
            }
        }
        // The crash reason (ssh stderr tail) is kept for every failed session;
        // only the "потеряно" line waits for a session that proved stable.
        let stderr_tail = last_stderr.lock().unwrap().clone()
            .filter(|t| !t.trim().is_empty());
        *last_stderr.lock().unwrap() = None;
        if stable {
            lost_seen = true;
            logger.app("stderr", "Туннель: соединение потеряно");
            // The first session's drain task came from start_tunnel_with;
            // joining it before the read makes the stderr tail deterministic.
            if let Some(h) = stderr_handle.take().or(initial_stderr_handle.take()) {
                let _ = tokio::time::timeout(Duration::from_millis(500), h).await;
            }
        }
        if let Some(tail) = stderr_tail {
            let mut guard = tunnel_clone.lock().unwrap();
            if tunnel_session_valid(&guard, my_session) {
                guard.last_error = Some(tail);
            }
        }

        loop {
            {
                let guard = tunnel_clone.lock().unwrap();
                if !tunnel_session_valid(&guard, my_session) {
                    return;
                }
            }
            if launch.max_attempts > 0 && failures as u64 >= launch.max_attempts {
                events.emit(
                    "tunnel-restart-failed",
                    serde_json::json!({"attempts": failures, "delay_secs": launch.delay_secs}),
                );
                let failed_msg = format!("Туннель: попытки исчерпаны ({})", failures);
                logger.app("stderr", &failed_msg);
                let mut guard = tunnel_clone.lock().unwrap();
                if guard.session_id == my_session {
                    guard.active = false;
                    guard.starting = false;
                    guard.started_at = None;
                    guard.launch = None;
                    guard.attempts = failures;
                    guard.next_retry_at = None;
                    guard.last_error = Some(redact_text(&logger, &failed_msg));
                    guard.failed = true;
                }
                return;
            }
            if !in_streak {
                events.emit(
                    "tunnel-restarting",
                    serde_json::json!({"delay_secs": launch.delay_secs, "attempts": failures}),
                );
                in_streak = true;
            }
            {
                let mut guard = tunnel_clone.lock().unwrap();
                if !tunnel_session_valid(&guard, my_session) {
                    return;
                }
                guard.attempts = failures;
                guard.next_retry_at = Some(Instant::now() + Duration::from_secs(launch.delay_secs));
            }

            // Fixed delay in 1s slices so Stop interrupts it within a second.
            let mut stopped = false;
            for _ in 0..launch.delay_secs {
                tokio::time::sleep(Duration::from_secs(1)).await;
                if !tunnel_session_valid(&tunnel_clone.lock().unwrap(), my_session) {
                    stopped = true;
                    break;
                }
            }
            if stopped {
                return;
            }
            {
                let mut guard = tunnel_clone.lock().unwrap();
                if !tunnel_session_valid(&guard, my_session) {
                    return;
                }
                guard.next_retry_at = None;
            }

            match spawn_fn(&launch) {
                Ok(mut c) => {
                    let pid = c.id();
                    let fresh_last = Arc::new(Mutex::new(None));
                    last_stderr = fresh_last.clone();
                    let handles = spawn_log_drain_shared(&mut c, logger.clone(), "ssh", fresh_last);
                    stderr_handle = handles.stderr;
                    let _ = handles.stdout;
                    let now = Instant::now();
                    let mut guard = tunnel_clone.lock().unwrap();
                    match tunnel_adopt_child(&mut guard, my_session, c) {
                        Ok(()) => {
                            spawned_at = Some(now);
                            guard.started_at = Some(now);
                            guard.next_retry_at = None;
                            guard.failed = false;
                            guard.attempts = failures;
                            drop(guard);
                            if lost_seen {
                                logger.app(
                                    "stderr",
                                    format!("Туннель восстановлен (PID {})", pid.unwrap_or(0)),
                                );
                            }
                            break; // back to polling
                        }
                        Err(mut c) => {
                            drop(guard);
                            let _ = c.start_kill();
                            return;
                        }
                    }
                }
                Err(e) => {
                    let msg = format!("Туннель: ошибка запуска ssh: {}", e);
                    logger.app("stderr", &msg);
                    failures = tunnel_next_attempt(failures, Duration::ZERO);
                    let mut guard = tunnel_clone.lock().unwrap();
                    if tunnel_session_valid(&guard, my_session) {
                        guard.attempts = failures;
                    }
                }
            }
        }
    }
}

#[tauri::command]
async fn start_tunnel(app: AppHandle, state: State<'_, AppState>, config: serde_json::Value) -> Result<String, String> {
    let launch = parse_tunnel_launch(&config)?;
    {
        let guard = state.tunnel.lock().unwrap();
        if guard.active || guard.child.is_some() || guard.adopted_pid.is_some() {
            return Err("Туннель уже запущен".to_string());
        }
    }
    let managed = collect_managed_pids(&state);
    let scanned = scan_tunnel_processes_async()
        .await
        .map_err(|e| format!("Не удалось проверить запущенные туннели: {}", e))?;
    if let Some(conflict) = find_tunnel_conflict(&launch, &managed, &scanned) {
        return Err(format!(
            "Туннель не запущен: {} уже используется ssh процессом (PID {}). Возьмите его под управление в списке туннелей или остановите.",
            launch.remote, conflict.pid
        ));
    }
    let events = Events::from_app(&app);
    start_tunnel_with(
        Arc::clone(&state.tunnel),
        state.logs.clone(),
        state.secrets.clone(),
        config,
        spawn_ssh,
        TUNNEL_START_PROBE,
        events,
    )
    .await
}

async fn start_tunnel_with<F>(
    tunnel_arc: Arc<Mutex<TunnelState>>,
    logs: Arc<Mutex<LogBuffer>>,
    secrets: Arc<RwLock<Vec<String>>>,
    config: serde_json::Value,
    spawn_fn: F,
    probe: Duration,
    events: Events,
) -> Result<String, String>
where
    F: Fn(&TunnelLaunch) -> std::io::Result<Child> + Send + Sync + 'static,
{
    let launch = parse_tunnel_launch(&config)?;
    start_tunnel_launch_with(tunnel_arc, logs, secrets, launch, spawn_fn, probe, events).await
}

async fn start_tunnel_launch_with<F>(
    tunnel_arc: Arc<Mutex<TunnelState>>,
    logs: Arc<Mutex<LogBuffer>>,
    secrets: Arc<RwLock<Vec<String>>>,
    launch: TunnelLaunch,
    spawn_fn: F,
    probe: Duration,
    events: Events,
) -> Result<String, String>
where
    F: Fn(&TunnelLaunch) -> std::io::Result<Child> + Send + Sync + 'static,
{
    let logger = Logger { logs, secrets };
    let (my_session, handles, pid, spawn_instant) = {
        let mut tunnel = tunnel_arc.lock().unwrap();
        // `active` also covers the restart-backoff window, where `child` is None.
        if tunnel.active || tunnel.child.is_some() {
            return Err("Туннель уже запущен".to_string());
        }
        tunnel.session_id = tunnel.session_id.wrapping_add(1);
        let my_session = tunnel.session_id;
        tunnel.active = true;
        tunnel.starting = true;
        tunnel.started_at = Some(Instant::now());
        tunnel.attempts = 0;
        tunnel.next_retry_at = None;
        tunnel.last_error = None;
        tunnel.failed = false;

        let mut child = match spawn_fn(&launch) {
            Ok(c) => c,
            Err(e) => {
                let msg = format!("Не удалось запустить ssh: {}", e);
                let app_msg = format!("Туннель: ошибка запуска ssh: {}", e);
                logger.app("stderr", &app_msg);
                tunnel.active = false;
                tunnel.starting = false;
                tunnel.started_at = None;
                tunnel.launch = None;
                tunnel.attempts = 0;
                tunnel.next_retry_at = None;
                tunnel.failed = false;
                tunnel.last_error = Some(redact_text(&logger, &app_msg));
                tunnel.session_id = tunnel.session_id.wrapping_add(1);
                return Err(msg);
            }
        };
        let handles = spawn_log_drain_handles(&mut child, logger.clone(), "ssh");
        let pid = child.id();
        let spawn_instant = Instant::now();
        tunnel.child = Some(child);
        tunnel.launch = Some(launch.clone());
        (my_session, handles, pid, spawn_instant)
    };

    enum ProbeStep {
        Exit(std::io::Result<std::process::ExitStatus>),
        Alive,
        Wait,
    }
    let deadline = Instant::now() + probe;
    let exit_outcome: Option<std::io::Result<std::process::ExitStatus>>;
    loop {
        let step = {
            let mut guard = tunnel_arc.lock().unwrap();
            if !tunnel_session_valid(&guard, my_session) {
                return Ok("Туннель остановлен".to_string());
            }
            let exited = match guard.child.as_mut() {
                Some(c) => match c.try_wait() {
                    Ok(Some(status)) => Some(Ok(status)),
                    Ok(None) => None,
                    Err(e) => Some(Err(e)),
                },
                None => Some(Err(std::io::Error::new(std::io::ErrorKind::Other, "ssh child gone"))),
            };
            if let Some(outcome) = exited {
                ProbeStep::Exit(outcome)
            } else if Instant::now() >= deadline {
                guard.starting = false;
                ProbeStep::Alive
            } else {
                ProbeStep::Wait
            }
        };
        match step {
            ProbeStep::Exit(outcome) => {
                exit_outcome = Some(outcome);
                break;
            }
            ProbeStep::Alive => {
                let tunnel_clone = Arc::clone(&tunnel_arc);
                let launch_clone = launch.clone();
                let supervisor_logger = logger.clone();
                tokio::spawn(tunnel_supervisor_with(
                    tunnel_clone,
                    my_session,
                    spawn_fn,
                    launch_clone,
                    supervisor_logger,
                    events,
                    spawn_instant,
                    handles.stderr,
                    handles.last_stderr.clone(),
                    Duration::from_secs(1),
                ));
                let started_msg = format!("Туннель запущен (PID {})", pid.unwrap_or(0));
                logger.app("stderr", &started_msg);
                return Ok(started_msg);
            }
            ProbeStep::Wait => {
                let remaining = deadline.saturating_duration_since(Instant::now());
                tokio::time::sleep(remaining.min(Duration::from_millis(50))).await;
            }
        }
    }

    // The ssh child exited inside the probe window.
    {
        let mut guard = tunnel_arc.lock().unwrap();
        if !tunnel_session_valid(&guard, my_session) {
            return Ok("Туннель остановлен".to_string());
        }
        guard.child = None;
    }
    if let Some(stderr) = handles.stderr {
        let _ = tokio::time::timeout(Duration::from_millis(500), stderr).await;
    }
    let _ = handles.stdout;
    let last = handles.last_stderr.lock().unwrap().clone();
    let detail = match (last.filter(|s| !s.trim().is_empty()), exit_outcome) {
        (Some(text), _) => text.trim().to_string(),
        (None, Some(Ok(status))) => match status.code() {
            Some(code) => format!("код выхода {}", code),
            None => "ssh завершился без кода выхода".to_string(),
        },
        (None, Some(Err(e))) => format!("ошибка ожидания ssh: {}", e),
        (None, None) => "ssh завершился".to_string(),
    };
    let app_msg = format!("Туннель: ssh завершился до подключения: {}", detail);
    logger.app("stderr", &app_msg);
    {
        let mut guard = tunnel_arc.lock().unwrap();
        if !tunnel_session_valid(&guard, my_session) {
            return Ok("Туннель остановлен".to_string());
        }
        guard.child = None;
        guard.active = false;
        guard.starting = false;
        guard.started_at = None;
        guard.launch = None;
        guard.attempts = 0;
        guard.next_retry_at = None;
        guard.failed = false;
        guard.last_error = Some(redact_text(&logger, &app_msg));
        guard.session_id = guard.session_id.wrapping_add(1);
    }
    Err(format!("Не удалось подключиться: {}", detail))
}

#[tauri::command]
async fn stop_tunnel(state: State<'_, AppState>) -> Result<String, String> {
    let was_active = stop_tunnel_state(&state.tunnel, false).await?;
    if was_active {
        Ok("Туннель остановлен".to_string())
    } else {
        Err("Туннель не запущен".to_string())
    }
}

/// `starting` = spawn probe window (read-only), `running` = live child,
/// `failed` = max restart attempts exhausted, `restarting` = supervisor alive
/// in backoff (Stop must stay available), `stopped` = neither.
fn tunnel_status_line(running: bool, active: bool, starting: bool, failed: bool, uptime: u64) -> String {
    if starting {
        "starting".to_string()
    } else if running && !failed {
        format!("running:{}s", uptime)
    } else if failed {
        "failed".to_string()
    } else if active {
        "restarting".to_string()
    } else {
        "stopped".to_string()
    }
}

/// Clear the tunnel for Stop. Split out because the command's `State` cannot be
/// built in tests; the supervisor exits on `active == false`.
fn take_tunnel_for_stop_full(state: &mut TunnelState) -> (Option<Child>, Option<u32>, bool) {
    let was_active = state.active || state.child.is_some() || state.adopted_pid.is_some();
    state.active = false;
    state.starting = false;
    state.started_at = None;
    state.launch = None;
    state.attempts = 0;
    state.next_retry_at = None;
    state.last_error = None;
    state.failed = false;
    state.adopted_origin = false;
    state.session_id = state.session_id.wrapping_add(1);
    (state.child.take(), state.adopted_pid.take(), was_active)
}

fn take_tunnel_for_stop(state: &mut TunnelState) -> (Option<Child>, bool) {
    let (child, _pid, was_active) = take_tunnel_for_stop_full(state);
    (child, was_active)
}

fn tunnel_status_of(state: &mut TunnelState) -> String {
    if state.starting {
        return tunnel_status_line(false, state.active, true, false, 0);
    }
    let running = tunnel_running(state);
    tunnel_status_line(
        running,
        state.active,
        state.starting,
        state.failed,
        state.started_at.map(|t| t.elapsed().as_secs()).unwrap_or(0),
    )
}

#[tauri::command]
fn get_tunnel_status(state: State<'_, AppState>) -> Result<String, String> {
    let mut tunnel = state.tunnel.lock().unwrap();
    Ok(tunnel_status_of(&mut tunnel))
}

fn remaining_secs(at: Instant) -> u64 {
    let d = at.saturating_duration_since(Instant::now());
    (d.as_millis() as u64 + 999) / 1000
}

fn tunnel_state_json(state: &mut TunnelState) -> serde_json::Value {
    let starting = state.starting;
    let running = if starting { false } else { tunnel_running(state) };
    let name = if starting {
        "starting"
    } else if running {
        "running"
    } else if state.active {
        "restarting"
    } else if state.failed {
        "failed"
    } else {
        "stopped"
    };
    let pid = state.child.as_ref().and_then(|c| c.id()).or(state.adopted_pid);
    let uptime_secs = state.started_at.map(|t| t.elapsed().as_secs()).unwrap_or(0);
    let delay_secs = state.launch.as_ref().map(|l| l.delay_secs).unwrap_or(0);
    let next_retry_in_secs = state.next_retry_at.map(remaining_secs);
    let launch = state.launch.as_ref();
    serde_json::json!({
        "state": name,
        "pid": pid,
        "uptime_secs": uptime_secs,
        "attempts": state.attempts,
        "delay_secs": delay_secs,
        "next_retry_in_secs": next_retry_in_secs,
        "last_error": state.last_error.clone(),
        "host": launch.map(|l| l.host.clone()),
        "ssh_port": launch.map(|l| l.port),
        "remote_spec": launch.map(|l| l.remote.clone()),
        "keepalive_secs": launch.map(|l| l.keepalive),
        "adopted": state.adopted_origin,
    })
}

#[tauri::command]
fn get_tunnel_state(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let mut tunnel = state.tunnel.lock().unwrap();
    Ok(tunnel_state_json(&mut tunnel))
}


// ==================== Tunnel manager: discovery and adoption ====================

#[derive(Clone, Debug, Serialize, PartialEq)]
struct TunnelProcess {
    pid: u32,
    host: String,
    ssh_port: u64,
    remote_spec: String,
    keepalive_secs: u64,
    uptime_secs: u64,
}

#[derive(Clone, Debug)]
struct RawProcess {
    pid: u32,
    argv: Vec<String>,
    uptime_secs: u64,
}

/// Split a Windows-style command line into argv without a shell. Quoted
/// substrings stay together; backslash before a quote escapes it.
#[cfg_attr(target_os = "linux", allow(dead_code))]
fn split_command_line(line: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut in_quote: Option<char> = None;
    let mut chars = line.chars().peekable();
    let mut started = false;
    while let Some(c) = chars.next() {
        match in_quote {
            Some(q) => {
                if c == q {
                    in_quote = None;
                } else if c == '\\' && chars.peek() == Some(&q) {
                    cur.push(chars.next().unwrap());
                } else {
                    cur.push(c);
                }
                started = true;
            }
            None => {
                if c == '"' || c == '\'' {
                    in_quote = Some(c);
                    started = true;
                } else if c.is_whitespace() {
                    if started {
                        args.push(std::mem::take(&mut cur));
                        started = false;
                    }
                } else {
                    cur.push(c);
                    started = true;
                }
            }
        }
    }
    if started {
        args.push(cur);
    }
    args
}

fn parse_ssh_option(opt: &str, port: &mut u64, keepalive: &mut u64) -> Option<()> {
    let lower = opt.to_ascii_lowercase();
    if let Some(v) = lower.strip_prefix("port=") {
        let p = v.parse::<u64>().ok()?;
        validate_port(p).ok()?;
        *port = p;
    } else if let Some(v) = lower.strip_prefix("serveraliveinterval=") {
        let k = v.parse::<u64>().ok()?;
        if k > 3600 {
            return None;
        }
        *keepalive = k;
    }
    Some(())
}

/// Recognise an ssh reverse-tunnel process from its argv. Only a process with
/// a valid `-R` remote spec and destination host is reported.
fn parse_ssh_tunnel_args(argv: &[String], uptime_secs: u64) -> Option<TunnelProcess> {
    let exe = argv.first()?.rsplit(['/', '\\']).next()?.to_ascii_lowercase();
    if exe != "ssh" && exe != "ssh.exe" {
        return None;
    }
    let mut i = 1usize;
    let mut port = 22u64;
    let mut keepalive = 30u64;
    let mut remote: Option<String> = None;
    let mut host: Option<String> = None;
    while i < argv.len() {
        let a = &argv[i];
        if a == "--" {
            if host.is_none() {
                host = argv.get(i + 1).cloned();
            }
            break;
        }
        if a == "-R" {
            let value = argv.get(i + 1)?;
            if let Some(prev) = &remote {
                if prev != value {
                    return None; // multiple forwards cannot be represented safely
                }
            } else {
                remote = Some(value.clone());
            }
            i += 2;
            continue;
        }
        if let Some(value) = a.strip_prefix("-R") {
            if !value.is_empty() {
                if let Some(prev) = &remote {
                    if prev != value {
                        return None;
                    }
                } else {
                    remote = Some(value.to_string());
                }
                i += 1;
                continue;
            }
        }
        if a == "-p" {
            let value = argv.get(i + 1)?.parse::<u64>().ok()?;
            validate_port(value).ok()?;
            port = value;
            i += 2;
            continue;
        }
        if let Some(value) = a.strip_prefix("-p") {
            if !value.is_empty() {
                let p = value.parse::<u64>().ok()?;
                validate_port(p).ok()?;
                port = p;
                i += 1;
                continue;
            }
        }
        if a == "-o" {
            let value = argv.get(i + 1)?;
            parse_ssh_option(value, &mut port, &mut keepalive)?;
            i += 2;
            continue;
        }
        if let Some(value) = a.strip_prefix("-o") {
            if !value.is_empty() {
                parse_ssh_option(value, &mut port, &mut keepalive)?;
                i += 1;
                continue;
            }
        }
        if a.starts_with('-') {
            if matches!(
                a.as_str(),
                "-B" | "-b" | "-c" | "-D" | "-E" | "-e" | "-F" | "-I" | "-i" | "-J" | "-L"
                    | "-l" | "-m" | "-O" | "-Q" | "-S" | "-W" | "-w"
            ) {
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        if host.is_none() {
            host = Some(a.clone());
        }
        i += 1;
    }
    let host = host?;
    if host.is_empty() || host.starts_with('-') {
        return None;
    }
    let remote_spec = remote?;
    validate_remote_spec(&remote_spec).ok()?;
    Some(TunnelProcess {
        pid: 0,
        host,
        ssh_port: port,
        remote_spec,
        keepalive_secs: keepalive,
        uptime_secs,
    })
}

#[cfg(target_os = "linux")]
fn proc_start_ticks(pid: u32) -> Option<u64> {
    let stat = std::fs::read_to_string(format!("/proc/{}/stat", pid)).ok()?;
    let close = stat.rfind(')')?;
    let after = stat.get(close + 2..)?;
    after.split_whitespace().nth(19)?.parse::<u64>().ok()
}

#[cfg(target_os = "linux")]
fn read_raw_processes() -> Result<Vec<RawProcess>, String> {
    use std::os::unix::fs::MetadataExt;
    let my_uid = std::fs::metadata("/proc/self").map(|m| m.uid()).ok();
    let sys_uptime = std::fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| s.split_whitespace().next()?.parse::<f64>().ok())
        .unwrap_or(0.0);
    let entries = std::fs::read_dir("/proc").map_err(|e| format!("Не удалось прочитать /proc: {}", e))?;
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_string) else { continue };
        let Ok(pid) = name.parse::<u32>() else { continue };
        if pid == 0 {
            continue;
        }
        let path = entry.path();
        let owner_ok = match my_uid {
            Some(uid) => std::fs::metadata(&path).map(|m| m.uid() == uid).unwrap_or(false),
            None => true,
        };
        if !owner_ok {
            continue;
        }
        let Ok(bytes) = std::fs::read(path.join("cmdline")) else { continue };
        let argv: Vec<String> = bytes
            .split(|b| *b == 0)
            .filter(|p| !p.is_empty())
            .map(|p| String::from_utf8_lossy(p).into_owned())
            .collect();
        let Some(exe) = argv.first().map(|s| s.rsplit(['/', '\\']).next().unwrap_or(s).to_ascii_lowercase()) else { continue };
        if exe != "ssh" && exe != "ssh.exe" {
            continue;
        }
        let uptime_secs = proc_start_ticks(pid)
            .map(|ticks| {
                let started = ticks as f64 / 100.0;
                (sys_uptime - started).max(0.0) as u64
            })
            .unwrap_or(0);
        out.push(RawProcess { pid, argv, uptime_secs });
    }
    Ok(out)
}

#[cfg(all(unix, not(target_os = "linux")))]
fn read_raw_processes() -> Result<Vec<RawProcess>, String> {
    let mut cmd = std::process::Command::new("ps");
    hide_console_window(&mut cmd);
    let output = cmd
        .args(["-axo", "pid=,command="])
        .output()
        .map_err(|e| format!("Не удалось запустить ps: {}", e))?;
    if !output.status.success() {
        return Err(format!(
            "ps завершился с ошибкой: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let mut out = Vec::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let trimmed = line.trim_start();
        let Some(pid_end) = trimmed.find(char::is_whitespace) else { continue };
        let Ok(pid) = trimmed[..pid_end].parse::<u32>() else { continue };
        let command = trimmed[pid_end..].trim_start();
        let argv = split_command_line(command);
        if argv.is_empty() {
            continue;
        }
        out.push(RawProcess { pid, argv, uptime_secs: 0 });
    }
    Ok(out)
}

#[cfg(windows)]
#[derive(Deserialize)]
struct WinRawProcess {
    #[serde(default)]
    pid: u32,
    #[serde(default)]
    cmd: String,
    #[serde(default)]
    uptime_secs: u64,
}

#[cfg(windows)]
fn read_raw_processes() -> Result<Vec<RawProcess>, String> {
    const SCRIPT: &str = r#"$ErrorActionPreference='SilentlyContinue'; [Console]::OutputEncoding=[System.Text.Encoding]::UTF8; $OutputEncoding=[System.Text.Encoding]::UTF8; $now=Get-Date; @(Get-CimInstance Win32_Process -Filter "Name='ssh.exe'" | ForEach-Object { $u=0; if ($_.CreationDate) { $u=[int](($now - $_.CreationDate).TotalSeconds) }; [pscustomobject]@{ pid=[int]$_.ProcessId; cmd=[string]$_.CommandLine; uptime_secs=$u } }) | ConvertTo-Json -Compress"#;
    let mut cmd = std::process::Command::new("powershell.exe");
    hide_console_window(&mut cmd);
    let output = cmd
        .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        .output()
        .map_err(|e| format!("Не удалось запустить PowerShell для сканирования ssh: {}", e))?;
    if !output.status.success() {
        return Err(format!(
            "PowerShell не смог просканировать ssh процессы: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let text = stdout.trim();
    if text.is_empty() {
        return Ok(Vec::new());
    }
    let value: serde_json::Value = serde_json::from_str(text)
        .map_err(|e| format!("Некорректный ответ сканера процессов: {}", e))?;
    let items: Vec<&serde_json::Value> = match &value {
        serde_json::Value::Array(a) => a.iter().collect(),
        serde_json::Value::Object(_) => vec![&value],
        _ => Vec::new(),
    };
    let mut out = Vec::new();
    for item in items {
        let raw: WinRawProcess = match serde_json::from_value(item.clone()) {
            Ok(v) => v,
            Err(_) => continue,
        };
        if raw.pid == 0 || raw.cmd.trim().is_empty() {
            continue;
        }
        let argv = split_command_line(&raw.cmd);
        if argv.is_empty() {
            continue;
        }
        out.push(RawProcess { pid: raw.pid, argv, uptime_secs: raw.uptime_secs });
    }
    Ok(out)
}

#[cfg(not(any(unix, windows)))]
fn read_raw_processes() -> Result<Vec<RawProcess>, String> {
    Ok(Vec::new())
}

fn scan_tunnel_processes() -> Result<Vec<TunnelProcess>, String> {
    let mut list: Vec<TunnelProcess> = read_raw_processes()?
        .into_iter()
        .filter_map(|raw| {
            let mut p = parse_ssh_tunnel_args(&raw.argv, raw.uptime_secs)?;
            p.pid = raw.pid;
            Some(p)
        })
        .collect();
    list.sort_by_key(|p| p.pid);
    list.dedup_by_key(|p| p.pid);
    Ok(list)
}

async fn scan_tunnel_processes_async() -> Result<Vec<TunnelProcess>, String> {
    tokio::task::spawn_blocking(scan_tunnel_processes)
        .await
        .map_err(|e| format!("Сканер процессов прерван: {}", e))?
}

fn tunnel_pid_of(state: &TunnelState) -> Option<u32> {
    state.child.as_ref().and_then(|c| c.id()).or(state.adopted_pid)
}

fn collect_managed_pids(state: &AppState) -> HashSet<u32> {
    let mut pids = HashSet::new();
    {
        let primary = state.tunnel.lock().unwrap();
        if let Some(pid) = tunnel_pid_of(&primary) {
            pids.insert(pid);
        }
    }
    let arcs: Vec<_> = state
        .tunnels
        .lock()
        .unwrap()
        .extra
        .iter()
        .map(|t| t.state.clone())
        .collect();
    for arc in arcs {
        let guard = arc.lock().unwrap();
        if let Some(pid) = tunnel_pid_of(&guard) {
            pids.insert(pid);
        }
    }
    pids
}

fn remote_listen_key(spec: &str) -> String {
    let parts: Vec<&str> = spec.split(':').collect();
    if parts.len() >= 2 {
        format!("{}:{}", parts[0], parts[1])
    } else {
        spec.to_string()
    }
}

fn find_tunnel_conflict<'a>(
    launch: &TunnelLaunch,
    managed_pids: &HashSet<u32>,
    scanned: &'a [TunnelProcess],
) -> Option<&'a TunnelProcess> {
    let target = remote_listen_key(&launch.remote);
    scanned
        .iter()
        .find(|p| !managed_pids.contains(&p.pid) && remote_listen_key(&p.remote_spec) == target)
}

fn attach_tunnel_meta(mut value: serde_json::Value, id: Option<u64>, managed: bool) -> serde_json::Value {
    if let Some(map) = value.as_object_mut() {
        map.insert("id".to_string(), serde_json::json!(id));
        map.insert("managed".to_string(), serde_json::json!(managed));
    }
    value
}

fn fill_launch_fields(value: &mut serde_json::Value, launch: &TunnelLaunch) {
    if let Some(map) = value.as_object_mut() {
        if map.get("host").map_or(true, |v| v.is_null()) {
            map.insert("host".to_string(), serde_json::json!(launch.host));
        }
        if map.get("ssh_port").map_or(true, |v| v.is_null()) {
            map.insert("ssh_port".to_string(), serde_json::json!(launch.port));
        }
        if map.get("remote_spec").map_or(true, |v| v.is_null()) {
            map.insert("remote_spec".to_string(), serde_json::json!(launch.remote));
        }
        if map.get("keepalive_secs").map_or(true, |v| v.is_null()) {
            map.insert("keepalive_secs".to_string(), serde_json::json!(launch.keepalive));
        }
    }
}

fn tunnel_process_json(p: &TunnelProcess) -> serde_json::Value {
    serde_json::json!({
        "id": null,
        "managed": false,
        "adopted": false,
        "state": "running",
        "pid": p.pid,
        "uptime_secs": p.uptime_secs,
        "attempts": 0,
        "delay_secs": 0,
        "host": p.host,
        "ssh_port": p.ssh_port,
        "remote_spec": p.remote_spec,
        "keepalive_secs": p.keepalive_secs,
    })
}

#[cfg(unix)]
fn send_pid_signal(pid: u32, signal: &str) -> std::io::Result<std::process::ExitStatus> {
    let mut cmd = std::process::Command::new("kill");
    hide_console_window(&mut cmd);
    cmd.args([signal, &pid.to_string()]).status()
}

#[cfg(windows)]
fn kill_pid_tree(pid: u32) -> std::io::Result<std::process::ExitStatus> {
    let mut cmd = std::process::Command::new("taskkill");
    hide_console_window(&mut cmd);
    cmd.args(["/PID", &pid.to_string(), "/T", "/F"]).status()
}

/// Stop a verified external tunnel PID. Refuses if the process no longer looks
/// like a reverse ssh tunnel, so a reused PID is never killed by mistake.
async fn terminate_adopted_pid(pid: u32) -> Result<(), String> {
    let scanned = scan_tunnel_processes_async().await?;
    if !scanned.iter().any(|p| p.pid == pid) {
        return Ok(());
    }
    #[cfg(unix)]
    {
        let _ = send_pid_signal(pid, "-TERM");
        for _ in 0..20 {
            if !is_pid_alive(pid) {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let _ = send_pid_signal(pid, "-KILL");
        if is_pid_alive(pid) {
            return Err(format!("Не удалось остановить процесс PID {}", pid));
        }
        Ok(())
    }
    #[cfg(windows)]
    {
        let status = kill_pid_tree(pid)
            .map_err(|e| format!("Не удалось остановить процесс PID {}: {}", pid, e))?;
        if !status.success() && is_pid_alive(pid) {
            return Err(format!("Не удалось остановить процесс PID {}", pid));
        }
        Ok(())
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = pid;
        Err("Остановка внешнего процесса не поддерживается на этой платформе".to_string())
    }
}

async fn stop_tunnel_state(arc: &Arc<Mutex<TunnelState>>, verify_adopted: bool) -> Result<bool, String> {
    // Invalidate the supervisor session before touching the process, otherwise
    // its poll can see the PID gone and respawn it while Stop is still running.
    let (child, adopted_pid, was_active) = {
        let mut guard = arc.lock().unwrap();
        take_tunnel_for_stop_full(&mut guard)
    };
    if let Some(mut child) = child {
        let _ = child.kill().await;
    }
    if verify_adopted {
        if let Some(pid) = adopted_pid {
            terminate_adopted_pid(pid).await?;
        }
    }
    Ok(was_active)
}

fn merge_external_into_managed(
    tunnels: &mut Vec<serde_json::Value>,
    scanned: Vec<TunnelProcess>,
    managed_pids: &HashSet<u32>,
) {
    let managed_count = tunnels.len();
    let mut external_assigned = vec![false; managed_count];
    for p in scanned {
        if managed_pids.contains(&p.pid) {
            continue;
        }
        let key = remote_listen_key(&p.remote_spec);
        let candidate_idx = (0..managed_count).find(|&i| {
            if external_assigned[i] {
                return false;
            }
            let entry = &tunnels[i];
            let has_own_pid = entry
                .get("pid")
                .and_then(|v| v.as_u64())
                .map_or(false, |pid| pid > 0);
            if has_own_pid {
                return false;
            }
            entry
                .get("remote_spec")
                .and_then(|v| v.as_str())
                .map(remote_listen_key)
                .as_deref()
                == Some(key.as_str())
        });
        if let Some(idx) = candidate_idx {
            if let Some(map) = tunnels[idx].as_object_mut() {
                map.insert("external_pid".to_string(), serde_json::json!(p.pid));
                map.insert("external_uptime_secs".to_string(), serde_json::json!(p.uptime_secs));
            }
            external_assigned[idx] = true;
        } else {
            tunnels.push(tunnel_process_json(&p));
        }
    }
}

#[tauri::command]
async fn list_tunnels(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let cfg = state.settings.lock().unwrap().config().clone();
    let configured = parse_tunnel_launch(&cfg).ok();
    let saved = saved_tunnels(&cfg);
    let mut primary_json = {
        let mut guard = state.tunnel.lock().unwrap();
        tunnel_state_json(&mut guard)
    };
    if let Some(launch) = &configured {
        fill_launch_fields(&mut primary_json, launch);
    }
    if let Some(map) = primary_json.as_object_mut() {
        map.insert("autostart".to_string(), serde_json::json!(primary_autostart(&cfg)));
    }
    let mut managed_pids: HashSet<u32> = HashSet::new();
    if let Some(pid) = primary_json.get("pid").and_then(|v| v.as_u64()) {
        if pid > 0 {
            managed_pids.insert(pid as u32);
        }
    }
    let primary = attach_tunnel_meta(primary_json, Some(0), true);

    let entries: Vec<(u64, Arc<Mutex<TunnelState>>, TunnelLaunch)> = state
        .tunnels
        .lock()
        .unwrap()
        .extra
        .iter()
        .map(|t| (t.id, t.state.clone(), t.launch.clone()))
        .collect();
    let mut tunnels = vec![primary];
    for (id, arc, launch) in entries {
        let mut value = {
            let mut guard = arc.lock().unwrap();
            tunnel_state_json(&mut guard)
        };
        fill_launch_fields(&mut value, &launch);
        if let Some(map) = value.as_object_mut() {
            let autostart = saved
                .iter()
                .find(|t| t.id == id)
                .map(|t| t.autostart)
                .unwrap_or(false);
            map.insert("autostart".to_string(), serde_json::json!(autostart));
        }
        if let Some(pid) = value.get("pid").and_then(|v| v.as_u64()) {
            if pid > 0 {
                managed_pids.insert(pid as u32);
            }
        }
        tunnels.push(attach_tunnel_meta(value, Some(id), true));
    }

    let mut scan_error: Option<String> = None;
    match scan_tunnel_processes_async().await {
        Ok(scanned) => merge_external_into_managed(&mut tunnels, scanned, &managed_pids),
        Err(e) => scan_error = Some(e),
    }
    Ok(serde_json::json!({
        "tunnels": tunnels,
        "scan_error": scan_error,
    }))
}

fn restore_saved_tunnels(reg: &mut TunnelRegistry, cfg: &serde_json::Value, logger: &Logger) {
    let mut saved = saved_tunnels(cfg);
    saved.sort_by_key(|t| t.id);
    let mut seen = HashSet::new();
    for t in saved {
        if t.id == 0 {
            logger.app("stderr", "Туннель без id пропущен");
            continue;
        }
        if !seen.insert(t.id) {
            logger.app("stderr", format!("Дублирующийся id туннеля {} пропущен", t.id));
            continue;
        }
        match saved_tunnel_launch(&t) {
            Ok(launch) => {
                let arc = Arc::new(Mutex::new(TunnelState::default()));
                reg.restore(t.id, arc, launch);
            }
            Err(e) => logger.app("stderr", format!("Туннель {}: {}", t.id, e)),
        }
    }
}

fn ensure_extra_entry(
    tunnels: &Arc<Mutex<TunnelRegistry>>,
    id: u64,
    launch: TunnelLaunch,
) -> Arc<Mutex<TunnelState>> {
    let mut reg = tunnels.lock().unwrap();
    if let Some(entry) = reg.extra.iter_mut().find(|t| t.id == id) {
        let inactive = {
            let guard = entry.state.lock().unwrap();
            !guard.active && guard.child.is_none() && guard.adopted_pid.is_none()
        };
        if inactive {
            entry.launch = launch;
        }
        return entry.state.clone();
    }
    let arc = Arc::new(Mutex::new(TunnelState::default()));
    reg.add_with_id(id, arc.clone(), launch);
    arc
}

async fn start_managed_tunnel_inner(app: AppHandle, id: u64) -> Result<String, String> {
    let state = app
        .try_state::<AppState>()
        .ok_or("Состояние приложения недоступно")?;
    let cfg = state.settings.lock().unwrap().config().clone();
    let (arc, launch) = if id == 0 {
        let launch = parse_tunnel_launch(&cfg)?;
        (Arc::clone(&state.tunnel), launch)
    } else {
        let saved = saved_tunnels(&cfg)
            .into_iter()
            .find(|t| t.id == id)
            .ok_or_else(|| "Туннель не найден".to_string())?;
        let launch = saved_tunnel_launch(&saved)?;
        let arc = ensure_extra_entry(&state.tunnels, id, launch.clone());
        (arc, launch)
    };
    {
        let guard = arc.lock().unwrap();
        if guard.active || guard.child.is_some() || guard.adopted_pid.is_some() {
            return Err("Туннель уже запущен".to_string());
        }
    }
    let managed = collect_managed_pids(&state);
    let scanned = scan_tunnel_processes_async()
        .await
        .map_err(|e| format!("Не удалось проверить запущенные туннели: {}", e))?;
    if let Some(conflict) = find_tunnel_conflict(&launch, &managed, &scanned) {
        return Err(format!(
            "Туннель не запущен: {} уже используется ssh процессом (PID {}). Возьмите его под управление в списке туннелей или остановите.",
            launch.remote, conflict.pid
        ));
    }
    let events = Events::from_app(&app);
    start_tunnel_launch_with(
        arc,
        state.logs.clone(),
        state.secrets.clone(),
        launch,
        spawn_ssh,
        TUNNEL_START_PROBE,
        events,
    )
    .await
}

#[tauri::command]
async fn start_managed_tunnel(app: AppHandle, state: State<'_, AppState>, id: u64) -> Result<String, String> {
    let _ = &state;
    start_managed_tunnel_inner(app, id).await
}

fn new_adopted_tunnel_launch(
    cfg: &serde_json::Value,
    found: &TunnelProcess,
) -> Result<TunnelLaunch, String> {
    let primary = cfg.get("tunnel");
    let delay_secs =
        parse_u64_field(primary, "restart_delay_secs", 10, 1, 3600, "сек").unwrap_or(10);
    let max_attempts =
        parse_u64_field(primary, "restart_max_attempts", 0, 0, 1000, "попыток").unwrap_or(0);
    if found.host.starts_with('-') {
        return Err(format!("Некорректный SSH-хост туннеля: '{}'", found.host));
    }
    let launch = TunnelLaunch {
        host: found.host.clone(),
        port: found.ssh_port,
        remote: found.remote_spec.clone(),
        keepalive: found.keepalive_secs,
        delay_secs,
        max_attempts,
    };
    validate_launch_limits(
        launch.port,
        &launch.remote,
        launch.keepalive,
        launch.delay_secs,
        launch.max_attempts,
    )?;
    Ok(launch)
}

#[tauri::command]
async fn adopt_tunnel(app: AppHandle, state: State<'_, AppState>, pid: u32) -> Result<String, String> {
    if pid == 0 {
        return Err("Некорректный PID процесса".to_string());
    }
    if collect_managed_pids(&state).contains(&pid) {
        return Err(format!("Процесс PID {} уже под управлением", pid));
    }
    let scanned = scan_tunnel_processes_async()
        .await
        .map_err(|e| format!("Не удалось просканировать туннели: {}", e))?;
    let found = scanned
        .into_iter()
        .find(|p| p.pid == pid)
        .ok_or_else(|| format!("Reverse SSH туннель с PID {} не найден", pid))?;
    if !is_pid_alive(pid) {
        return Err(format!("Процесс PID {} уже завершился", pid));
    }

    // Validate a potential new entry before killing the external process.
    {
        let store = state.settings.lock().unwrap();
        let cfg = store.config();
        if matches!(adopt_target_for_remote(cfg, &found), AdoptTarget::New) {
            new_adopted_tunnel_launch(cfg, &found)?;
        }
    }
    terminate_adopted_pid(pid)
        .await
        .map_err(|e| format!("Не удалось остановить внешний процесс PID {}: {}", pid, e))?;

    let logger = state.logger();
    let events = Events::from_app(&app);
    let reg_next_id = state.tunnels.lock().unwrap().next_id;
    // Re-resolve and persist under one settings lock: a concurrent adopt of the
    // same remote now sees the saved entry instead of creating a duplicate.
    let (launch, extra_id, created_new_id) = {
        let mut store = state.settings.lock().unwrap();
        match adopt_target_for_remote(store.config(), &found) {
            AdoptTarget::Primary => {
                let launch = parse_tunnel_launch(store.config())?;
                (launch, None, None)
            }
            AdoptTarget::Extra(id) => {
                let saved = saved_tunnels(store.config())
                    .into_iter()
                    .find(|t| t.id == id)
                    .ok_or_else(|| "Туннель не найден".to_string())?;
                let launch = saved_tunnel_launch(&saved)?;
                (launch, Some(id), None)
            }
            AdoptTarget::New => {
                let launch = new_adopted_tunnel_launch(store.config(), &found)?;
                let id = next_tunnel_id(store.config(), reg_next_id);
                let saved_entry = ManagedTunnel {
                    id,
                    ssh_host: launch.host.clone(),
                    ssh_port: launch.port,
                    remote_spec: launch.remote.clone(),
                    keepalive_secs: launch.keepalive,
                    restart_delay_secs: launch.delay_secs,
                    restart_max_attempts: launch.max_attempts,
                    autostart: false,
                };
                store.upsert_saved_tunnel(&saved_entry, &logger, &events)?;
                (launch, Some(id), Some(id))
            }
        }
    };
    let arc = match extra_id {
        Some(id) => ensure_extra_entry(&state.tunnels, id, launch.clone()),
        None => Arc::clone(&state.tunnel),
    };
    {
        let guard = arc.lock().unwrap();
        if guard.active || guard.child.is_some() || guard.adopted_pid.is_some() {
            return Err("Туннель уже запущен".to_string());
        }
    }
    match start_tunnel_launch_with(
        arc.clone(),
        state.logs.clone(),
        state.secrets.clone(),
        launch,
        spawn_ssh,
        TUNNEL_START_PROBE,
        events.clone(),
    )
    .await
    {
        Ok(started) => {
            let managed_pid = tunnel_pid_of(&arc.lock().unwrap());
            Ok(match managed_pid {
                Some(managed_pid) => format!("Туннель взят под управление (PID {})", managed_pid),
                None => started,
            })
        }
        Err(e) => {
            let start_error = format!(
                "Внешний процесс PID {} остановлен, но не удалось запустить управляемый туннель: {}",
                pid, e
            );
            if let Some(id) = created_new_id {
                let active = {
                    let guard = arc.lock().unwrap();
                    guard.active || guard.child.is_some() || guard.adopted_pid.is_some()
                };
                if !active {
                    let rollback = {
                        let mut store = state.settings.lock().unwrap();
                        store.remove_saved_tunnel(id, &logger, &events)
                    };
                    if let Err(err) = rollback {
                        return Err(format!(
                            "{}; не удалось откатить сохранённую запись {}: {}",
                            start_error, id, err
                        ));
                    }
                    {
                        let mut reg = state.tunnels.lock().unwrap();
                        reg.extra.retain(|t| t.id != id);
                    }
                }
            }
            Err(start_error)
        }
    }
}

#[tauri::command]
async fn stop_managed_tunnel(state: State<'_, AppState>, id: u64) -> Result<String, String> {
    let arc = if id == 0 {
        Arc::clone(&state.tunnel)
    } else {
        let reg = state.tunnels.lock().unwrap();
        reg.extra
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.state.clone())
            .ok_or("Туннель не найден")?
    };
    let was_active = stop_tunnel_state(&arc, id != 0).await?;
    if was_active {
        Ok("Туннель остановлен".to_string())
    } else {
        Ok("Туннель не запущен".to_string())
    }
}

#[tauri::command]
async fn remove_managed_tunnel(app: AppHandle, state: State<'_, AppState>, id: u64) -> Result<String, String> {
    if id == 0 {
        return Err("Основной туннель удалить нельзя".to_string());
    }
    let entry = {
        let reg = state.tunnels.lock().unwrap();
        reg.extra
            .iter()
            .find(|t| t.id == id)
            .map(|t| (t.state.clone(), t.launch.clone()))
    };
    let mut remote = None;
    if let Some((arc, launch)) = &entry {
        let guard = arc.lock().unwrap();
        if guard.active || guard.child.is_some() || guard.adopted_pid.is_some() {
            return Err("Нельзя удалить активный туннель: сначала остановите его".to_string());
        }
        drop(guard);
        remote = Some(launch.remote.clone());
    }
    let cfg = state.settings.lock().unwrap().config().clone();
    let saved = saved_tunnels(&cfg).into_iter().find(|t| t.id == id);
    if entry.is_none() && saved.is_none() {
        return Err("Туннель не найден".to_string());
    }
    if remote.is_none() {
        remote = saved.as_ref().map(|t| t.remote_spec.clone());
    }
    if let Some(remote_spec) = remote {
        let managed = collect_managed_pids(&state);
        let scanned = scan_tunnel_processes_async()
            .await
            .map_err(|e| format!("Не удалось проверить запущенные туннели: {}", e))?;
        let key = remote_listen_key(&remote_spec);
        if scanned.iter().any(|p| {
            !managed.contains(&p.pid) && remote_listen_key(&p.remote_spec) == key
        }) {
            return Err("Нельзя удалить туннель: он используется внешним ssh процессом".to_string());
        }
    }
    // Stop runtime first, then persist config removal; keep the registry entry
    // if either step fails so config and runtime stay coherent.
    if let Some((arc, _)) = entry {
        let _ = stop_tunnel_state(&arc, true).await?;
    }
    {
        let logger = state.logger();
        let events = Events::from_app(&app);
        let mut store = state.settings.lock().unwrap();
        if saved.is_some() {
            store.remove_saved_tunnel(id, &logger, &events)?;
        }
    }
    {
        let mut reg = state.tunnels.lock().unwrap();
        reg.extra.retain(|t| t.id != id);
    }
    Ok("Туннель удалён".to_string())
}

#[tauri::command]
fn set_tunnel_autostart(
    app: AppHandle,
    state: State<'_, AppState>,
    id: u64,
    enabled: bool,
) -> Result<(), String> {
    let logger = state.logger();
    let events = Events::from_app(&app);
    let mut store = state.settings.lock().unwrap();
    if id == 0 {
        store.set_primary_tunnel_autostart(enabled, &logger, &events)
    } else {
        store.set_saved_tunnel_autostart(id, enabled, &logger, &events)
    }
}

#[tauri::command]
fn set_basalt_autostart(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<(), String> {
    let logger = state.logger();
    let events = Events::from_app(&app);
    let mut store = state.settings.lock().unwrap();
    store.set_config_bool("basalt_autostart", enabled, &logger, &events)
}

#[cfg(windows)]
fn set_windows_run_autostart(enabled: bool, exe: &Path) -> Result<(), String> {
    let mut cmd = std::process::Command::new("reg");
    hide_console_window(&mut cmd);
    if enabled {
        let value = format!("\"{}\"", exe.display());
        cmd.args([
            "add",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            "/v",
            "BasaltManager",
            "/t",
            "REG_SZ",
            "/d",
            &value,
            "/f",
        ]);
    } else {
        cmd.args([
            "delete",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            "/v",
            "BasaltManager",
            "/f",
        ]);
    }
    let status = cmd
        .status()
        .map_err(|e| format!("Не удалось изменить автозапуск Windows: {}", e))?;
    if status.success() {
        return Ok(());
    }
    if enabled {
        return Err("Не удалось записать автозапуск Windows в реестр".to_string());
    }
    // Delete fails when the value is already absent: that is a successful disable.
    // If the value still exists after the failed delete, report the real failure.
    let mut query = std::process::Command::new("reg");
    hide_console_window(&mut query);
    let present = query
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            "/v",
            "BasaltManager",
        ])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if present {
        return Err("Не удалось удалить автозапуск Windows из реестра".to_string());
    }
    Ok(())
}

#[cfg(windows)]
fn apply_app_autostart(
    enabled: bool,
    previous: bool,
    store: &mut SettingsStore,
    logger: &Logger,
    events: &Events,
) -> Result<(), String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("Не удалось определить путь приложения: {}", e))?;
    set_windows_run_autostart(enabled, &exe)?;
    if let Err(e) = store.set_config_bool("autostart_with_windows", enabled, logger, events) {
        let _ = set_windows_run_autostart(previous, &exe);
        return Err(e);
    }
    Ok(())
}

#[tauri::command]
fn set_app_autostart(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<(), String> {
    let logger = state.logger();
    let events = Events::from_app(&app);
    let mut store = state.settings.lock().unwrap();
    #[cfg(windows)]
    {
        let previous = store
            .config()
            .get("autostart_with_windows")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        apply_app_autostart(enabled, previous, &mut store, &logger, &events)
    }
    #[cfg(not(windows))]
    {
        if enabled {
            return Err("Автозапуск приложения при входе в Windows поддерживается только на Windows".to_string());
        }
        store.set_config_bool("autostart_with_windows", enabled, &logger, &events)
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
    #[serde(default)]
    pub downloaded: bool,
    #[serde(default)]
    pub exact_match: bool,
    pub local_file: Option<String>,
}

/// One family of Basalt variants (e.g. "Qwen/Qwen4-35B-A3B") with all the
/// user-uploaded quants grouped under it.
#[derive(Serialize, Clone)]
pub struct ModelGroup {
    pub family: String,
    pub downloads: u64,
    pub downloaded: bool,
    pub models: Vec<ModelInfo>,
}

/// Catalog plus a non-fatal local-scan failure (catalog still renders).
#[derive(Serialize, Clone)]
pub struct CatalogResponse {
    pub groups: Vec<ModelGroup>,
    pub local_scan_error: Option<String>,
}

#[derive(Serialize, Clone)]
pub struct ModelsDirInfo {
    pub path: String,
    pub exists: bool,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct DownloadProgress {
    pub model_id: String,
    pub downloaded: u64,
    pub total: u64,
    pub percent: f64,
    pub file_name: String,
}

fn last_path_segment(raw: &str) -> &str {
    raw.rsplit(|c| c == '/' || c == '\\').next().unwrap_or(raw)
}

const MODEL_EXT: &str = "basalt";

fn is_model_ext(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .map(|e| e.eq_ignore_ascii_case(MODEL_EXT))
        .unwrap_or(false)
}

fn strip_model_ext(s: &str) -> String {
    let suffix = format!(".{}", MODEL_EXT);
    if s.len() >= suffix.len() && s[s.len() - suffix.len()..].eq_ignore_ascii_case(&suffix) {
        s[..s.len() - suffix.len()].to_string()
    } else {
        s.to_string()
    }
}

/// Shared normalization of both catalog ids and local file names: last segment,
/// lowercase, `.basalt`/`-basalt` stripped, shard `-00001-of-00002` stripped.
/// Exact keys keep the quant suffix.
fn normalize_model_key(raw: &str) -> String {
    static SHARD: OnceLock<regex::Regex> = OnceLock::new();
    let shard = SHARD.get_or_init(|| regex::Regex::new(r"-\d{5}-of-\d{5}$").unwrap());
    let lower = last_path_segment(raw).to_lowercase();
    let mut s = strip_model_ext(&lower);
    if let Some(x) = s.strip_suffix("-basalt") {
        s = x.to_string();
    }
    shard.replace(&s, "").into_owned()
}

fn family_key(id: &str, tags: &[serde_json::Value]) -> String {
    // Prefer the explicit base_model tag the uploader set.
    let raw = tags
        .iter()
        .filter_map(|t| t.as_str())
        .find(|t| t.starts_with("base_model:"))
        .map(|t| &t["base_model:".len()..])
        .unwrap_or(id);
    let mut key = normalize_model_key(raw);
    // Repo ids and hand-downloaded files carry quant suffixes; strip only those so
    // both sides normalize the same. Size (`30b`, `8b`) and architecture (`a3b`)
    // stay: they distinguish families.
    static QUANT: OnceLock<regex::Regex> = OnceLock::new();
    let quant = QUANT.get_or_init(|| {
        regex::Regex::new(
            r"(?i)(?:UD-(?:IQ|Q)\d+(?:_[A-Z0-9]+)*|NVFP4(?:-DQ\d+(?:_K)?)?|DQ\d+(?:_K)?|Q\d+(?:_[A-Z0-9]+)*|MXFP8|FP8|FP4|BF16|F16|F32)$",
        )
        .unwrap()
    });
    loop {
        let trimmed = key.trim_end_matches(['-', '_', '.']).to_string();
        match quant.find(&trimmed) {
            Some(m) if m.start() > 0 => key = trimmed[..m.start()].to_string(),
            _ => {
                key = trimmed;
                break;
            }
        }
    }
    if key.is_empty() {
        normalize_model_key(raw)
    } else {
        key
    }
}

/// Match a catalog repo against local files: exact (normalized equality) first,
/// family second. Returns (exact, local name). Exact overrides family.
fn local_match(local: &[LocalModelInfo], repo_id: &str, tags: &[serde_json::Value]) -> Option<(bool, String)> {
    let repo_exact = normalize_model_key(repo_id);
    for l in local {
        if normalize_model_key(&l.name) == repo_exact {
            return Some((true, l.name.clone()));
        }
    }
    let repo_family = family_key(repo_id, tags);
    for l in local {
        if family_key(&l.name, &[]) == repo_family {
            return Some((false, l.name.clone()));
        }
    }
    None
}

/// Resolve the models dir and scan it. A failure degrades the catalog instead of failing it.
fn local_models_for(models_dir: Option<&str>) -> (Option<Vec<LocalModelInfo>>, Option<String>) {
    match resolve_models_dir(models_dir) {
        Ok(dir) => match scan_models_in(&dir) {
            Ok(list) => (Some(list), None),
            Err(e) => (None, Some(e)),
        },
        Err(e) => (None, Some(e)),
    }
}

/// One comparator for rows and groups: downloaded desc, downloads desc,
/// lowercase name asc, id/path bytes asc.
fn model_sort_key(downloaded: bool, downloads: u64, name: &str, id: &str) -> (std::cmp::Reverse<(bool, u64)>, String, Vec<u8>) {
    (std::cmp::Reverse((downloaded, downloads)), name.to_lowercase(), id.as_bytes().to_vec())
}

/// Merge local hits into catalog entries BEFORE grouping (tags stay available), then sort.
fn build_catalog(entries: Vec<(ModelInfo, Vec<serde_json::Value>)>, local: Option<&[LocalModelInfo]>) -> Vec<ModelGroup> {
    let mut groups: Vec<(String, u64, bool, Vec<ModelInfo>)> = vec![];
    for (mut info, tags) in entries {
        if let Some(local) = local {
            if let Some((exact, file)) = local_match(local, &info.id, &tags) {
                info.downloaded = true;
                info.exact_match = exact;
                info.local_file = Some(format!("{}.{}", file, MODEL_EXT));
            }
        }
        let key = family_key(&info.id, &tags);
        match groups.iter_mut().find(|(k, _, _, _)| *k == key) {
            Some((_, total, downloaded, list)) => {
                *total += info.downloads;
                *downloaded |= info.downloaded;
                list.push(info);
            }
            None => {
                let downloads = info.downloads;
                let downloaded = info.downloaded;
                groups.push((key, downloads, downloaded, vec![info]));
            }
        }
    }

    let mut out: Vec<ModelGroup> = groups
        .into_iter()
        .map(|(family, downloads, downloaded, mut models)| {
            models.sort_by_key(|m| model_sort_key(m.downloaded, m.downloads, &m.name, &m.id));
            ModelGroup { family, downloads, downloaded, models }
        })
        .collect();
    out.sort_by_key(|g| model_sort_key(g.downloaded, g.downloads, &g.family, &g.family));
    out
}

fn catalog_url(limit: u32) -> String {
    format!(
        "https://huggingface.co/api/models?filter={}&sort=downloads&direction=-1&limit={}",
        MODEL_EXT, limit
    )
}

fn search_url(query: &str, limit: u32) -> String {
    format!(
        "https://huggingface.co/api/models?search={}&filter={}&sort=downloads&direction=-1&limit={}",
        urlencoding::encode(query),
        MODEL_EXT,
        limit
    )
}

fn has_basalt_tag(m: &serde_json::Value) -> bool {
    m.get("tags")
        .and_then(|t| t.as_array())
        .map(|tags| tags.iter().any(|t| t.as_str() == Some(MODEL_EXT)))
        .unwrap_or(false)
}

fn parse_hf_models_response(status: u16, body: &str) -> Result<Vec<serde_json::Value>, String> {
    if !(200..300).contains(&status) {
        return Err(format!("HuggingFace API returned {}", status));
    }
    let models: Vec<serde_json::Value> =
        serde_json::from_str(body).map_err(|e| format!("Failed to parse response: {}", e))?;
    Ok(models.into_iter().filter(has_basalt_tag).collect())
}

fn encode_model_id(model_id: &str) -> String {
    model_id
        .split('/')
        .map(|seg| urlencoding::encode(seg).into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

fn validate_model_id(model_id: &str) -> Result<(), String> {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        regex::Regex::new(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,95}/[A-Za-z0-9][A-Za-z0-9._-]{0,95}$").unwrap()
    });
    if !re.is_match(model_id) || model_id.contains("..") {
        return Err(format!("Недопустимый идентификатор модели: '{}'", model_id));
    }
    Ok(())
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct ModelFile {
    pub rfilename: String,
    pub size_bytes: u64,
}

fn basalt_files_from_siblings(siblings: &serde_json::Value) -> Vec<ModelFile> {
    let mut files: Vec<ModelFile> = vec![];
    let Some(items) = siblings.as_array() else {
        return files;
    };
    for f in items {
        let Some(path) = f.get("rfilename").and_then(|v| v.as_str()) else {
            continue;
        };
        let lower = path.to_ascii_lowercase();
        if !lower.ends_with(&format!(".{}", MODEL_EXT)) {
            continue;
        }
        let size_bytes = f.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
        files.push(ModelFile { rfilename: path.to_string(), size_bytes });
    }
    files.sort_by(|a, b| {
        let a_zero = a.size_bytes == 0;
        let b_zero = b.size_bytes == 0;
        a_zero
            .cmp(&b_zero)
            .then_with(|| if !a_zero { b.size_bytes.cmp(&a.size_bytes) } else { std::cmp::Ordering::Equal })
            .then_with(|| a.rfilename.cmp(&b.rfilename))
    });
    files
}

fn parse_model_files_response(status: u16, body: &str) -> Result<Vec<ModelFile>, String> {
    if !(200..300).contains(&status) {
        return Err(format!("HuggingFace API returned {}", status));
    }
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|e| format!("Failed to parse response: {}", e))?;
    let siblings = value.get("siblings").cloned().unwrap_or_else(|| serde_json::json!([]));
    Ok(basalt_files_from_siblings(&siblings))
}

/// Browse popular Basalt text models, grouped by base model family.
#[tauri::command]
async fn browse_models(limit: Option<u32>, models_dir: Option<String>) -> Result<CatalogResponse, String> {
    let url = catalog_url(limit.unwrap_or(100));

    let client = reqwest::Client::new();
    let response = client
        .get(&url)
        .header("User-Agent", "basalt-manager")
        .send()
        .await
        .map_err(|e| format!("HuggingFace API error: {}", e))?;

    let status = response.status().as_u16();
    let body = response
        .text()
        .await
        .map_err(|e| format!("HuggingFace API error: {}", e))?;
    let models = parse_hf_models_response(status, &body)?;

    let mut entries: Vec<(ModelInfo, Vec<serde_json::Value>)> = vec![];
    for m in models {
        let tags: Vec<serde_json::Value> = m
            .get("tags")
            .and_then(|t| t.as_array())
            .cloned()
            .unwrap_or_default();
        let id = match m.get("id").and_then(|v| v.as_str()) {
            Some(id) => id.to_string(),
            None => continue,
        };
        let info = ModelInfo {
            id: id.clone(),
            name: id,
            downloads: m.get("downloads").and_then(|v| v.as_u64()).unwrap_or(0),
            likes: m.get("likes").and_then(|v| v.as_u64()).unwrap_or(0),
            pipeline_tag: m.get("pipeline_tag").and_then(|v| v.as_str()).map(|s| s.to_string()),
            description: None,
            downloaded: false,
            exact_match: false,
            local_file: None,
        };
        entries.push((info, tags));
    }

    let (local, local_scan_error) = local_models_for(models_dir.as_deref());
    Ok(CatalogResponse {
        groups: build_catalog(entries, local.as_deref()),
        local_scan_error,
    })
}

#[tauri::command]
async fn search_models(query: String, limit: Option<u32>) -> Result<Vec<ModelInfo>, String> {
    let limit = limit.unwrap_or(20);
    let url = search_url(&query, limit * 3);

    let client = reqwest::Client::new();
    let response = client
        .get(&url)
        .header("User-Agent", "basalt-manager")
        .send()
        .await
        .map_err(|e| format!("HuggingFace API error: {}", e))?;

    let status = response.status().as_u16();
    let body = response
        .text()
        .await
        .map_err(|e| format!("HuggingFace API error: {}", e))?;
    let models = parse_hf_models_response(status, &body)?;

    let result: Vec<ModelInfo> = models
        .into_iter()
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
                downloaded: false,
                exact_match: false,
                local_file: None,
            })
        })
        .take(limit as usize)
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

/// Server-side half of the "file already exists" flow: first call (overwrite=false)
/// errors with the target path; the UI confirms and retries with overwrite=true.
fn ensure_download_target(file_path: &Path, overwrite: bool) -> Result<(), String> {
    if file_path.exists() && !overwrite {
        return Err(format!("Файл уже есть: {}", file_path.display()));
    }
    Ok(())
}

/// Finalize `.part` -> dest. If dest exists it is swapped through `old`:
/// first rename failure leaves dest untouched; second failure restores `old`.
/// `.part` is always removed on failure.
fn finalize_download_with<F>(part: &Path, dest: &Path, old: &Path, mut rename_fn: F) -> Result<(), String>
where
    F: FnMut(&Path, &Path) -> std::io::Result<()>,
{
    if dest.exists() && !dest.is_file() {
        let _ = std::fs::remove_file(part);
        return Err(format!("Не удалось записать {}: путь занят", dest.display()));
    }
    if dest.is_dir() {
        let _ = std::fs::remove_file(part);
        return Err(format!("Не удалось записать {}: это каталог", dest.display()));
    }
    if dest.exists() {
        if let Err(e) = rename_fn(dest, old) {
            let _ = std::fs::remove_file(part);
            return Err(format!("Не удалось заменить {}: {}", dest.display(), e));
        }
        if let Err(e) = rename_fn(part, dest) {
            let _ = rename_fn(old, dest);
            let _ = std::fs::remove_file(part);
            return Err(format!(
                "Не удалось записать {}; старый файл сохранён в {}: {}",
                dest.display(),
                old.display(),
                e
            ));
        }
        let _ = std::fs::remove_file(old);
    } else if let Err(e) = rename_fn(part, dest) {
        let _ = std::fs::remove_file(part);
        return Err(format!("Не удалось записать {}: {}", dest.display(), e));
    }
    Ok(())
}

/// Move `.part` into place; on any failure the `.part` is removed and the old file kept.
fn finalize_download(part_path: &Path, file_path: &Path) -> Result<(), String> {
    let name = file_path.file_name().and_then(|n| n.to_str()).unwrap_or("model");
    let old = file_path.with_file_name(format!("{}.old.{}", name, unix_nanos()));
    finalize_download_with(part_path, file_path, &old, |from, to| std::fs::rename(from, to))
}

fn split_old_suffix(name: &str) -> Option<(&str, &str)> {
    let idx = name.rfind(".old.")?;
    Some((&name[..idx], &name[idx + ".old.".len()..]))
}

/// Recover leftover `<base>.old.<digits>` files: if dest is absent restore the
/// newest old; if dest exists remove the old files. Best effort.
fn recover_old_in(dir: &Path, depth_left: u32) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut by_dest: std::collections::HashMap<String, Vec<PathBuf>> = std::collections::HashMap::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else { continue };
        if file_type.is_dir() {
            if depth_left > 1 {
                recover_old_in(&path, depth_left - 1);
            }
            continue;
        }
        let fname = entry.file_name();
        let Some(fname) = fname.to_str() else { continue };
        let Some((base, digits)) = split_old_suffix(fname) else { continue };
        if base.is_empty() || digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        by_dest.entry(base.to_string()).or_default().push(path);
    }
    for (base, mut olds) in by_dest {
        let dest = dir.join(&base);
        if dest.exists() {
            for old in olds {
                let _ = std::fs::remove_file(&old);
            }
            continue;
        }
        olds.sort_by(|a, b| {
            let num = |p: &Path| -> u128 {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .and_then(split_old_suffix)
                    .and_then(|(_, d)| d.parse::<u128>().ok())
                    .unwrap_or(0)
            };
            num(a).cmp(&num(b)).then_with(|| a.as_os_str().cmp(b.as_os_str()))
        });
        let newest = olds.pop();
        if let Some(newest) = newest {
            if std::fs::rename(&newest, &dest).is_ok() {
                for old in olds {
                    let _ = std::fs::remove_file(&old);
                }
            }
        }
    }
}

fn recover_old_downloads(models_dir: &Path) {
    recover_old_in(models_dir, 4);
}

/// `?blobs=true` is required or `siblings[].size` is absent (measured), and the
/// repo id must keep its raw slash: HF answers 400 to `%2F` in this path.
fn model_files_url(model_id: &str) -> String {
    format!("https://huggingface.co/api/models/{}?blobs=true", model_id)
}

/// Relative POSIX path, segments `[A-Za-z0-9._()+ -]+`, no `.`/`..`/empty,
/// no backslash, no leading `/` or drive letter, no controls, <=512, `.basalt` ci.
fn validate_rfilename_syntax(rfilename: &str) -> Result<(), String> {
    if rfilename.is_empty() || rfilename.len() > 512 {
        return Err(format!("Недопустимое имя файла: '{}'", rfilename));
    }
    if rfilename.chars().any(|c| c.is_control()) {
        return Err(format!("Недопустимое имя файла: '{}'", rfilename));
    }
    if rfilename.contains('\\') || rfilename.starts_with('/') {
        return Err(format!("Недопустимое имя файла: '{}'", rfilename));
    }
    let bytes = rfilename.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(format!("Недопустимое имя файла: '{}'", rfilename));
    }
    if !rfilename.to_ascii_lowercase().ends_with(&format!(".{}", MODEL_EXT)) {
        return Err(format!("Файл не .{}: '{}'", MODEL_EXT, rfilename));
    }
    for seg in rfilename.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." {
            return Err(format!("Недопустимое имя файла: '{}'", rfilename));
        }
        if !seg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '(' | ')' | '+' | ' ' | '-'))
        {
            return Err(format!("Недопустимое имя файла: '{}'", rfilename));
        }
    }
    Ok(())
}

/// Exact match against the sibling list fetched from HF (including subfolders).
fn validate_rfilename(rfilename: &str, siblings: &[ModelFile]) -> Result<(), String> {
    if siblings.iter().any(|s| s.rfilename == rfilename) {
        Ok(())
    } else {
        Err(format!("Файл '{}' не найден в репозитории", rfilename))
    }
}

#[tauri::command]
async fn list_model_files(model_id: String) -> Result<Vec<ModelFile>, String> {
    validate_model_id(&model_id)?;
    let url = model_files_url(&encode_model_id(&model_id));
    let client = reqwest::Client::new();
    let response = client
        .get(&url)
        .header("User-Agent", "basalt-manager")
        .send()
        .await
        .map_err(|e| format!("HuggingFace API error: {}", e))?;
    let status = response.status().as_u16();
    let body = response
        .text()
        .await
        .map_err(|e| format!("HuggingFace API error: {}", e))?;
    parse_model_files_response(status, &body)
}

/// Keeps `rfilename` subdirectories while escaping spaces and other unsafe chars.
fn encode_rfilename(path: &str) -> String {
    path.split('/')
        .map(|seg| urlencoding::encode(seg).into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

#[tauri::command]
async fn download_model(app: AppHandle, model_id: String, rfilename: String, models_dir: Option<String>, overwrite: bool) -> Result<String, String> {
    // Validation before network: id + rfilename syntax.
    validate_model_id(&model_id)?;
    validate_rfilename_syntax(&rfilename)?;

    let models_dir = resolve_models_dir(models_dir.as_deref())?;

    std::fs::create_dir_all(&models_dir)
        .map_err(|e| format!("Failed to create models dir: {}", e))?;
    recover_old_downloads(&models_dir);

    let files_url = model_files_url(&encode_model_id(&model_id));
    let client = reqwest::Client::new();
    let repo = client
        .get(&files_url)
        .header("User-Agent", "basalt-manager")
        .send()
        .await
        .map_err(|e| format!("Download failed: {}", e))?;
    let status = repo.status().as_u16();
    let body = repo
        .text()
        .await
        .map_err(|e| format!("Download failed: {}", e))?;
    let siblings = parse_model_files_response(status, &body)?;
    // Exact match against siblings before starting the download.
    validate_rfilename(&rfilename, &siblings)?;

    let file_name = rfilename.rsplit('/').next().unwrap_or(&rfilename).to_string();
    let file_path = models_dir.join(&file_name);
    ensure_download_target(&file_path, overwrite)?;
    let part_path = models_dir.join(format!("{}.part", file_name));

    let download_url = format!(
        "https://huggingface.co/{}/resolve/main/{}",
        encode_model_id(&model_id),
        encode_rfilename(&rfilename)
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
    // No resume: download from zero into .part; rename only on success so a
    // broken stream never leaves a half-file that list_local_models would show.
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

    finalize_download(&part_path, &file_path)?;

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

/// One resolver for download, scan and listing. Empty/blank -> Downloads/basalt-models.
fn resolve_models_dir(configured: Option<&str>) -> Result<PathBuf, String> {
    match configured.map(str::trim).filter(|s| !s.is_empty()) {
        Some(p) => Ok(PathBuf::from(p)),
        None => Ok(dirs::download_dir()
            .ok_or("Не удалось определить папку загрузок")?
            .join("basalt-models")),
    }
}

/// Recursive scan (depth <= 4). Symlinked directories are not followed (no cycles),
/// extension is case-insensitive, `name` is the relative path without `.basalt`.
fn scan_models_in(dir: &Path) -> Result<Vec<LocalModelInfo>, String> {
    if !dir.exists() {
        return Ok(vec![]);
    }
    recover_old_downloads(dir);
    let mut out = vec![];
    walk_models(dir, dir, 4, &mut out).map_err(|e| format!("Failed to read models dir {}: {}", dir.display(), e))?;
    // N-04: identical stems in different subfolders both stay; order is deterministic.
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.name.as_bytes().cmp(b.name.as_bytes())));
    Ok(out)
}

fn walk_models(root: &Path, dir: &Path, depth_left: u32, out: &mut Vec<LocalModelInfo>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            if depth_left > 1 {
                walk_models(root, &path, depth_left - 1, out)?;
            }
            continue;
        }
        // Symlinked dirs are skipped; symlinked files are read as files.
        if file_type.is_symlink() && path.is_dir() {
            continue;
        }
        if !is_model_ext(&path) {
            continue;
        }
        let rel = path.strip_prefix(root).unwrap_or(path.as_path()).with_extension("");
        let name = rel.to_string_lossy().replace('\\', "/");
        let size_bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        out.push(LocalModelInfo { name, size_bytes });
    }
    Ok(())
}

#[tauri::command]
fn list_local_models(models_dir: Option<String>) -> Result<Vec<LocalModelInfo>, String> {
    let dir = resolve_models_dir(models_dir.as_deref())?;
    let mut models = scan_models_in(&dir)?;
    models.sort_by_key(|m| model_sort_key(true, 0, &m.name, &m.name));
    Ok(models)
}

#[tauri::command]
fn get_models_dir(models_dir: Option<String>) -> Result<ModelsDirInfo, String> {
    let dir = resolve_models_dir(models_dir.as_deref())?;
    Ok(ModelsDirInfo {
        path: dir.to_string_lossy().into_owned(),
        exists: dir.exists(),
    })
}

#[tauri::command]
fn select_model(state: State<'_, AppState>, model_id: String) -> Result<String, String> {
    let logger = state.logger();
    let events = Events::noop();
    let mut store = state.settings.lock().unwrap();
    store.set_selected_model(model_id.clone(), &logger, &events)?;
    Ok(format!("Model selected: {}", model_id))
}

#[tauri::command]
fn get_selected_model(state: State<'_, AppState>) -> Result<Option<String>, String> {
    let store = state.settings.lock().unwrap();
    Ok(store.selected_model())
}

// ==================== Logs commands ====================

#[tauri::command]
fn get_logs(since_seq: Option<u64>, state: State<'_, AppState>) -> Result<Vec<LogLine>, String> {
    Ok(state.logs.lock().unwrap().since(since_seq))
}

#[tauri::command]
fn clear_logs(state: State<'_, AppState>) {
    state.logs.lock().unwrap().clear();
}


// ==================== Bug report ====================

const BUG_REPORT_REPO: &str = "mytab0r/basalt-manager";
const MAX_ISSUE_URL_LEN: usize = 7000;

fn redact_json(value: &serde_json::Value, secrets: &[String]) -> serde_json::Value {
    match value {
        serde_json::Value::String(s) => {
            serde_json::Value::String(redact_log_line(s, secrets))
        }
        serde_json::Value::Array(items) => serde_json::Value::Array(
            items.iter().map(|v| redact_json(v, secrets)).collect(),
        ),
        serde_json::Value::Object(map) => serde_json::Value::Object(
            map.iter()
                .map(|(k, v)| (k.clone(), redact_json(v, secrets)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn bug_report_title(comment: &str) -> String {
    let first = comment.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let version = env!("CARGO_PKG_VERSION");
    if first.is_empty() {
        format!("Багрепорт из приложения v{}", version)
    } else if first.chars().count() > 60 {
        let short: String = first.chars().take(60).collect();
        format!("Багрепорт: {}... (v{})", short, version)
    } else {
        format!("Багрепорт: {} (v{})", first, version)
    }
}

fn bug_report_markdown(report: &serde_json::Value) -> String {
    let pretty = |key: &str| {
        serde_json::to_string_pretty(report.get(key).unwrap_or(&serde_json::Value::Null))
            .unwrap_or_default()
    };
    let comment = report
        .get("comment")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    let mut out = format!(
        "# Bug report: Basalt Manager {}\n\n_Отправлено из приложения Basalt Manager (секреты вырезаны)._\n\n## Что случилось\n\n{}\n\n## Окружение\n\n",
        report
            .get("app_version")
            .and_then(|v| v.as_str())
            .unwrap_or(""),
        if comment.is_empty() { "Не указано." } else { comment }
    );
    for key in ["app_version", "os", "arch", "timestamp_ms"] {
        let val = match report.get(key) {
            Some(serde_json::Value::String(s)) => s.clone(),
            Some(v) => v.to_string(),
            None => String::new(),
        };
        out.push_str(&format!("- {}: {}\n", key, val));
    }
    out.push_str(&format!(
        "\n## Настройки (секреты вырезаны)\n\n```json\n{}\n```\n\n## Статус Basalt\n\n```json\n{}\n```\n\n## Статус туннеля\n\n```json\n{}\n```\n\n## Логи (секреты вырезаны)\n\n```text\n",
        pretty("settings"),
        pretty("server"),
        pretty("tunnel")
    ));
    let lines = report
        .get("logs")
        .and_then(|v| v.as_array())
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    for line in lines {
        out.push_str(&format!(
            "{} {} [{}] {} (x{})\n",
            line.get("timestamp").and_then(|v| v.as_u64()).unwrap_or(0),
            line.get("source").and_then(|v| v.as_str()).unwrap_or(""),
            line.get("stream").and_then(|v| v.as_str()).unwrap_or(""),
            line.get("text").and_then(|v| v.as_str()).unwrap_or(""),
            line.get("count").and_then(|v| v.as_u64()).unwrap_or(1),
        ));
    }
    out.push_str("```\n");
    out
}

/// Prefilled new-issue link. Truncates the body to fit a URL so the owner can
/// still submit by hand when `gh` is unavailable; the full text stays local.
fn github_issue_url(title: &str, body: &str) -> String {
    let base = format!(
        "https://github.com/{}/issues/new?title={}&labels=bug&body=",
        BUG_REPORT_REPO,
        urlencoding::encode(title)
    );
    let full = format!("{}{}", base, urlencoding::encode(body));
    if full.len() <= MAX_ISSUE_URL_LEN {
        return full;
    }
    let notice =
        "\n\n... (отчёт сокращён для ссылки; полный текст сохранён локально и скопирован в буфер)";
    let bounds: Vec<usize> = body
        .char_indices()
        .map(|(i, _)| i)
        .chain(std::iter::once(body.len()))
        .collect();
    let mut lo = 0usize;
    let mut hi = bounds.len() - 1;
    while lo < hi {
        let mid = (lo + hi + 1) / 2;
        let candidate = format!(
            "{}{}{}",
            base,
            urlencoding::encode(&body[..bounds[mid]]),
            urlencoding::encode(notice)
        );
        if candidate.len() <= MAX_ISSUE_URL_LEN {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    format!(
        "{}{}{}",
        base,
        urlencoding::encode(&body[..bounds[lo]]),
        urlencoding::encode(notice)
    )
}

/// Best-effort automatic issue creation when the user has authenticated `gh`.
/// Piped stdin/stdout, no console window, bounded wait.
async fn create_issue_via_gh(title: &str, body: &str) -> Option<String> {
    use tokio::io::AsyncWriteExt;
    let mut cmd = Command::new("gh");
    hide_console_window(&mut cmd);
    cmd.args([
        "issue",
        "create",
        "--repo",
        BUG_REPORT_REPO,
        "--label",
        "bug",
        "--title",
        title,
        "--body-file",
        "-",
    ])
    .env("GH_PROMPT_DISABLED", "1")
    .env("NO_COLOR", "1")
    .stdin(std::process::Stdio::piped())
    .stdout(std::process::Stdio::piped())
    .stderr(std::process::Stdio::piped())
    .kill_on_drop(true);
    let mut child = cmd.spawn().ok()?;
    if let Some(mut stdin) = child.stdin.take() {
        let write = async {
            stdin.write_all(body.as_bytes()).await?;
            stdin.shutdown().await
        };
        if tokio::time::timeout(Duration::from_secs(10), write)
            .await
            .ok()?
            .is_err()
        {
            return None;
        }
    }
    let out = tokio::time::timeout(Duration::from_secs(30), child.wait_with_output())
        .await
        .ok()?
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| line.starts_with("https://github.com/"))
        .map(str::to_string)
}

fn open_url_in_browser(url: &str) -> Result<(), String> {
    #[cfg(windows)]
    let mut cmd = {
        let mut c = std::process::Command::new("cmd");
        c.args(["/C", "start", "", url]);
        c
    };
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = std::process::Command::new("open");
        c.arg(url);
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(url);
        c
    };
    hide_console_window(&mut cmd);
    cmd.spawn()
        .map(|_| ())
        .map_err(|e| format!("Не удалось открыть браузер: {}", e))
}

fn save_bug_report(report: &serde_json::Value, timestamp_ms: u64) -> Result<PathBuf, String> {
    let dir = dirs::config_dir()
        .ok_or_else(|| "Не удалось определить каталог конфигурации".to_string())?
        .join("basalt-manager")
        .join("bugreports");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {}", dir.display(), e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    }
    let path = dir.join(format!("bugreport-{}.json", timestamp_ms));
    let text = serde_json::to_string_pretty(report).map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| format!("{}: {}", path.display(), e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(path)
}

struct AutoReportGate {
    in_flight: bool,
    last: Vec<(String, Instant)>,
}

static AUTO_REPORT_GATE: OnceLock<Mutex<AutoReportGate>> = OnceLock::new();

fn auto_report_begin(key: &str) -> bool {
    let now = Instant::now();
    let mut gate = AUTO_REPORT_GATE
        .get_or_init(|| Mutex::new(AutoReportGate { in_flight: false, last: Vec::new() }))
        .lock()
        .unwrap();
    if gate.in_flight {
        return false;
    }
    gate.last
        .retain(|(_, t)| now.duration_since(*t) < Duration::from_secs(6 * 3600));
    if gate
        .last
        .iter()
        .any(|(k, t)| k == key && now.duration_since(*t) < Duration::from_secs(3600))
    {
        return false;
    }
    if gate
        .last
        .iter()
        .any(|(_, t)| now.duration_since(*t) < Duration::from_secs(120))
    {
        return false;
    }
    gate.in_flight = true;
    gate.last.push((key.to_string(), now));
    true
}

struct AutoReportReset;

impl Drop for AutoReportReset {
    fn drop(&mut self) {
        if let Some(gate) = AUTO_REPORT_GATE.get() {
            if let Ok(mut gate) = gate.lock() {
                gate.in_flight = false;
            }
        }
    }
}

async fn run_hidden_capture(
    cmd: &str,
    args: &[&str],
    stdin_data: Option<&str>,
    timeout: Duration,
    envs: &[(&str, &str)],
) -> Option<String> {
    let mut c = Command::new(cmd);
    hide_console_window(&mut c);
    c.args(args)
        .stdin(if stdin_data.is_some() {
            std::process::Stdio::piped()
        } else {
            std::process::Stdio::null()
        })
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    for (k, v) in envs {
        c.env(k, v);
    }
    let mut child = c.spawn().ok()?;
    if let Some(data) = stdin_data {
        use tokio::io::AsyncWriteExt;
        if let Some(mut stdin) = child.stdin.take() {
            let write = async {
                stdin.write_all(data.as_bytes()).await?;
                stdin.shutdown().await
            };
            if tokio::time::timeout(Duration::from_secs(3), write)
                .await
                .ok()?
                .is_err()
            {
                return None;
            }
        }
    }
    let out = tokio::time::timeout(timeout, child.wait_with_output())
        .await
        .ok()?
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

// ==================== llmfit hardware & model recommendations ====================

const LLMFIT_TIMEOUT: Duration = Duration::from_secs(25);
const LLMFIT_USE_CASES: [&str; 6] = ["general", "coding", "reasoning", "chat", "multimodal", "embedding"];
const LLMFIT_MIN_FITS: [&str; 3] = ["perfect", "good", "marginal"];

fn llmfit_recommend_args(
    limit: Option<u32>,
    use_case: Option<&str>,
    min_fit: Option<&str>,
) -> Result<Vec<String>, String> {
    let limit = limit.unwrap_or(5);
    if !(1..=20).contains(&limit) {
        return Err("limit должен быть от 1 до 20".into());
    }
    let mut args = vec!["recommend".to_string(), "--json".to_string(), "--limit".to_string(), limit.to_string()];
    if let Some(use_case) = use_case.filter(|v| !v.is_empty()) {
        if !LLMFIT_USE_CASES.contains(&use_case) {
            return Err(format!("Недопустимый use_case: {}", use_case));
        }
        args.push("--use-case".into());
        args.push(use_case.to_string());
    }
    if let Some(min_fit) = min_fit.filter(|v| !v.is_empty()) {
        if !LLMFIT_MIN_FITS.contains(&min_fit) {
            return Err(format!("Недопустимый min_fit: {}", min_fit));
        }
        args.push("--min-fit".into());
        args.push(min_fit.to_string());
    }
    Ok(args)
}

fn find_llmfit_in_dirs(dirs: impl Iterator<Item = PathBuf>, name: &str) -> Option<PathBuf> {
    dirs.map(|d| d.join(name)).find(|p| p.is_file())
}

fn resolve_llmfit() -> Result<PathBuf, String> {
    if let Some(p) = std::env::var_os("LLMFIT_PATH").map(PathBuf::from).filter(|p| p.is_file()) {
        return Ok(p);
    }
    let name = if cfg!(windows) { "llmfit.exe" } else { "llmfit" };
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
        dirs.push(exe_dir);
    }
    if let Some(path) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&path));
    }
    if let Some(p) = find_llmfit_in_dirs(dirs.into_iter(), name) {
        return Ok(p);
    }
    Err("llmfit не найден. Положите llmfit.exe рядом с Basalt Manager, добавьте его в PATH или укажите LLMFIT_PATH.".into())
}

async fn run_llmfit_json(args: &[&str]) -> Result<serde_json::Value, String> {
    let exe = resolve_llmfit()?;
    let mut c = Command::new(&exe);
    hide_console_window(&mut c);
    c.args(args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    let child = c.spawn().map_err(|e| format!("Не удалось запустить llmfit ({}): {}", exe.display(), e))?;
    let out = tokio::time::timeout(LLMFIT_TIMEOUT, child.wait_with_output())
        .await
        .map_err(|_| "llmfit не ответил за 25 секунд".to_string())?
        .map_err(|e| format!("Ошибка llmfit: {}", e))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let detail: String = stderr.trim().chars().take(300).collect();
        return Err(if detail.is_empty() {
            format!("llmfit завершился с кодом {:?}", out.status.code())
        } else {
            format!("llmfit завершился с ошибкой: {}", detail)
        });
    }
    parse_llmfit_json(&String::from_utf8_lossy(&out.stdout))
}

fn parse_llmfit_json(stdout: &str) -> Result<serde_json::Value, String> {
    let text = stdout.trim();
    if text.is_empty() {
        return Err("llmfit вернул пустой ответ".into());
    }
    serde_json::from_str(text).map_err(|e| format!("llmfit вернул некорректный JSON: {}", e))
}

#[tauri::command]
async fn get_hardware_profile() -> Result<serde_json::Value, String> {
    run_llmfit_json(&["system", "--json"]).await
}

struct BasaltPackSpec {
    file: &'static str,
    quant: &'static str,
    weights_gb: f64,
    loaded_gb: f64,
    min_vram_gb: f64,
    context: u32,
    rank: u8,
    ref_tps: Option<f64>,
}

struct BasaltModelSpec {
    name: &'static str,
    param_count: Option<&'static str>,
    params_b: Option<f64>,
    multimodal: bool,
    moe: bool,
    packs: &'static [BasaltPackSpec],
}

// shortcut: статический каталог паков Basalt (файлы с Hugging Face, loaded_gb из доков Basalt); обновлять при новых релизах.
const BASALT_MODELS: &[BasaltModelSpec] = &[
    BasaltModelSpec {
        name: "Qwen4-35B-A3B",
        param_count: Some("35B"),
        params_b: Some(35.0),
        multimodal: true,
        moe: true,
        packs: &[
            BasaltPackSpec { file: "Qwen4-35B-A3B-STQ-2.000bpw-6GB-8GB.basalt", quant: "STQ 2.000 bpw (6-8 GB)", weights_gb: 24.48, loaded_gb: 13.05, min_vram_gb: 6.0, context: 32768, rank: 10, ref_tps: Some(369.0) },
            BasaltPackSpec { file: "Qwen4-35B-A3B-STQ-2.500bpw-8GB.basalt", quant: "STQ 2.500 bpw (8 GB)", weights_gb: 26.50, loaded_gb: 15.06, min_vram_gb: 8.0, context: 32768, rank: 20, ref_tps: Some(369.0) },
            BasaltPackSpec { file: "Qwen4-35B-A3B-STQ-2.750bpw-12GB.basalt", quant: "STQ 2.750 bpw (12 GB)", weights_gb: 27.50, loaded_gb: 16.06, min_vram_gb: 12.0, context: 131072, rank: 30, ref_tps: Some(407.0) },
            BasaltPackSpec { file: "Qwen4-35B-A3B-STQ-3.000bpw-16GB.basalt", quant: "STQ 3.000 bpw (16 GB)", weights_gb: 28.51, loaded_gb: 17.07, min_vram_gb: 16.0, context: 262144, rank: 40, ref_tps: Some(407.0) },
            BasaltPackSpec { file: "Qwen4-35B-A3B-NVFP4.basalt", quant: "NVFP4", weights_gb: 34.38, loaded_gb: 22.86, min_vram_gb: 16.0, context: 131072, rank: 45, ref_tps: Some(407.0) },
            BasaltPackSpec { file: "Qwen4-35B-A3B-STQ-4.000bpw-24GB.basalt", quant: "STQ 4.000 bpw (24 GB)", weights_gb: 32.54, loaded_gb: 21.10, min_vram_gb: 24.0, context: 262144, rank: 55, ref_tps: Some(407.0) },
            BasaltPackSpec { file: "Qwen4-35B-A3B-MXFP8.basalt", quant: "MXFP8", weights_gb: 61.87, loaded_gb: 50.35, min_vram_gb: 48.0, context: 262144, rank: 60, ref_tps: None },
        ],
    },
    BasaltModelSpec {
        name: "Muse-Glimmer-1.5-30B",
        param_count: Some("30B"),
        params_b: Some(30.0),
        multimodal: true,
        moe: false,
        packs: &[
            BasaltPackSpec { file: "Muse-Glimmer-1.5-30B-STQ-2.00bpw-Attn2.50.basalt", quant: "STQ 2.00 bpw", weights_gb: 11.74, loaded_gb: 11.74, min_vram_gb: 12.0, context: 131072, rank: 10, ref_tps: Some(90.0) },
            BasaltPackSpec { file: "Muse-Glimmer-1.5-30B-STQ-2.50bpw-Attn3.00.basalt", quant: "STQ 2.50 bpw", weights_gb: 13.31, loaded_gb: 13.31, min_vram_gb: 12.0, context: 131072, rank: 20, ref_tps: Some(90.0) },
            BasaltPackSpec { file: "Muse-Glimmer-1.5-30B-STQ-3.00bpw-Attn3.50.basalt", quant: "STQ 3.00 bpw", weights_gb: 14.88, loaded_gb: 14.88, min_vram_gb: 16.0, context: 131072, rank: 30, ref_tps: Some(245.0) },
            BasaltPackSpec { file: "Muse-Glimmer-1.5-30B-STQ-3.50bpw-Attn4.00.basalt", quant: "STQ 3.50 bpw", weights_gb: 16.45, loaded_gb: 16.45, min_vram_gb: 24.0, context: 262144, rank: 40, ref_tps: Some(245.0) },
            BasaltPackSpec { file: "Muse-Glimmer-1.5-30B-NVFP4.basalt", quant: "NVFP4", weights_gb: 19.31, loaded_gb: 19.31, min_vram_gb: 24.0, context: 262144, rank: 50, ref_tps: Some(245.0) },
        ],
    },
    BasaltModelSpec {
        name: "Qwen3.8-27B",
        param_count: Some("27B"),
        params_b: Some(27.0),
        multimodal: true,
        moe: false,
        packs: &[
            BasaltPackSpec { file: "Qwen3.8-27B-QUASAR-NVFP4.basalt", quant: "NVFP4", weights_gb: 21.15, loaded_gb: 21.15, min_vram_gb: 24.0, context: 131072, rank: 10, ref_tps: Some(228.0) },
        ],
    },
    BasaltModelSpec {
        name: "Gemma-4-26B-A4B",
        param_count: Some("26B"),
        params_b: Some(26.0),
        multimodal: true,
        moe: true,
        packs: &[
            BasaltPackSpec { file: "Gemma-4-26B-A4B-it-NVFP4-F8.basalt", quant: "NVFP4-F8", weights_gb: 18.43, loaded_gb: 18.43, min_vram_gb: 16.0, context: 262144, rank: 10, ref_tps: Some(409.0) },
        ],
    },
    BasaltModelSpec {
        name: "Gemma-4-12B",
        param_count: Some("12B"),
        params_b: Some(12.0),
        multimodal: false,
        moe: false,
        packs: &[
            BasaltPackSpec { file: "Gemma-4-12B-it-F8.basalt", quant: "F8", weights_gb: 14.39, loaded_gb: 14.39, min_vram_gb: 16.0, context: 131072, rank: 10, ref_tps: Some(241.0) },
        ],
    },
    BasaltModelSpec {
        name: "Gemma-4-31B",
        param_count: Some("31B"),
        params_b: Some(31.0),
        multimodal: true,
        moe: false,
        packs: &[
            BasaltPackSpec { file: "Gemma-4-31B-it-NVFP4-F8.basalt", quant: "NVFP4-F8", weights_gb: 26.13, loaded_gb: 26.13, min_vram_gb: 32.0, context: 131072, rank: 10, ref_tps: Some(145.0) },
        ],
    },
    BasaltModelSpec {
        name: "Mistral-5-Nano",
        param_count: Some("95B"),
        params_b: Some(95.0),
        multimodal: true,
        moe: true,
        packs: &[
            BasaltPackSpec { file: "Mistral-5-Nano-Preview-MXFP4.basalt", quant: "MXFP4", weights_gb: 59.21, loaded_gb: 59.21, min_vram_gb: 16.0, context: 262144, rank: 10, ref_tps: Some(386.0) },
        ],
    },
    BasaltModelSpec {
        name: "Inkling-2-Mini",
        param_count: None,
        params_b: None,
        multimodal: true,
        moe: true,
        packs: &[
            BasaltPackSpec { file: "Inkling-2-Mini-NVFP4-MX8.basalt", quant: "NVFP4-MX8", weights_gb: 19.61, loaded_gb: 19.61, min_vram_gb: 16.0, context: 262144, rank: 10, ref_tps: Some(321.0) },
        ],
    },
];

fn basalt_blackwell_system(system: &serde_json::Value) -> bool {
    if system["backend"].as_str() != Some("CUDA") {
        return false;
    }
    let mut names: Vec<&str> = Vec::new();
    if let Some(n) = system["gpu_name"].as_str() {
        names.push(n);
    }
    if let Some(gpus) = system["gpus"].as_array() {
        names.extend(gpus.iter().filter_map(|g| g["name"].as_str()));
    }
    const PATTERNS: [&str; 11] = [
        "rtx 50", "blackwell", "gb10", "gb200", "gb300", "b100", "b200", "b300",
        "rtx spark", "dgx spark", "rtx pro 6000",
    ];
    names.iter().any(|name| {
        let lower = name.to_ascii_lowercase();
        PATTERNS.iter().any(|p| lower.contains(p))
    })
}

fn basalt_recommendations(
    system: Option<&serde_json::Value>,
    use_case: Option<&str>,
) -> Vec<serde_json::Value> {
    if use_case == Some("embedding") {
        return Vec::new();
    }
    let Some(system) = system else { return Vec::new() };
    if !basalt_blackwell_system(system) {
        return Vec::new();
    }
    let Some(vram) = system["gpu_vram_gb"].as_f64().filter(|v| *v > 0.0) else {
        return Vec::new();
    };
    let ram_avail = system["available_ram_gb"]
        .as_f64()
        .filter(|v| *v > 0.0)
        .or_else(|| system["total_ram_gb"].as_f64())
        .unwrap_or(0.0);
    let mut bandwidth = 0.0f64;
    if let Some(gpus) = system["gpus"].as_array() {
        for gpu in gpus {
            if let Some(bw) = gpu["memory_bandwidth_gbps"].as_f64() {
                bandwidth = bandwidth.max(bw);
            }
        }
    }
    let scale = if bandwidth > 0.0 { (bandwidth / 1792.0).clamp(0.05, 1.5) } else { 0.0 };
    let mut out = Vec::new();
    for model in BASALT_MODELS {
        if use_case == Some("multimodal") && !model.multimodal {
            continue;
        }
        let best = model
            .packs
            .iter()
            .filter(|p| {
                p.min_vram_gb <= vram + 0.5
                    && p.loaded_gb <= vram + ram_avail + 0.5
            })
            .max_by_key(|p| p.rank);
        let Some(pack) = best else { continue };
        let total_memory_gb = pack.loaded_gb;
        let memory_required_gb = total_memory_gb.min(vram);
        let offloaded_gb = (total_memory_gb - vram).max(0.0);
        let estimated_tps = if scale > 0.0 {
            pack.ref_tps.map(|tps| ((tps * scale) * 10.0).round() / 10.0)
        } else {
            None
        };
        let mut notes = vec![format!("Файл: {}.", pack.file)];
        if offloaded_gb > 0.5 {
            let part = if model.moe { "экспертов" } else { "весов" };
            notes.push(format!("Часть {part} (~{:.1} GB) выгружается в RAM.", offloaded_gb));
        }
        if estimated_tps.is_some() {
            notes.push(if offloaded_gb > 0.5 {
                "Оценка tok/s по ПСП GPU от замеров Basalt на RTX 5090; часть весов в RAM, реальная скорость может быть ниже.".into()
            } else {
                "Оценка tok/s по ПСП GPU от замеров Basalt на RTX 5090, не замер на этой машине.".into()
            });
        }
        notes.push("Движок Basalt (CUDA/Blackwell): NVFP4/STQ, драфтеры DFlash 2/MTP.".into());
        let fit_level = if vram + 0.5 >= pack.min_vram_gb + 1.0 { "Perfect" } else { "Good" };
        out.push(serde_json::json!({
            "name": format!("{}: {}", model.name, pack.quant),
            "provider": "Basalt",
            "parameter_count": model.param_count,
            "params_b": model.params_b,
            "context_length": pack.context,
            "usable_context": pack.context,
            "fit_level": fit_level,
            "fit_label": fit_level,
            "score": null,
            "estimated_tps": estimated_tps,
            "runtime": "Basalt",
            "runtime_label": "Basalt",
            "best_quant": pack.quant,
            "quantization": pack.quant,
            "format": "basalt",
            "is_moe": model.moe,
            "disk_size_gb": (pack.weights_gb * 100.0).round() / 100.0,
            "memory_required_gb": (memory_required_gb * 100.0).round() / 100.0,
            "memory_available_gb": ((vram + ram_avail) * 100.0).round() / 100.0,
            "moe_offloaded_gb": if model.moe { Some((offloaded_gb * 100.0).round() / 100.0) } else { None },
            "total_memory_gb": (total_memory_gb * 100.0).round() / 100.0,
            "notes": notes,
        }));
    }
    out
}

#[tauri::command]
async fn get_model_recommendations(
    limit: Option<u32>,
    use_case: Option<String>,
    min_fit: Option<String>,
) -> Result<serde_json::Value, String> {
    let args = llmfit_recommend_args(limit, use_case.as_deref(), min_fit.as_deref())?;
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut result = run_llmfit_json(&refs).await?;
    let basalt = basalt_recommendations(result.get("system"), use_case.as_deref());
    if !basalt.is_empty() {
        if let Some(models) = result.get_mut("models").and_then(|v| v.as_array_mut()) {
            models.splice(0..0, basalt);
        } else if result.is_object() {
            result["models"] = serde_json::Value::Array(basalt);
        }
    }
    Ok(result)
}

fn parse_git_credential_password(output: &str) -> Option<String> {
    output
        .lines()
        .find_map(|line| line.strip_prefix("password="))
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(str::to_string)
}

/// Token sources, in order: env, gh CLI, cached git credential (GCM/cache).
async fn resolve_github_token() -> Option<String> {
    for key in ["GH_TOKEN", "GITHUB_TOKEN"] {
        if let Ok(value) = std::env::var(key) {
            let token = value.trim();
            if !token.is_empty() {
                return Some(token.to_string());
            }
        }
    }
    if let Some(out) = run_hidden_capture("gh", &["auth", "token"], None, Duration::from_secs(5), &[]).await {
        if let Some(token) = out.lines().map(str::trim).find(|l| !l.is_empty()) {
            return Some(token.to_string());
        }
    }
    let out = run_hidden_capture(
        "git",
        &["credential", "fill"],
        Some("protocol=https\nhost=github.com\n\n"),
        Duration::from_secs(6),
        &[("GIT_TERMINAL_PROMPT", "0"), ("GCM_INTERACTIVE", "never")],
    )
    .await?;
    parse_git_credential_password(&out)
}

async fn create_issue_via_token(title: &str, body: &str) -> Option<String> {
    let token = resolve_github_token().await?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .ok()?;
    let resp = client
        .post(format!("https://api.github.com/repos/{}/issues", BUG_REPORT_REPO))
        .header("Authorization", format!("Bearer {}", token))
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", format!("basalt-manager/{}", env!("CARGO_PKG_VERSION")))
        .json(&serde_json::json!({ "title": title, "body": body, "labels": ["bug"] }))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let value: serde_json::Value = resp.json().await.ok()?;
    value
        .get("html_url")
        .and_then(|v| v.as_str())
        .map(str::to_string)
}

async fn post_issue_to_relay(
    url: &str,
    key: &str,
    title: &str,
    body: &str,
) -> Option<String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent(format!("basalt-manager/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .ok()?;
    let mut req = client.post(url).json(&serde_json::json!({
        "title": title,
        "body": body,
        "app_version": env!("CARGO_PKG_VERSION"),
    }));
    if !key.is_empty() {
        req = req.header("X-Report-Key", key);
    }
    let resp = req.send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let value: serde_json::Value = resp.json().await.ok()?;
    value
        .get("issue_url")
        .and_then(|v| v.as_str())
        .map(str::to_string)
}

fn relay_report_config() -> Option<(&'static str, &'static str)> {
    let url = option_env!("BASALT_REPORT_URL")?.trim();
    if url.is_empty() {
        return None;
    }
    Some((url, option_env!("BASALT_REPORT_KEY").unwrap_or("")))
}

async fn create_issue_remote(title: &str, body: &str) -> Option<String> {
    if let Some((url, key)) = relay_report_config() {
        if let Some(issue_url) = post_issue_to_relay(url, key, title, body).await {
            return Some(issue_url);
        }
    }
    if let Some(url) = create_issue_via_gh(title, body).await {
        return Some(url);
    }
    create_issue_via_token(title, body).await
}

struct BugReportBundle {
    report: serde_json::Value,
    markdown: String,
    title: String,
    timestamp_ms: u64,
}

async fn collect_bug_report(
    state: &AppState,
    comment: Option<String>,
) -> Result<BugReportBundle, String> {
    let logger = state.logger();
    let (effective, view, api_key) = {
        let mut store = state.settings.lock().unwrap();
        let events = Events::noop();
        if store.migration_error.is_some() {
            let _ = store.attempt_migration(&logger, &events);
        }
        (
            store.effective_config(&serde_json::json!({})),
            store.settings_view(),
            store.api_key.clone(),
        )
    };
    let mut secrets = state.secrets.read().unwrap().clone();
    for value in secrets_from_effective(&effective)
        .into_iter()
        .chain(api_key)
    {
        if !secrets.contains(&value) {
            secrets.push(value);
        }
    }

    let (saved_url, spawned, uptime, pid, last_error) = {
        let b = state.basalt.lock().unwrap();
        let (spawned, uptime) = basalt_status_snapshot(&b);
        (
            b.url.clone(),
            spawned,
            uptime,
            b.child.as_ref().and_then(|c| c.id()),
            b.last_error.clone(),
        )
    };
    let url = status_url(saved_url.as_deref(), &effective);
    let selected_model = effective
        .get("selected_model")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let health_ok = basalt_health_ok(&url).await;
    let server = build_server_info(
        spawned,
        health_ok,
        pid,
        uptime,
        url,
        selected_model,
        last_error,
    );
    let tunnel = {
        let mut t = state.tunnel.lock().unwrap();
        tunnel_state_json(&mut t)
    };
    let logs = serde_json::to_value(state.logs.lock().unwrap().since(None))
        .unwrap_or_else(|_| serde_json::json!([]));
    let timestamp_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let comment = redact_log_line(comment.unwrap_or_default().trim(), &secrets);
    let report = redact_json(
        &serde_json::json!({
            "schema": 1,
            "app_version": env!("CARGO_PKG_VERSION"),
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "timestamp_ms": timestamp_ms,
            "comment": comment,
            "settings": view,
            "server": server,
            "tunnel": tunnel,
            "logs": logs,
        }),
        &secrets,
    );
    let markdown = bug_report_markdown(&report);
    let title = bug_report_title(&comment);
    Ok(BugReportBundle {
        report,
        markdown,
        title,
        timestamp_ms,
    })
}

async fn auto_submit_bug_report(app: AppHandle, key: String, context: String) {
    if !auto_report_begin(&key) {
        return;
    }
    let _reset = AutoReportReset;
    let bundle = {
        let state = app.state::<AppState>();
        match collect_bug_report(&state, Some(context)).await {
            Ok(bundle) => bundle,
            Err(_) => return,
        }
    };
    let saved = save_bug_report(&bundle.report, bundle.timestamp_ms);
    let logger = app.state::<AppState>().logger();
    if let Some(url) = create_issue_remote(&bundle.title, &bundle.markdown).await {
        logger.app("app", format!("Автоотчёт отправлен: {}", url));
        return;
    }
    match saved {
        Ok(path) => logger.app(
            "app",
            format!("Автоотчёт сохранён локально: {}", path.display()),
        ),
        Err(e) => logger.app("stderr", format!("Автоотчёт не сохранён: {}", e)),
    }
}

fn spawn_auto_report(app: &AppHandle, key: &str, context: String) {
    let app = app.clone();
    let key = key.to_string();
    tokio::spawn(async move {
        auto_submit_bug_report(app, key, context).await;
    });
}

/// Collects redacted logs, settings, launch/server/tunnel state and submits
/// them: via `gh issue create`/GitHub API if available, else saves a local
/// JSON, copies the Markdown (UI) and opens a prefilled new-issue page.
#[tauri::command]
async fn submit_bug_report(
    state: State<'_, AppState>,
    comment: Option<String>,
) -> Result<serde_json::Value, String> {
    let bundle = collect_bug_report(&state, comment).await?;
    let (file, file_error) = match save_bug_report(&bundle.report, bundle.timestamp_ms) {
        Ok(path) => (Some(path.to_string_lossy().into_owned()), None),
        Err(e) => (None, Some(e)),
    };

    if let Some(issue_url) = create_issue_remote(&bundle.title, &bundle.markdown).await {
        return Ok(serde_json::json!({
            "mode": "issue",
            "issue_url": issue_url,
            "github_url": issue_url,
            "opened": true,
            "file": file,
            "file_error": file_error,
            "markdown": bundle.markdown,
        }));
    }

    let github_url = github_issue_url(&bundle.title, &bundle.markdown);
    let (opened, open_error) = match open_url_in_browser(&github_url) {
        Ok(()) => (true, None),
        Err(e) => (false, Some(e)),
    };
    Ok(serde_json::json!({
        "mode": "browser",
        "issue_url": serde_json::Value::Null,
        "github_url": github_url,
        "opened": opened,
        "open_error": open_error,
        "file": file,
        "file_error": file_error,
        "markdown": bundle.markdown,
    }))
}

// ==================== api-key file & PATH helpers ====================

fn api_key_file_name(pid: u32) -> String {
    format!("api-key.{}", pid)
}

fn run_api_key_path_in(base: &Path, pid: u32) -> PathBuf {
    base.join("basalt-manager").join("run").join(api_key_file_name(pid))
}

fn api_key_run_path() -> Option<PathBuf> {
    dirs::config_dir().map(|base| run_api_key_path_in(&base, std::process::id()))
}

fn remove_key_file(path: Option<&Path>) {
    if let Some(p) = path {
        let _ = std::fs::remove_file(p);
    }
}

/// Take the stored key file path and remove the file (Stop/tray/exhaustion).
fn take_and_cleanup_key_file(basalt: &mut BasaltState) {
    let key_file = basalt.key_file.take();
    remove_key_file(key_file.as_deref());
}

fn clear_secrets(secrets: &RwLock<Vec<String>>) {
    secrets.write().unwrap().clear();
}

fn ensure_private_dir(dir: &Path) {
    let _ = std::fs::create_dir_all(dir);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    }
}

/// Atomic write via tmp 0600 + sync + rename + set_permissions 0600; run and
/// config directories 0700 on Unix (best effort). `set_perms` is injected for tests.
fn write_api_key_file_with<F>(path: &Path, key: &str, set_perms: F) -> Result<(), String>
where
    F: Fn(&Path) -> std::io::Result<()>,
{
    let run_dir = path
        .parent()
        .ok_or_else(|| format!("Неверный путь файла ключа: {}", path.display()))?;
    if let Some(config_dir) = run_dir.parent() {
        ensure_private_dir(config_dir);
    }
    ensure_private_dir(run_dir);
    let tmp = write_tmp_secret(run_dir, format!("{}\n", key).as_bytes(), |_| Ok(()))?;
    if cfg!(windows) {
        let _ = std::fs::remove_file(path);
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("Не удалось записать {}: {}", path.display(), e));
    }
    if let Err(e) = set_perms(path) {
        let _ = std::fs::remove_file(path);
        return Err(format!("Не удалось выставить права {}: {}", path.display(), e));
    }
    Ok(())
}

fn write_api_key_file(path: &Path, key: &str) -> Result<(), String> {
    write_api_key_file_with(path, key, |p| {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o600))
        }
        #[cfg(not(unix))]
        {
            let _ = p;
            Ok(())
        }
    })
}

#[cfg(target_os = "linux")]
fn is_pid_alive(pid: u32) -> bool {
    pid != 0 && Path::new(&format!("/proc/{}", pid)).exists()
}

#[cfg(all(unix, not(target_os = "linux")))]
fn is_pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    let mut cmd = std::process::Command::new("kill");
    hide_console_window(&mut cmd);
    cmd.args(["-0", &pid.to_string()])
        .status()
        .map(|s| s.success())
        .unwrap_or(true)
}

#[cfg(windows)]
fn is_pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    let mut cmd = std::process::Command::new("tasklist");
    hide_console_window(&mut cmd);
    cmd.args(["/FI", &format!("PID eq {}", pid), "/NH"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).contains(&pid.to_string()))
        .unwrap_or(true)
}

/// Remove `api-key.<pid>` only when mtime is older than 24h, pid is not the
/// current one, and the pid is not alive.
fn cleanup_stale_key_files(run_dir: &Path, now: SystemTime, current_pid: u32) {
    let Ok(entries) = std::fs::read_dir(run_dir) else { return };
    for entry in entries.flatten() {
        let fname = entry.file_name();
        let Some(fname) = fname.to_str() else { continue };
        let Some(pid_str) = fname.strip_prefix("api-key.") else { continue };
        if pid_str.is_empty() || !pid_str.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let Ok(pid) = pid_str.parse::<u32>() else { continue };
        if pid == current_pid {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        let Ok(modified) = meta.modified() else { continue };
        let Ok(age) = now.duration_since(modified) else { continue };
        if age <= Duration::from_secs(24 * 3600) {
            continue;
        }
        if is_pid_alive(pid) {
            continue;
        }
        let _ = std::fs::remove_file(entry.path());
    }
}

fn path_list_separator() -> char {
    if cfg!(windows) { ';' } else { ':' }
}

/// Relative tails that lead from a picked folder to the nvidia cu13 DLL dir.
const ENV_DLL_TAILS: &[&str] = &[
    ".venv/Lib/site-packages/nvidia/cu13/bin/x86_64",
    "venv/Lib/site-packages/nvidia/cu13/bin/x86_64",
    "Lib/site-packages/nvidia/cu13/bin/x86_64",
    "site-packages/nvidia/cu13/bin/x86_64",
    "nvidia/cu13/bin/x86_64",
    "cu13/bin/x86_64",
    "bin/x86_64",
    "x86_64",
];

fn env_dll_dir_missing(dir: &Path) -> Vec<&'static str> {
    ENV_DLL_NAMES
        .iter()
        .copied()
        .filter(|name| !dir.join(name).is_file())
        .collect()
}

fn env_dll_dir_has_dll(dir: &Path) -> bool {
    env_dll_dir_missing(dir).is_empty()
}

/// Find the nvidia cu13 DLL dir from any folder the owner picked (basalt root,
/// .venv, site-packages, nvidia, x86_64 itself). Prefers a dir with the DLL.
fn find_env_dll_dir(picked: &Path) -> Option<PathBuf> {
    if !picked.is_dir() {
        return None;
    }
    if env_dll_dir_has_dll(picked) {
        return Some(picked.to_path_buf());
    }
    let mut fallback: Option<PathBuf> = None;
    for ancestor in picked.ancestors().take(4) {
        for tail in ENV_DLL_TAILS {
            let mut cand = ancestor.to_path_buf();
            for seg in tail.split('/') {
                cand.push(seg);
            }
            if !cand.is_dir() {
                continue;
            }
            if env_dll_dir_has_dll(&cand) {
                return Some(cand);
            }
            if fallback.is_none() {
                fallback = Some(cand);
            }
        }
    }
    fallback
}

fn normalize_env_dir(raw: &str) -> String {
    match find_env_dll_dir(Path::new(raw)) {
        Some(found) if found != Path::new(raw) => found.to_string_lossy().into_owned(),
        _ => raw.to_string(),
    }
}

#[tauri::command]
fn resolve_env_path_dir(dir: String) -> Result<serde_json::Value, String> {
    let picked = PathBuf::from(dir.trim());
    if !picked.is_dir() {
        return Err(format!("Папка не найдена: {}", picked.display()));
    }
    let resolved = find_env_dll_dir(&picked).map(|p| p.to_string_lossy().into_owned());
    Ok(serde_json::json!({ "resolved": resolved }))
}

/// Configured PATH entries: split by `sep`, trimmed, empty dropped, and a
/// picked ancestor folder resolved to the nvidia cu13 DLL dir inside it.
fn configured_env_paths(configured: &str, sep: char) -> Vec<String> {
    configured
        .split(sep)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(normalize_env_dir)
        .collect()
}

/// Prepend configured PATH entries to the inherited PATH (split by the real
/// OS via split_paths), joined with `sep`.
fn merge_env_path(existing: &OsStr, configured: &str, sep: char) -> Option<OsString> {
    let mut all = configured_env_paths(configured, sep);
    if all.is_empty() {
        return None;
    }
    for p in std::env::split_paths(existing) {
        let s = p.to_string_lossy();
        if !s.is_empty() {
            all.push(s.into_owned());
        }
    }
    Some(OsString::from(all.join(&sep.to_string())))
}

/// Fail loud before spawn when the configured DLL directory does not exist:
/// basalt.exe otherwise dies with an OS dialog about a missing DLL.
fn validate_env_prefix_dirs(prefix: &[String]) -> Result<(), String> {
    for dir in prefix {
        // `%VAR%` entries are expanded only by the Windows shell, not by Rust.
        if dir.contains('%') {
            continue;
        }
        if !Path::new(dir).is_dir() {
            return Err(format!(
                "Каталог из PATH-префикса (basalt_env_path) не существует: {}. Укажите каталог с DLL, на Windows это <папка basalt>\\.venv\\Lib\\site-packages\\nvidia\\cu13\\bin\\x86_64",
                dir
            ));
        }
    }
    Ok(())
}

const ENV_DLL_NAMES: &[&str] = &["cublas64_13.dll", "cublasLt64_13.dll"];

fn env_prefix_contains_dll(prefix: &[String]) -> bool {
    prefix
        .iter()
        .filter(|dir| !dir.contains('%'))
        .any(|dir| env_dll_dir_has_dll(Path::new(dir)))
}

/// On Windows basalt.exe dies with a bare missing-DLL dialog when the
/// configured PATH prefix exists but holds no cu13 libraries; fail before spawn.
fn validate_env_dll_present(prefix: &[String]) -> Result<(), String> {
    // `%VAR%` entries are expanded only by the Windows shell; cannot inspect.
    if prefix.is_empty() || prefix.iter().any(|d| d.contains('%')) || env_prefix_contains_dll(prefix) {
        return Ok(());
    }
    let missing = prefix
        .iter()
        .find(|dir| !dir.contains('%'))
        .map(|dir| env_dll_dir_missing(Path::new(dir)))
        .unwrap_or_else(|| ENV_DLL_NAMES.to_vec());
    Err(format!(
        "В PATH-префиксе (basalt_env_path) нет {}: Basalt не найдёт DLL. Укажите каталог <папка basalt>\\.venv\\Lib\\site-packages\\nvidia\\cu13\\bin\\x86_64 или выберите папку basalt в поле PATH-префикса",
        missing.join(" и ")
    ))
}


// ==================== Settings (app config) ====================

fn config_path() -> Result<std::path::PathBuf, String> {
    dirs::config_dir()
        .ok_or_else(|| "Could not find config directory".to_string())
        .map(|d| d.join("basalt-manager").join("config.json"))
}

fn secret_path_for_config(config_path: &Path) -> PathBuf {
    config_path
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("secrets")
        .join("api_key")
}

/// File-level ops for secret replacement/clear; tests inject failures here.
struct SecretOps<'a> {
    rename: &'a dyn Fn(&Path, &Path) -> std::io::Result<()>,
    remove: &'a dyn Fn(&Path) -> std::io::Result<()>,
    set_perms: &'a dyn Fn(&Path) -> std::io::Result<()>,
    write_config: &'a dyn Fn(&Path, &serde_json::Value) -> Result<(), String>,
}

/// Write a secret tmp file (same dir) with sync + injected perms before rename.
fn write_tmp_secret<F>(dir: &Path, data: &[u8], perms_fn: F) -> Result<PathBuf, String>
where
    F: Fn(&Path) -> std::io::Result<()>,
{
    ensure_private_dir(dir);
    let tmp = dir.join(format!("api_key.tmp.{}", unix_nanos()));
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts
        .open(&tmp)
        .map_err(|e| format!("Не удалось создать {}: {}", tmp.display(), e))?;
    let write_result = (|| -> Result<(), String> {
        std::io::Write::write_all(&mut f, data)
            .map_err(|e| format!("Не удалось записать {}: {}", tmp.display(), e))?;
        f.sync_all()
            .map_err(|e| format!("Не удалось сбросить {}: {}", tmp.display(), e))?;
        Ok(())
    })();
    drop(f);
    if let Err(e) = write_result {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    if let Err(e) = perms_fn(&tmp) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("Не удалось выставить права {}: {}", tmp.display(), e));
    }
    Ok(tmp)
}

fn secret_old_entries(secret_path: &Path) -> Vec<PathBuf> {
    let Some(dir) = secret_path.parent() else { return vec![] };
    let Some(name) = secret_path.file_name().and_then(|n| n.to_str()) else { return vec![] };
    let prefix = format!("{}.old.", name);
    let Ok(entries) = std::fs::read_dir(dir) else { return vec![] };
    let mut out = vec![];
    for entry in entries.flatten() {
        let fname = entry.file_name();
        let Some(fname) = fname.to_str() else { continue };
        let Some(suffix) = fname.strip_prefix(&prefix) else { continue };
        if suffix.is_empty() || !suffix.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        out.push(entry.path());
    }
    out
}

fn read_secret_file(path: &Path) -> Option<String> {
    let content = std::fs::read_to_string(path).ok()?;
    let trimmed = content.trim_end_matches(['\r', '\n']);
    if trimmed.trim().is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn old_suffix_num(path: &Path) -> u128 {
    path.file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.rsplit_once(".old."))
        .and_then(|(_, s)| s.parse::<u128>().ok())
        .unwrap_or(0)
}

/// Startup secret recovery: restore a valid `.old` only when active is
/// missing/empty; remove stale `.old` only when active is nonempty.
fn recover_secret_files(secret_path: &Path, logger: &Logger) -> Option<String> {
    let mut active = read_secret_file(secret_path);
    let mut olds = secret_old_entries(secret_path);
    olds.sort_by(|a, b| old_suffix_num(a).cmp(&old_suffix_num(b)).then_with(|| a.as_os_str().cmp(b.as_os_str())));
    if active.is_none() {
        let valid: Vec<PathBuf> = olds.iter().filter(|p| read_secret_file(p).is_some()).cloned().collect();
        if let Some(newest) = valid.last().cloned() {
            if secret_path.exists() {
                let _ = std::fs::remove_file(secret_path);
            }
            match std::fs::rename(&newest, secret_path) {
                Ok(()) => {
                    active = read_secret_file(secret_path).or_else(|| read_secret_file(&newest));
                    if active.is_some() {
                        olds.retain(|p| p != &newest);
                    } else {
                        logger.app("stderr", format!("Файл старого ключа не восстановлен: {}", newest.display()));
                        return None;
                    }
                }
                Err(e) => {
                    logger.app("stderr", format!("Не удалось восстановить {}: {}", secret_path.display(), e));
                    return None;
                }
            }
        } else {
            for old in &olds {
                logger.app("stderr", format!("Файл старого ключа оставлен: {}", old.display()));
            }
            return None;
        }
    }
    if active.is_some() {
        for old in olds {
            if let Err(e) = std::fs::remove_file(&old) {
                logger.app("stderr", format!("Не удалось удалить старый файл ключа {}: {}", old.display(), e));
            }
        }
    }
    active
}

fn replace_secret_file_with(
    ops: &SecretOps,
    secret_path: &Path,
    key: &str,
    config_path: &Path,
    config: &serde_json::Value,
    logger: &Logger,
) -> Result<(), String> {
    let dir = secret_path
        .parent()
        .ok_or_else(|| format!("Неверный путь файла ключа: {}", secret_path.display()))?;
    let filename = secret_path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| format!("Неверный путь файла ключа: {}", secret_path.display()))?;
    ensure_private_dir(dir);
    if let Some(parent) = dir.parent() {
        ensure_private_dir(parent);
    }
    let tmp = write_tmp_secret(dir, format!("{}\n", key).as_bytes(), |p| (ops.set_perms)(p))?;
    let old_path = dir.join(format!("{}.old.{}", filename, unix_nanos()));
    let had_active = secret_path.exists();
    let mut rotated = false;
    if had_active {
        if let Err(e) = (ops.rename)(secret_path, &old_path) {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("Не удалось заменить файл ключа {}: {}", secret_path.display(), e));
        }
        rotated = true;
    }
    if let Err(e) = (ops.rename)(&tmp, secret_path) {
        if rotated {
            let _ = (ops.rename)(&old_path, secret_path);
        }
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("Не удалось записать файл ключа {}: {}", secret_path.display(), e));
    }
    if let Err(e) = (ops.write_config)(config_path, config) {
        let _ = (ops.remove)(secret_path);
        if rotated {
            let _ = (ops.rename)(&old_path, secret_path);
        }
        return Err(e);
    }
    if rotated {
        if let Err(e) = (ops.remove)(&old_path) {
            logger.app(
                "stderr",
                format!("Не удалось удалить старый файл ключа {}: {}", old_path.display(), e),
            );
        }
    }
    Ok(())
}

/// Clear: write config without key, delete stale `.old`, then active.
fn clear_secret_file_with(
    ops: &SecretOps,
    secret_path: &Path,
    config_path: &Path,
    config: &serde_json::Value,
) -> Result<(), String> {
    (ops.write_config)(config_path, config)?;
    for old in secret_old_entries(secret_path) {
        if let Err(e) = (ops.remove)(&old) {
            return Err(format!("Не удалось удалить старый файл ключа {}: {}", old.display(), e));
        }
    }
    if secret_path.exists() {
        if let Err(e) = (ops.remove)(secret_path) {
            return Err(format!("Не удалось удалить файл ключа {}: {}", secret_path.display(), e));
        }
    }
    Ok(())
}

fn set_secret_perms(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Ok(())
    }
}

fn resolve_basalt_launch(config: &serde_json::Value) -> (String, Option<String>) {
    let exe = config.get("basalt_path").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).unwrap_or("basalt-server").to_string();
    let dir = config.get("basalt_config_dir").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).map(String::from);
    (exe, dir)
}

struct ParsedArgs {
    args: Vec<String>,
    used_fallback: bool,
}

/// Tokenize extra args without shlex: POSIX semantics would eat Windows backslashes
/// and treat `#` as a comment. Double quotes group; backslash and `#` are ordinary;
/// `""` yields one empty token; an unclosed quote falls back to split_whitespace.
fn parse_extra_args(s: &str) -> ParsedArgs {
    let mut args: Vec<String> = vec![];
    let mut cur = String::new();
    let mut started = false;
    let mut in_quotes = false;
    for ch in s.chars() {
        match ch {
            '"' => {
                in_quotes = !in_quotes;
                started = true;
            }
            c if c.is_ascii_whitespace() && !in_quotes => {
                if started {
                    args.push(std::mem::take(&mut cur));
                    started = false;
                }
            }
            c => {
                cur.push(c);
                started = true;
            }
        }
    }
    if in_quotes {
        return ParsedArgs {
            args: s.split_whitespace().map(str::to_string).collect(),
            used_fallback: true,
        };
    }
    if started {
        args.push(cur);
    }
    ParsedArgs { args, used_fallback: false }
}

/// Kept as the single accessor used by tests and callers.
#[cfg(test)]
fn build_basalt_args(config: &serde_json::Value) -> Vec<String> {
    config
        .get("basalt_extra_args")
        .and_then(|v| v.as_str())
        .map(|s| parse_extra_args(s).args)
        .unwrap_or_default()
}

struct SpannedArg {
    value: String,
    start: usize,
    end: usize,
}

/// Same tokenizer as `parse_extra_args`, keeping byte spans in the source.
fn parse_extra_spans(s: &str) -> Result<Vec<SpannedArg>, String> {
    let mut args = vec![];
    let mut cur = String::new();
    let mut start: Option<usize> = None;
    let mut end = 0usize;
    let mut in_quotes = false;
    for (idx, ch) in s.char_indices() {
        match ch {
            '"' => {
                if start.is_none() {
                    start = Some(idx);
                }
                in_quotes = !in_quotes;
                end = idx + ch.len_utf8();
            }
            c if c.is_ascii_whitespace() && !in_quotes => {
                if let Some(st) = start.take() {
                    args.push(SpannedArg { value: std::mem::take(&mut cur), start: st, end });
                }
            }
            c => {
                if start.is_none() {
                    start = Some(idx);
                }
                cur.push(c);
                end = idx + c.len_utf8();
            }
        }
    }
    if in_quotes {
        return Err("Некорректные extra args: незакрытая кавычка".to_string());
    }
    if let Some(st) = start.take() {
        args.push(SpannedArg { value: cur, start: st, end });
    }
    Ok(args)
}

/// Remove manual `--api-key` tokens from extra args, deleting only their byte
/// spans (plus adjacent separators) so all other text stays byte-for-byte.
fn strip_manual_api_key(src: &str) -> Result<(String, Option<String>), String> {
    let args = parse_extra_spans(src)?;
    let mut removed = vec![false; args.len()];
    let mut value: Option<String> = None;
    let mut i = 0usize;
    while i < args.len() {
        let tok = &args[i];
        let mut mark: Option<(usize, usize, String)> = None;
        if tok.value == "--api-key" {
            if i + 1 >= args.len() {
                return Err("Некорректные extra args: у --api-key нет значения".to_string());
            }
            let next = &args[i + 1];
            if is_known_flag(&next.value) {
                return Err("Некорректные extra args: у --api-key нет значения".to_string());
            }
            let raw = &src[next.start..next.end];
            if next.value.is_empty()
                || raw.contains('"')
                || raw.chars().any(|c| c.is_ascii_whitespace())
            {
                return Err(
                    "Некорректные extra args: значение --api-key должно быть без кавычек и пробелов"
                        .to_string(),
                );
            }
            mark = Some((i, i + 1, next.value.clone()));
            i += 2;
        } else if let Some(rest) = tok.value.strip_prefix("--api-key=") {
            if rest.is_empty() {
                return Err("Некорректные extra args: у --api-key= нет значения".to_string());
            }
            let raw = &src[tok.start..tok.end];
            let raw_val = raw.strip_prefix("--api-key=").unwrap_or("");
            if raw_val.is_empty()
                || raw_val.contains('"')
                || raw_val.chars().any(|c| c.is_ascii_whitespace())
            {
                return Err(
                    "Некорректные extra args: значение --api-key должно быть без кавычек и пробелов"
                        .to_string(),
                );
            }
            mark = Some((i, i, rest.to_string()));
            i += 1;
        } else {
            i += 1;
        }
        if let Some((a, b, val)) = mark {
            if let Some(prev) = &value {
                if prev != &val {
                    return Err("Некорректные extra args: несколько разных значений --api-key".to_string());
                }
            } else {
                value = Some(val);
            }
            for flag in &mut removed[a..=b] {
                *flag = true;
            }
        }
    }
    let Some(val) = value else {
        return Ok((src.to_string(), None));
    };
    let mut out = String::new();
    let mut cursor = 0usize;
    let mut idx = 0usize;
    while idx < args.len() {
        if removed[idx] {
            let run_start = args[idx].start;
            let mut last = idx;
            while last + 1 < args.len() && removed[last + 1] {
                last += 1;
            }
            out.push_str(&src[cursor..run_start]);
            cursor = if last + 1 < args.len() {
                args[last + 1].start
            } else {
                src.len()
            };
            idx = last + 1;
        } else {
            idx += 1;
        }
    }
    out.push_str(&src[cursor..]);
    Ok((out.trim_end().to_string(), Some(val)))
}

struct LaunchConfig {
    exe: String,
    dir: Option<String>,
    args: Vec<String>,
    env_path: Option<OsString>,
    env_prefix: Vec<String>,
    used_fallback: bool,
    needs_api_key_file: bool,
    api_key: Option<String>,
    effective_config: Option<String>,
    ignored_manual_flags: Vec<String>,
}

fn config_field(config: &serde_json::Value, key: &str) -> Option<String> {
    config
        .get(key)
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn extra_tokens(config: &serde_json::Value) -> Vec<String> {
    config
        .get("basalt_extra_args")
        .and_then(|v| v.as_str())
        .map(|s| parse_extra_args(s).args)
        .unwrap_or_default()
}

fn manual_config_value(tokens: &[String]) -> Option<String> {
    let mut i = 0;
    while i < tokens.len() {
        let tok = &tokens[i];
        if tok == "--config" {
            if let Some(next) = tokens.get(i + 1) {
                if !next.starts_with('-') && !next.is_empty() {
                    return Some(next.clone());
                }
            }
        } else if let Some(v) = tok.strip_prefix("--config=") {
            if !v.is_empty() {
                return Some(v.to_string());
            }
        }
        i += 1;
    }
    None
}

/// Known CLI flag tokens. A value after `--api-key` may start with a single
/// dash (e.g. `-secret123`); only a known flag token stops it being the value.
fn is_known_flag(tok: &str) -> bool {
    tok.starts_with("--") || matches!(tok, "-N" | "-T" | "-p" | "-R" | "serve")
}

fn manual_api_key_value(tokens: &[String]) -> Option<String> {
    let mut i = 0;
    while i < tokens.len() {
        let tok = &tokens[i];
        if tok == "--api-key" {
            if let Some(next) = tokens.get(i + 1) {
                if !next.is_empty() && !is_known_flag(next) {
                    return Some(next.clone());
                }
            }
        } else if let Some(v) = tok.strip_prefix("--api-key=") {
            if !v.is_empty() {
                return Some(v.to_string());
            }
        }
        i += 1;
    }
    None
}

fn default_config_path(config: &serde_json::Value) -> Option<PathBuf> {
    let dir = config_field(config, "basalt_config_dir")?;
    let p = PathBuf::from(dir).join("basalt_config.json");
    if p.exists() { Some(p) } else { None }
}

/// Effective config: explicit field, else manual `--config` from extra args
/// (no default substitution), else existing `<basalt_config_dir>/basalt_config.json`.
fn effective_config_file(config: &serde_json::Value) -> Option<PathBuf> {
    if let Some(explicit) = config_field(config, "basalt_config_file") {
        return Some(PathBuf::from(explicit));
    }
    let tokens = extra_tokens(config);
    if let Some(manual) = manual_config_value(&tokens) {
        return Some(PathBuf::from(manual));
    }
    default_config_path(config)
}

fn mask_api_key_args(args: &[String]) -> (Vec<String>, bool) {
    let mut out = Vec::with_capacity(args.len());
    let mut redacted = false;
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a == "--api-key" {
            out.push(a.clone());
            if i + 1 < args.len() && !is_known_flag(&args[i + 1]) && !args[i + 1].is_empty() {
                out.push("[REDACTED]".to_string());
                redacted = true;
                i += 2;
                continue;
            }
        } else if a.starts_with("--api-key=") {
            out.push("--api-key=[REDACTED]".to_string());
            redacted = true;
        } else {
            out.push(a.clone());
        }
        i += 1;
    }
    (out, redacted)
}

/// `[REDACTED]` in the built display for manual `--api-key` forms.
fn display_args(args: &[String]) -> Vec<String> {
    mask_api_key_args(args).0
}

/// Keys from settings for log redaction: nonempty basalt_api_key plus any
/// manual `--api-key` value in extra args (both if both are present).
fn secrets_from_effective(config: &serde_json::Value) -> Vec<String> {
    let mut out = vec![];
    if let Some(field) = config
        .get("basalt_api_key")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
    {
        out.push(field.to_string());
    }
    if let Some(manual) = manual_api_key_value(&extra_tokens(config)) {
        if !out.contains(&manual) {
            out.push(manual);
        }
    }
    out
}

fn set_secrets_from_effective(secrets: &RwLock<Vec<String>>, config: &serde_json::Value) {
    *secrets.write().unwrap() = secrets_from_effective(config);
}

/// The one source of truth for preview AND spawn.
fn launch_config(config: &serde_json::Value) -> LaunchConfig {
    let (exe, dir) = resolve_basalt_launch(config);
    let parsed = config
        .get("basalt_extra_args")
        .and_then(|v| v.as_str())
        .map(parse_extra_args)
        .unwrap_or(ParsedArgs { args: vec![], used_fallback: false });
    let tokens = parsed.args.clone();

    let explicit = config_field(config, "basalt_config_file");
    let manual_config = manual_config_value(&tokens);
    let default_config = default_config_path(config);
    let effective = effective_config_file(config).map(|p| p.to_string_lossy().into_owned());
    let field_key = config
        .get("basalt_api_key")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string);
    let want_key = field_key.is_some();
    let structural_serve = effective.is_some() || want_key;

    // Strip manual flags by tokens AFTER parse_extra_args (quotes already removed).
    let mut extra: Vec<String> = vec![];
    let mut ignored_manual_flags: Vec<String> = vec![];
    let mut i = 0;
    while i < tokens.len() {
        let tok = &tokens[i];
        let has_value_next = tokens.get(i + 1).map(|n| !n.starts_with('-')).unwrap_or(false);
        if explicit.is_some() && tok == "--config" {
            ignored_manual_flags.push("--config".to_string());
            i += if has_value_next { 2 } else { 1 };
            continue;
        }
        if explicit.is_some() && tok.starts_with("--config=") {
            ignored_manual_flags.push("--config".to_string());
            i += 1;
            continue;
        }
        if want_key && (tok == "--api-key" || tok == "--api-key-file") {
            ignored_manual_flags.push(tok.clone());
            i += if has_value_next { 2 } else { 1 };
            continue;
        }
        if want_key && (tok.starts_with("--api-key=") || tok.starts_with("--api-key-file=")) {
            ignored_manual_flags.push(if tok.starts_with("--api-key-file=") {
                "--api-key-file".to_string()
            } else {
                "--api-key".to_string()
            });
            i += 1;
            continue;
        }
        extra.push(tok.clone());
        i += 1;
    }
    // Leading `serve` is stripped ONLY when structural serve is added; legacy keeps it.
    if structural_serve && extra.first().map(|s| s.as_str()) == Some("serve") {
        extra.remove(0);
    }

    let mut args: Vec<String> = vec![];
    if structural_serve {
        args.push("serve".to_string());
    }
    if let Some(e) = &explicit {
        args.push("--config".to_string());
        args.push(e.clone());
    } else if manual_config.is_none() {
        if let Some(p) = &default_config {
            args.push("--config".to_string());
            args.push(p.to_string_lossy().into_owned());
        }
    }
    if want_key {
        if let Some(p) = api_key_run_path() {
            args.push("--api-key-file".to_string());
            args.push(p.to_string_lossy().into_owned());
        }
    }
    args.extend(extra);

    let env_cfg = config
        .get("basalt_env_path")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let sep = path_list_separator();
    let env_prefix = configured_env_paths(env_cfg, sep);
    let existing_path = std::env::var_os("PATH").unwrap_or_default();
    let env_path = merge_env_path(&existing_path, env_cfg, sep);

    let api_key = field_key.or_else(|| manual_api_key_value(&tokens));

    LaunchConfig {
        exe,
        dir,
        args,
        env_path,
        env_prefix,
        used_fallback: parsed.used_fallback,
        needs_api_key_file: want_key,
        api_key,
        effective_config: effective,
        ignored_manual_flags,
    }
}

fn reject_launch_model_args(lc: &LaunchConfig) -> Result<(), String> {
    if lc.effective_config.is_none() {
        return Ok(());
    }
    for a in &lc.args {
        if a == "--model" || a.starts_with("--model=") || a == "--alias" || a.starts_with("--alias=") {
            return Err(format!(
                "При использовании конфига Basalt ключи --model и --alias запрещены (найдено: {})",
                a
            ));
        }
    }
    Ok(())
}

#[derive(Serialize, Clone)]
pub struct LaunchPreview {
    pub exe: String,
    pub dir: Option<String>,
    pub args: Vec<String>,
    pub display: String,
    pub used_fallback: bool,
    pub redacted: bool,
    pub effective_config: Option<String>,
    pub ignored_manual_flags: Vec<String>,
}

fn quote_segment(s: &str) -> String {
    if s.is_empty() || s.contains(' ') || s.contains('"') {
        // Backslash is left alone so Windows paths stay readable; launch uses no shell.
        format!("\"{}\"", s.replace('"', "\\\""))
    } else {
        s.to_string()
    }
}

/// exe and cwd are always quoted: the spec's acceptance example shows
/// `cd "/cfg" && "/opt/basalt" ...`; args are quoted only when needed.
fn quote_always(s: &str) -> String {
    format!("\"{}\"", s.replace('"', "\\\""))
}

fn render_display(lc: &LaunchConfig) -> String {
    let exe = quote_always(&lc.exe);
    let args = display_args(&lc.args);
    let cmd = if args.is_empty() {
        exe
    } else {
        format!("{} {}", exe, args.iter().map(|a| quote_segment(a)).collect::<Vec<_>>().join(" "))
    };
    let cmd = match lc.dir.as_deref().filter(|d| !d.is_empty()) {
        Some(dir) => format!("cd {} && {}", quote_always(dir), cmd),
        None => cmd,
    };
    if lc.env_prefix.is_empty() {
        return cmd;
    }
    let sep = path_list_separator();
    let prefix = lc.env_prefix.join(&sep.to_string());
    if cfg!(windows) {
        format!("$env:PATH=\"{}{}$env:PATH\"; {}", prefix, sep, cmd)
    } else {
        format!("PATH=\"{}{}$PATH\" {}", prefix, sep, cmd)
    }
}

#[tauri::command]
fn preview_basalt_launch(state: State<'_, AppState>, config: serde_json::Value) -> Result<LaunchPreview, String> {
    let effective = state.settings.lock().unwrap().effective_config(&config);
    preview_basalt_effective(&effective)
}

fn preview_basalt_effective(config: &serde_json::Value) -> Result<LaunchPreview, String> {
    let lc = launch_config(config);
    reject_launch_model_args(&lc)?;
    let (masked_args, redacted) = mask_api_key_args(&lc.args);
    let display = render_display(&lc);
    Ok(LaunchPreview {
        exe: lc.exe,
        dir: lc.dir,
        args: masked_args,
        display,
        used_fallback: lc.used_fallback,
        redacted,
        effective_config: lc.effective_config,
        ignored_manual_flags: lc.ignored_manual_flags,
    })
}

fn config_file_corrupted(path: &Path) -> Option<String> {
    if !path.exists() {
        return None;
    }
    let existing = std::fs::read_to_string(path).ok()?;
    serde_json::from_str::<serde_json::Value>(&existing).err().map(|e| e.to_string())
}

/// Back up an unparseable config.json and emit config-corrupted before writing.
fn write_config_checked(path: &Path, config: &serde_json::Value, logger: &Logger, events: &Events) -> Result<(), String> {
    if let Some(e) = config_file_corrupted(path) {
        let bak = path.with_extension("json.bak");
        let _ = std::fs::copy(path, &bak);
        logger.app("stderr", format!("save_settings: corrupted config {}: {}", path.display(), e));
        events.emit(
            "config-corrupted",
            serde_json::json!(format!(
                "Конфиг повреждён: {}. Резервная копия: {}",
                path.display(),
                bak.display()
            )),
        );
    }
    save_config_in(path, config)
}

fn save_config_in(path: &Path, config: &serde_json::Value) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("Неверный путь конфига: {}", path.display()))?;
    ensure_private_dir(parent);
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| format!("Неверный путь конфига: {}", path.display()))?;
    let tmp = parent.join(format!("{}.tmp.{}", name, std::process::id()));
    let json = serde_json::to_string_pretty(config).unwrap();
    let write_result = (|| -> Result<(), String> {
        let mut opts = std::fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts
            .open(&tmp)
            .map_err(|e| format!("Не удалось создать {}: {}", tmp.display(), e))?;
        std::io::Write::write_all(&mut f, json.as_bytes())
            .map_err(|e| format!("Failed to write config: {}", e))?;
        f.sync_all()
            .map_err(|e| format!("Не удалось сбросить {}: {}", tmp.display(), e))?;
        Ok(())
    })();
    if let Err(e) = write_result {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    commit_config_replacement(&tmp, path, cfg!(windows))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
            .map_err(|e| format!("Не удалось выставить права {}: {}", path.display(), e))?;
    }
    Ok(())
}

/// Windows cannot rename over an existing file: two-phase swap only when dest
/// exists. A missing dest (first Save) is a plain rename.
fn commit_config_replacement(tmp: &Path, path: &Path, windows: bool) -> Result<(), String> {
    if windows && path.exists() {
        two_phase_rename(tmp, path)
    } else {
        std::fs::rename(tmp, path).map_err(|e| {
            let _ = std::fs::remove_file(tmp);
            format!("Не удалось записать {}: {}", path.display(), e)
        })
    }
}

// ==================== Basalt config file (basalt_config.json) ====================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ConfigStamp {
    pub mtime_ms: u64,
    pub size: u64,
}

#[derive(Debug, Serialize, Clone)]
pub struct BasaltConfigFile {
    pub path: String,
    pub value: serde_json::Value,
    pub stamp: ConfigStamp,
}

fn file_stamp(path: &Path) -> Result<ConfigStamp, String> {
    let md = std::fs::metadata(path)
        .map_err(|e| format!("Не удалось прочитать {}: {}", path.display(), e))?;
    let mtime_ms = md
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    Ok(ConfigStamp { mtime_ms, size: md.len() })
}

fn unix_nanos() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
}

/// N-06: restore a leftover `<path>.old.*` (Windows two-phase crash) BEFORE canonicalize,
/// otherwise canonicalize on a missing path fails and the restore is unreachable.
fn restore_old_file(path: &Path) -> Result<(), String> {
    if path.exists() {
        return Ok(());
    }
    let (Some(parent), Some(name)) = (path.parent(), path.file_name().and_then(|n| n.to_str())) else {
        return Ok(());
    };
    let prefix = format!("{}.old.", name);
    let Ok(entries) = std::fs::read_dir(parent) else {
        return Ok(());
    };
    let mut candidates: Vec<(SystemTime, String, PathBuf)> = vec![];
    for entry in entries.flatten() {
        let fname = entry.file_name();
        let Some(fname) = fname.to_str() else { continue };
        if !fname.starts_with(&prefix) {
            continue;
        }
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let mtime = entry.metadata().ok().and_then(|m| m.modified().ok()).unwrap_or(UNIX_EPOCH);
        candidates.push((mtime, fname.to_string(), p));
    }
    candidates.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.as_bytes().cmp(b.1.as_bytes())));
    if let Some((_, _, newest)) = candidates.pop() {
        std::fs::rename(&newest, path)
            .map_err(|e| format!("Не удалось восстановить {}: {}", path.display(), e))?;
    }
    Ok(())
}

fn json_leaf_type(v: &serde_json::Value) -> &'static str {
    match v {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "boolean",
        serde_json::Value::Number(_) => "number",
        serde_json::Value::String(_) => "string",
        serde_json::Value::Array(_) => "array",
        serde_json::Value::Object(_) => "object",
    }
}

/// Every original leaf must keep its JSON type (a number sent as a string is rejected).
fn check_types(path: &str, original: &serde_json::Value, new: &serde_json::Value) -> Result<(), String> {
    match (original, new) {
        (serde_json::Value::Object(a), serde_json::Value::Object(b)) => {
            for (k, v) in a {
                let child = if path.is_empty() { k.clone() } else { format!("{}.{}", path, k) };
                match b.get(k) {
                    Some(nv) => check_types(&child, v, nv)?,
                    None => return Err(format!("Отсутствует ключ: {}", child)),
                }
            }
            Ok(())
        }
        (serde_json::Value::Array(a), serde_json::Value::Array(b)) => {
            let shown = if path.is_empty() { "<root>" } else { path };
            if b.len() < a.len() {
                return Err(format!("Изменилось число элементов {}", shown));
            }
            for (i, (av, bv)) in a.iter().zip(b.iter()).enumerate() {
                check_types(&format!("{}[{}]", path, i), av, bv)?;
            }
            for (i, nv) in b.iter().enumerate().skip(a.len()) {
                if path == "models" {
                    let ok = matches!(nv, serde_json::Value::Object(m)
                        if m.get("model").and_then(|v| v.as_str()).map(|s| !s.trim().is_empty()).unwrap_or(false));
                    if !ok {
                        return Err(format!("Неверный элемент {}[{}]: нужен объект с непустым полем model", shown, i));
                    }
                } else {
                    let is_scalar = matches!(
                        nv,
                        serde_json::Value::String(_) | serde_json::Value::Number(_) | serde_json::Value::Bool(_)
                    );
                    if !is_scalar {
                        return Err(format!("Неверный тип добавленного элемента {}[{}]: {}", shown, i, json_leaf_type(nv)));
                    }
                    if let Some(first) = a.first() {
                        let expected = json_leaf_type(first);
                        let actual = json_leaf_type(nv);
                        if expected != actual {
                            return Err(format!(
                                "Неверный тип добавленного элемента {}[{}]: ожидалось {}, стало {}",
                                shown, i, expected, actual
                            ));
                        }
                    }
                }
            }
            Ok(())
        }
        _ => {
            let (ot, nt) = (json_leaf_type(original), json_leaf_type(new));
            if ot != nt {
                return Err(format!(
                    "Тип значения {} изменён: было {}, стало {}",
                    if path.is_empty() { "<root>" } else { path },
                    ot,
                    nt
                ));
            }
            Ok(())
        }
    }
}

/// `.bak` once per canonical path per session; an existing `.bak` is never overwritten.
fn backup_once(backups: &Mutex<HashSet<PathBuf>>, canonical: &Path) -> Result<(), String> {
    let mut set = backups.lock().unwrap();
    if set.contains(canonical) {
        return Ok(());
    }
    let name = canonical.file_name().and_then(|n| n.to_str()).unwrap_or("config.json");
    let mut bak = canonical.with_file_name(format!("{}.bak", name));
    if bak.exists() {
        bak = canonical.with_file_name(format!("{}.{}.bak", name, unix_nanos()));
    }
    std::fs::copy(canonical, &bak)
        .map_err(|e| format!("Не удалось создать резервную копию {}: {}", bak.display(), e))?;
    set.insert(canonical.to_path_buf());
    Ok(())
}

/// Windows cannot rename over an existing file: two-phase swap through a unique `.old`.
/// Always compiled so the .old lifecycle is testable on Linux too.
fn two_phase_rename(tmp: &Path, canonical: &Path) -> Result<(), String> {
    let name = canonical.file_name().and_then(|n| n.to_str()).unwrap_or("config.json");
    let parent = canonical.parent().ok_or_else(|| format!("Неверный путь: {}", canonical.display()))?;
    let old = parent.join(format!("{}.old.{}", name, unix_nanos()));
    if let Err(e) = std::fs::rename(canonical, &old) {
        let _ = std::fs::remove_file(tmp);
        return Err(format!("Не удалось записать {}: {}", canonical.display(), e));
    }
    if let Err(e) = std::fs::rename(tmp, canonical) {
        let _ = std::fs::rename(&old, canonical);
        let _ = std::fs::remove_file(tmp);
        return Err(format!("Не удалось записать {}: {}", canonical.display(), e));
    }
    // Best effort: a leftover .old is restored on the next read, not a Save failure.
    let _ = std::fs::remove_file(&old);
    Ok(())
}

fn write_basalt_config_core(
    backups: &Mutex<HashSet<PathBuf>>,
    path: String,
    value: serde_json::Value,
    stamp: ConfigStamp,
) -> Result<ConfigStamp, String> {
    if path.trim().is_empty() {
        return Err("Укажите файл конфига".to_string());
    }
    let p = PathBuf::from(&path);
    restore_old_file(&p)?;
    let canonical = std::fs::canonicalize(&p).map_err(|e| format!("Файл не найден: {}: {}", path, e))?;

    let current = file_stamp(&canonical)?;
    if current.mtime_ms != stamp.mtime_ms || current.size != stamp.size {
        return Err("Конфиг изменился на диске, перечитайте его".to_string());
    }
    let content = std::fs::read_to_string(&canonical)
        .map_err(|e| format!("Не удалось прочитать {}: {}", canonical.display(), e))?;
    let original: serde_json::Value = serde_json::from_str(&content)
        .map_err(|e| format!("Файл не JSON: {}: {}", canonical.display(), e))?;
    check_types("", &original, &value)?;

    let metadata = std::fs::metadata(&canonical)
        .map_err(|e| format!("Не удалось прочитать {}: {}", canonical.display(), e))?;
    if metadata.permissions().readonly() {
        return Err(format!("Файл только для чтения: {}", canonical.display()));
    }

    backup_once(backups, &canonical)?;

    let name = canonical
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| format!("Неверный путь: {}", canonical.display()))?;
    let parent = canonical
        .parent()
        .ok_or_else(|| format!("Неверный путь: {}", canonical.display()))?;
    let tmp = parent.join(format!("{}.tmp", name));
    let json = serde_json::to_string_pretty(&value)
        .map_err(|e| format!("Не удалось сериализовать конфиг: {}", e))?;

    let write_result = (|| -> Result<(), String> {
        let mut f = std::fs::File::create(&tmp)
            .map_err(|e| format!("Не удалось создать {}: {}", tmp.display(), e))?;
        std::io::Write::write_all(&mut f, json.as_bytes())
            .map_err(|e| format!("Не удалось записать {}: {}", tmp.display(), e))?;
        f.sync_all()
            .map_err(|e| format!("Не удалось сбросить {}: {}", tmp.display(), e))?;
        // Copy the source permissions so a 0600 file stays 0600.
        std::fs::set_permissions(&tmp, metadata.permissions())
            .map_err(|e| format!("Не удалось выставить права {}: {}", tmp.display(), e))?;
        Ok(())
    })();
    if let Err(e) = write_result {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }

    if cfg!(windows) {
        two_phase_rename(&tmp, &canonical)?;
    } else if let Err(e) = std::fs::rename(&tmp, &canonical) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("Не удалось записать {}: {}", canonical.display(), e));
    }

    file_stamp(&canonical)
}

#[tauri::command]
fn read_basalt_config(path: String) -> Result<BasaltConfigFile, String> {
    if path.trim().is_empty() {
        return Err("Укажите файл конфига".to_string());
    }
    let p = PathBuf::from(&path);
    restore_old_file(&p)?;
    let canonical = std::fs::canonicalize(&p).map_err(|e| format!("Файл не найден: {}: {}", path, e))?;
    let content = std::fs::read_to_string(&canonical)
        .map_err(|e| format!("Не удалось прочитать {}: {}", path, e))?;
    let value: serde_json::Value = serde_json::from_str(&content)
        .map_err(|e| format!("Файл не JSON: {}: {}", path, e))?;
    let stamp = file_stamp(&canonical)?;
    Ok(BasaltConfigFile {
        path: canonical.to_string_lossy().into_owned(),
        value,
        stamp,
    })
}

#[tauri::command]
fn write_basalt_config(
    state: State<'_, AppState>,
    path: String,
    value: serde_json::Value,
    stamp: ConfigStamp,
) -> Result<ConfigStamp, String> {
    write_basalt_config_core(&state.config_backups, path, value, stamp)
}

#[allow(dead_code)]
fn merge_settings(config: &mut serde_json::Value, settings: serde_json::Value) {    if let serde_json::Value::Object(map) = settings {
        for (k, v) in map {
            config[k] = v;
        }
    }
}

fn validate_keepalive(config: &serde_json::Value) -> Result<(), String> {
    let tunnel = config.get("tunnel");
    parse_u64_field(tunnel, "ssh_port", 22, 1, 65535, "порт SSH")?;
    parse_u64_field(tunnel, "keepalive_secs", 30, 0, 3600, "сек")?;
    parse_u64_field(tunnel, "restart_delay_secs", 10, 1, 3600, "сек")?;
    parse_u64_field(tunnel, "restart_max_attempts", 0, 0, 1000, "попыток")?;
    Ok(())
}

fn validate_tunnel_fields(config: &serde_json::Value) -> Result<(), String> {
    if let Some(spec) = config
        .get("tunnel")
        .and_then(|t| t.get("remote_spec"))
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
    {
        validate_remote_spec(spec)?;
    }
    validate_keepalive(config)
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct SaveResult {
    pub has_api_key: bool,
    pub basalt_extra_args: String,
}

fn migrate_candidate(
    candidate: &serde_json::Value,
    new_key: Option<&str>,
    existing_key: Option<&str>,
    secret_path: &Path,
    config_path: &Path,
    logger: &Logger,
    events: &Events,
) -> Result<(serde_json::Value, Option<String>), String> {
    let field_key = match candidate.get("basalt_api_key") {
        None | Some(serde_json::Value::Null) => None,
        Some(serde_json::Value::String(s)) => {
            if s.trim().is_empty() {
                None
            } else {
                Some(s.clone())
            }
        }
        Some(_) => return Err("Некорректное значение basalt_api_key: ожидалась строка".to_string()),
    };
    let mut stripped_args: Option<String> = None;
    let mut manual_key: Option<String> = None;
    if let Some(serde_json::Value::String(args)) = candidate.get("basalt_extra_args") {
        let (stripped, manual) = strip_manual_api_key(args)?;
        stripped_args = Some(stripped);
        manual_key = manual;
    }
    let chosen = if let Some(new_key) = new_key {
        if let Some(m) = &manual_key {
            if m != new_key {
                return Err("Конфликт API-ключа: в --api-key и новом ключе разные значения".to_string());
            }
        }
        Some(new_key.to_string())
    } else {
        if let (Some(f), Some(m)) = (&field_key, &manual_key) {
            if f != m {
                return Err("Конфликт API-ключа: в настройках и в --api-key разные значения".to_string());
            }
        }
        let chosen = field_key.or(manual_key);
        if let (Some(c), Some(e)) = (&chosen, existing_key) {
            if c != e {
                return Err("Конфликт API-ключа: в настройках и в файле секрета разные значения".to_string());
            }
        }
        chosen
    };
    let mut cleaned = candidate.clone();
    if let Some(obj) = cleaned.as_object_mut() {
        obj.remove("basalt_api_key");
        obj.remove("basalt_api_key_clear");
        if let Some(args) = stripped_args {
            obj.insert("basalt_extra_args".to_string(), serde_json::Value::String(args));
        }
    }
    let final_key = chosen.clone().or_else(|| existing_key.map(str::to_string));
    match &chosen {
        Some(key) => {
            let same_existing = existing_key == Some(key.as_str())
                && read_secret_file(secret_path).as_deref() == Some(key.as_str());
            if same_existing {
                write_config_checked(config_path, &cleaned, logger, events)?;
            } else {
                let write_cfg = |p: &Path, v: &serde_json::Value| write_config_checked(p, v, logger, events);
                let ops = SecretOps {
                    rename: &|from, to| std::fs::rename(from, to),
                    remove: &|p| std::fs::remove_file(p),
                    set_perms: &set_secret_perms,
                    write_config: &write_cfg,
                };
                replace_secret_file_with(&ops, secret_path, key, config_path, &cleaned, logger)?;
            }
        }
        None => {
            write_config_checked(config_path, &cleaned, logger, events)?;
        }
    }
    Ok((cleaned, final_key))
}

/// Merge the settings form onto the stored config without losing saved-tunnel
/// identity/autostart or the primary tunnel autostart flag when a partial form
/// omits them.
fn merge_saved_tunnels_for_form(base: Option<&serde_json::Value>, incoming: &serde_json::Value) -> Option<serde_json::Value> {
    let inc = incoming.as_array()?;
    let base_raw: Vec<serde_json::Value> = base
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let base_models: Vec<(usize, ManagedTunnel)> = base_raw
        .iter()
        .enumerate()
        .filter_map(|(i, v)| parse_saved_tunnel(v).map(|t| (i, t)))
        .collect();
    let mut max_id = base_raw
        .iter()
        .filter_map(|v| v.get("id").and_then(|v| v.as_u64()))
        .max()
        .unwrap_or(0);
    let mut out: Vec<serde_json::Value> = Vec::new();
    let mut seen_ids = HashSet::new();
    let mut replaced_base = HashSet::new();
    for item in inc {
        if item.as_object().is_none() {
            continue;
        }
        let mut entry = item.clone();
        let obj = entry.as_object_mut().unwrap();
        let raw_id = obj.get("id").and_then(|v| v.as_u64()).unwrap_or(0);
        let base_match = if raw_id > 0 && !seen_ids.contains(&raw_id) {
            base_models.iter().find(|(_, t)| t.id == raw_id)
        } else {
            None
        };
        let id = if let Some((idx, _)) = base_match {
            replaced_base.insert(*idx);
            raw_id
        } else {
            max_id = max_id.wrapping_add(1);
            let id = max_id;
            obj.insert("id".to_string(), serde_json::json!(id));
            id
        };
        if id > max_id {
            max_id = id;
        }
        if !seen_ids.insert(id) {
            continue;
        }
        if let Some((_, prev)) = base_match {
            if obj.get("autostart").is_none() {
                obj.insert("autostart".to_string(), serde_json::json!(prev.autostart));
            }
        } else if obj.get("autostart").is_none() {
            obj.insert("autostart".to_string(), serde_json::json!(false));
        }
        out.push(entry);
    }
    // Preserve base entries element-wise, including malformed ones; only
    // entries explicitly referenced by incoming are replaced.
    for (idx, prev) in base_raw.into_iter().enumerate() {
        if !replaced_base.contains(&idx) {
            out.push(prev);
        }
    }
    Some(serde_json::Value::Array(out))
}

fn merge_clean_settings(base: &serde_json::Value, incoming: &serde_json::Value) -> serde_json::Value {
    let mut out = base.clone();
    if let Some(inc) = incoming.as_object() {
        if let Some(obj) = out.as_object_mut() {
            for (k, v) in inc {
                if k == "basalt_api_key" || k == "basalt_api_key_clear" {
                    continue;
                }
                if k == "tunnel" {
                    if let Some(inc_tunnel) = v.as_object() {
                        if inc_tunnel.get("autostart").is_none() {
                            if let Some(prev) = obj
                                .get("tunnel")
                                .and_then(|t| t.get("autostart"))
                                .cloned()
                            {
                                let mut merged = inc_tunnel.clone();
                                merged.insert("autostart".to_string(), prev);
                                obj.insert(k.clone(), serde_json::Value::Object(merged));
                                continue;
                            }
                        }
                    }
                }
                if k == "tunnels" {
                    if let Some(merged) = merge_saved_tunnels_for_form(obj.get("tunnels"), v) {
                        obj.insert(k.clone(), merged);
                        continue;
                    }
                    continue;
                }
                obj.insert(k.clone(), v.clone());
            }
        }
    }
    out
}

struct SettingsStore {
    config_path: PathBuf,
    secret_path: PathBuf,
    config: serde_json::Value,
    api_key: Option<String>,
    has_api_key: bool,
    migration_error: Option<String>,
    corrupted_backup: Option<PathBuf>,
}

impl SettingsStore {
    fn load(config_path: &Path, secret_path: &Path, logger: &Logger) -> Self {
        let recovered_key = recover_secret_files(secret_path, logger);
        let mut corrupted_backup = None;
        let config = match std::fs::read_to_string(config_path) {
            Ok(content) => match serde_json::from_str::<serde_json::Value>(&content) {
                Ok(v) => v,
                Err(e) => {
                    let bak = config_path.with_extension("json.bak");
                    let _ = std::fs::copy(config_path, &bak);
                    corrupted_backup = Some(bak);
                    logger.app(
                        "stderr",
                        format!("load_config: parse error in {}: {}", config_path.display(), e),
                    );
                    serde_json::json!({})
                }
            },
            Err(_) => serde_json::json!({}),
        };
        let mut store = SettingsStore {
            config_path: config_path.to_path_buf(),
            secret_path: secret_path.to_path_buf(),
            config,
            api_key: recovered_key.clone(),
            has_api_key: recovered_key.is_some(),
            migration_error: None,
            corrupted_backup,
        };
        store.set_initial_secrets(logger);
        let has_field = store.config.get("basalt_api_key").is_some();
        let has_manual_hint = store
            .config
            .get("basalt_extra_args")
            .and_then(|v| v.as_str())
            .map(|s| s.contains("--api-key"))
            .unwrap_or(false);
        if has_field || has_manual_hint {
            let events = Events::noop();
            let _ = store.attempt_migration(logger, &events);
        }
        store
    }

    fn config(&self) -> &serde_json::Value {
        &self.config
    }

    #[allow(dead_code)]
    fn has_api_key(&self) -> bool {
        self.has_api_key
    }

    #[allow(dead_code)]
    fn migration_error(&self) -> Option<String> {
        self.migration_error.clone()
    }

    fn selected_model(&self) -> Option<String> {
        self.config
            .get("selected_model")
            .and_then(|v| v.as_str())
            .map(str::to_string)
    }

    fn set_initial_secrets(&self, logger: &Logger) {
        let mut sec = secrets_from_effective(&self.config);
        if let Some(key) = &self.api_key {
            if !sec.contains(key) {
                sec.insert(0, key.clone());
            }
        }
        logger.set_secrets(sec);
    }

    fn refresh_secrets(&self, logger: &Logger) {
        let effective = self.effective_config(&serde_json::json!({}));
        logger.set_secrets(secrets_from_effective(&effective));
    }

    fn attempt_migration(&mut self, logger: &Logger, events: &Events) -> Result<(), String> {
        let existing = self.api_key.clone();
        match migrate_candidate(
            &self.config,
            None,
            existing.as_deref(),
            &self.secret_path,
            &self.config_path,
            logger,
            events,
        ) {
            Ok((cleaned, key)) => {
                self.config = cleaned;
                self.api_key = key;
                self.has_api_key = self.api_key.is_some();
                self.migration_error = None;
                self.refresh_secrets(logger);
                Ok(())
            }
            Err(e) => {
                self.migration_error = Some(e.clone());
                self.set_initial_secrets(logger);
                Err(e)
            }
        }
    }

    fn persist_config(&mut self, logger: &Logger, events: &Events) -> Result<(), String> {
        write_config_checked(&self.config_path, &self.config, logger, events)
    }

    fn mutate_config<F>(&mut self, logger: &Logger, events: &Events, f: F) -> Result<(), String>
    where
        F: FnOnce(&mut serde_json::Value) -> Result<(), String>,
    {
        let previous = self.config.clone();
        let mut next = if self.config.is_object() {
            self.config.clone()
        } else {
            serde_json::json!({})
        };
        f(&mut next)?;
        self.config = next;
        if let Err(e) = self.persist_config(logger, events) {
            self.config = previous;
            return Err(e);
        }
        Ok(())
    }

    fn set_config_bool(&mut self, key: &str, enabled: bool, logger: &Logger, events: &Events) -> Result<(), String> {
        self.mutate_config(logger, events, |cfg| {
            let obj = cfg.as_object_mut().ok_or("Конфиг повреждён")?;
            obj.insert(key.to_string(), serde_json::Value::Bool(enabled));
            Ok(())
        })
    }

    fn set_primary_tunnel_autostart(&mut self, enabled: bool, logger: &Logger, events: &Events) -> Result<(), String> {
        self.mutate_config(logger, events, |cfg| {
            let obj = cfg.as_object_mut().ok_or("Конфиг повреждён")?;
            let tunnel = obj
                .entry("tunnel".to_string())
                .or_insert_with(|| serde_json::json!({}));
            if !tunnel.is_object() {
                *tunnel = serde_json::json!({});
            }
            tunnel
                .as_object_mut()
                .ok_or("Конфиг повреждён")?
                .insert("autostart".to_string(), serde_json::Value::Bool(enabled));
            Ok(())
        })
    }

    fn set_saved_tunnel_autostart(&mut self, id: u64, enabled: bool, logger: &Logger, events: &Events) -> Result<(), String> {
        self.mutate_config(logger, events, |cfg| {
            let arr = tunnels_array_mut(cfg)?;
            for item in arr.iter_mut() {
                if parse_saved_tunnel(item).map(|t| t.id) == Some(id) {
                    item.as_object_mut()
                        .ok_or("Конфиг повреждён")?
                        .insert("autostart".to_string(), serde_json::Value::Bool(enabled));
                    return Ok(());
                }
            }
            Err("Туннель не найден".to_string())
        })
    }

    fn upsert_saved_tunnel(&mut self, tunnel: &ManagedTunnel, logger: &Logger, events: &Events) -> Result<(), String> {
        self.mutate_config(logger, events, |cfg| {
            let entry = serde_json::to_value(tunnel).map_err(|e| e.to_string())?;
            let arr = tunnels_array_mut(cfg)?;
            if let Some(slot) = arr
                .iter_mut()
                .find(|v| parse_saved_tunnel(v).map(|t| t.id) == Some(tunnel.id))
            {
                *slot = entry;
            } else {
                arr.push(entry);
            }
            Ok(())
        })
    }

    fn remove_saved_tunnel(&mut self, id: u64, logger: &Logger, events: &Events) -> Result<(), String> {
        self.mutate_config(logger, events, |cfg| {
            let arr = tunnels_array_mut(cfg)?;
            let before = arr.len();
            arr.retain(|v| parse_saved_tunnel(v).map_or(true, |t| t.id != id));
            if arr.len() == before {
                return Err("Туннель не найден".to_string());
            }
            Ok(())
        })
    }

    fn set_selected_model(&mut self, model_id: String, logger: &Logger, events: &Events) -> Result<(), String> {
        if self.migration_error.is_some() {
            return Err("Исправьте ошибки настроек перед изменением модели".to_string());
        }
        let previous = self.config.clone();
        if let Some(obj) = self.config.as_object_mut() {
            obj.insert("selected_model".to_string(), serde_json::Value::String(model_id));
        }
        if let Err(e) = self.persist_config(logger, events) {
            self.config = previous;
            return Err(e);
        }
        Ok(())
    }

    fn effective_config(&self, incoming: &serde_json::Value) -> serde_json::Value {
        let mut out = merge_clean_settings(&self.config, incoming);
        if let Some(obj) = out.as_object_mut() {
            obj.remove("basalt_api_key");
            obj.remove("basalt_api_key_clear");
        } else {
            out = serde_json::json!({});
        }
        let incoming_key = incoming
            .get("basalt_api_key")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string);
        let key = incoming_key.or_else(|| self.api_key.clone());
        if let Some(key) = key {
            if let Some(obj) = out.as_object_mut() {
                obj.insert("basalt_api_key".to_string(), serde_json::Value::String(key));
            }
        }
        out
    }

    fn save_result(&self) -> SaveResult {
        SaveResult {
            has_api_key: self.has_api_key,
            basalt_extra_args: self
                .config
                .get("basalt_extra_args")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
        }
    }

    fn save_form(&mut self, payload: &serde_json::Value, logger: &Logger, events: &Events) -> Result<SaveResult, String> {
        let new_key = match payload.get("basalt_api_key") {
            None => None,
            Some(serde_json::Value::String(s)) => {
                if s.trim().is_empty() {
                    None
                } else {
                    Some(s.clone())
                }
            }
            Some(_) => return Err("Некорректное значение basalt_api_key: ожидалась строка".to_string()),
        };
        let clear = match payload.get("basalt_api_key_clear") {
            None => false,
            Some(serde_json::Value::Bool(b)) => *b,
            Some(_) => {
                return Err("Некорректное значение basalt_api_key_clear: ожидалось true или false".to_string())
            }
        };
        if clear && new_key.is_some() {
            return Err("Нельзя одновременно сохранить новый API-ключ и очистить ключ".to_string());
        }

        let base = if config_file_corrupted(&self.config_path).is_some() {
            let _ = std::fs::copy(&self.config_path, self.config_path.with_extension("json.bak"));
            serde_json::json!({})
        } else {
            self.config.clone()
        };
        let mut candidate = merge_clean_settings(&base, payload);
        validate_tunnel_fields(&candidate)?;

        if clear {
            let (stripped_args, manual_key) = match candidate.get("basalt_extra_args") {
                Some(serde_json::Value::String(args)) => {
                    let (stripped, manual) = strip_manual_api_key(args)?;
                    (Some(stripped), manual)
                }
                _ => (None, None),
            };
            if manual_key.is_some() {
                return Err("Нельзя очистить API-ключ, пока в extra args указан --api-key".to_string());
            }
            if let Some(args) = stripped_args {
                if let Some(obj) = candidate.as_object_mut() {
                    obj.insert("basalt_extra_args".to_string(), serde_json::Value::String(args));
                }
            }
            let field_key = match candidate.get("basalt_api_key") {
                None | Some(serde_json::Value::Null) => None,
                Some(serde_json::Value::String(s)) => {
                    if s.trim().is_empty() {
                        None
                    } else {
                        Some(s.clone())
                    }
                }
                Some(_) => return Err("Некорректное значение basalt_api_key: ожидалась строка".to_string()),
            };
            if let (Some(f), Some(e)) = (&field_key, &self.api_key) {
                if f != e {
                    return Err("Конфликт API-ключа: в настройках и в файле секрета разные значения".to_string());
                }
            }
            if let Some(obj) = candidate.as_object_mut() {
                obj.remove("basalt_api_key");
                obj.remove("basalt_api_key_clear");
            }
            let write_cfg = |p: &Path, v: &serde_json::Value| write_config_checked(p, v, logger, events);
            let ops = SecretOps {
                rename: &|from, to| std::fs::rename(from, to),
                remove: &|p| std::fs::remove_file(p),
                set_perms: &set_secret_perms,
                write_config: &write_cfg,
            };
            clear_secret_file_with(&ops, &self.secret_path, &self.config_path, &candidate)?;
            self.config = candidate;
            self.api_key = None;
            self.has_api_key = false;
            self.migration_error = None;
            self.refresh_secrets(logger);
            return Ok(self.save_result());
        }

        let (cleaned, final_key) = migrate_candidate(
            &candidate,
            new_key.as_deref(),
            self.api_key.as_deref(),
            &self.secret_path,
            &self.config_path,
            logger,
            events,
        )?;
        self.config = cleaned;
        self.api_key = final_key;
        self.has_api_key = self.api_key.is_some();
        self.migration_error = None;
        self.refresh_secrets(logger);
        Ok(self.save_result())
    }

    fn settings_view(&self) -> serde_json::Value {
        let mut out = self.config.clone();
        if let Some(obj) = out.as_object_mut() {
            obj.remove("basalt_api_key");
            obj.remove("basalt_api_key_clear");
            obj.insert("has_api_key".to_string(), serde_json::Value::Bool(self.has_api_key));
            obj.insert(
                "migration_error".to_string(),
                match &self.migration_error {
                    Some(msg) => serde_json::Value::String(msg.clone()),
                    None => serde_json::Value::Null,
                },
            );
            obj.entry("tunnels".to_string()).or_insert_with(|| serde_json::json!([]));
            obj.entry("basalt_autostart".to_string()).or_insert_with(|| serde_json::json!(false));
            obj.entry("autostart_with_windows".to_string()).or_insert_with(|| serde_json::json!(false));
            let tunnel = obj.entry("tunnel".to_string()).or_insert_with(|| serde_json::json!({}));
            if !tunnel.is_object() {
                *tunnel = serde_json::json!({});
            }
            if let Some(t) = tunnel.as_object_mut() {
                t.entry("autostart".to_string()).or_insert_with(|| serde_json::json!(false));
            }
        }
        out
    }
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let logger = state.logger();
    let events = Events::noop();
    let mut store = state.settings.lock().unwrap();
    if store.migration_error.is_some() {
        let _ = store.attempt_migration(&logger, &events);
    }
    Ok(store.settings_view())
}

#[tauri::command]
fn save_settings(app: AppHandle, state: State<'_, AppState>, settings: serde_json::Value) -> Result<SaveResult, String> {
    let logger = state.logger();
    let events = Events::from_app(&app);
    let mut store = state.settings.lock().unwrap();
    store.save_form(&settings, &logger, &events)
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
        let tags = vec![serde_json::json!("base_model:Qwen/Qwen3-30B"), serde_json::json!("basalt")];
        assert_eq!(family_key("someuser/Qwen3-30B-Basalt", &tags), "qwen3-30b");
    }

    #[test]
    fn family_key_keeps_size_strips_quant() {
        // Quant/Basalt suffixes and shards are stripped; size and architecture stay.
        assert_eq!(family_key("Baiyunbuche/Qwen3-30B-A3B-Basalt", &[]), "qwen3-30b-a3b");
        assert_eq!(family_key("Qwen3-30B-A3B-Q4_K_M", &[]), "qwen3-30b-a3b");
        assert_eq!(family_key("Qwen3-30B-A3B-Q8_0-00001-of-00002", &[]), "qwen3-30b-a3b");
        assert_eq!(family_key("u/Qwen3-8B-Basalt", &[]), "qwen3-8b");
        assert_ne!(family_key("u/Qwen3-8B-Basalt", &[]), family_key("u/Qwen3-30B-Basalt", &[]));
        assert_eq!(family_key("Qwen4-35B-A3B-Basalt", &[]), "qwen4-35b-a3b");
        assert_eq!(family_key("Qwen4-35B-A3B-Q8_0.basalt", &[]), "qwen4-35b-a3b");
        assert_eq!(family_key("Qwen3.8-FN-Q8_0.basalt", &[]), "qwen3.8-fn");
        assert_eq!(family_key("Qwen3.8-FN-UD-IQ1_M.basalt", &[]), "qwen3.8-fn");
        assert_eq!(family_key("Qwen3.8-FN-UD-Q4_K_XL.basalt", &[]), "qwen3.8-fn");
        for name in ["Qwen3.8-FN-Q4_0.basalt", "Qwen3.8-FN-Q6_K.basalt", "Qwen3.8-FN-NVFP4.basalt", "Qwen3.8-FN-NVFP4-DQ6_K.basalt", "Qwen3.8-FN-DQ8.basalt", "Qwen3.8-FN-NVFP4-DQ8.basalt"] {
            assert_eq!(family_key(name, &[]), "qwen3.8-fn", "{}", name);
        }
        // Documented no-badge case: FN != Flash-Next.
        assert_ne!(family_key("jesdga/Qwen3.8-Flash-Next-Basalt", &[]), family_key("Qwen3.8-FN-Q8_0.basalt", &[]));
        // Exact key keeps the quant.
        assert_eq!(normalize_model_key("Qwen4-35B-A3B-Q8_0.basalt"), "qwen4-35b-a3b-q8_0");
        assert_ne!(normalize_model_key("Qwen4-35B-A3B-Q8_0.basalt"), normalize_model_key("Qwen4-35B-A3B-Basalt"));
    }

    #[test]
    fn model_files_url_and_list_validation() {
        assert_eq!(
            model_files_url("Qwen/Qwen3-30B-A3B-Basalt"),
            "https://huggingface.co/api/models/Qwen/Qwen3-30B-A3B-Basalt?blobs=true"
        );
        let siblings = serde_json::json!([
            {"rfilename": "README.md", "size": 10},
            {"rfilename": "model-Q4_K_M.basalt", "size": 100},
            {"rfilename": "model-Q8_0.BASALT", "size": 200},
            {"rfilename": "no-size.basalt"}
        ]);
        let files = basalt_files_from_siblings(&siblings);
        let names: Vec<&str> = files.iter().map(|f| f.rfilename.as_str()).collect();
        assert_eq!(names, vec!["model-Q8_0.BASALT", "model-Q4_K_M.basalt", "no-size.basalt"]);
        assert_eq!(files[2].size_bytes, 0);
        assert_eq!(encode_rfilename("sub dir/a b.basalt"), "sub%20dir/a%20b.basalt");
        assert!(validate_rfilename("sub/x.basalt", &files).is_err());
        let files_with_sub = vec![ModelFile { rfilename: "sub/x.basalt".to_string(), size_bytes: 5 }];
        assert!(validate_rfilename("sub/x.basalt", &files_with_sub).is_ok());
        assert!(validate_rfilename("sub/X.basalt", &files_with_sub).is_err());
    }

    #[test]
    fn catalog_and_search_urls_use_basalt_filter() {
        let c = catalog_url(50);
        assert!(c.contains("filter=basalt"), "{}", c);
        assert!(c.contains("limit=50"), "{}", c);
        assert!(!c.contains("pipeline_tag"), "{}", c);
        let q = search_url("qwen model", 20);
        assert!(q.contains("search=qwen%20model"), "{}", q);
        assert!(q.contains("filter=basalt"), "{}", q);
        assert!(!q.contains("pipeline_tag"), "{}", q);
    }

    #[test]
    fn parse_hf_models_response_fixtures() {
        let body = r#"[{"id":"a/one","tags":["basalt"]},{"id":"b/two","tags":["other"]}]"#;
        let models = parse_hf_models_response(200, body).unwrap();
        assert_eq!(models.len(), 1);
        assert_eq!(models[0]["id"], "a/one");
        assert!(parse_hf_models_response(404, body).is_err());
        assert!(parse_hf_models_response(500, "{}").is_err());
        assert!(parse_hf_models_response(200, "not json").is_err());
        assert!(parse_hf_models_response(200, "{}").is_err());
    }

    #[test]
    fn parse_model_files_response_fixtures() {
        let body = r#"{"siblings":[{"rfilename":"a.basalt","size":10},{"rfilename":"b.basalt"},{"rfilename":"c.txt","size":1}]}"#;
        let files = parse_model_files_response(200, body).unwrap();
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].rfilename, "a.basalt");
        assert_eq!(files[1].size_bytes, 0);
        assert!(parse_model_files_response(404, body).is_err());
        assert!(parse_model_files_response(500, body).is_err());
        assert!(parse_model_files_response(200, "{bad").is_err());
    }

    #[test]
    fn validate_model_id_allowlist() {
        for bad in [
            "../x", "a?b/c", "a#b/c", "a/b/c", "/a", "a/", "a//b", "a\\b", "%2e%2e/x", "-a/b", "a/..",
            "a/b..c", "",
        ] {
            assert!(validate_model_id(bad).is_err(), "expected reject: {}", bad);
        }
        assert!(validate_model_id("ok/repo").is_ok());
        assert!(validate_model_id("org/model.v1_test").is_ok());
    }

    #[test]
    fn validate_rfilename_syntax_cases() {
        for bad in [
            "/x.basalt", "C:/x.basalt", "C:x.basalt", "\\x.basalt", "sub\\x.basalt", "../x.basalt",
            "a/./b.basalt", "a//b.basalt", "x.txt", "", "a/\u{0007}b.basalt",
        ] {
            assert!(validate_rfilename_syntax(bad).is_err(), "expected reject: {:?}", bad);
        }
        let too_long = format!("{}.basalt", "a".repeat(510));
        assert!(validate_rfilename_syntax(&too_long).is_err());
        assert!(validate_rfilename_syntax("sub/x.basalt").is_ok());
        assert!(validate_rfilename_syntax("My Model (v1)+.basalt").is_ok());
    }

    #[test]
    fn model_ext_case_insensitive() {
        assert!(is_model_ext(Path::new("a.basalt")));
        assert!(is_model_ext(Path::new("a.BASALT")));
        assert!(is_model_ext(Path::new("a.Basalt")));
        assert!(!is_model_ext(Path::new("a.txt")));
        assert_eq!(strip_model_ext("Model.BASALT"), "Model");
        assert_eq!(strip_model_ext("Model.basalt"), "Model");
        assert_eq!(strip_model_ext("Model.txt"), "Model.txt");
    }

    #[test]
    fn status_lines_and_source() {
        assert_eq!(basalt_status_line(true, true, 7), "online:7s");
        assert_eq!(basalt_status_line(false, true, 0), "online-ext:0s");
        assert_eq!(basalt_status_line(true, false, 0), "offline:0s");
        assert_eq!(basalt_status_line(false, false, 0), "stopped");
        // Tunnel vocabulary: running / restarting (backoff) / stopped.
        assert_eq!(tunnel_status_line(true, true, false, false, 3), "running:3s");
        assert_eq!(tunnel_status_line(true, true, false, true, 3), "failed");
        assert_eq!(tunnel_status_line(false, true, false, true, 0), "failed");
        assert_eq!(tunnel_status_line(false, true, false, false, 0), "restarting");
        assert_eq!(tunnel_status_line(false, false, false, false, 0), "stopped");
        assert_eq!(tunnel_status_line(false, true, true, false, 0), "starting");
        // The saved launch URL wins over a stale disk config.
        let disk = serde_json::json!({"basalt_url": "http://127.0.0.1:9000/health"});
        assert_eq!(status_url(Some("http://127.0.0.1:8080/health"), &disk), "http://127.0.0.1:8080/health");
        assert_eq!(status_url(None, &disk), "http://127.0.0.1:9000/health");
        assert_eq!(status_url(None, &serde_json::json!({})), "http://127.0.0.1:8080/health");
    }

    #[test]
    fn parse_tunnel_launch_reads_config_not_disk() {
        let cfg = serde_json::json!({"tunnel": {
            "ssh_host": "root@example", "ssh_port": 2222,
            "remote_spec": "172.19.0.1:8090:127.0.0.1:8080", "keepalive_secs": 0
        }});
        let launch = parse_tunnel_launch(&cfg).unwrap();
        assert_eq!(launch.host, "root@example");
        assert_eq!(launch.port, 2222);
        assert_eq!(launch.keepalive, 0);
        assert!(parse_tunnel_launch(&serde_json::json!({"tunnel": {}})).is_err());
        let bad = serde_json::json!({"tunnel": {"ssh_host": "h", "remote_spec": "1:2:3"}});
        assert!(parse_tunnel_launch(&bad).is_err());
    }

    #[test]
    fn merge_settings_form_keeps_selected_model() {
        // The form payload omits selected_model; merge must not overwrite it.
        let mut config = serde_json::json!({"selected_model": "fresh", "basalt_path": "/old"});
        merge_settings(
            &mut config,
            serde_json::json!({"basalt_path": "/new", "models_dir": "", "basalt_url": "http://127.0.0.1:8080/health"}),
        );
        assert_eq!(config["selected_model"], "fresh");
        assert_eq!(config["basalt_path"], "/new");
        assert_eq!(config["models_dir"], "");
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

    // ==================== ux-fixes-round3: helpers ====================

    fn test_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let p = std::env::temp_dir().join(format!("basalt-manager-test-{}-{}", tag, nanos));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn remove_dir(dir: &Path) {
        let _ = std::fs::remove_dir_all(dir);
    }

    fn model_info(id: &str, downloads: u64) -> ModelInfo {
        ModelInfo {
            id: id.to_string(),
            name: id.to_string(),
            downloads,
            likes: 0,
            pipeline_tag: None,
            description: None,
            downloaded: false,
            exact_match: false,
            local_file: None,
        }
    }

    fn local(name: &str) -> LocalModelInfo {
        LocalModelInfo { name: name.to_string(), size_bytes: 1 }
    }

    // ==================== extra-args parser ====================

    #[test]
    fn parse_extra_args_quoted_spaces() {
        let p = parse_extra_args(r#"--api-key "sk-a b""#);
        assert_eq!(p.args, vec!["--api-key", "sk-a b"]);
        assert!(!p.used_fallback);
    }

    #[test]
    fn parse_extra_args_windows_path() {
        assert_eq!(parse_extra_args(r"--model C:\Models\q.basalt").args, vec!["--model", r"C:\Models\q.basalt"]);
    }

    #[test]
    fn parse_extra_args_empty_quotes() {
        assert_eq!(parse_extra_args(r#"--x """#).args, vec!["--x", ""]);
    }

    #[test]
    fn parse_extra_args_unbalanced() {
        let p = parse_extra_args(r#"--model "C:\My Models\q.basalt"#);
        assert!(p.used_fallback);
        assert_eq!(p.args, vec!["--model", "\"C:\\My", "Models\\q.basalt"]);
    }

    #[test]
    fn parse_extra_args_hash_and_single_quote() {
        assert_eq!(parse_extra_args(r##"--x "#not-a-comment""##).args, vec!["--x", "#not-a-comment"]);
        assert_eq!(parse_extra_args("--x 'literal'").args, vec!["--x", "'literal'"]);
    }

    #[test]
    fn parse_extra_args_multiple_spaces_and_concat() {
        assert_eq!(parse_extra_args("  --a   1  ").args, vec!["--a", "1"]);
        assert_eq!(parse_extra_args(r#"a"b c""#).args, vec!["ab c"]);
        assert!(parse_extra_args("").args.is_empty());
    }

    // ==================== preview / launch ====================

    #[test]
    fn preview_matches_launch() {
        let cfg = serde_json::json!({
            "basalt_path": "/opt/basalt",
            "basalt_config_dir": "/cfg",
            "basalt_extra_args": "--api-key \"sk-a b\""
        });
        let lc = launch_config(&cfg);
        let pv = preview_basalt_effective(&cfg).unwrap();
        assert_eq!(pv.exe, lc.exe);
        assert_eq!(pv.dir, lc.dir);
        assert_eq!(pv.args, vec!["--api-key", "[REDACTED]"]);
        assert_eq!(pv.display, r#"cd "/cfg" && "/opt/basalt" --api-key [REDACTED]"#);
        assert!(pv.redacted);
        assert!(!pv.used_fallback);
        assert_eq!(pv.effective_config, None);
        assert!(pv.ignored_manual_flags.is_empty());
    }

    #[test]
    fn preview_display_quotes() {
        let lc = LaunchConfig {
            exe: "a b".into(),
            dir: Some("d\"x".into()),
            args: vec![
                "".into(),
                "ok".into(),
            ],
            env_path: None,
            env_prefix: vec![],
            used_fallback: false,
            needs_api_key_file: false,
            api_key: None,
            effective_config: None,
            ignored_manual_flags: vec![],
        };
        assert_eq!(render_display(&lc), r#"cd "d\"x" && "a b" "" ok"#);
        let lc2 = LaunchConfig {
            exe: r"C:\x\b.exe".into(),
            dir: None,
            args: vec![],
            env_path: None,
            env_prefix: vec![],
            used_fallback: false,
            needs_api_key_file: false,
            api_key: None,
            effective_config: None,
            ignored_manual_flags: vec![],
        };
        assert_eq!(render_display(&lc2), "\"C:\\x\\b.exe\"");
        let sep = path_list_separator();
        let lc3 = LaunchConfig {
            exe: "basalt.exe".into(),
            dir: Some(
                if cfg!(windows) { r"D:\Claude\basalt" } else { "/cfg" }.into(),
            ),
            args: vec!["serve".into()],
            env_path: None,
            env_prefix: vec!["dll".into(), "extra".into()],
            used_fallback: false,
            needs_api_key_file: false,
            api_key: None,
            effective_config: None,
            ignored_manual_flags: vec![],
        };
        let shown = render_display(&lc3);
        let expected = if cfg!(windows) {
            format!("$env:PATH=\"dll{sep}extra{sep}$env:PATH\"; ")
        } else {
            format!("PATH=\"dll{sep}extra{sep}$PATH\" ")
        };
        assert!(shown.starts_with(&expected), "{}", shown);
        assert_eq!(preview_basalt_effective(&serde_json::json!({"basalt_extra_args": "--x \"a"})).unwrap().used_fallback, true);
    }

    #[test]
    fn preview_display_shows_env_prefix_from_config() {
        let sep = path_list_separator();
        let cfg = serde_json::json!({"basalt_env_path": format!(" <d1> {sep} <d2> ")});
        let lc = launch_config(&cfg);
        assert_eq!(lc.env_prefix, vec!["<d1>".to_string(), "<d2>".to_string()]);
        let shown = render_display(&lc);
        let expected = if cfg!(windows) {
            "$env:PATH=\"<d1>;<d2>;$env:PATH\"; "
        } else {
            "PATH=\"<d1>:<d2>:$PATH\" "
        };
        assert!(shown.starts_with(expected), "{}", shown);
        assert!(!render_display(&launch_config(&serde_json::json!({}))).contains("PATH"));
    }

    #[test]
    fn validate_env_prefix_dirs_reports_missing_dir() {
        let dir = std::env::temp_dir().join(format!("basalt-env-prefix-validate-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(validate_env_prefix_dirs(&[dir.to_string_lossy().into_owned()]).is_ok());
        assert!(validate_env_prefix_dirs(&[]).is_ok());
        assert!(validate_env_prefix_dirs(&["%SOME_VAR%".to_string()]).is_ok());
        let missing = dir.join("nope");
        let err = validate_env_prefix_dirs(&[missing.to_string_lossy().into_owned()]).unwrap_err();
        assert!(err.contains("basalt_env_path"), "{}", err);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn validate_env_dll_present_checks_dll_file() {
        let dir = std::env::temp_dir().join(format!("basalt-dll-check-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let d = dir.to_string_lossy().into_owned();
        assert!(validate_env_dll_present(&[]).is_ok());
        assert!(validate_env_dll_present(&["%SOME_VAR%".to_string()]).is_ok());
        let err = validate_env_dll_present(&[d.clone()]).unwrap_err();
        assert!(
            err.contains("basalt_env_path")
                && err.contains("cublas64_13.dll")
                && err.contains("cublasLt64_13.dll"),
            "{}",
            err
        );
        std::fs::write(dir.join("cublasLt64_13.dll"), b"").unwrap();
        let partial = validate_env_dll_present(&[d.clone()]).unwrap_err();
        assert!(partial.contains("cublas64_13.dll"), "{}", partial);
        assert!(!partial.contains("cublasLt64_13.dll"), "{}", partial);
        std::fs::write(dir.join("cublas64_13.dll"), b"").unwrap();
        assert!(validate_env_dll_present(&[d]).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parse_git_credential_password_reads_password_line() {
        let out = "protocol=https\nhost=github.com\nusername=mytab0r\npassword=gho_abc123\n";
        assert_eq!(parse_git_credential_password(out).as_deref(), Some("gho_abc123"));
        assert_eq!(parse_git_credential_password("protocol=https\n"), None);
        assert_eq!(parse_git_credential_password("password=   \n"), None);
    }

    #[test]
    fn relay_post_sends_json_and_reads_issue_url() {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let mut buf = Vec::new();
            let mut tmp = [0u8; 4096];
            let mut body_len = 0usize;
            loop {
                let n = sock.read(&mut tmp).unwrap();
                if n == 0 { break; }
                buf.extend_from_slice(&tmp[..n]);
                let text = String::from_utf8_lossy(&buf);
                if let Some(pos) = text.find("\r\n\r\n") {
                    if body_len == 0 {
                        let header = text[..pos].to_ascii_lowercase();
                        body_len = header.lines().find_map(|l| l.strip_prefix("content-length:").and_then(|v| v.trim().parse().ok())).unwrap_or(0);
                    }
                    if buf.len() >= pos + 4 + body_len { break; }
                }
            }
            let text = String::from_utf8_lossy(&buf).into_owned();
            let body = b"{\"issue_url\":\"https://github.com/x/y/issues/1\"}";
            write!(
                sock,
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                body.len()
            ).unwrap();
            sock.write_all(body).unwrap();
            text
        });
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let url = format!("http://{}/report", addr);
        let got = rt.block_on(post_issue_to_relay(&url, "test-key", "Заголовок", "Тело"));
        let req = server.join().unwrap();
        assert_eq!(got.as_deref(), Some("https://github.com/x/y/issues/1"));
        assert!(req.starts_with("POST /report HTTP/1.1"));
        assert!(req.contains("x-report-key: test-key") || req.contains("X-Report-Key: test-key"));
        assert!(req.contains("\"title\":\"Заголовок\""));
        assert!(req.contains("\"body\":\"Тело\""));
    }

    #[test]
    fn bug_report_redacts_secrets_and_truncates_url() {
        let secrets = vec!["sk-super-secret-123".to_string()];
        let report = redact_json(
            &serde_json::json!({
                "app_version": "0.2.9",
                "comment": "упало с ключом sk-super-secret-123",
                "settings": { "basalt_extra_args": "--api-key=sk-super-secret-123", "basalt_env_path": "C:\\x" },
                "server": { "state": "offline" },
                "tunnel": { "state": "stopped" },
                "logs": [{"timestamp": 1, "source": "basalt", "stream": "stderr", "text": "Authorization: Bearer sk-super-secret-123", "count": 2}],
            }),
            &secrets,
        );
        let serialized = report.to_string();
        assert!(!serialized.contains("sk-super-secret-123"), "{}", serialized);
        assert!(serialized.contains("[REDACTED]"), "{}", serialized);
        let md = bug_report_markdown(&report);
        assert!(md.contains("## Настройки") && md.contains("## Логи"), "{}", md);
        assert!(!md.contains("sk-super-secret-123"), "{}", md);

        let long_body = "строка лога\n".repeat(3000);
        let url = github_issue_url("Заголовок", &long_body);
        assert!(url.len() <= MAX_ISSUE_URL_LEN, "{}", url.len());
        assert!(url.starts_with("https://github.com/mytab0r/basalt-manager/issues/new?"));
        assert!(url.contains("labels=bug"));
        assert!(github_issue_url("T", "body").ends_with("body=body"));
        let title = bug_report_title("  первая строка\nвторая строка");
        assert!(title.contains("первая строка") && !title.contains('\n'), "{}", title);
        assert!(bug_report_title("  ").contains("Багрепорт"));
    }

    #[test]
    fn find_env_dll_dir_resolves_picked_ancestors_and_normalizes() {
        let root = std::env::temp_dir().join(format!("basalt-env-pick-{}", std::process::id()));
        let dll_dir = root
            .join(".venv")
            .join("Lib")
            .join("site-packages")
            .join("nvidia")
            .join("cu13")
            .join("bin")
            .join("x86_64");
        std::fs::create_dir_all(&dll_dir).unwrap();
        std::fs::write(dll_dir.join("cublas64_13.dll"), b"").unwrap();
        std::fs::write(dll_dir.join("cublasLt64_13.dll"), b"").unwrap();
        for picked in [
            root.clone(),
            root.join(".venv"),
            root.join(".venv").join("Lib").join("site-packages"),
            root.join(".venv").join("Lib").join("site-packages").join("nvidia"),
            root.join(".venv").join("Lib").join("site-packages").join("nvidia").join("cu13").join("bin"),
            dll_dir.clone(),
        ] {
            assert_eq!(find_env_dll_dir(&picked), Some(dll_dir.clone()), "{:?}", picked);
        }
        assert_eq!(normalize_env_dir(&root.to_string_lossy()), dll_dir.to_string_lossy());
        assert_eq!(normalize_env_dir("<missing>"), "<missing>");
        assert!(find_env_dll_dir(&root.join("no-such-dir")).is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    // ==================== models dir + scan ====================

    #[test]
    fn models_dir_configured_and_default() {
        assert_eq!(resolve_models_dir(Some("/data/models")).unwrap(), PathBuf::from("/data/models"));
        assert_eq!(resolve_models_dir(Some("   ")), resolve_models_dir(None));
        match dirs::download_dir() {
            Some(d) => assert_eq!(resolve_models_dir(None).unwrap(), d.join("basalt-models")),
            None => assert!(resolve_models_dir(None).is_err()),
        }
    }

    #[test]
    fn scan_models_in_roundtrip() {
        let dir = test_dir("scan-roundtrip");
        std::fs::write(dir.join("a.basalt"), b"x").unwrap();
        std::fs::create_dir_all(dir.join("nested/sub")).unwrap();
        std::fs::write(dir.join("nested/sub/b.basalt"), b"yy").unwrap();
        let models = scan_models_in(&dir).unwrap();
        let names: Vec<&str> = models.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, vec!["a", "nested/sub/b"]);
        assert_eq!(models[1].size_bytes, 2);
        remove_dir(&dir);
    }

    #[test]
    fn scan_is_case_insensitive() {
        let dir = test_dir("scan-case");
        std::fs::write(dir.join("Model.BASALT"), b"x").unwrap();
        let models = scan_models_in(&dir).unwrap();
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].name, "Model");
        remove_dir(&dir);
    }

    #[test]
    fn scan_skips_dirs_and_non_model() {
        let dir = test_dir("scan-skip");
        std::fs::create_dir_all(dir.join("folder.basalt")).unwrap();
        std::fs::write(dir.join("z.txt"), b"x").unwrap();
        std::fs::write(dir.join("old.gguf"), b"x").unwrap();
        assert!(!is_model_ext(Path::new("old.gguf")));
        std::fs::write(dir.join("ok.basalt"), b"x").unwrap();
        let models = scan_models_in(&dir).unwrap();
        assert_eq!(models.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), vec!["ok"]);
        assert!(scan_models_in(&dir.join("missing")).unwrap().is_empty());
        remove_dir(&dir);
    }

    #[test]
    fn scan_recurses_depth_capped_and_skips_symlink_dirs() {
        let dir = test_dir("scan-depth");
        std::fs::create_dir_all(dir.join("1/2/3")).unwrap();
        std::fs::write(dir.join("1/2/3/visible.basalt"), b"x").unwrap();
        std::fs::create_dir_all(dir.join("1/2/3/4")).unwrap();
        std::fs::write(dir.join("1/2/3/4/too-deep.basalt"), b"x").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&dir, dir.join("link")).unwrap();

        let models = scan_models_in(&dir).unwrap();
        let names: Vec<&str> = models.iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, vec!["1/2/3/visible"]);
        remove_dir(&dir);
    }

    #[test]
    fn get_models_dir_reports_path() {
        let dir = test_dir("get-dir");
        let info = get_models_dir(Some(dir.to_string_lossy().into_owned())).unwrap();
        assert!(info.exists);
        assert_eq!(PathBuf::from(info.path), dir);
        let missing = get_models_dir(Some(dir.join("nope").to_string_lossy().into_owned())).unwrap();
        assert!(!missing.exists);
        remove_dir(&dir);
    }

    // ==================== normalization / merge ====================

    #[test]
    fn normalize_strips_shard_suffix() {
        assert_eq!(
            normalize_model_key("Qwen3-30B-A3B-Q4_K_M-00001-of-00002.basalt"),
            "qwen3-30b-a3b-q4_k_m"
        );
        assert_eq!(normalize_model_key("org/repo-Basalt"), "repo");
        assert_eq!(normalize_model_key(r"a\b\X.BASALT"), "x");
    }

    #[test]
    fn family_key_normalizes_org_tag() {
        let tags = vec![serde_json::json!("base_model:Qwen/Qwen3-30B-A3B")];
        assert_eq!(
            family_key("x/Qwen3-30B-A3B-Basalt", &tags),
            family_key("Qwen3-30B-A3B-Q4_K_M-00001-of-00002", &[])
        );
    }

    #[test]
    fn catalog_marks_exact_and_family() {
        let family_local = vec![local("Qwen3-30B-A3B-Q4_K_M")];
        let groups = build_catalog(
            vec![(model_info("Qwen/Qwen3-30B-A3B-Basalt", 100), vec![])],
            Some(&family_local),
        );
        let m = &groups[0].models[0];
        assert!(m.downloaded);
        assert!(!m.exact_match, "different quant is family, not exact");
        assert_eq!(m.local_file.as_deref(), Some("Qwen3-30B-A3B-Q4_K_M.basalt"));
        assert!(groups[0].downloaded);

        let exact_local = vec![local("Qwen3-30B-A3B-Basalt")];
        let groups = build_catalog(
            vec![(model_info("Qwen/Qwen3-30B-A3B-Basalt", 100), vec![])],
            Some(&exact_local),
        );
        assert!(groups[0].models[0].downloaded);
        assert!(groups[0].models[0].exact_match);
    }

    #[test]
    fn catalog_group_downloaded() {
        let entries = vec![
            (model_info("org/alpha", 5), vec![]),
            (model_info("org/alpha-q4", 5), vec![]),
        ];
        let groups = build_catalog(entries.clone(), Some(&[local("alpha")]));
        assert_eq!(groups.len(), 1);
        assert!(groups[0].downloaded);
        // Documented family limitation: one local quant marks the whole family.
        assert!(groups[0].models.iter().all(|m| m.downloaded));

        let groups = build_catalog(entries, None);
        assert!(!groups[0].downloaded);
        assert!(groups[0].models.iter().all(|m| !m.downloaded));
    }

    #[test]
    fn catalog_degrades_on_scan_error() {
        let dir = test_dir("scan-error");
        let file = dir.join("not-a-dir.txt");
        std::fs::write(&file, b"x").unwrap();
        let (local, err) = local_models_for(Some(file.to_str().unwrap()));
        assert!(local.is_none());
        assert!(err.is_some());
        // Absent model dir is not an error.
        let (local, err) = local_models_for(Some(dir.join("missing").to_str().unwrap()));
        assert_eq!(local.unwrap().len(), 0);
        assert!(err.is_none());
        remove_dir(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn catalog_degrades_on_scan_permission_error() {
        use std::os::unix::fs::PermissionsExt;
        let dir = test_dir("scan-perm");
        let locked = dir.join("locked");
        std::fs::create_dir_all(&locked).unwrap();
        std::fs::write(locked.join("m.basalt"), b"x").unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        let (local, err) = local_models_for(Some(locked.to_str().unwrap()));
        // Running as root a 0o000 dir is still readable, so either outcome is valid;
        // the invariant is that an error is never swallowed into an empty success.
        assert_eq!(local.is_none(), err.is_some());
        let _ = std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755));
        remove_dir(&dir);
    }

    #[test]
    fn model_sort_key_orders() {
        let mut rows = vec![
            ("b", false, 10u64),
            ("a", false, 10),
            ("B", false, 10),
            ("z", true, 1),
            ("y", true, 5),
        ];
        rows.sort_by_key(|&(name, dl, dls)| model_sort_key(dl, dls, name, name));
        let order: Vec<&str> = rows.iter().map(|(n, _, _)| *n).collect();
        assert_eq!(order, vec!["y", "z", "a", "B", "b"]);
    }

    #[test]
    fn model_group_sort_orders() {
        let entries = vec![
            (model_info("org/beta", 500), vec![]),
            (model_info("org/gamma", 500), vec![]),
            (model_info("org/alpha", 5), vec![]),
        ];
        let groups = build_catalog(entries, Some(&[local("alpha")]));
        let families: Vec<&str> = groups.iter().map(|g| g.family.as_str()).collect();
        assert_eq!(families, vec!["alpha", "beta", "gamma"]);
        // Deterministic: same input, same order.
        let again = build_catalog(
            vec![
                (model_info("org/gamma", 500), vec![]),
                (model_info("org/beta", 500), vec![]),
                (model_info("org/alpha", 5), vec![]),
            ],
            Some(&[local("alpha")]),
        );
        assert_eq!(again.iter().map(|g| g.family.clone()).collect::<Vec<_>>(), families);
    }

    // ==================== download ====================

    #[test]
    fn download_repeat_requires_confirmation() {
        let dir = test_dir("download-exists");
        let existing = dir.join("m.basalt");
        std::fs::write(&existing, b"old").unwrap();
        assert!(ensure_download_target(&existing, false).is_err());
        assert!(ensure_download_target(&existing, true).is_ok());
        assert!(ensure_download_target(&dir.join("missing.basalt"), false).is_ok());
        assert_eq!(std::fs::read(&existing).unwrap(), b"old");
        remove_dir(&dir);
    }

    #[test]
    fn download_finalize_error_removes_part() {
        let dir = test_dir("download-finalize");
        let part = dir.join("x.basalt.part");
        std::fs::write(&part, b"partial").unwrap();
        let target = dir.join("target-is-a-dir");
        std::fs::create_dir_all(&target).unwrap();
        assert!(finalize_download(&part, &target).is_err());
        assert!(!part.exists(), ".part must be removed on finalize failure");
        remove_dir(&dir);
    }

    // ==================== Basalt config ====================

    fn read_json(path: &Path) -> serde_json::Value {
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    fn init_config(dir: &Path, value: &serde_json::Value) -> PathBuf {
        let path = dir.join("basalt_config.json");
        std::fs::write(&path, serde_json::to_vec(value).unwrap()).unwrap();
        path
    }

    #[test]
    fn config_read_write_backup() {
        let dir = test_dir("config-rw");
        let original = serde_json::json!({"version": 1, "server": {"port": 8080}});
        let path = init_config(&dir, &original);
        let original_bytes = std::fs::read(&path).unwrap();
        let backups = Mutex::new(HashSet::new());
        let p = path.to_string_lossy().into_owned();

        let read = read_basalt_config(p.clone()).unwrap();
        assert_eq!(read.value, original);
        let mut edited = read.value.clone();
        edited["server"]["port"] = serde_json::json!(9090);
        let stamp = write_basalt_config_core(&backups, p.clone(), edited.clone(), read.stamp).unwrap();

        assert_eq!(read_json(&path)["server"]["port"], serde_json::json!(9090));
        let bak = dir.join("basalt_config.json.bak");
        assert_eq!(std::fs::read(&bak).unwrap(), original_bytes);

        // Second Save with the returned stamp and no edits passes and keeps .bak.
        let stamp2 = write_basalt_config_core(&backups, p, edited, stamp).unwrap();
        assert!(stamp2.size > 0);
        assert_eq!(std::fs::read(&bak).unwrap(), original_bytes);
        remove_dir(&dir);
    }

    #[test]
    fn config_backup_per_path() {
        let dir = test_dir("config-per-path");
        let backups = Mutex::new(HashSet::new());
        let mut paths = vec![];
        for sub in ["a", "b"] {
            let d = dir.join(sub);
            std::fs::create_dir_all(&d).unwrap();
            let path = init_config(&d, &serde_json::json!({"v": 1}));
            let read = read_basalt_config(path.to_string_lossy().into_owned()).unwrap();
            write_basalt_config_core(&backups, path.to_string_lossy().into_owned(), read.value, read.stamp).unwrap();
            paths.push(d);
        }
        assert!(paths[0].join("basalt_config.json.bak").exists());
        assert!(paths[1].join("basalt_config.json.bak").exists());
        remove_dir(&dir);
    }

    #[test]
    fn config_existing_bak_not_overwritten() {
        let dir = test_dir("config-existing-bak");
        let path = init_config(&dir, &serde_json::json!({"v": 1}));
        let bak = dir.join("basalt_config.json.bak");
        std::fs::write(&bak, b"old-backup").unwrap();
        let backups = Mutex::new(HashSet::new());
        let read = read_basalt_config(path.to_string_lossy().into_owned()).unwrap();
        write_basalt_config_core(&backups, path.to_string_lossy().into_owned(), read.value, read.stamp).unwrap();
        assert_eq!(std::fs::read(&bak).unwrap(), b"old-backup");
        let timestamped = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter_map(|e| e.file_name().to_str().map(str::to_string))
            .any(|n| n.starts_with("basalt_config.json.") && n.ends_with(".bak") && n != "basalt_config.json.bak");
        assert!(timestamped, "expected a timestamped .bak next to the existing one");
        remove_dir(&dir);
    }

    #[test]
    fn config_write_aborts_on_mtime_change() {
        let dir = test_dir("config-mtime");
        let path = init_config(&dir, &serde_json::json!({"v": 1}));
        let backups = Mutex::new(HashSet::new());
        let read = read_basalt_config(path.to_string_lossy().into_owned()).unwrap();
        std::fs::write(&path, serde_json::to_vec(&serde_json::json!({"v": 2, "extra": true})).unwrap()).unwrap();
        let err = write_basalt_config_core(&backups, path.to_string_lossy().into_owned(), read.value, read.stamp).unwrap_err();
        assert!(err.contains("изменился"), "unexpected: {}", err);
        assert_eq!(read_json(&path)["v"], serde_json::json!(2));
        remove_dir(&dir);
    }

    #[test]
    fn config_write_rejects_type_change() {
        let dir = test_dir("config-types");
        let path = init_config(&dir, &serde_json::json!({"server": {"port": 8080}}));
        let backups = Mutex::new(HashSet::new());
        let read = read_basalt_config(path.to_string_lossy().into_owned()).unwrap();
        let mut edited = read.value.clone();
        edited["server"]["port"] = serde_json::json!("8080");
        let err = write_basalt_config_core(&backups, path.to_string_lossy().into_owned(), edited, read.stamp).unwrap_err();
        assert!(err.contains("Тип"), "unexpected: {}", err);
        assert_eq!(read_json(&path)["server"]["port"], serde_json::json!(8080));
        remove_dir(&dir);
    }

    #[test]
    fn config_write_readonly_target() {
        let dir = test_dir("config-readonly");
        let path = init_config(&dir, &serde_json::json!({"v": 1}));
        let mut perms = std::fs::metadata(&path).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&path, perms.clone()).unwrap();
        let backups = Mutex::new(HashSet::new());
        let read = read_basalt_config(path.to_string_lossy().into_owned()).unwrap();
        let err = write_basalt_config_core(&backups, path.to_string_lossy().into_owned(), read.value.clone(), read.stamp).unwrap_err();
        assert!(err.contains("только для чтения"), "unexpected: {}", err);
        perms.set_readonly(false);
        let _ = std::fs::set_permissions(&path, perms);
        assert_eq!(read_json(&path)["v"], serde_json::json!(1));
        remove_dir(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn config_preserves_0600() {
        use std::os::unix::fs::PermissionsExt;
        let dir = test_dir("config-mode");
        let path = init_config(&dir, &serde_json::json!({"v": 1}));
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        let backups = Mutex::new(HashSet::new());
        let read = read_basalt_config(path.to_string_lossy().into_owned()).unwrap();
        write_basalt_config_core(&backups, path.to_string_lossy().into_owned(), read.value, read.stamp).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        remove_dir(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn config_writes_through_symlink() {
        let dir = test_dir("config-symlink");
        let real = dir.join("real.json");
        std::fs::write(&real, serde_json::to_vec(&serde_json::json!({"v": 1})).unwrap()).unwrap();
        let link = dir.join("link.json");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let backups = Mutex::new(HashSet::new());
        let read = read_basalt_config(link.to_string_lossy().into_owned()).unwrap();
        assert_eq!(PathBuf::from(&read.path), std::fs::canonicalize(&real).unwrap());
        let mut edited = read.value.clone();
        edited["v"] = serde_json::json!(2);
        write_basalt_config_core(&backups, link.to_string_lossy().into_owned(), edited, read.stamp).unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(read_json(&real)["v"], serde_json::json!(2));
        assert!(dir.join("real.json.bak").exists());
        remove_dir(&dir);
    }

    #[test]
    fn config_windows_old_restore() {
        let dir = test_dir("config-old-restore");
        let path = dir.join("basalt_config.json");
        std::fs::write(dir.join("basalt_config.json.old.1700000000"), br#"{"v": 7}"#).unwrap();
        let read = read_basalt_config(path.to_string_lossy().into_owned()).unwrap();
        assert_eq!(read.value["v"], serde_json::json!(7));
        assert!(path.exists());
        assert!(!dir.join("basalt_config.json.old.1700000000").exists());
        remove_dir(&dir);
    }

    #[test]
    fn config_windows_old_collision() {
        let dir = test_dir("config-old-collision");
        let path = init_config(&dir, &serde_json::json!({"v": 1}));
        std::fs::write(dir.join("basalt_config.json.old.1"), b"leftover").unwrap();

        let backups = Mutex::new(HashSet::new());
        let read = read_basalt_config(path.to_string_lossy().into_owned()).unwrap();
        let mut edited = read.value.clone();
        edited["v"] = serde_json::json!(2);
        write_basalt_config_core(&backups, path.to_string_lossy().into_owned(), edited, read.stamp).unwrap();
        assert_eq!(read_json(&path)["v"], serde_json::json!(2));

        // Exercise the Windows swap directly: a leftover .old must not block it.
        let tmp = dir.join("basalt_config.json.tmp");
        std::fs::write(&tmp, serde_json::to_vec(&serde_json::json!({"v": 3})).unwrap()).unwrap();
        two_phase_rename(&tmp, &path).unwrap();
        assert_eq!(read_json(&path)["v"], serde_json::json!(3));
        assert!(!tmp.exists());
        assert!(dir.join("basalt_config.json.old.1").exists());
        remove_dir(&dir);
    }

    #[test]
    fn config_read_errors() {
        let dir = test_dir("config-errors");
        assert!(read_basalt_config("".into()).is_err());
        let missing = dir.join("none.json");
        assert!(read_basalt_config(missing.to_string_lossy().into_owned()).is_err());
        let bad = dir.join("bad.json");
        std::fs::write(&bad, b"{not json").unwrap();
        let err = read_basalt_config(bad.to_string_lossy().into_owned()).unwrap_err();
        assert!(err.contains("JSON"), "unexpected: {}", err);
        remove_dir(&dir);
    }

    /// Fake process for lifecycle tests. Tokio's spawn needs a runtime context.
    #[cfg(unix)]
    fn fake_child(script: &str) -> Child {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                Command::new("/bin/sh")
                    .args(["-c", script])
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                    .unwrap()
            })
    }

    #[cfg(unix)]
    fn reap_fake(mut child: Child) -> std::process::ExitStatus {
        for _ in 0..500 {
            if let Some(status) = child.try_wait().unwrap() {
                return status;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("fake child did not exit");
    }

    #[test]
    fn tunnel_attempts_count_consecutive_short_sessions() {
        // Existing test updated under 0-based semantics (long session resets to 0).
        let short = Duration::from_secs(5);
        assert_eq!(tunnel_next_attempt(0, short), 1);
        assert_eq!(tunnel_next_attempt(1, short), 2);
        assert_eq!(tunnel_next_attempt(2, short), 3);
        assert_eq!(tunnel_next_attempt(9, short), 10);
        // A healthy session resets the failure streak to 0.
        assert_eq!(tunnel_next_attempt(3, TUNNEL_HEALTHY_SESSION), 0);
        assert_eq!(tunnel_next_attempt(7, Duration::from_secs(61)), 0);
        // Spawn error is +1 (session 0).
        assert_eq!(tunnel_next_attempt(2, Duration::ZERO), 3);
        // Documented sequences: max=3 fails after three short sessions; healthy resets.
        let mut failures = 0u32;
        for expected in [1u32, 2, 3] {
            failures = tunnel_next_attempt(failures, short);
            assert_eq!(failures, expected);
        }
        assert!(failures as u64 >= 3);
        failures = tunnel_next_attempt(failures, Duration::from_secs(61));
        assert_eq!(failures, 0);
        for expected in [1u32, 2, 3] {
            failures = tunnel_next_attempt(failures, short);
            assert_eq!(failures, expected);
        }
    }

    #[test]
    fn ssh_args_matches_script() {
        let launch = TunnelLaunch {
            host: "root@167.99.134.201".to_string(),
            port: 2222,
            remote: "172.19.0.1:8090:127.0.0.1:8080".to_string(),
            keepalive: 30,
            delay_secs: 10,
            max_attempts: 0,
        };
        assert_eq!(
            ssh_args(&launch),
            vec![
                "-N", "-T", "-p", "2222", "-o", "BatchMode=yes", "-o",
                "ServerAliveInterval=30", "-o", "ServerAliveCountMax=3", "-o",
                "ExitOnForwardFailure=yes", "-o", "StrictHostKeyChecking=accept-new",
                "-R", "172.19.0.1:8090:127.0.0.1:8080", "root@167.99.134.201"
            ]
        );
    }

    #[test]
    fn parse_tunnel_launch_ranges_and_defaults() {
        let base = |extra: serde_json::Value| serde_json::json!({"tunnel": {
            "ssh_host": "root@example", "ssh_port": 2222,
            "remote_spec": "172.19.0.1:8090:127.0.0.1:8080", "keepalive_secs": 30,
            "restart_delay_secs": extra.get("d").cloned().unwrap_or(serde_json::json!(10)),
            "restart_max_attempts": extra.get("m").cloned().unwrap_or(serde_json::json!(0))
        }});
        let defaults = parse_tunnel_launch(&serde_json::json!({"tunnel": {
            "ssh_host": "root@example", "remote_spec": "172.19.0.1:8090:127.0.0.1:8080"
        }})).unwrap();
        assert_eq!(defaults.delay_secs, 10);
        assert_eq!(defaults.max_attempts, 0);
        let ok = parse_tunnel_launch(&base(serde_json::json!({"d": 1, "m": 1000}))).unwrap();
        assert_eq!(ok.delay_secs, 1);
        assert_eq!(ok.max_attempts, 1000);
        let err0 = parse_tunnel_launch(&base(serde_json::json!({"d": 0}))).unwrap_err();
        assert!(err0.contains("restart_delay_secs") && err0.contains("от 1 до 3600"), "{}", err0);
        for (d, m) in [
            (serde_json::json!(4000), serde_json::json!(0)),
            (serde_json::json!(10), serde_json::json!(1001)),
            (serde_json::json!("abc"), serde_json::json!(0)),
            (serde_json::json!(-1), serde_json::json!(0)),
            (serde_json::json!(1.5), serde_json::json!(0)),
            (serde_json::json!(null), serde_json::json!(0)),
            (serde_json::json!(10), serde_json::json!("abc")),
            (serde_json::json!(10), serde_json::json!(-1)),
            (serde_json::json!(10), serde_json::json!(1.5)),
            (serde_json::json!(10), serde_json::json!(null)),
        ] {
            assert!(parse_tunnel_launch(&base(serde_json::json!({"d": d, "m": m}))).is_err(), "{:?} {:?}", d, m);
        }
        let dash = serde_json::json!({"tunnel": {
            "ssh_host": "-oProxyCommand=evil", "remote_spec": "172.19.0.1:8090:127.0.0.1:8080"
        }});
        assert!(parse_tunnel_launch(&dash).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn tunnel_status_follows_child_not_active() {
        // `active` stays true during backoff, but a dead ssh must not read running.
        let mut state = TunnelState {
            active: true,
            child: Some(fake_child("exit 1")),
            ..Default::default()
        };
        let deadline = Instant::now() + Duration::from_secs(5);
        while tunnel_running(&mut state) {
            assert!(Instant::now() < deadline, "fake ssh did not exit");
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(state.active);
        assert!(state.child.is_none());

        // A live child is running.
        let mut live = TunnelState {
            active: true,
            child: Some(fake_child("sleep 5")),
            ..Default::default()
        };
        assert!(tunnel_running(&mut live));
        if let Some(mut c) = live.child.take() {
            let _ = c.start_kill();
            let _ = reap_fake(c);
        }
    }

    #[test]
    fn tunnel_backoff_reads_restarting_and_stop_ends_it() {
        // Backoff: supervisor alive, ssh child already reaped.
        let mut state = TunnelState {
            active: true,
            ..Default::default()
        };
        let running = tunnel_running(&mut state);
        assert!(!running);
        assert_eq!(tunnel_status_line(running, state.active, false, false, 0), "restarting");

        // Stop during backoff must be accepted and clear `active`; the supervisor
        // returns on `!active` (poll loop and 1s backoff slices), so it ends here.
        let (child, was_active) = take_tunnel_for_stop(&mut state);
        assert!(child.is_none());
        assert!(was_active);
        assert!(!state.active);
        assert_eq!(tunnel_status_line(false, state.active, false, false, 0), "stopped");
    }

    #[cfg(unix)]
    #[test]
    fn basalt_poll_cannot_steal_exit_from_monitor() {
        let mut state = BasaltState {
            active: true,
            child: Some(fake_child("exit 1")),
            ..Default::default()
        };

        // Frequent status polling must leave the child (and its exit) alone.
        for _ in 0..20 {
            let (active, _) = basalt_status_snapshot(&state);
            assert!(active);
            assert!(state.child.is_some());
            std::thread::sleep(Duration::from_millis(10));
        }

        // The monitor's reap sees the exit exactly once, so crash + restart survive.
        let deadline = Instant::now() + Duration::from_secs(5);
        let status = loop {
            if let Some(status) = reap_basalt(&mut state) {
                break status.expect("reap error");
            }
            assert!(Instant::now() < deadline, "fake basalt did not exit");
            std::thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(status.code(), Some(1));
        assert!(state.child.is_none());
        assert!(state.active); // restart still pending
        assert!(reap_basalt(&mut state).is_none());
    }

    #[test]
    fn basalt_start_refused_during_backoff() {
        // Backoff: child already gone, but a second supervisor must not start.
        let backing_off = BasaltState {
            active: true,
            ..Default::default()
        };
        assert!(basalt_start_guard(&backing_off).is_err());
        assert!(basalt_start_guard(&BasaltState::default()).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn basalt_second_start_keeps_single_child() {
        let mut state = BasaltState {
            active: true,
            child: Some(fake_child("sleep 5")),
            ..Default::default()
        };
        assert!(basalt_start_guard(&state).is_err());
        assert!(state.child.is_some(), "first child must stay the only one");
        if let Some(mut c) = state.child.take() {
            let _ = c.start_kill();
            let _ = reap_fake(c);
        }
    }

    // ==================== round4-basalt-parity ====================

    #[test]
    fn effective_config_file_sources() {
        let dir = test_dir("effective");
        let cfg_file = dir.join("basalt_config.json");
        std::fs::write(&cfg_file, b"{}").unwrap();

        let none = serde_json::json!({});
        assert_eq!(effective_config_file(&none), None);

        let default = serde_json::json!({"basalt_config_dir": dir.to_string_lossy()});
        assert_eq!(effective_config_file(&default), Some(cfg_file.clone()));

        let manual = serde_json::json!({
            "basalt_config_dir": dir.to_string_lossy(),
            "basalt_extra_args": "serve --config other.json --port 1"
        });
        assert_eq!(effective_config_file(&manual), Some(PathBuf::from("other.json")));

        let explicit = serde_json::json!({
            "basalt_config_file": "explicit.json",
            "basalt_config_dir": dir.to_string_lossy(),
            "basalt_extra_args": "--config other.json"
        });
        assert_eq!(effective_config_file(&explicit), Some(PathBuf::from("explicit.json")));
        remove_dir(&dir);
    }

    #[test]
    fn launch_config_default_and_manual_config() {
        let dir = test_dir("launch-config");
        let cfg_file = dir.join("basalt_config.json");
        std::fs::write(&cfg_file, b"{}").unwrap();

        let default_cfg = serde_json::json!({"basalt_config_dir": dir.to_string_lossy()});
        let lc = launch_config(&default_cfg);
        assert_eq!(lc.effective_config, Some(cfg_file.to_string_lossy().into_owned()));
        assert_eq!(lc.args, vec!["serve", "--config", cfg_file.to_string_lossy().as_ref()]);

        // Manual config wins default: default is NOT substituted, serve is not lost/duplicated.
        let manual_cfg = serde_json::json!({
            "basalt_config_dir": dir.to_string_lossy(),
            "basalt_extra_args": "serve --config other.json --port 1"
        });
        let lc = launch_config(&manual_cfg);
        assert_eq!(lc.effective_config, Some("other.json".to_string()));
        assert_eq!(lc.args, vec!["serve", "--config", "other.json", "--port", "1"]);
        assert!(lc.ignored_manual_flags.is_empty());

        // Manual config without default file still gives effective config.
        let manual_only = serde_json::json!({"basalt_extra_args": "--config other.json"});
        let lc = launch_config(&manual_only);
        assert_eq!(lc.effective_config, Some("other.json".to_string()));
        assert_eq!(lc.args, vec!["serve", "--config", "other.json"]);
        remove_dir(&dir);
    }

    #[test]
    fn legacy_serve_preserved() {
        let cfg = serde_json::json!({"basalt_extra_args": "serve --port 8080"});
        let lc = launch_config(&cfg);
        assert_eq!(lc.effective_config, None);
        assert_eq!(lc.args, vec!["serve", "--port", "8080"]);
        assert_eq!(preview_basalt_effective(&cfg).unwrap().args, vec!["serve", "--port", "8080"]);
    }

    #[test]
    fn launch_config_strips_manual_flags_and_serve() {
        let cfg = serde_json::json!({
            "basalt_config_file": "explicit.json",
            "basalt_extra_args": "serve --config other.json --port 1"
        });
        let lc = launch_config(&cfg);
        assert_eq!(lc.effective_config, Some("explicit.json".to_string()));
        assert_eq!(lc.args, vec!["serve", "--config", "explicit.json", "--port", "1"]);
        assert_eq!(lc.ignored_manual_flags, vec!["--config"]);

        // Quoted value with spaces is one token.
        let quoted = serde_json::json!({
            "basalt_config_file": "explicit.json",
            "basalt_extra_args": "--config \"other file.json\" --port 1"
        });
        let lc = launch_config(&quoted);
        assert_eq!(lc.args, vec!["serve", "--config", "explicit.json", "--port", "1"]);
        assert_eq!(lc.ignored_manual_flags, vec!["--config"]);

        // --config=value form and trailing --config.
        let eq = serde_json::json!({
            "basalt_config_file": "explicit.json",
            "basalt_extra_args": "--config=other.json --port 1"
        });
        let lc = launch_config(&eq);
        assert_eq!(lc.args, vec!["serve", "--config", "explicit.json", "--port", "1"]);

        let trailing = serde_json::json!({
            "basalt_config_file": "explicit.json",
            "basalt_extra_args": "--port 1 --config"
        });
        let lc = launch_config(&trailing);
        assert_eq!(lc.args, vec!["serve", "--config", "explicit.json", "--port", "1"]);
        assert_eq!(lc.ignored_manual_flags, vec!["--config"]);

        // Next token starting with `-` is not eaten.
        let dash_next = serde_json::json!({
            "basalt_config_file": "explicit.json",
            "basalt_extra_args": "--config --port 1"
        });
        let lc = launch_config(&dash_next);
        assert_eq!(lc.args, vec!["serve", "--config", "explicit.json", "--port", "1"]);
        assert_eq!(lc.ignored_manual_flags, vec!["--config"]);
    }

    #[test]
    fn launch_config_strips_manual_key_flags() {
        let cfg = serde_json::json!({
            "basalt_api_key": "sk-fieldsecret",
            "basalt_extra_args": "--api-key \"old key\" --api-key-file old.txt --port 8080"
        });
        let lc = launch_config(&cfg);
        assert!(lc.needs_api_key_file);
        assert_eq!(lc.api_key.as_deref(), Some("sk-fieldsecret"));
        assert_eq!(lc.ignored_manual_flags, vec!["--api-key", "--api-key-file"]);
        assert!(!lc.args.iter().any(|a| a.contains("sk-fieldsecret")));
        assert!(!lc.args.iter().any(|a| a == "old key" || a == "old.txt"));
        assert_eq!(lc.args[0], "serve");
        assert_eq!(lc.args[1], "--api-key-file");
        let expected = api_key_run_path().unwrap();
        assert_eq!(lc.args[2], expected.to_string_lossy());
        assert_eq!(lc.args[3], "--port");
        assert_eq!(lc.args[4], "8080");
        assert!(expected.ends_with(format!("basalt-manager/run/api-key.{}", std::process::id())));

        let eq = serde_json::json!({
            "basalt_api_key": "sk-fieldsecret",
            "basalt_extra_args": "--api-key=one --api-key-file=two --port 1"
        });
        let lc = launch_config(&eq);
        assert_eq!(lc.args.last().map(|s| s.as_str()), Some("1"));
        assert!(!lc.args.iter().any(|a| a.contains("one") || a.contains("two")));

        // Next token starting with `-` is not eaten.
        let dash_next = serde_json::json!({
            "basalt_api_key": "sk-fieldsecret",
            "basalt_extra_args": "--api-key --port 1"
        });
        let lc = launch_config(&dash_next);
        assert!(lc.args.contains(&"--port".to_string()));
        assert!(lc.args.contains(&"1".to_string()));
    }

    #[test]
    fn launch_config_manual_key_stays_when_field_empty() {
        let cfg = serde_json::json!({"basalt_extra_args": "--api-key \"sk-secret123\" --port 1"});
        let lc = launch_config(&cfg);
        assert!(!lc.needs_api_key_file);
        assert_eq!(lc.api_key.as_deref(), Some("sk-secret123"));
        assert_eq!(lc.args, vec!["--api-key", "sk-secret123", "--port", "1"]);
        assert_eq!(secrets_from_effective(&cfg), vec!["sk-secret123".to_string()]);
        let pv = preview_basalt_effective(&cfg).unwrap();
        assert_eq!(pv.args, vec!["--api-key", "[REDACTED]", "--port", "1"]);
        assert!(pv.redacted);
    }

    #[test]
    fn preview_masks_api_key() {
        let cfg = serde_json::json!({"basalt_extra_args": "--api-key sk-secret123 --api-key=sk-eq456"});
        let pv = preview_basalt_effective(&cfg).unwrap();
        assert!(pv.redacted);
        assert_eq!(pv.args, vec!["--api-key", "[REDACTED]", "--api-key=[REDACTED]"]);
        assert!(!pv.display.contains("sk-secret123"), "{}", pv.display);
        assert!(!pv.display.contains("sk-eq456"), "{}", pv.display);
    }

    #[test]
    fn preview_rejects_model_alias_with_effective_config() {
        for extra in ["--model foo", "--model=foo", "--alias foo", "--alias=foo"] {
            let cfg = serde_json::json!({
                "basalt_config_file": "explicit.json",
                "basalt_extra_args": extra
            });
            assert!(preview_basalt_effective(&cfg.clone()).is_err(), "{}", extra);
            assert!(reject_launch_model_args(&launch_config(&cfg)).is_err(), "{}", extra);
        }
        let legacy = serde_json::json!({"basalt_extra_args": "--model foo"});
        assert!(reject_launch_model_args(&launch_config(&legacy)).is_ok());
        assert!(preview_basalt_effective(&legacy).is_ok());
    }

    #[test]
    fn launch_config_secrets_field_and_manual() {
        let cfg = serde_json::json!({
            "basalt_api_key": "sk-fieldsecret",
            "basalt_extra_args": "--api-key manualsecret"
        });
        assert_eq!(
            secrets_from_effective(&cfg),
            vec!["sk-fieldsecret".to_string(), "manualsecret".to_string()]
        );
        assert!(secrets_from_effective(&serde_json::json!({})).is_empty());
    }

    #[test]
    fn merge_env_path_separators() {
        let existing = OsStr::new("A:B");
        assert_eq!(merge_env_path(existing, "C;D", ';'), Some(OsString::from("C;D;A;B")));
        assert_eq!(merge_env_path(existing, "C:D", ':'), Some(OsString::from("C:D:A:B")));
        assert_eq!(merge_env_path(existing, "  ", ':'), None);
        assert_eq!(merge_env_path(existing, " ; ; ", ';'), None);
        assert_eq!(merge_env_path(OsStr::new(""), "C", ':'), Some(OsString::from("C")));
        assert_eq!(percent_lit(), path_list_separator().to_string());
        let lc = launch_config(&serde_json::json!({"basalt_env_path": "C:\\venv\\bin"}));
        let env = lc.env_path.unwrap();
        let text = env.to_string_lossy();
        assert!(text.starts_with("C:\\venv\\bin"), "{}", text);
    }

    fn percent_lit() -> String {
        if cfg!(windows) { ";".to_string() } else { ":".to_string() }
    }

    #[cfg(unix)]
    #[test]
    fn api_key_file_private_permissions_and_content() {
        use std::os::unix::fs::PermissionsExt;
        let base = test_dir("key-file");
        let path = run_api_key_path_in(&base, 4242);
        assert_eq!(api_key_file_name(4242), "api-key.4242");
        assert!(path.ends_with("basalt-manager/run/api-key.4242"));
        write_api_key_file(&path, "sk-secret123").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "sk-secret123\n");
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let run_mode = std::fs::metadata(path.parent().unwrap()).unwrap().permissions().mode() & 0o777;
        assert_eq!(run_mode, 0o700);
        let cfg_mode = std::fs::metadata(path.parent().unwrap().parent().unwrap()).unwrap().permissions().mode() & 0o777;
        assert_eq!(cfg_mode, 0o700);
        remove_dir(&base);
    }

    #[test]
    fn cleanup_stale_key_files_dead_live_current() {
        let base = test_dir("stale-keys");
        let run_dir = base.join("run");
        std::fs::create_dir_all(&run_dir).unwrap();
        let old = SystemTime::now() - Duration::from_secs(25 * 3600);
        let make = |name: &str, old_mtime: bool| -> PathBuf {
            let p = run_dir.join(name);
            std::fs::write(&p, b"x").unwrap();
            if old_mtime {
                let f = std::fs::OpenOptions::new().write(true).open(&p).unwrap();
                f.set_modified(old).unwrap();
            }
            p
        };
        let current = std::process::id();
        let dead = 4_000_000u32;
        let stale_dead = make(&format!("api-key.{}", dead), true);
        let fresh_dead = make(&format!("api-key.{}", dead + 1), false);
        let current_file = make(&format!("api-key.{}", current), true);
        let live_pid = 1u32;
        let live_file = make(&format!("api-key.{}", live_pid), true);
        cleanup_stale_key_files(&run_dir, SystemTime::now(), current);
        assert!(!stale_dead.exists(), "stale dead pid removed");
        assert!(fresh_dead.exists(), "fresh file kept");
        assert!(current_file.exists(), "current pid kept");
        if is_pid_alive(live_pid) {
            assert!(live_file.exists(), "live pid kept");
        }
        assert!(is_pid_alive(current));
        remove_dir(&base);
    }

    #[cfg(unix)]
    #[test]
    fn save_config_writes_0600_always_and_dirs_0700() {
        use std::os::unix::fs::PermissionsExt;
        for with_key in [false, true] {
            let base = test_dir(if with_key { "save-cfg-key" } else { "save-cfg-nokey" });
            let app_dir = base.join("basalt-manager");
            let path = app_dir.join("config.json");
            let cfg = if with_key {
                serde_json::json!({"basalt_api_key": "sk-secret123"})
            } else {
                serde_json::json!({"basalt_path": "/opt/basalt"})
            };
            save_config_in(&path, &cfg).unwrap();
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "config.json 0600 always");
            let dir_mode = std::fs::metadata(&app_dir).unwrap().permissions().mode() & 0o777;
            assert_eq!(dir_mode, 0o700, "config dir 0700");
            assert_eq!(read_json(&path), cfg);
            let leftovers: Vec<_> = std::fs::read_dir(&app_dir)
                .unwrap()
                .flatten()
                .filter_map(|e| e.file_name().to_str().map(str::to_string))
                .filter(|n| n.contains(".tmp."))
                .collect();
            assert!(leftovers.is_empty(), "tmp removed");
            remove_dir(&base);
        }
    }

    #[test]
    fn finalize_download_with_branches() {
        let dir = test_dir("finalize-with");
        // Success without existing dest.
        let part = dir.join("a.part");
        let dest = dir.join("a.basalt");
        let old = dir.join("a.basalt.old.1");
        std::fs::write(&part, b"new").unwrap();
        finalize_download_with(&part, &dest, &old, |f, t| std::fs::rename(f, t)).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), b"new");
        assert!(!part.exists());

        // Existing dest swapped through old and old removed.
        std::fs::write(&dest, b"old").unwrap();
        std::fs::write(&part, b"new2").unwrap();
        finalize_download_with(&part, &dest, &old, |f, t| std::fs::rename(f, t)).unwrap();
        assert_eq!(std::fs::read(&dest).unwrap(), b"new2");
        assert!(!old.exists());

        // First rename fails: dest untouched, part removed.
        std::fs::write(&dest, b"old3").unwrap();
        std::fs::write(&part, b"new3").unwrap();
        let err = finalize_download_with(&part, &dest, &old, |_f, _t| {
            Err(std::io::Error::new(std::io::ErrorKind::Other, "first fail"))
        })
        .unwrap_err();
        assert!(!err.is_empty());
        assert_eq!(std::fs::read(&dest).unwrap(), b"old3");
        assert!(!part.exists());

        // Second rename fails: old restored to dest, Err mentions old path.
        std::fs::write(&dest, b"old4").unwrap();
        std::fs::write(&part, b"new4").unwrap();
        let calls = std::cell::Cell::new(0);
        let err = finalize_download_with(&part, &dest, &old, |f, t| {
            let n = calls.get() + 1;
            calls.set(n);
            if n == 2 {
                Err(std::io::Error::new(std::io::ErrorKind::Other, "second fail"))
            } else {
                std::fs::rename(f, t)
            }
        })
        .unwrap_err();
        assert!(err.contains(&old.to_string_lossy().to_string()), "{}", err);
        assert_eq!(std::fs::read(&dest).unwrap(), b"old4");
        assert!(!old.exists());
        assert!(!part.exists());
        remove_dir(&dir);
    }

    #[test]
    fn recover_old_downloads_sweep() {
        let dir = test_dir("recover-old");
        let nested = dir.join("sub");
        std::fs::create_dir_all(&nested).unwrap();

        // dest absent, multiple olds: newest restored, rest removed.
        std::fs::write(dir.join("a.basalt.old.100"), b"older").unwrap();
        std::fs::write(dir.join("a.basalt.old.200"), b"newest").unwrap();
        // dest exists: old removed, dest kept.
        std::fs::write(dir.join("b.basalt"), b"current").unwrap();
        std::fs::write(dir.join("b.basalt.old.5"), b"leftover").unwrap();
        // nested recovered.
        std::fs::write(nested.join("c.basalt.old.7"), b"nested").unwrap();

        recover_old_downloads(&dir);
        assert_eq!(std::fs::read(dir.join("a.basalt")).unwrap(), b"newest");
        assert!(!dir.join("a.basalt.old.100").exists());
        assert!(!dir.join("a.basalt.old.200").exists());
        assert_eq!(std::fs::read(dir.join("b.basalt")).unwrap(), b"current");
        assert!(!dir.join("b.basalt.old.5").exists());
        assert_eq!(std::fs::read(nested.join("c.basalt")).unwrap(), b"nested");
        assert!(!nested.join("c.basalt.old.7").exists());
        remove_dir(&dir);
    }

    #[test]
    fn logs_ring_cap_overflow_clear() {
        let mut buf = LogBuffer::new();
        for i in 0..LOG_CAP {
            buf.push("basalt", "stdout", format!("line {}", i));
        }
        assert_eq!(buf.lines.len(), 2000);
        assert_eq!(buf.lines.front().unwrap().seq, 1);
        buf.push("basalt", "stderr", "extra".to_string());
        assert_eq!(buf.lines.len(), 2000);
        assert_eq!(buf.lines.front().unwrap().seq, 2);
        let all = buf.since(None);
        assert_eq!(all.last().unwrap().seq, 2001);
        assert!(all.windows(2).all(|w| w[0].seq < w[1].seq));
        let since = buf.since(Some(2000));
        assert_eq!(since.len(), 1);
        assert_eq!(since[0].seq, 2001);
        assert_eq!(since[0].source, "basalt");
        assert_eq!(since[0].stream, "stderr");
        buf.clear();
        assert!(buf.since(None).is_empty());
        buf.push("ssh", "stdout", "after clear".to_string());
        assert_eq!(buf.since(None)[0].seq, 2002, "clear keeps seq");
    }

    #[test]
    fn get_logs_since_and_clear_helpers() {
        let mut buf = LogBuffer::new();
        buf.push("basalt", "stdout", "a".into());
        buf.push("ssh", "stderr", "b".into());
        assert_eq!(buf.since(None).len(), 2);
        assert_eq!(buf.since(Some(1)).len(), 1);
        assert_eq!(buf.since(Some(0)).len(), 2);
        assert!(buf.since(Some(2)).is_empty());
        buf.clear();
        assert!(buf.since(None).is_empty());
    }

    #[test]
    fn redact_log_line_secrets() {
        let secret = "sk secret123";
        let secrets = vec![secret.to_string()];
        let raw = redact_log_line("using sk secret123 now", &secrets);
        assert!(!raw.contains(secret), "{}", raw);
        assert!(raw.contains("[REDACTED]"));
        let enc = urlencoding::encode(secret).into_owned();
        let url_line = redact_log_line(&format!("url=sk%20secret123&x=1"), &secrets);
        assert!(!url_line.contains(&enc), "{}", url_line);
        let plus_line = redact_log_line("plus sk+secret123 end", &secrets);
        assert!(!plus_line.contains("sk+secret123"), "{}", plus_line);
        // Short secret (<6) does not corrupt the log.
        let short = vec!["abc".to_string()];
        assert_eq!(redact_log_line("value abc ok", &short), "value abc ok");
        // --api-key forms masked.
        let flag = redact_log_line("run --api-key sk-abcdef --api-key=xyz --api-key-file /tmp/key --api-key-file=/tmp/k2", &[]);
        assert!(!flag.contains("sk-abcdef"), "{}", flag);
        assert!(!flag.contains("xyz"), "{}", flag);
        assert!(!flag.contains("/tmp/key"), "{}", flag);
        assert!(flag.contains("[REDACTED]"));
    }

    #[test]
    fn current_secret_updated_on_save_settings() {
        let secrets = RwLock::new(vec![]);
        let cfg = serde_json::json!({"basalt_api_key": "sk-first123", "basalt_extra_args": "--api-key manualkey"});
        set_secrets_from_effective(&secrets, &cfg);
        assert_eq!(secrets.read().unwrap().clone(), vec!["sk-first123".to_string(), "manualkey".to_string()]);
        let updated = serde_json::json!({"basalt_api_key": "sk-second456"});
        set_secrets_from_effective(&secrets, &updated);
        assert_eq!(secrets.read().unwrap().clone(), vec!["sk-second456".to_string()]);
        secrets.write().unwrap().clear();
        assert!(secrets.read().unwrap().is_empty());
    }

    #[test]
    fn check_types_append_rules() {
        // models: [] -> object with non-empty model ok.
        assert!(check_types("", &serde_json::json!({"models": []}), &serde_json::json!({"models": [{"model": "m.basalt"}]})).is_ok());
        // models: [] -> string rejected.
        assert!(check_types("", &serde_json::json!({"models": []}), &serde_json::json!({"models": ["m.basalt"]})).is_err());
        // models append object without model rejected.
        assert!(check_types("", &serde_json::json!({"models": []}), &serde_json::json!({"models": [{"gpu": 0}]})).is_err());
        assert!(check_types("", &serde_json::json!({"models": []}), &serde_json::json!({"models": [{"model": ""}]})).is_err());
        // Type change of existing models[0].model rejected.
        assert!(check_types(
            "",
            &serde_json::json!({"models": [{"model": "a.basalt"}]}),
            &serde_json::json!({"models": [{"model": 1}]})
        ).is_err());
        // Existing model entry type change rejected.
        assert!(check_types(
            "",
            &serde_json::json!({"models": [{"model": "a.basalt"}]}),
            &serde_json::json!({"models": ["a.basalt"]})
        ).is_err());
        // Other array: same scalar type append ok; wrong type rejected.
        assert!(check_types(
            "",
            &serde_json::json!({"server": {"allowed-host": ["a"]}}),
            &serde_json::json!({"server": {"allowed-host": ["a", "b"]}})
        ).is_ok());
        assert!(check_types(
            "",
            &serde_json::json!({"server": {"allowed-host": ["a"]}}),
            &serde_json::json!({"server": {"allowed-host": ["a", 1]}})
        ).is_err());
        assert!(check_types(
            "",
            &serde_json::json!({"server": {"allowed-host": ["a"]}}),
            &serde_json::json!({"server": {"allowed-host": ["a", {}]}})
        ).is_err());
        // Empty original array accepts scalars only.
        assert!(check_types(
            "",
            &serde_json::json!({"engine": {"control-vector-layer-range": []}}),
            &serde_json::json!({"engine": {"control-vector-layer-range": [0, 5]}})
        ).is_ok());
        assert!(check_types(
            "",
            &serde_json::json!({"engine": {"control-vector-layer-range": []}}),
            &serde_json::json!({"engine": {"control-vector-layer-range": [[]]}})
        ).is_err());
        // Shrinking array still rejected.
        assert!(check_types(
            "",
            &serde_json::json!({"models": [{"model": "a.basalt"}]}),
            &serde_json::json!({"models": []})
        ).is_err());
    }

    // ==================== gate#2 backend fixes ====================

    #[test]
    fn commit_config_replacement_windows_missing_dest() {
        let dir = test_dir("commit-cfg-win-absent");
        let tmp = dir.join("config.json.tmp");
        let path = dir.join("config.json");
        std::fs::write(&tmp, b"{}").unwrap();
        assert!(!path.exists());
        // windows=true with absent dest must plain-rename, not fail two-phase.
        commit_config_replacement(&tmp, &path, true).unwrap();
        assert!(path.exists());
        assert_eq!(std::fs::read(&path).unwrap(), b"{}");
        assert!(!tmp.exists());

        // Existing dest on windows uses two_phase_rename and replaces.
        let tmp2 = dir.join("config.json.tmp2");
        std::fs::write(&tmp2, b"{\"v\":2}").unwrap();
        commit_config_replacement(&tmp2, &path, true).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"{\"v\":2}");
        assert!(!tmp2.exists());
        remove_dir(&dir);
    }

    #[test]
    fn catalog_local_match_dotted_names_and_exact() {
        let family_local = vec![local("Qwen3.8-Flash-Next-Q8_0")];
        let groups = build_catalog(
            vec![(model_info("org/Qwen3.8-Flash-Next-Basalt", 100), vec![])],
            Some(&family_local),
        );
        let m = &groups[0].models[0];
        assert!(m.downloaded, "Flash-Next family local must match");
        assert!(!m.exact_match);
        assert_eq!(m.local_file.as_deref(), Some("Qwen3.8-Flash-Next-Q8_0.basalt"));

        // FN is not a false exact/family badge for Flash-Next.
        let fn_local = vec![local("Qwen3.8-FN-Q8_0")];
        let groups = build_catalog(
            vec![(model_info("jesdga/Qwen3.8-Flash-Next-Basalt", 100), vec![])],
            Some(&fn_local),
        );
        assert!(!groups[0].models[0].downloaded);
        assert!(!groups[0].downloaded);

        // Dotted exact match.
        let exact_local = vec![local("Model.v1")];
        let groups = build_catalog(
            vec![(model_info("org/Model.v1-Basalt", 100), vec![])],
            Some(&exact_local),
        );
        let m = &groups[0].models[0];
        assert!(m.downloaded);
        assert!(m.exact_match);
        assert_eq!(m.local_file.as_deref(), Some("Model.v1.basalt"));
    }

    #[cfg(unix)]
    #[test]
    fn tunnel_session_race_stop_then_start() {
        // Old supervisor started with session_id 1 and is in backoff.
        let mut state = TunnelState { active: true, session_id: 1, ..Default::default() };
        // Stop increments session id; immediate Start increments again and installs new child.
        let (old_child, was_active) = take_tunnel_for_stop(&mut state);
        assert!(old_child.is_none());
        assert!(was_active);
        assert_eq!(state.session_id, 2);
        state.session_id = state.session_id.wrapping_add(1);
        state.active = true;
        let my_new = state.session_id;
        assert_eq!(my_new, 3);
        let new_child = fake_child("sleep 5");
        assert!(tunnel_adopt_child(&mut state, my_new, new_child).is_ok());
        assert!(state.child.is_some());

        // Old supervisor wakes from sleep: invalid session, must not spawn/adopt/overwrite.
        assert!(!tunnel_session_valid(&state, 1));
        // Simulated old spawn result cannot be adopted into new session.
        let stale_child = fake_child("sleep 5");
        match tunnel_adopt_child(&mut state, 1, stale_child) {
            Err(mut c) => {
                let _ = c.start_kill();
                let _ = reap_fake(c);
            }
            Ok(()) => panic!("stale supervisor must not adopt child"),
        }
        assert!(state.child.is_some(), "new child stays intact");
        // Current session with existing child also refuses a second child.
        let extra_child = fake_child("sleep 5");
        match tunnel_adopt_child(&mut state, my_new, extra_child) {
            Err(mut c) => {
                let _ = c.start_kill();
                let _ = reap_fake(c);
            }
            Ok(()) => panic!("must not replace existing child"),
        }
        if let Some(mut c) = state.child.take() {
            let _ = c.start_kill();
            let _ = reap_fake(c);
        }
    }

    #[test]
    fn key_file_cleanup_lifecycle_paths() {
        let dir = test_dir("key-cleanup");
        let make = |name: &str| -> PathBuf {
            let p = dir.join(name);
            std::fs::write(&p, b"secret").unwrap();
            p
        };
        // spawn error cleanup by path
        let spawn_err = make("api-key.spawn");
        remove_key_file(Some(&spawn_err));
        assert!(!spawn_err.exists());
        // Stop cleanup via state helper
        let stop_file = make("api-key.stop");
        let mut b = BasaltState { key_file: Some(stop_file.clone()), ..Default::default() };
        take_and_cleanup_key_file(&mut b);
        assert!(!stop_file.exists());
        assert!(b.key_file.is_none());
        // supervisor exhaustion cleanup via state helper
        let exhausted = make("api-key.exhausted");
        let mut b = BasaltState { key_file: Some(exhausted.clone()), ..Default::default() };
        take_and_cleanup_key_file(&mut b);
        assert!(!exhausted.exists());
        remove_dir(&dir);
    }

    #[test]
    fn save_settings_secrets_update_and_stop_clear() {
        let secrets = RwLock::new(vec![]);
        let saved = serde_json::json!({"basalt_api_key": "sk-saved123"});
        set_secrets_from_effective(&secrets, &saved);
        assert_eq!(secrets.read().unwrap().clone(), vec!["sk-saved123".to_string()]);
        let respawn = serde_json::json!({"basalt_api_key": "sk-saved123", "basalt_extra_args": "--api-key manual123"});
        set_secrets_from_effective(&secrets, &respawn);
        assert_eq!(
            secrets.read().unwrap().clone(),
            vec!["sk-saved123".to_string(), "manual123".to_string()]
        );
        clear_secrets(&secrets);
        assert!(secrets.read().unwrap().is_empty());
    }

    #[test]
    fn write_api_key_file_permission_error_removes_file_and_rewrite() {
        let dir = test_dir("key-write-perm");
        let path = dir.join("api-key.9");
        let write_ok = |_p: &Path| Ok(());
        write_api_key_file_with(&path, "first", write_ok).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "first\n");
        // Sequential rewrite replaces content.
        write_api_key_file_with(&path, "second", write_ok).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "second\n");
        // Failure after rename removes secret file.
        let err = write_api_key_file_with(&path, "third", |_p| {
            Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "chmod denied"))
        })
        .unwrap_err();
        assert!(err.contains("права"), "{}", err);
        assert!(!path.exists(), "secret file removed on chmod failure");
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter_map(|e| e.file_name().to_str().map(str::to_string))
            .filter(|n| n.contains(".tmp."))
            .collect();
        assert!(leftovers.is_empty());
        remove_dir(&dir);
    }

    #[test]
    fn preview_masks_api_key_starting_with_dash() {
        let cfg = serde_json::json!({"basalt_extra_args": "--api-key -secret123 --port 1"});
        let pv = preview_basalt_effective(&cfg.clone()).unwrap();
        assert_eq!(pv.args, vec!["--api-key", "[REDACTED]", "--port", "1"]);
        assert!(pv.redacted);
        assert!(!pv.display.contains("-secret123"), "{}", pv.display);
        assert_eq!(secrets_from_effective(&cfg), vec!["-secret123".to_string()]);
        let lc = launch_config(&cfg);
        assert_eq!(lc.api_key.as_deref(), Some("-secret123"));
        // Known flag right after --api-key is not treated as its value.
        let flag_next = serde_json::json!({"basalt_extra_args": "--api-key --port 1"});
        let pv2 = preview_basalt_effective(&flag_next.clone()).unwrap();
        assert_eq!(pv2.args, vec!["--api-key", "--port", "1"]);
        assert!(!pv2.redacted);
        assert!(secrets_from_effective(&flag_next).is_empty());
    }
    // ==================== round6-robust-ui backend tests ====================

    fn test_logger() -> Logger {
        Logger {
            logs: Arc::new(Mutex::new(LogBuffer::new())),
            secrets: Arc::new(RwLock::new(Vec::new())),
        }
    }

    fn recording_events() -> (Events, Arc<Mutex<Vec<(String, serde_json::Value)>>>) {
        let rec = Arc::new(Mutex::new(Vec::new()));
        let r = rec.clone();
        (
            Events(Arc::new(move |event, payload| {
                r.lock().unwrap().push((event.to_string(), payload));
            })),
            rec,
        )
    }

    fn test_store_empty(tag: &str) -> (SettingsStore, PathBuf, PathBuf, PathBuf, Logger) {
        let base = test_dir(tag);
        let app_dir = base.join("basalt-manager");
        let cfg = app_dir.join("config.json");
        let sec = app_dir.join("secrets").join("api_key");
        let logger = test_logger();
        let store = SettingsStore::load(&cfg, &sec, &logger);
        (store, base, cfg, sec, logger)
    }

    fn test_store_with_config(tag: &str, config: &serde_json::Value) -> (SettingsStore, PathBuf, PathBuf, PathBuf, Logger) {
        let base = test_dir(tag);
        let app_dir = base.join("basalt-manager");
        std::fs::create_dir_all(&app_dir).unwrap();
        let cfg = app_dir.join("config.json");
        let sec = app_dir.join("secrets").join("api_key");
        std::fs::write(&cfg, serde_json::to_vec(config).unwrap()).unwrap();
        let logger = test_logger();
        let store = SettingsStore::load(&cfg, &sec, &logger);
        (store, base, cfg, sec, logger)
    }

    #[cfg(unix)]
    fn sh_child(script: &str) -> std::io::Result<Child> {
        Command::new("/bin/sh")
            .args(["-c", script])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
    }

    #[cfg(unix)]
    fn sh_spawn(script: &'static str) -> impl Fn(&TunnelLaunch) -> std::io::Result<Child> + Send + Sync + 'static {
        move |_launch| sh_child(script)
    }

    fn tunnel_config_for_test() -> serde_json::Value {
        serde_json::json!({"tunnel": {
            "ssh_host": "root@example",
            "ssh_port": 2222,
            "remote_spec": "172.19.0.1:8090:127.0.0.1:8080",
            "keepalive_secs": 30,
            "restart_delay_secs": 1,
            "restart_max_attempts": 0
        }})
    }

    #[test]
    fn logs_aggregate_after_redaction_and_seq() {
        let logger = test_logger();
        logger.set_secrets(vec!["sk-secret123".to_string()]);
        logger.line("ssh", "stderr", "error sk-secret123 one");
        logger.line("ssh", "stderr", "error sk-secret123 one");
        {
            let buf = logger.logs.lock().unwrap();
            let all = buf.since(None);
            assert_eq!(all.len(), 1);
            assert_eq!(all[0].id, 1);
            assert_eq!(all[0].seq, 2);
            assert_eq!(all[0].count, 2);
            assert_eq!(all[0].text, "error [REDACTED] one");
            let since = buf.since(Some(1));
            assert_eq!(since.len(), 1);
            assert_eq!(since[0].seq, 2);
            assert_eq!(since[0].count, 2);
        }
        // Updated tail is bumped with a new seq so pollers see it once more.
        logger.line("ssh", "stderr", "other line");
        logger.line("ssh", "stderr", "other line");
        let all = logger.logs.lock().unwrap().since(None);
        assert_eq!(all.len(), 2);
        assert_eq!(all[1].id, 3);
        assert_eq!(all[1].seq, 4);
        assert_eq!(all[1].count, 2);
        // 100 identical lines -> one record count=100.
        for _ in 0..100 {
            logger.line("basalt", "stdout", "same line");
        }
        let all = logger.logs.lock().unwrap().since(None);
        assert_eq!(all.len(), 3);
        assert_eq!(all[2].count, 100);
    }

    #[test]
    fn logs_repeat_does_not_take_capacity() {
        let mut buf = LogBuffer::new();
        for i in 0..LOG_CAP {
            buf.push("basalt", "stdout", format!("line {}", i));
        }
        assert_eq!(buf.lines.len(), LOG_CAP);
        for _ in 0..50 {
            buf.push("basalt", "stdout", format!("line {}", LOG_CAP - 1));
        }
        assert_eq!(buf.lines.len(), LOG_CAP);
        let tail = buf.lines.back().unwrap();
        assert_eq!(tail.count, 51);
        assert_eq!(tail.id, LOG_CAP as u64);
        buf.push("basalt", "stdout", "new".to_string());
        assert_eq!(buf.lines.len(), LOG_CAP);
        assert_eq!(buf.lines.front().unwrap().id, 2);
        assert_eq!(buf.lines.back().unwrap().text, "new");
    }

    #[test]
    fn logger_app_logs_source_app_and_redacts() {
        let logger = test_logger();
        logger.set_secrets(vec!["sk-secret123".to_string()]);
        logger.app("stderr", "app message sk-secret123");
        let all = logger.logs.lock().unwrap().since(None);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].source, "app");
        assert_eq!(all[0].stream, "stderr");
        assert_eq!(all[0].text, "app message [REDACTED]");
    }

    #[test]
    fn store_save_persists_selected_model_and_view() {
        let (mut store, base, cfg, sec, logger) = test_store_empty("store-save");
        let events = Events::noop();
        store.set_selected_model("m1".to_string(), &logger, &events).unwrap();
        assert_eq!(store.selected_model().as_deref(), Some("m1"));
        let res = store
            .save_form(&serde_json::json!({"basalt_path": "/opt/basalt"}), &logger, &events)
            .unwrap();
        assert_eq!(res, SaveResult { has_api_key: false, basalt_extra_args: String::new() });
        let disk = read_json(&cfg);
        assert_eq!(disk["selected_model"], serde_json::json!("m1"));
        assert_eq!(disk["basalt_path"], serde_json::json!("/opt/basalt"));
        let view = store.settings_view();
        assert!(view.get("basalt_api_key").is_none());
        assert_eq!(view["has_api_key"], serde_json::json!(false));
        assert!(view["migration_error"].is_null());
        drop(store);
        let reloaded = SettingsStore::load(&cfg, &sec, &logger);
        assert_eq!(reloaded.selected_model().as_deref(), Some("m1"));
        remove_dir(&base);
    }

    #[test]
    fn store_broken_config_backup_and_event() {
        let base = test_dir("store-broken");
        let app_dir = base.join("basalt-manager");
        std::fs::create_dir_all(&app_dir).unwrap();
        let cfg = app_dir.join("config.json");
        let sec = app_dir.join("secrets").join("api_key");
        std::fs::write(&cfg, b"{not json").unwrap();
        let logger = test_logger();
        let mut store = SettingsStore::load(&cfg, &sec, &logger);
        let bak = cfg.with_extension("json.bak");
        assert_eq!(store.corrupted_backup.as_deref(), Some(bak.as_path()));
        assert_eq!(std::fs::read(&bak).unwrap(), b"{not json");
        assert!(store.config().as_object().unwrap().is_empty());
        assert!(logger.logs.lock().unwrap().since(None).iter().any(|l| l.source == "app"));

        // Corrupted disk at save time: back up and emit config-corrupted, still save.
        std::fs::write(&cfg, b"{bad again").unwrap();
        let (events, recorded) = recording_events();
        store
            .save_form(&serde_json::json!({"basalt_path": "/opt/basalt"}), &logger, &events)
            .unwrap();
        assert_eq!(std::fs::read(&bak).unwrap(), b"{bad again");
        assert_eq!(read_json(&cfg)["basalt_path"], serde_json::json!("/opt/basalt"));
        let rec = recorded.lock().unwrap();
        assert!(rec.iter().any(|(e, _)| e == "config-corrupted"));
        remove_dir(&base);
    }

    #[test]
    fn store_parallel_commands_keep_config_valid() {
        let (store, base, cfg, _sec, logger) = test_store_empty("store-parallel");
        let store = Arc::new(Mutex::new(store));
        let mut handles = vec![];
        for i in 0..8 {
            let s = store.clone();
            let lg = logger.clone();
            handles.push(std::thread::spawn(move || {
                let ev = Events::noop();
                let mut guard = s.lock().unwrap();
                guard
                    .save_form(&serde_json::json!({"field_key": format!("v{}", i)}), &lg, &ev)
                    .unwrap();
                guard.set_selected_model(format!("m{}", i), &lg, &ev).unwrap();
            }));
        }
        for h in handles {
            h.join().unwrap();
        }
        let disk = read_json(&cfg);
        assert!(disk["field_key"].as_str().unwrap().starts_with('v'));
        assert!(disk["selected_model"].as_str().unwrap().starts_with('m'));
        remove_dir(&base);
    }

    #[test]
    fn secret_save_replaces_without_leaving_old() {
        let (mut store, base, cfg, sec, logger) = test_store_empty("secret-new");
        let events = Events::noop();
        let res = store
            .save_form(
                &serde_json::json!({"basalt_api_key": "sk-new123", "basalt_extra_args": "--ctx-size 8192"}),
                &logger,
                &events,
            )
            .unwrap();
        assert!(res.has_api_key);
        assert_eq!(res.basalt_extra_args, "--ctx-size 8192");
        let disk = read_json(&cfg);
        assert!(disk.get("basalt_api_key").is_none());
        assert_eq!(disk["basalt_extra_args"], serde_json::json!("--ctx-size 8192"));
        assert_eq!(std::fs::read_to_string(&sec).unwrap(), "sk-new123\n");
        assert_eq!(logger.secrets.read().unwrap().clone(), vec!["sk-new123".to_string()]);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&sec).unwrap().permissions().mode() & 0o777, 0o600);
            assert_eq!(
                std::fs::metadata(sec.parent().unwrap()).unwrap().permissions().mode() & 0o777,
                0o700
            );
        }
        store
            .save_form(&serde_json::json!({"basalt_api_key": "sk-second456"}), &logger, &events)
            .unwrap();
        assert_eq!(std::fs::read_to_string(&sec).unwrap(), "sk-second456\n");
        let olds: Vec<_> = std::fs::read_dir(sec.parent().unwrap())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("api_key.old."))
            .collect();
        assert!(olds.is_empty());
        assert_eq!(logger.secrets.read().unwrap().clone(), vec!["sk-second456".to_string()]);
        remove_dir(&base);
    }

    #[test]
    fn replace_secret_file_with_failure_matrix() {
        let mk = |tag: &str| -> (PathBuf, PathBuf, PathBuf, Logger) {
            let base = test_dir(tag);
            let secret = base.join("secrets").join("api_key");
            std::fs::create_dir_all(secret.parent().unwrap()).unwrap();
            std::fs::write(&secret, b"old-key\n").unwrap();
            let cfg = base.join("config.json");
            std::fs::write(&cfg, b"{\"old\":true}").unwrap();
            (base, secret, cfg, test_logger())
        };

        // rename active->old fails: old active stays, config untouched.
        let (base, secret, cfg, logger) = mk("replace-rename1");
        let renamed = std::cell::Cell::new(0u32);
        let rename = |from: &Path, to: &Path| {
            renamed.set(renamed.get() + 1);
            if renamed.get() == 1 {
                Err(std::io::Error::new(std::io::ErrorKind::Other, "rename1 fail"))
            } else {
                std::fs::rename(from, to)
            }
        };
        let remove = |p: &Path| std::fs::remove_file(p);
        let write_cfg = |_p: &Path, _v: &serde_json::Value| Ok(());
        let ops = SecretOps { rename: &rename, remove: &remove, set_perms: &set_secret_perms, write_config: &write_cfg };
        assert!(replace_secret_file_with(&ops, &secret, "new-key", &cfg, &serde_json::json!({"old": false}), &logger).is_err());
        assert_eq!(std::fs::read_to_string(&secret).unwrap(), "old-key\n");
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), "{\"old\":true}");
        remove_dir(&base);

        // rename tmp->active fails: old restored.
        let (base, secret, cfg, logger) = mk("replace-rename2");
        let renamed = std::cell::Cell::new(0u32);
        let rename = |from: &Path, to: &Path| {
            renamed.set(renamed.get() + 1);
            if renamed.get() == 2 {
                Err(std::io::Error::new(std::io::ErrorKind::Other, "rename2 fail"))
            } else {
                std::fs::rename(from, to)
            }
        };
        let remove = |p: &Path| std::fs::remove_file(p);
        let write_cfg = |_p: &Path, _v: &serde_json::Value| Ok(());
        let ops = SecretOps { rename: &rename, remove: &remove, set_perms: &set_secret_perms, write_config: &write_cfg };
        assert!(replace_secret_file_with(&ops, &secret, "new-key", &cfg, &serde_json::json!({"old": false}), &logger).is_err());
        assert_eq!(std::fs::read_to_string(&secret).unwrap(), "old-key\n");
        let leftovers: Vec<_> = std::fs::read_dir(secret.parent().unwrap())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains(".old.") || e.file_name().to_string_lossy().contains(".tmp."))
            .collect();
        assert!(leftovers.is_empty(), "leftovers after rollback");
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), "{\"old\":true}");
        remove_dir(&base);

        // perms failure leaves old active, removes tmp.
        let (base, secret, cfg, logger) = mk("replace-perms");
        let rename = |from: &Path, to: &Path| std::fs::rename(from, to);
        let remove = |p: &Path| std::fs::remove_file(p);
        let write_cfg = |_p: &Path, _v: &serde_json::Value| Ok(());
        let perms = |_p: &Path| Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "chmod denied"));
        let ops = SecretOps { rename: &rename, remove: &remove, set_perms: &perms, write_config: &write_cfg };
        let err = replace_secret_file_with(&ops, &secret, "new-key", &cfg, &serde_json::json!({"old": false}), &logger).unwrap_err();
        assert!(err.contains("права"), "{}", err);
        assert_eq!(std::fs::read_to_string(&secret).unwrap(), "old-key\n");
        let tmps: Vec<_> = std::fs::read_dir(secret.parent().unwrap())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp."))
            .collect();
        assert!(tmps.is_empty());
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), "{\"old\":true}");
        remove_dir(&base);

        // config write failure removes new active and restores old.
        let (base, secret, cfg, logger) = mk("replace-config");
        let rename = |from: &Path, to: &Path| std::fs::rename(from, to);
        let remove = |p: &Path| std::fs::remove_file(p);
        let write_cfg = |_p: &Path, _v: &serde_json::Value| Err("config write failed".to_string());
        let ops = SecretOps { rename: &rename, remove: &remove, set_perms: &set_secret_perms, write_config: &write_cfg };
        let err = replace_secret_file_with(&ops, &secret, "new-key", &cfg, &serde_json::json!({"old": false}), &logger).unwrap_err();
        assert!(err.contains("config write failed"));
        assert_eq!(std::fs::read_to_string(&secret).unwrap(), "old-key\n");
        let leftovers: Vec<_> = std::fs::read_dir(secret.parent().unwrap())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains(".old."))
            .collect();
        assert!(leftovers.is_empty());
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), "{\"old\":true}");
        remove_dir(&base);

        // old delete failure after success = warning only, new active stays.
        let (base, secret, cfg, logger) = mk("replace-old-delete");
        let rename = |from: &Path, to: &Path| std::fs::rename(from, to);
        let remove = |p: &Path| {
            if p.to_string_lossy().contains(".old.") {
                Err(std::io::Error::new(std::io::ErrorKind::Other, "old delete denied"))
            } else {
                std::fs::remove_file(p)
            }
        };
        let write_cfg = |p: &Path, v: &serde_json::Value| {
            std::fs::write(p, serde_json::to_vec(v).unwrap()).map_err(|e| e.to_string())
        };
        let ops = SecretOps { rename: &rename, remove: &remove, set_perms: &set_secret_perms, write_config: &write_cfg };
        replace_secret_file_with(&ops, &secret, "new-key", &cfg, &serde_json::json!({"new": true}), &logger).unwrap();
        assert_eq!(std::fs::read_to_string(&secret).unwrap(), "new-key\n");
        assert_eq!(read_json(&cfg)["new"], serde_json::json!(true));
        let old_count = std::fs::read_dir(secret.parent().unwrap())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains(".old."))
            .count();
        assert_eq!(old_count, 1);
        assert!(logger.logs.lock().unwrap().since(None).iter().any(|l| l.source == "app"));
        remove_dir(&base);
    }

    #[test]
    fn clear_secret_order_and_failures() {
        let base = test_dir("clear-ops");
        let secret = base.join("secrets").join("api_key");
        std::fs::create_dir_all(secret.parent().unwrap()).unwrap();
        std::fs::write(&secret, b"new-key\n").unwrap();
        let stale = secret.parent().unwrap().join("api_key.old.123");
        std::fs::write(&stale, b"old-key\n").unwrap();
        let cfg = base.join("config.json");
        std::fs::write(&cfg, b"{\"old\":true}").unwrap();
        let logger = test_logger();
        let mode = std::cell::Cell::new(0u8);
        let remove = |p: &Path| {
            let is_old = p.to_string_lossy().contains(".old.");
            match mode.get() {
                0 if is_old => Err(std::io::Error::new(std::io::ErrorKind::Other, "old delete fail")),
                1 if !is_old => Err(std::io::Error::new(std::io::ErrorKind::Other, "active delete fail")),
                _ => std::fs::remove_file(p),
            }
        };
        let write_cfg = |p: &Path, v: &serde_json::Value| {
            std::fs::write(p, serde_json::to_vec(v).unwrap()).map_err(|e| e.to_string())
        };
        let ops = SecretOps {
            rename: &|from, to| std::fs::rename(from, to),
            remove: &remove,
            set_perms: &set_secret_perms,
            write_config: &write_cfg,
        };
        // Stale delete fails first: active is not deleted.
        assert!(clear_secret_file_with(&ops, &secret, &cfg, &serde_json::json!({"new": 1})).is_err());
        assert!(secret.exists());
        assert!(stale.exists());
        // Active delete fails after stale removed.
        mode.set(1);
        assert!(clear_secret_file_with(&ops, &secret, &cfg, &serde_json::json!({"new": 1})).is_err());
        assert!(secret.exists());
        assert!(!stale.exists());
        // Retry succeeds.
        mode.set(2);
        clear_secret_file_with(&ops, &secret, &cfg, &serde_json::json!({"new": 1})).unwrap();
        assert!(!secret.exists());
        assert_eq!(read_json(&cfg)["new"], serde_json::json!(1));
        remove_dir(&base);

        // Config write failure: active untouched and remove never called.
        let base = test_dir("clear-config-fail");
        let secret = base.join("secrets").join("api_key");
        std::fs::create_dir_all(secret.parent().unwrap()).unwrap();
        std::fs::write(&secret, b"keep-key\n").unwrap();
        let cfg = base.join("config.json");
        std::fs::write(&cfg, b"{\"old\":true}").unwrap();
        let removed = std::cell::Cell::new(0u32);
        let remove = |p: &Path| {
            removed.set(removed.get() + 1);
            std::fs::remove_file(p)
        };
        let write_fail = |_p: &Path, _v: &serde_json::Value| Err("config fail".to_string());
        let ops = SecretOps {
            rename: &|from, to| std::fs::rename(from, to),
            remove: &remove,
            set_perms: &set_secret_perms,
            write_config: &write_fail,
        };
        assert!(clear_secret_file_with(&ops, &secret, &cfg, &serde_json::json!({"new": 2})).is_err());
        assert_eq!(removed.get(), 0);
        assert_eq!(std::fs::read_to_string(&secret).unwrap(), "keep-key\n");
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), "{\"old\":true}");
        let _ = logger;
        remove_dir(&base);
    }

    #[test]
    fn clear_store_success_stale_old_and_restart() {
        let (mut store, base, cfg, sec, logger) = test_store_empty("clear-store");
        let events = Events::noop();
        store
            .save_form(
                &serde_json::json!({"basalt_api_key": "sk-first123", "basalt_extra_args": "--port 1"}),
                &logger,
                &events,
            )
            .unwrap();
        // Simulate a leftover .old from a failed old-delete on replace.
        let stale = sec.parent().unwrap().join("api_key.old.999");
        std::fs::write(&stale, b"sk-older789\n").unwrap();
        let res = store
            .save_form(&serde_json::json!({"basalt_api_key_clear": true}), &logger, &events)
            .unwrap();
        assert_eq!(res, SaveResult { has_api_key: false, basalt_extra_args: "--port 1".to_string() });
        assert!(!sec.exists());
        assert!(!stale.exists());
        let disk = read_json(&cfg);
        assert!(disk.get("basalt_api_key").is_none());
        assert!(logger.secrets.read().unwrap().is_empty());
        drop(store);
        // Restart must not resurrect a cleared key.
        let reloaded = SettingsStore::load(&cfg, &sec, &logger);
        assert!(!reloaded.has_api_key());
        assert!(reloaded.api_key.is_none());
        remove_dir(&base);
    }

    #[cfg(unix)]
    #[test]
    fn clear_store_delete_failure_keeps_has_api_key() {
        let (mut store, base, _cfg, sec, logger) = test_store_empty("clear-store-fail");
        let events = Events::noop();
        store
            .save_form(&serde_json::json!({"basalt_api_key": "sk-first123"}), &logger, &events)
            .unwrap();
        // Make active undeletable by replacing it with a non-empty directory.
        std::fs::remove_file(&sec).unwrap();
        std::fs::create_dir_all(sec.join("blocked")).unwrap();
        let err = store
            .save_form(&serde_json::json!({"basalt_api_key_clear": true}), &logger, &events)
            .unwrap_err();
        assert!(!err.is_empty());
        assert!(store.has_api_key());
        assert_eq!(store.api_key.as_deref(), Some("sk-first123"));
        assert!(logger.secrets.read().unwrap().contains(&"sk-first123".to_string()));
        remove_dir(&base);
    }

    #[test]
    fn crash_recovery_old_rules() {
        // Active missing, multiple valid .old -> newest restored, rest removed.
        let base = test_dir("recover-missing");
        let secret = base.join("secrets").join("api_key");
        std::fs::create_dir_all(secret.parent().unwrap()).unwrap();
        std::fs::write(secret.parent().unwrap().join("api_key.old.10"), b"older\n").unwrap();
        std::fs::write(secret.parent().unwrap().join("api_key.old.20"), b"newer\n").unwrap();
        let logger = test_logger();
        let cfg = base.join("config.json");
        let store = SettingsStore::load(&cfg, &secret, &logger);
        assert_eq!(std::fs::read_to_string(&secret).unwrap(), "newer\n");
        assert_eq!(store.api_key.as_deref(), Some("newer"));
        assert!(store.has_api_key());
        assert!(!secret.parent().unwrap().join("api_key.old.10").exists());
        assert!(!secret.parent().unwrap().join("api_key.old.20").exists());
        remove_dir(&base);

        // Active empty + valid .old -> restored.
        let base = test_dir("recover-empty");
        let secret = base.join("secrets").join("api_key");
        std::fs::create_dir_all(secret.parent().unwrap()).unwrap();
        std::fs::write(&secret, b"").unwrap();
        std::fs::write(secret.parent().unwrap().join("api_key.old.5"), b"restored\n").unwrap();
        let logger = test_logger();
        let store = SettingsStore::load(&base.join("config.json"), &secret, &logger);
        assert_eq!(std::fs::read_to_string(&secret).unwrap(), "restored\n");
        assert!(store.has_api_key());
        remove_dir(&base);

        // Active nonempty + stale .old -> active wins, stale removed.
        let base = test_dir("recover-active");
        let secret = base.join("secrets").join("api_key");
        std::fs::create_dir_all(secret.parent().unwrap()).unwrap();
        std::fs::write(&secret, b"current\n").unwrap();
        std::fs::write(secret.parent().unwrap().join("api_key.old.7"), b"stale\n").unwrap();
        let logger = test_logger();
        let store = SettingsStore::load(&base.join("config.json"), &secret, &logger);
        assert_eq!(store.api_key.as_deref(), Some("current"));
        assert!(!secret.parent().unwrap().join("api_key.old.7").exists());
        remove_dir(&base);

        // Active missing + valid + invalid .old -> valid restored, invalid removed.
        let base = test_dir("recover-mixed");
        let secret = base.join("secrets").join("api_key");
        std::fs::create_dir_all(secret.parent().unwrap()).unwrap();
        std::fs::write(secret.parent().unwrap().join("api_key.old.100"), b"valid\n").unwrap();
        std::fs::write(secret.parent().unwrap().join("api_key.old.200"), b"").unwrap();
        let logger = test_logger();
        let store = SettingsStore::load(&base.join("config.json"), &secret, &logger);
        assert_eq!(store.api_key.as_deref(), Some("valid"));
        assert!(!secret.parent().unwrap().join("api_key.old.100").exists());
        assert!(!secret.parent().unwrap().join("api_key.old.200").exists());
        remove_dir(&base);

        // Active missing + only invalid .old -> kept until active exists.
        let base = test_dir("recover-invalid");
        let secret = base.join("secrets").join("api_key");
        std::fs::create_dir_all(secret.parent().unwrap()).unwrap();
        let invalid = secret.parent().unwrap().join("api_key.old.300");
        std::fs::write(&invalid, b"").unwrap();
        let logger = test_logger();
        let store = SettingsStore::load(&base.join("config.json"), &secret, &logger);
        assert!(!store.has_api_key());
        assert!(invalid.exists());
        assert!(logger.logs.lock().unwrap().since(None).iter().any(|l| l.source == "app"));
        std::fs::write(&secret, b"here\n").unwrap();
        let store2 = SettingsStore::load(&base.join("config.json"), &secret, &logger);
        assert!(store2.has_api_key());
        assert!(!invalid.exists());
        remove_dir(&base);
    }

    #[test]
    fn payload_type_validation_and_empty_key_noop() {
        let (mut store, base, cfg, sec, logger) = test_store_empty("payload-types");
        let events = Events::noop();
        store
            .save_form(&serde_json::json!({"basalt_api_key": "sk-first123", "basalt_path": "/opt"}), &logger, &events)
            .unwrap();
        let cfg_bytes = std::fs::read(&cfg).unwrap();
        let sec_bytes = std::fs::read(&sec).unwrap();
        for bad in [
            serde_json::json!({"basalt_api_key": 123}),
            serde_json::json!({"basalt_api_key": null}),
            serde_json::json!({"basalt_api_key": ["x"]}),
            serde_json::json!({"basalt_api_key_clear": "yes"}),
            serde_json::json!({"basalt_api_key_clear": 1}),
            serde_json::json!({"basalt_api_key_clear": null}),
            serde_json::json!({"basalt_api_key": "sk-new123", "basalt_api_key_clear": true}),
        ] {
            assert!(store.save_form(&bad, &logger, &events).is_err(), "{}", bad);
        }
        assert_eq!(std::fs::read(&cfg).unwrap(), cfg_bytes);
        assert_eq!(std::fs::read(&sec).unwrap(), sec_bytes);
        // Empty string without clear: key untouched, other fields saved.
        let res = store
            .save_form(&serde_json::json!({"basalt_api_key": "", "basalt_path": "/new"}), &logger, &events)
            .unwrap();
        assert!(res.has_api_key);
        assert_eq!(std::fs::read_to_string(&sec).unwrap(), "sk-first123\n");
        assert_eq!(read_json(&cfg)["basalt_path"], serde_json::json!("/new"));
        remove_dir(&base);
    }

    #[test]
    fn strip_manual_api_key_forms_and_errors() {
        assert_eq!(
            strip_manual_api_key("--ctx-size 8192 --api-key sk-test --threads 8").unwrap(),
            ("--ctx-size 8192 --threads 8".to_string(), Some("sk-test".to_string()))
        );
        assert_eq!(
            strip_manual_api_key("--api-key sk-test --threads 8").unwrap(),
            ("--threads 8".to_string(), Some("sk-test".to_string()))
        );
        assert_eq!(
            strip_manual_api_key("--ctx-size 8192 --api-key sk-test").unwrap(),
            ("--ctx-size 8192".to_string(), Some("sk-test".to_string()))
        );
        assert_eq!(
            strip_manual_api_key("--api-key=sk-eq123 --threads 8").unwrap(),
            ("--threads 8".to_string(), Some("sk-eq123".to_string()))
        );
        assert_eq!(
            strip_manual_api_key("--threads 8 --api-key=sk-eq123").unwrap(),
            ("--threads 8".to_string(), Some("sk-eq123".to_string()))
        );
        assert_eq!(
            strip_manual_api_key("--a 1 --api-key sk-same123 --b 2 --api-key=sk-same123 --c 3").unwrap(),
            ("--a 1 --b 2 --c 3".to_string(), Some("sk-same123".to_string()))
        );
        // No manual key: byte-for-byte original.
        let unchanged = "  --ctx-size   8192  ";
        assert_eq!(strip_manual_api_key(unchanged).unwrap(), (unchanged.to_string(), None));
        for bad in [
            "--api-key \"sk-test\"",
            "--api-key \"sk a b\"",
            "--api-key=sk-test\"x\"",
            "--api-key",
            "--api-key --port 1",
            "--api-key=",
            "--api-key= --port 1",
            "--x \"unclosed",
            "--api-key sk-one --api-key sk-two",
            "--api-key=sk-one --api-key sk-two",
            "--x \"a\" --api-key \"sk-test\"",
        ] {
            assert!(strip_manual_api_key(bad).is_err(), "expected Err for {}", bad);
        }
        let (args, key) = strip_manual_api_key("  --ctx-size 8192   --api-key sk-test --threads 8  ").unwrap();
        assert_eq!(key.as_deref(), Some("sk-test"));
        assert_eq!(args, "  --ctx-size 8192   --threads 8  ".trim_end());
    }

    #[test]
    fn migration_loads_field_and_manual() {
        let (store, base, cfg, sec, logger) = test_store_with_config(
            "migrate-field",
            &serde_json::json!({"basalt_api_key": "sk-field123", "basalt_path": "/x"}),
        );
        assert!(store.has_api_key());
        assert_eq!(store.api_key.as_deref(), Some("sk-field123"));
        assert!(store.migration_error().is_none());
        assert_eq!(std::fs::read_to_string(&sec).unwrap(), "sk-field123\n");
        assert!(read_json(&cfg).get("basalt_api_key").is_none());
        assert!(logger.secrets.read().unwrap().contains(&"sk-field123".to_string()));
        remove_dir(&base);

        let (store, base, cfg, sec, logger) = test_store_with_config(
            "migrate-manual",
            &serde_json::json!({"basalt_extra_args": "--ctx-size 8192 --api-key sk-manual123 --threads 8"}),
        );
        assert!(store.has_api_key());
        assert_eq!(store.api_key.as_deref(), Some("sk-manual123"));
        assert_eq!(std::fs::read_to_string(&sec).unwrap(), "sk-manual123\n");
        assert_eq!(read_json(&cfg)["basalt_extra_args"], serde_json::json!("--ctx-size 8192 --threads 8"));
        assert_eq!(logger.secrets.read().unwrap().clone(), vec!["sk-manual123".to_string()]);
        remove_dir(&base);

        let (store, base, cfg, sec, _logger) = test_store_with_config(
            "migrate-dedup",
            &serde_json::json!({
                "basalt_api_key": "sk-same123",
                "basalt_extra_args": "--api-key sk-same123 --port 1"
            }),
        );
        assert!(store.migration_error().is_none());
        assert_eq!(std::fs::read_to_string(&sec).unwrap(), "sk-same123\n");
        let disk = read_json(&cfg);
        assert!(disk.get("basalt_api_key").is_none());
        assert_eq!(disk["basalt_extra_args"], serde_json::json!("--port 1"));
        remove_dir(&base);
    }

    #[test]
    fn migration_conflict_and_save_clears_error() {
        let (mut store, base, cfg, sec, logger) = test_store_with_config(
            "migrate-conflict",
            &serde_json::json!({
                "basalt_api_key": "sk-a1234",
                "basalt_extra_args": "--api-key sk-b1234 --port 1",
                "basalt_path": "/keep"
            }),
        );
        assert!(store.has_api_key() == false);
        assert!(store.migration_error().is_some());
        let before = std::fs::read(&cfg).unwrap();
        assert_eq!(std::fs::read(&cfg).unwrap(), before);
        assert!(!sec.exists());
        let view = store.settings_view();
        assert!(view.get("basalt_api_key").is_none());
        assert_eq!(view["has_api_key"], serde_json::json!(false));
        assert!(view["migration_error"].is_string());
        // Secrets snapshot still masks both conflicting values.
        let secrets = logger.secrets.read().unwrap().clone();
        assert!(secrets.contains(&"sk-a1234".to_string()));
        assert!(secrets.contains(&"sk-b1234".to_string()));
        // Retry still reports error, files stay untouched.
        let events = Events::noop();
        assert!(store.attempt_migration(&logger, &events).is_err());
        assert!(store.migration_error().is_some());
        assert_eq!(std::fs::read(&cfg).unwrap(), before);
        assert!(!sec.exists());
        // Fixing extra args on Save migrates and clears migration_error.
        let res = store
            .save_form(
                &serde_json::json!({"basalt_extra_args": "--api-key sk-a1234 --port 1"}),
                &logger,
                &events,
            )
            .unwrap();
        assert!(res.has_api_key);
        assert_eq!(res.basalt_extra_args, "--port 1");
        assert!(store.migration_error().is_none());
        assert_eq!(store.api_key.as_deref(), Some("sk-a1234"));
        assert_eq!(std::fs::read_to_string(&sec).unwrap(), "sk-a1234\n");
        let disk = read_json(&cfg);
        assert!(disk.get("basalt_api_key").is_none());
        assert_eq!(disk["basalt_extra_args"], serde_json::json!("--port 1"));
        remove_dir(&base);
    }

    #[test]
    fn migration_conflict_with_existing_secret() {
        let base = test_dir("migrate-secret-conflict");
        let app = base.join("basalt-manager");
        let cfg = app.join("config.json");
        let sec = app.join("secrets").join("api_key");
        std::fs::create_dir_all(sec.parent().unwrap()).unwrap();
        std::fs::write(&sec, b"sk-disk123\n").unwrap();
        std::fs::write(&cfg, br#"{"basalt_api_key":"sk-other456"}"#).unwrap();
        let logger = test_logger();
        let store = SettingsStore::load(&cfg, &sec, &logger);
        assert!(store.migration_error().is_some());
        assert_eq!(store.api_key.as_deref(), Some("sk-disk123"));
        assert!(store.has_api_key());
        assert_eq!(std::fs::read_to_string(&sec).unwrap(), "sk-disk123\n");
        assert_eq!(std::fs::read(&cfg).unwrap(), br#"{"basalt_api_key":"sk-other456"}"#);
        remove_dir(&base);

        let base = test_dir("migrate-secret-same");
        let app = base.join("basalt-manager");
        let cfg = app.join("config.json");
        let sec = app.join("secrets").join("api_key");
        std::fs::create_dir_all(sec.parent().unwrap()).unwrap();
        std::fs::write(&sec, b"sk-same123\n").unwrap();
        std::fs::write(&cfg, br#"{"basalt_api_key":"sk-same123"}"#).unwrap();
        let logger = test_logger();
        let store = SettingsStore::load(&cfg, &sec, &logger);
        assert!(store.migration_error().is_none());
        assert_eq!(std::fs::read_to_string(&sec).unwrap(), "sk-same123\n");
        assert!(read_json(&cfg).get("basalt_api_key").is_none());
        remove_dir(&base);
    }

    #[test]
    fn migration_quoted_value_and_save_retry() {
        let (mut store, base, cfg, sec, logger) = test_store_with_config(
            "migrate-quoted",
            &serde_json::json!({
                "basalt_extra_args": "--ctx-size 8192 --api-key \"sk-test123\" --threads 8"
            }),
        );
        let before = std::fs::read(&cfg).unwrap();
        assert!(store.migration_error().is_some());
        assert!(!sec.exists());
        assert_eq!(std::fs::read(&cfg).unwrap(), before);
        let events = Events::noop();
        let res = store
            .save_form(
                &serde_json::json!({"basalt_extra_args": "--ctx-size 8192 --api-key sk-test123 --threads 8"}),
                &logger,
                &events,
            )
            .unwrap();
        assert_eq!(res.basalt_extra_args, "--ctx-size 8192 --threads 8");
        assert!(res.has_api_key);
        assert!(store.migration_error().is_none());
        assert_eq!(std::fs::read_to_string(&sec).unwrap(), "sk-test123\n");
        assert_eq!(read_json(&cfg)["basalt_extra_args"], serde_json::json!("--ctx-size 8192 --threads 8"));
        remove_dir(&base);
    }

    #[test]
    fn save_form_conflict_new_key_vs_manual() {
        let (mut store, base, cfg, sec, logger) = test_store_empty("save-conflict");
        let events = Events::noop();
        let err = store
            .save_form(
                &serde_json::json!({"basalt_api_key": "sk-new123", "basalt_extra_args": "--api-key sk-old123"}),
                &logger,
                &events,
            )
            .unwrap_err();
        assert!(!err.is_empty());
        assert!(!cfg.exists());
        assert!(!sec.exists());
        assert!(store.migration_error().is_none());
        // Clear + manual is Err too.
        let err2 = store
            .save_form(
                &serde_json::json!({"basalt_api_key_clear": true, "basalt_extra_args": "--api-key sk-old123"}),
                &logger,
                &events,
            )
            .unwrap_err();
        assert!(!err2.is_empty());
        remove_dir(&base);
    }

    #[test]
    fn effective_config_preview_and_start_contract() {
        let (mut store, base, cfg, sec, logger) = test_store_empty("effective-store");
        let events = Events::noop();
        store
            .save_form(
                &serde_json::json!({
                    "basalt_path": "/opt/basalt",
                    "basalt_config_file": "/cfg/base.json",
                    "basalt_api_key": "sk-stored123"
                }),
                &logger,
                &events,
            )
            .unwrap();
        assert!(read_json(&cfg).get("basalt_api_key").is_none());
        assert_eq!(std::fs::read_to_string(&sec).unwrap(), "sk-stored123\n");

        let eff = store.effective_config(&serde_json::json!({}));
        assert_eq!(eff["basalt_api_key"], serde_json::json!("sk-stored123"));
        let lc = launch_config(&eff);
        assert_eq!(lc.exe, "/opt/basalt");
        assert!(lc.needs_api_key_file);
        assert_eq!(lc.api_key.as_deref(), Some("sk-stored123"));
        let expected_key_path = api_key_run_path().unwrap().to_string_lossy().into_owned();
        assert_eq!(
            lc.args,
            vec![
                "serve".to_string(),
                "--config".to_string(),
                "/cfg/base.json".to_string(),
                "--api-key-file".to_string(),
                expected_key_path.clone()
            ]
        );
        let pv = preview_basalt_effective(&eff).unwrap();
        assert_eq!(pv.args, lc.args);
        assert!(!pv.display.contains("sk-stored123"));
        assert!(pv.display.contains("--api-key-file"));
        assert_eq!(secrets_from_effective(&eff), vec!["sk-stored123".to_string()]);

        // Incoming typed key wins for preview/start, not written to config.
        let eff2 = store.effective_config(&serde_json::json!({"basalt_api_key": "sk-input999", "basalt_path": "/new"}));
        assert_eq!(eff2["basalt_api_key"], serde_json::json!("sk-input999"));
        let lc2 = launch_config(&eff2);
        assert_eq!(lc2.api_key.as_deref(), Some("sk-input999"));
        assert_eq!(lc2.exe, "/new");
        assert!(read_json(&cfg).get("basalt_api_key").is_none());

        // Empty key / clear flag do not remove stored key from effective config.
        let eff3 = store.effective_config(&serde_json::json!({"basalt_api_key": "", "basalt_api_key_clear": true}));
        assert_eq!(eff3["basalt_api_key"], serde_json::json!("sk-stored123"));
        assert!(eff3.get("basalt_api_key_clear").is_none());
        assert_eq!(launch_config(&eff3).api_key.as_deref(), Some("sk-stored123"));

        // per-PID key file path with key is 0600.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let run_dir = base.join("run");
            let key_path = run_dir.join("api-key.4242");
            write_api_key_file(&key_path, lc.api_key.as_deref().unwrap()).unwrap();
            assert_eq!(std::fs::metadata(&key_path).unwrap().permissions().mode() & 0o777, 0o600);
        }
        remove_dir(&base);
    }

    #[test]
    fn effective_config_during_migration_error_masks_manual() {
        let (store, base, _cfg, _sec, logger) = test_store_with_config(
            "effective-error",
            &serde_json::json!({
                "basalt_api_key": "sk-a1234",
                "basalt_extra_args": "--api-key sk-b1234 --port 1"
            }),
        );
        assert!(store.migration_error().is_some());
        let eff = store.effective_config(&serde_json::json!({}));
        assert!(eff.get("basalt_api_key").is_none());
        assert_eq!(eff["basalt_extra_args"], serde_json::json!("--api-key sk-b1234 --port 1"));
        let pv = preview_basalt_effective(&eff).unwrap();
        assert_eq!(pv.args, vec!["--api-key", "[REDACTED]", "--port", "1"]);
        assert!(pv.redacted);
        assert!(!pv.display.contains("sk-b1234"));
        assert_eq!(secrets_from_effective(&eff), vec!["sk-b1234".to_string()]);
        assert!(logger.secrets.read().unwrap().contains(&"sk-b1234".to_string()));
        remove_dir(&base);
    }

    #[test]
    fn parse_u64_field_and_save_validation() {
        let tunnel = serde_json::json!({});
        assert_eq!(parse_u64_field(Some(&tunnel), "ssh_port", 22, 1, 65535, "порт SSH").unwrap(), 22);
        assert_eq!(parse_u64_field(None, "ssh_port", 22, 1, 65535, "порт SSH").unwrap(), 22);
        assert_eq!(parse_u64_field(Some(&serde_json::json!({"ssh_port": 1})), "ssh_port", 22, 1, 65535, "порт SSH").unwrap(), 1);
        assert_eq!(parse_u64_field(Some(&serde_json::json!({"ssh_port": 65535})), "ssh_port", 22, 1, 65535, "порт SSH").unwrap(), 65535);
        for bad in [serde_json::json!(null), serde_json::json!("22"), serde_json::json!(1.5), serde_json::json!(-1), serde_json::json!(true)] {
            let t = serde_json::json!({"ssh_port": bad});
            let err = parse_u64_field(Some(&t), "ssh_port", 22, 1, 65535, "порт SSH").unwrap_err();
            assert!(err.contains("ожидалось целое число от 1 до 65535"), "{}", err);
            assert!(err.contains("порт SSH"), "{}", err);
        }
        for bad in [0u64, 65536] {
            let t = serde_json::json!({"ssh_port": bad});
            let err = parse_u64_field(Some(&t), "ssh_port", 22, 1, 65535, "порт SSH").unwrap_err();
            assert!(err.contains("должно быть от 1 до 65535"), "{}", err);
            assert!(err.contains("порт SSH"), "{}", err);
        }
        assert_eq!(parse_u64_field(Some(&serde_json::json!({"keepalive_secs": 0})), "keepalive_secs", 30, 0, 3600, "сек").unwrap(), 0);
        assert_eq!(parse_u64_field(Some(&serde_json::json!({"keepalive_secs": 3600})), "keepalive_secs", 30, 0, 3600, "сек").unwrap(), 3600);
        assert!(parse_u64_field(Some(&serde_json::json!({"keepalive_secs": 3601})), "keepalive_secs", 30, 0, 3600, "сек").is_err());
        assert!(parse_u64_field(Some(&serde_json::json!({"restart_delay_secs": 0})), "restart_delay_secs", 10, 1, 3600, "сек").is_err());
        assert_eq!(parse_u64_field(Some(&serde_json::json!({"restart_max_attempts": 1000})), "restart_max_attempts", 0, 0, 1000, "попыток").unwrap(), 1000);
        assert!(parse_u64_field(Some(&serde_json::json!({"restart_max_attempts": 1001})), "restart_max_attempts", 0, 0, 1000, "попыток").is_err());

        // parse_tunnel_launch rejects bad keepalive / port types.
        let bad_keepalive = serde_json::json!({"tunnel": {
            "ssh_host": "h", "remote_spec": "172.19.0.1:8090:127.0.0.1:8080", "keepalive_secs": "30"
        }});
        assert!(parse_tunnel_launch(&bad_keepalive).is_err());
        let bad_port = serde_json::json!({"tunnel": {
            "ssh_host": "h", "remote_spec": "172.19.0.1:8090:127.0.0.1:8080", "ssh_port": null
        }});
        assert!(parse_tunnel_launch(&bad_port).is_err());

        // save_form validates before any write.
        let (mut store, base, cfg, _sec, logger) = test_store_with_config("save-validate", &serde_json::json!({"basalt_path": "/keep"}));
        let before = std::fs::read(&cfg).unwrap();
        let events = Events::noop();
        for field in [
            serde_json::json!({"tunnel": {"ssh_port": 0}}),
            serde_json::json!({"tunnel": {"ssh_port": "22"}}),
            serde_json::json!({"tunnel": {"ssh_port": null}}),
            serde_json::json!({"tunnel": {"keepalive_secs": 3601}}),
            serde_json::json!({"tunnel": {"restart_delay_secs": 0}}),
            serde_json::json!({"tunnel": {"restart_max_attempts": 1001}}),
            serde_json::json!({"tunnel": {"remote_spec": "bad"}}),
        ] {
            assert!(store.save_form(&field, &logger, &events).is_err(), "{}", field);
        }
        assert_eq!(std::fs::read(&cfg).unwrap(), before);
        assert_eq!(store.config()["basalt_path"], serde_json::json!("/keep"));
        remove_dir(&base);
    }

    #[cfg(unix)]
    #[test]
    fn tunnel_start_probe_normal_status_and_cleanup() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let tunnel = Arc::new(Mutex::new(TunnelState::default()));
            let logs = Arc::new(Mutex::new(LogBuffer::new()));
            let secrets = Arc::new(RwLock::new(Vec::new()));
            let res = start_tunnel_with(
                tunnel.clone(),
                logs.clone(),
                secrets.clone(),
                tunnel_config_for_test(),
                sh_spawn("sleep 5"),
                Duration::from_millis(80),
                Events::noop(),
            )
            .await
            .unwrap();
            assert!(res.contains("Туннель запущен"), "{}", res);
            {
                let mut st = tunnel.lock().unwrap();
                assert!(st.active);
                assert!(!st.starting);
                assert!(st.child.is_some());
                assert_eq!(tunnel_status_of(&mut st), "running:0s");
                let (child, was_active) = take_tunnel_for_stop(&mut st);
                assert!(was_active);
                if let Some(mut c) = child {
                    let _ = c.kill().await;
                }
            }
        });
    }

    #[cfg(unix)]
    #[test]
    fn tunnel_start_early_exit_reports_stderr() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let tunnel = Arc::new(Mutex::new(TunnelState::default()));
            let logs = Arc::new(Mutex::new(LogBuffer::new()));
            let secrets = Arc::new(RwLock::new(Vec::new()));
            let started = Instant::now();
            let res = start_tunnel_with(
                tunnel.clone(),
                logs.clone(),
                secrets.clone(),
                tunnel_config_for_test(),
                sh_spawn("echo boom >&2; exit 7"),
                TUNNEL_START_PROBE,
                Events::noop(),
            )
            .await;
            let elapsed = started.elapsed();
            let err = res.unwrap_err();
            assert!(err.contains("Не удалось подключиться"), "{}", err);
            assert!(err.contains("boom"), "{}", err);
            assert!(elapsed < TUNNEL_START_PROBE, "early exit should not wait full probe: {:?}", elapsed);
            let lines = logs.lock().unwrap().since(None);
            assert!(lines.iter().any(|l| l.source == "app" && l.stream == "stderr"
                && l.text == "Туннель: ssh завершился до подключения: boom"), "{:?}", lines);
            let mut st = tunnel.lock().unwrap();
            assert!(!st.active);
            assert!(!st.starting);
            assert!(st.child.is_none());
            assert!(st.started_at.is_none());
            assert_eq!(tunnel_status_of(&mut st), "stopped");
        });
    }

    #[cfg(unix)]
    #[test]
    fn tunnel_start_spawn_failure_cleanup() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let tunnel = Arc::new(Mutex::new(TunnelState::default()));
            let logs = Arc::new(Mutex::new(LogBuffer::new()));
            let secrets = Arc::new(RwLock::new(Vec::new()));
            let res = start_tunnel_with(
                tunnel.clone(),
                logs.clone(),
                secrets.clone(),
                tunnel_config_for_test(),
                |_l| Err(std::io::Error::new(std::io::ErrorKind::Other, "no ssh")),
                Duration::from_millis(80),
                Events::noop(),
            )
            .await;
            let err = res.unwrap_err();
            assert!(err.contains("Не удалось запустить ssh"), "{}", err);
            let lines = logs.lock().unwrap().since(None);
            assert!(lines.iter().any(|l| l.source == "app" && l.stream == "stderr"
                && l.text == "Туннель: ошибка запуска ssh: no ssh"), "{:?}", lines);
            let st = tunnel.lock().unwrap();
            assert!(!st.active);
            assert!(!st.starting);
            assert!(st.child.is_none());
            assert!(st.started_at.is_none());
            assert!(st.launch.is_none());
            assert_eq!(st.session_id, 2);
        });
    }

    #[cfg(unix)]
    #[test]
    fn tunnel_stop_during_probe_returns_cancel() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let tunnel = Arc::new(Mutex::new(TunnelState::default()));
            let logs = Arc::new(Mutex::new(LogBuffer::new()));
            let secrets = Arc::new(RwLock::new(Vec::new()));
            let handle = tokio::spawn(start_tunnel_with(
                tunnel.clone(),
                logs.clone(),
                secrets.clone(),
                tunnel_config_for_test(),
                sh_spawn("sleep 5"),
                Duration::from_secs(2),
                Events::noop(),
            ));
            tokio::time::sleep(Duration::from_millis(120)).await;
            {
                let mut st = tunnel.lock().unwrap();
                assert!(st.starting);
                assert_eq!(tunnel_status_of(&mut st), "starting");
                let (child, was_active) = take_tunnel_for_stop(&mut st);
                assert!(was_active);
                if let Some(mut c) = child {
                    let _ = c.kill().await;
                }
            }
            let res = handle.await.unwrap();
            assert_eq!(res.unwrap(), "Туннель остановлен");
            let st = tunnel.lock().unwrap();
            assert!(!st.active);
            assert!(!st.starting);
            assert!(st.child.is_none());
        });
    }

    #[cfg(unix)]
    #[test]
    fn tunnel_status_starting_is_read_only() {
        let mut state = TunnelState {
            active: true,
            starting: true,
            child: Some(fake_child("exit 1")),
            ..Default::default()
        };
        assert_eq!(tunnel_status_of(&mut state), "starting");
        assert!(state.child.is_some(), "status must not reap while starting");
        assert!(tunnel_running(&mut state));
        assert!(state.child.is_some());
        if let Some(mut c) = state.child.take() {
            let _ = c.start_kill();
            let _ = reap_fake(c);
        }
        assert_eq!(tunnel_status_line(false, true, true, false, 0), "starting");
    }

    #[cfg(unix)]
    #[test]
    fn tunnel_supervisor_short_sessions_emit_one_event_and_fail() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let tunnel = Arc::new(Mutex::new(TunnelState {
                active: true,
                session_id: 1,
                child: Some(sh_child("exit 0").unwrap()),
                ..Default::default()
            }));
            let logger = test_logger();
            let (events, recorded) = recording_events();
            let launch = TunnelLaunch {
                host: "h".into(),
                port: 22,
                remote: "1:2:3:4".into(),
                keepalive: 30,
                delay_secs: 0,
                max_attempts: 3,
            };
            tunnel_supervisor_with(
                tunnel.clone(),
                1,
                sh_spawn("exit 0"),
                launch,
                logger,
                events,
                Instant::now(),
                None,
                Arc::new(Mutex::new(None)),
                Duration::from_millis(10),
            )
            .await;
            let st = tunnel.lock().unwrap();
            assert!(!st.active);
            let rec = recorded.lock().unwrap();
            let restarting: Vec<_> = rec.iter().filter(|(e, _)| e == "tunnel-restarting").collect();
            let failed: Vec<_> = rec.iter().filter(|(e, _)| e == "tunnel-restart-failed").collect();
            assert_eq!(restarting.len(), 1, "{:?}", *rec);
            assert_eq!(restarting[0].1["attempts"], serde_json::json!(1));
            assert_eq!(failed.len(), 1, "{:?}", *rec);
            assert_eq!(failed[0].1["attempts"], serde_json::json!(3));
        });
    }

    #[cfg(unix)]
    #[test]
    fn tunnel_supervisor_max_zero_never_fails_and_single_event() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let tunnel = Arc::new(Mutex::new(TunnelState {
                active: true,
                session_id: 1,
                child: Some(sh_child("exit 0").unwrap()),
                ..Default::default()
            }));
            let logger = test_logger();
            let (events, recorded) = recording_events();
            let launch = TunnelLaunch {
                host: "h".into(),
                port: 22,
                remote: "1:2:3:4".into(),
                keepalive: 30,
                delay_secs: 0,
                max_attempts: 0,
            };
            let calls = Arc::new(Mutex::new(0u32));
            let tunnel_for_spawn = tunnel.clone();
            let calls_for_spawn = calls.clone();
            let spawn_fn = move |_l: &TunnelLaunch| {
                let mut n = calls_for_spawn.lock().unwrap();
                *n += 1;
                if *n == 3 {
                    let mut st = tunnel_for_spawn.lock().unwrap();
                    st.active = false;
                    st.session_id = st.session_id.wrapping_add(1);
                }
                sh_child("exit 0")
            };
            tunnel_supervisor_with(
                tunnel.clone(),
                1,
                spawn_fn,
                launch,
                logger,
                events,
                Instant::now(),
                None,
                Arc::new(Mutex::new(None)),
                Duration::from_millis(10),
            )
            .await;
            let rec = recorded.lock().unwrap();
            assert!(rec.iter().all(|(e, _)| e != "tunnel-restart-failed"), "{:?}", *rec);
            assert_eq!(rec.iter().filter(|(e, _)| e == "tunnel-restarting").count(), 1);
        });
    }

    #[cfg(unix)]
    #[test]
    fn tunnel_supervisor_healthy_session_resets_and_fails_after_three_spawn_errors() {
        assert_eq!(tunnel_after_session(3, true, Duration::from_secs(120)), (0, false));
        assert_eq!(tunnel_after_session(2, true, Duration::from_secs(5)), (3, true));
        assert_eq!(tunnel_after_session(0, false, Duration::ZERO), (1, false));

        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let tunnel = Arc::new(Mutex::new(TunnelState {
                active: true,
                session_id: 1,
                child: Some(sh_child("exit 0").unwrap()),
                ..Default::default()
            }));
            let logger = test_logger();
            let (events, recorded) = recording_events();
            let launch = TunnelLaunch {
                host: "h".into(),
                port: 22,
                remote: "1:2:3:4".into(),
                keepalive: 30,
                delay_secs: 0,
                max_attempts: 3,
            };
            let spawn_fn = |_l: &TunnelLaunch| Err(std::io::Error::new(std::io::ErrorKind::Other, "spawn fail"));
            let past = Instant::now() - Duration::from_secs(120);
            tunnel_supervisor_with(
                tunnel.clone(),
                1,
                spawn_fn,
                launch,
                logger,
                events,
                past,
                None,
                Arc::new(Mutex::new(None)),
                Duration::from_millis(10),
            )
            .await;
            let st = tunnel.lock().unwrap();
            assert!(!st.active);
            let rec = recorded.lock().unwrap();
            let restarting: Vec<_> = rec.iter().filter(|(e, _)| e == "tunnel-restarting").collect();
            let failed: Vec<_> = rec.iter().filter(|(e, _)| e == "tunnel-restart-failed").collect();
            assert_eq!(restarting.len(), 1, "{:?}", *rec);
            assert_eq!(restarting[0].1["attempts"], serde_json::json!(0));
            assert_eq!(failed.len(), 1, "{:?}", *rec);
            assert_eq!(failed[0].1["attempts"], serde_json::json!(3));
        });
    }

    #[test]
    fn script_parity_fixture_launch_preview_and_ssh_args() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("../../tests/fixtures/script_parity.json")).unwrap();
        assert!(fixture["start"].get("api_key").is_none());
        assert!(fixture["start"].get("basalt_api_key").is_none());
        assert!(fixture["tunnel"].get("api_key").is_none());
        let exe = fixture["start"]["exe"].as_str().unwrap();
        let config_file = fixture["start"]["config_file"].as_str().unwrap();
        let env_path = fixture["start"]["env_path"].as_str().unwrap();

        let (mut store, base, cfg, sec, logger) = test_store_empty("parity");
        let events = Events::noop();
        store
            .save_form(
                &serde_json::json!({
                    "basalt_path": exe,
                    "basalt_config_file": config_file,
                    "basalt_env_path": env_path,
                    "basalt_api_key": "sk-fixture123"
                }),
                &logger,
                &events,
            )
            .unwrap();
        assert!(read_json(&cfg).get("basalt_api_key").is_none());
        assert_eq!(std::fs::read_to_string(&sec).unwrap(), "sk-fixture123\n");
        let eff = store.effective_config(&serde_json::json!({}));
        let lc = launch_config(&eff);
        assert_eq!(lc.exe, exe);
        assert!(lc.needs_api_key_file);
        assert_eq!(lc.api_key.as_deref(), Some("sk-fixture123"));
        assert_eq!(lc.args.len(), 5);
        assert_eq!(lc.args[0], "serve");
        assert_eq!(lc.args[1], "--config");
        assert_eq!(lc.args[2], config_file);
        assert_eq!(lc.args[3], "--api-key-file");
        assert_eq!(lc.args[4], api_key_run_path().unwrap().to_string_lossy());
        let merged_env = lc.env_path.clone().unwrap().to_string_lossy().into_owned();
        assert!(merged_env.starts_with(env_path), "{}", merged_env);
        let pv = preview_basalt_effective(&eff).unwrap();
        assert_eq!(pv.exe, lc.exe);
        assert_eq!(pv.args, lc.args);
        assert!(!pv.redacted);
        assert!(!pv.display.contains("sk-fixture123"));

        let t = &fixture["tunnel"];
        let tunnel_cfg = serde_json::json!({"tunnel": {
            "ssh_host": t["ssh_host"],
            "ssh_port": t["ssh_port"],
            "remote_spec": t["remote_spec"],
            "keepalive_secs": t["keepalive"],
            "restart_delay_secs": t["restart_delay"]
        }});
        let launch = parse_tunnel_launch(&tunnel_cfg).unwrap();
        assert_eq!(
            ssh_args(&launch),
            vec![
                "-N", "-T", "-p", "2222", "-o", "BatchMode=yes", "-o",
                "ServerAliveInterval=30", "-o", "ServerAliveCountMax=3", "-o",
                "ExitOnForwardFailure=yes", "-o", "StrictHostKeyChecking=accept-new",
                "-R", "172.19.0.1:8090:127.0.0.1:8080", "root@167.99.134.201"
            ]
        );
        remove_dir(&base);
    }

    #[test]
    fn migration_strips_empty_field_and_corrupted_save_uses_empty_base() {
        let (store, base, cfg, _sec, _logger) =
            test_store_with_config("migrate-empty-field", &serde_json::json!({"basalt_api_key": "", "basalt_path": "/x"}));
        assert!(store.migration_error().is_none());
        assert!(!store.has_api_key());
        assert!(read_json(&cfg).get("basalt_api_key").is_none());
        assert_eq!(read_json(&cfg)["basalt_path"], serde_json::json!("/x"));
        remove_dir(&base);

        let (mut store, base, cfg, _sec, logger) = test_store_with_config(
            "corrupt-after-load",
            &serde_json::json!({"basalt_path": "/old"}),
        );
        std::fs::write(&cfg, b"{broken").unwrap();
        let (events, recorded) = recording_events();
        store
            .save_form(&serde_json::json!({"other": 1}), &logger, &events)
            .unwrap();
        let disk = read_json(&cfg);
        assert_eq!(disk["other"], serde_json::json!(1));
        assert!(disk.get("basalt_path").is_none(), "corrupted disk restarts from empty base");
        assert_eq!(recorded.lock().unwrap().iter().filter(|(e, _)| e == "config-corrupted").count(), 1);
        remove_dir(&base);
    }

    #[cfg(unix)]
    #[test]
    fn tunnel_state_json_lifecycle_and_serialization() {
        let mut st = TunnelState::default();
        let j = tunnel_state_json(&mut st);
        assert_eq!(j["state"], "stopped");
        assert_eq!(j["attempts"], 0);
        assert_eq!(j["uptime_secs"], 0);
        assert_eq!(j["delay_secs"], 0);
        assert!(j["pid"].is_null());
        assert!(j["next_retry_in_secs"].is_null());
        assert!(j["last_error"].is_null());

        st.starting = true;
        st.active = true;
        st.child = Some(fake_child("exit 0"));
        let j = tunnel_state_json(&mut st);
        assert_eq!(j["state"], "starting");
        assert!(j["pid"].as_u64().is_some());
        if let Some(c) = st.child.take() {
            let _ = reap_fake(c);
        }

        st.starting = false;
        st.active = true;
        st.started_at = Some(Instant::now());
        st.child = Some(fake_child("sleep 5"));
        st.launch = Some(TunnelLaunch {
            host: "h".into(),
            port: 22,
            remote: "1:2:3:4".into(),
            keepalive: 30,
            delay_secs: 10,
            max_attempts: 3,
        });
        let j = tunnel_state_json(&mut st);
        assert_eq!(j["state"], "running");
        assert!(j["pid"].as_u64().is_some());
        assert_eq!(j["delay_secs"], 10);
        assert!(j["next_retry_in_secs"].is_null());
        if let Some(mut c) = st.child.take() {
            let _ = c.start_kill();
            let _ = c.try_wait();
        }

        st.started_at = None;
        st.attempts = 2;
        st.last_error = Some("connection refused".into());
        st.next_retry_at = Some(Instant::now() + Duration::from_millis(1500));
        let j = tunnel_state_json(&mut st);
        assert_eq!(j["state"], "restarting");
        assert_eq!(j["attempts"], 2);
        assert_eq!(j["last_error"], "connection refused");
        assert_eq!(j["next_retry_in_secs"], 2);
        for key in ["state", "pid", "uptime_secs", "attempts", "delay_secs", "next_retry_in_secs", "last_error"] {
            assert!(j.get(key).is_some(), "missing {}", key);
        }

        st.active = false;
        st.failed = true;
        st.attempts = 3;
        st.next_retry_at = None;
        let j = tunnel_state_json(&mut st);
        assert_eq!(j["state"], "failed");
        assert_eq!(j["attempts"], 3);
        assert!(j["next_retry_in_secs"].is_null());
        assert_eq!(tunnel_status_of(&mut st), "failed");

        st.active = true;
        let (_, was_active) = take_tunnel_for_stop(&mut st);
        assert!(was_active);
        let j = tunnel_state_json(&mut st);
        assert_eq!(j["state"], "stopped");
        assert_eq!(j["attempts"], 0);
        assert!(j["last_error"].is_null());
        assert!(!st.failed);
    }

    #[test]
    fn build_server_info_state_combinations() {
        let running = build_server_info(
            true, true, Some(42), 7, "http://127.0.0.1:1".into(),
            Some("m1".into()), Some("err".into()),
        );
        assert_eq!(running["state"], "running");
        assert_eq!(running["spawned"], true);
        assert_eq!(running["external"], false);
        assert_eq!(running["health_ok"], true);
        assert_eq!(running["pid"], 42);
        assert_eq!(running["uptime_secs"], 7);
        assert_eq!(running["url"], "http://127.0.0.1:1");
        assert_eq!(running["selected_model"], "m1");
        assert_eq!(running["logs_available"], true);
        assert_eq!(running["last_error"], "err");

        let external = build_server_info(false, true, None, 0, "u".into(), None, None);
        assert_eq!(external["state"], "external");
        assert_eq!(external["external"], true);
        assert_eq!(external["logs_available"], false);
        assert!(external["pid"].is_null());
        assert!(external["selected_model"].is_null());

        let offline = build_server_info(true, false, Some(9), 3, "u".into(), None, Some("down".into()));
        assert_eq!(offline["state"], "offline");
        assert_eq!(offline["external"], false);
        assert_eq!(offline["logs_available"], true);
        assert_eq!(offline["last_error"], "down");

        let stopped = build_server_info(false, false, None, 0, "u".into(), None, None);
        assert_eq!(stopped["state"], "stopped");
        assert_eq!(stopped["spawned"], false);
        assert_eq!(stopped["external"], false);
        assert_eq!(stopped["health_ok"], false);
        for key in [
            "state", "spawned", "external", "health_ok", "pid", "uptime_secs",
            "url", "selected_model", "logs_available", "last_error",
        ] {
            assert!(stopped.get(key).is_some(), "missing {}", key);
        }
    }

    #[test]
    fn hide_console_window_helper_accepts_both_command_types() {
        let mut tokio_cmd = Command::new("ssh");
        hide_console_window(&mut tokio_cmd);
        let mut std_cmd = std::process::Command::new("ssh");
        hide_console_window(&mut std_cmd);
    }

    #[cfg(unix)]
    #[test]
    fn tunnel_supervisor_short_drop_is_quiet_and_recovers_silently() {
        // ssh children that die at once (port conflict shape); the supervisor
        // exhausts them, then Stop ends the session.
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let tunnel = Arc::new(Mutex::new(TunnelState {
                active: true,
                session_id: 1,
                child: Some(sh_child("exit 0").unwrap()),
                ..Default::default()
            }));
            let logger = test_logger();
            let calls = Arc::new(Mutex::new(0u32));
            let calls_for_spawn = calls.clone();
            let tunnel_for_stop = tunnel.clone();
            let spawn_fn = move |_l: &TunnelLaunch| {
                let n = *calls_for_spawn.lock().unwrap();
                // Stop from inside the second spawn: the first short drop must
                // have been silent, and the third spawn must never happen.
                if n == 1 {
                    let mut st = tunnel_for_stop.lock().unwrap();
                    st.active = false;
                    st.session_id += 1;
                }
                *calls_for_spawn.lock().unwrap() += 1;
                sh_child("exit 0")
            };
            tunnel_supervisor_with(
                tunnel.clone(),
                1,
                spawn_fn,
                TunnelLaunch {
                    host: "h".into(),
                    port: 22,
                    remote: "1:2:3:4".into(),
                    keepalive: 30,
                    delay_secs: 0,
                    max_attempts: 0,
                },
                logger.clone(),
                Events::noop(),
                Instant::now(),
                None,
                Arc::new(Mutex::new(None)),
                Duration::from_millis(10),
            )
            .await;
            let st = tunnel.lock().unwrap();
            assert_eq!(*calls.lock().unwrap(), 2);
            assert_eq!(st.attempts, 2);
            assert!(st.last_error.is_none(), "{:?}", st.last_error);
            drop(st);
            let lines = logger.logs.lock().unwrap().since(None);
            let app_lines: Vec<_> = lines.iter().filter(|l| l.source == "app").collect();
            assert_eq!(app_lines.iter().filter(|l| l.text == "Туннель: соединение потеряно").count(), 0, "{:?}", app_lines);
            assert_eq!(app_lines.iter().filter(|l| l.text.starts_with("Туннель восстановлен")).count(), 0, "{:?}", app_lines);
        });
    }

    #[cfg(unix)]
    #[test]
    fn tunnel_supervisor_logs_exit_and_restored_once() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let tunnel = Arc::new(Mutex::new(TunnelState {
                active: true,
                session_id: 1,
                child: Some(sh_child("exit 0").unwrap()),
                ..Default::default()
            }));
            let logger = test_logger();
            let launch = TunnelLaunch {
                host: "h".into(),
                port: 22,
                remote: "1:2:3:4".into(),
                keepalive: 30,
                delay_secs: 0,
                max_attempts: 0,
            };
            let tunnel_task = tunnel.clone();
            let handle = tokio::spawn(tunnel_supervisor_with(
                tunnel.clone(),
                1,
                sh_spawn("sleep 5"),
                launch,
                logger.clone(),
                Events::noop(),
                Instant::now(),
                None,
                Arc::new(Mutex::new(None)),
                Duration::from_millis(10),
            ));
            tokio::time::sleep(Duration::from_millis(150)).await;
            {
                let mut st = tunnel_task.lock().unwrap();
                st.active = false;
                if let Some(mut c) = st.child.take() {
                    let _ = c.start_kill();
                    let _ = c.try_wait();
                }
            }
            handle.await.unwrap();
            let lines = logger.logs.lock().unwrap().since(None);
            let app_lines: Vec<_> = lines.iter().filter(|l| l.source == "app").collect();
            // The first session is neither a loss (too short) nor a "restored" (nothing failed before).
            let exit_count = app_lines.iter().filter(|l| l.text == "Туннель: соединение потеряно").count();
            let restored: Vec<_> = app_lines.iter().filter(|l| l.text.starts_with("Туннель восстановлен (PID ")).collect();
            assert_eq!(exit_count, 0, "{:?}", app_lines);
            assert_eq!(restored.len(), 0, "{:?}", app_lines);
            assert_eq!(app_lines.len(), 0, "no duplicate lines while sleeping: {:?}", app_lines);
        });
    }

    #[cfg(unix)]
    #[test]
    fn tunnel_supervisor_failed_and_spawn_error_logs_redacted() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let tunnel = Arc::new(Mutex::new(TunnelState {
                active: true,
                session_id: 1,
                child: Some(sh_child("exit 0").unwrap()),
                ..Default::default()
            }));
            let logger = test_logger();
            logger.set_secrets(vec!["sk-secret123".into()]);
            let launch = TunnelLaunch {
                host: "h".into(),
                port: 22,
                remote: "1:2:3:4".into(),
                keepalive: 30,
                delay_secs: 0,
                max_attempts: 3,
            };
            let spawn_fn = |_l: &TunnelLaunch| {
                Err(std::io::Error::new(std::io::ErrorKind::Other, "spawn fail sk-secret123"))
            };
            tunnel_supervisor_with(
                tunnel.clone(),
                1,
                spawn_fn,
                launch,
                logger.clone(),
                Events::noop(),
                Instant::now(),
                None,
                Arc::new(Mutex::new(None)),
                Duration::from_millis(10),
            )
            .await;
            let st = tunnel.lock().unwrap();
            assert!(!st.active);
            assert!(st.failed);
            assert_eq!(st.attempts, 3);
            assert!(st.next_retry_at.is_none());
            let last = st.last_error.clone().unwrap();
            assert!(last.contains("Туннель: попытки исчерпаны (3)"), "{}", last);
            assert!(!last.contains("sk-secret123"), "{}", last);
            drop(st);
            let lines = logger.logs.lock().unwrap().since(None);
            let app_lines: Vec<_> = lines.iter().filter(|l| l.source == "app").collect();
            assert_eq!(app_lines.iter().filter(|l| l.text == "Туннель: соединение потеряно").count(), 0);
            assert_eq!(app_lines.iter().filter(|l| l.text == "Туннель: попытки исчерпаны (3)").count(), 1);
            let spawn_errors: Vec<_> = app_lines
                .iter()
                .filter(|l| l.text.starts_with("Туннель: ошибка запуска ssh:"))
                .collect();
            assert_eq!(spawn_errors.iter().map(|l| l.count).sum::<u64>(), 2);
            assert_eq!(spawn_errors.len(), 1, "identical lines aggregate");
            assert!(app_lines.iter().all(|l| !l.text.contains("sk-secret123")));
        });
    }

    #[cfg(unix)]
    #[test]
    fn tunnel_start_logs_started_and_early_exit_saves_last_error() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let tunnel = Arc::new(Mutex::new(TunnelState::default()));
            let logs = Arc::new(Mutex::new(LogBuffer::new()));
            let secrets = Arc::new(RwLock::new(Vec::new()));
            let res = start_tunnel_with(
                tunnel.clone(), logs.clone(), secrets.clone(),
                tunnel_config_for_test(), sh_spawn("sleep 5"),
                Duration::from_millis(60), Events::noop(),
            ).await.unwrap();
            assert!(res.contains("Туннель запущен (PID "), "{}", res);
            let lines = logs.lock().unwrap().since(None);
            assert_eq!(lines.iter().filter(|l| l.source == "app" && l.text.starts_with("Туннель запущен (PID ")).count(), 1);
            {
                let (child, _) = take_tunnel_for_stop(&mut tunnel.lock().unwrap());
                if let Some(mut c) = child { let _ = c.kill().await; }
            }

            let tunnel2 = Arc::new(Mutex::new(TunnelState::default()));
            let logs2 = Arc::new(Mutex::new(LogBuffer::new()));
            let secrets2 = Arc::new(RwLock::new(vec![]));
            let err = start_tunnel_with(
                tunnel2.clone(), logs2.clone(), secrets2,
                tunnel_config_for_test(), sh_spawn("echo boom >&2; exit 1"),
                TUNNEL_START_PROBE, Events::noop(),
            ).await.unwrap_err();
            assert!(err.contains("boom"), "{}", err);
            let j = tunnel_state_json(&mut tunnel2.lock().unwrap());
            assert_eq!(j["state"], "stopped");
            assert!(j["last_error"].as_str().unwrap().contains("boom"));
            assert!(j["next_retry_in_secs"].is_null());
        });
    }


    #[cfg(unix)]
    #[test]
    fn tunnel_break_keeps_stderr_tail_and_uptime_follows_child() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let tunnel = Arc::new(Mutex::new(TunnelState {
                active: true,
                session_id: 1,
                child: Some(sh_child("echo boom >&2; exit 0").unwrap()),
                started_at: Some(Instant::now() - Duration::from_secs(5)),
                ..Default::default()
            }));
            let logger = test_logger();
            let launch = TunnelLaunch {
                host: "h".into(),
                port: 22,
                remote: "1:2:3:4".into(),
                keepalive: 30,
                delay_secs: 0,
                max_attempts: 0,
            };
            let tunnel_task = tunnel.clone();
            let handle = tokio::spawn(tunnel_supervisor_with(
                tunnel.clone(),
                1,
                sh_spawn("sleep 5"),
                launch,
                logger,
                Events::noop(),
                Instant::now(),
                None,
                Arc::new(Mutex::new(Some("boom".to_string()))),
                Duration::from_millis(10),
            ));
            tokio::time::sleep(Duration::from_millis(200)).await;
            let j = {
                let mut st = tunnel_task.lock().unwrap();
                assert!(st.child.is_some(), "respawned");
                tunnel_state_json(&mut st)
            };
            assert_eq!(j["state"], "running");
            assert!(j["pid"].as_u64().is_some());
            assert_eq!(j["uptime_secs"], 0, "uptime belongs to the respawned child");
            let last = j["last_error"].as_str().unwrap_or("");
            assert!(last.contains("boom"), "{}", last);
            {
                let mut st = tunnel_task.lock().unwrap();
                st.active = false;
                if let Some(mut c) = st.child.take() {
                    let _ = c.start_kill();
                    let _ = c.try_wait();
                }
            }
            handle.await.unwrap();
        });
    }


    #[test]
    fn tunnel_status_failed_state_and_precedence() {
        let mut state = TunnelState {
            active: true,
            failed: true,
            child: None,
            ..Default::default()
        };
        assert_eq!(tunnel_status_of(&mut state), "failed");
        assert_eq!(tunnel_status_line(true, true, false, true, 5), "failed");
        assert_eq!(tunnel_status_line(false, false, false, true, 0), "failed");
        assert_eq!(tunnel_status_line(false, true, true, true, 0), "starting");
    }


    #[cfg(unix)]
    #[test]
    fn tunnel_break_joins_initial_stderr_drain_before_reading_tail() {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let logger = test_logger();
            let mut child = sh_child("sleep 0.15; echo boom >&2; exit 0").unwrap();
            let drain = spawn_log_drain_handles(&mut child, logger.clone(), "ssh");
            let tunnel = Arc::new(Mutex::new(TunnelState {
                active: true,
                session_id: 1,
                child: Some(child),
                ..Default::default()
            }));
            let launch = TunnelLaunch {
                host: "h".into(),
                port: 22,
                remote: "1:2:3:4".into(),
                keepalive: 30,
                delay_secs: 0,
                max_attempts: 0,
            };
            let tunnel_task = tunnel.clone();
            // A session older than the healthy threshold so its drop counts as a loss.
            let handle = tokio::spawn(tunnel_supervisor_with(
                tunnel.clone(),
                1,
                sh_spawn("sleep 5"),
                launch,
                logger,
                Events::noop(),
                Instant::now() - Duration::from_secs(120),
                drain.stderr,
                drain.last_stderr,
                Duration::from_millis(10),
            ));
            let deadline = Instant::now() + Duration::from_secs(3);
            loop {
                {
                    let st = tunnel_task.lock().unwrap();
                    if st.last_error.as_deref().is_some_and(|e| e.contains("boom")) {
                        break;
                    }
                }
                assert!(Instant::now() < deadline, "stderr tail was not recorded");
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            {
                let mut st = tunnel_task.lock().unwrap();
                st.active = false;
                if let Some(mut c) = st.child.take() {
                    let _ = c.start_kill();
                    let _ = c.try_wait();
                }
            }
            handle.await.unwrap();
        });
    }



    #[test]
    fn split_command_line_quotes_and_escapes() {
        assert_eq!(
            split_command_line("ssh -R 1:2:3:4 host"),
            vec!["ssh", "-R", "1:2:3:4", "host"]
        );
        assert_eq!(
            split_command_line(r#"C:\ssh.exe -o "ServerAliveInterval=15" "a b""#),
            vec!["C:\\ssh.exe", "-o", "ServerAliveInterval=15", "a b"]
        );
        assert!(split_command_line("   ").is_empty());
    }

    #[test]
    fn parse_ssh_tunnel_args_recognizes_reverse_forward() {
        let base = vec![
            "ssh", "-N", "-T", "-p", "2222", "-o", "ServerAliveInterval=15", "-o",
            "ExitOnForwardFailure=yes", "-R", "127.0.0.1:8090:192.168.1.5:22", "user@example.com",
        ];
        let argv: Vec<String> = base.iter().map(|s| s.to_string()).collect();
        let p = parse_ssh_tunnel_args(&argv, 42).expect("reverse ssh tunnel");
        assert_eq!(p.host, "user@example.com");
        assert_eq!(p.ssh_port, 2222);
        assert_eq!(p.remote_spec, "127.0.0.1:8090:192.168.1.5:22");
        assert_eq!(p.keepalive_secs, 15);
        assert_eq!(p.uptime_secs, 42);

        let inline: Vec<String> = vec![
            "/usr/bin/ssh.exe", "-R127.0.0.1:8090:192.168.1.5:22", "-p2200",
            "-oPort=22", "-oServerAliveInterval=20", "host",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        let p = parse_ssh_tunnel_args(&inline, 0).unwrap();
        assert_eq!(p.host, "host");
        assert_eq!(p.ssh_port, 22);
        assert_eq!(p.keepalive_secs, 20);
    }

    #[test]
    fn parse_ssh_tunnel_args_rejects_non_tunnels_and_conflicts() {
        let to_argv = |parts: &[&str]| parts.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(parse_ssh_tunnel_args(&to_argv(&["bash", "-R", "1:2:3:4", "host"]), 0).is_none());
        assert!(parse_ssh_tunnel_args(&to_argv(&["ssh", "host"]), 0).is_none());
        assert!(parse_ssh_tunnel_args(&to_argv(&["ssh", "-R", "bad", "host"]), 0).is_none());
        assert!(parse_ssh_tunnel_args(
            &to_argv(&["ssh", "-R", "1:2:3:4", "-R", "5:6:7:8", "host"]),
            0
        )
        .is_none());
        assert!(parse_ssh_tunnel_args(
            &to_argv(&["ssh", "-o", "ServerAliveInterval=9999", "-R", "1:2:3:4", "host"]),
            0
        )
        .is_none());
        assert!(parse_ssh_tunnel_args(&to_argv(&["ssh", "-R", "1:2:3:4", "-p", "0", "host"]), 0).is_none());
        let dup = to_argv(&["ssh", "-R", "1:2:3:4", "-R", "1:2:3:4", "host"]);
        assert!(parse_ssh_tunnel_args(&dup, 0).is_some());
    }

    #[test]
    fn conflict_matches_remote_listen_port_and_skips_managed() {
        assert_eq!(remote_listen_key("127.0.0.1:8090:1.2.3.4:22"), "127.0.0.1:8090");
        assert_eq!(remote_listen_key("8090:1.2.3.4:22"), "8090:1.2.3.4");
        let launch = TunnelLaunch {
            host: "h".into(),
            port: 22,
            remote: "127.0.0.1:8090:1.2.3.4:22".into(),
            keepalive: 30,
            delay_secs: 10,
            max_attempts: 0,
        };
        let p = |pid: u32, remote: &str| TunnelProcess {
            pid,
            host: "h".into(),
            ssh_port: 22,
            remote_spec: remote.into(),
            keepalive_secs: 30,
            uptime_secs: 0,
        };
        let scan = vec![
            p(10, "127.0.0.1:8090:5.6.7.8:22"),
            p(20, "127.0.0.1:9090:5.6.7.8:22"),
        ];
        let mut managed = HashSet::new();
        assert_eq!(find_tunnel_conflict(&launch, &managed, &scan).unwrap().pid, 10);
        managed.insert(10);
        assert!(find_tunnel_conflict(&launch, &managed, &scan).is_none());
    }

    #[cfg(unix)]
    #[test]
    fn adopted_state_reports_fields_and_stop_clears_it() {
        let mut st = TunnelState {
            active: true,
            adopted_pid: Some(std::process::id()),
            adopted_origin: true,
            started_at: Some(Instant::now()),
            launch: Some(TunnelLaunch {
                host: "example.com".into(),
                port: 2200,
                remote: "127.0.0.1:8090:127.0.0.1:22".into(),
                keepalive: 15,
                delay_secs: 10,
                max_attempts: 0,
            }),
            ..Default::default()
        };
        assert!(tunnel_running(&mut st));
        let j = tunnel_state_json(&mut st);
        assert_eq!(j["state"], "running");
        assert_eq!(j["pid"], std::process::id());
        assert_eq!(j["adopted"], true);
        assert_eq!(j["host"], "example.com");
        assert_eq!(j["ssh_port"], 2200);
        assert_eq!(j["remote_spec"], "127.0.0.1:8090:127.0.0.1:22");
        assert_eq!(j["keepalive_secs"], 15);

        let (child, pid, was_active) = take_tunnel_for_stop_full(&mut st);
        assert!(child.is_none());
        assert_eq!(pid, Some(std::process::id()));
        assert!(was_active);
        assert!(st.adopted_pid.is_none());
        assert!(!st.active);
        let j = tunnel_state_json(&mut st);
        assert_eq!(j["state"], "stopped");
        assert!(j["pid"].is_null());
        assert_eq!(j["adopted"], false);
    }

    #[cfg(unix)]
    #[test]
    fn dead_adopted_pid_is_cleared_not_running() {
        let mut st = TunnelState {
            active: true,
            adopted_pid: Some(u32::MAX),
            adopted_origin: true,
            ..Default::default()
        };
        assert!(!tunnel_running(&mut st));
        assert!(st.adopted_pid.is_none());
        assert_eq!(tunnel_state_json(&mut st)["state"], "restarting");
    }

    #[test]
    fn registry_allocates_distinct_ids() {
        let mut reg = TunnelRegistry::default();
        let a = reg.add(Arc::new(Mutex::new(TunnelState::default())), TunnelLaunch {
            host: "h".into(), port: 22, remote: "1:2:3:4".into(), keepalive: 30, delay_secs: 10, max_attempts: 0,
        });
        let b = reg.add(Arc::new(Mutex::new(TunnelState::default())), TunnelLaunch {
            host: "h".into(), port: 22, remote: "1:2:3:4".into(), keepalive: 30, delay_secs: 10, max_attempts: 0,
        });
        assert_ne!(a, b);
        assert_eq!(reg.extra.len(), 2);
        reg.add_with_id(0, Arc::new(Mutex::new(TunnelState::default())), TunnelLaunch {
            host: "h".into(), port: 22, remote: "1:2:3:4".into(), keepalive: 30, delay_secs: 10, max_attempts: 0,
        });
        assert_eq!(reg.extra.len(), 2);
        assert!(reg.extra.iter().all(|t| t.id > 0));
    }


    #[test]
    fn tunnel_config_defaults_backward_compatible_and_merge_preserves_autostart() {
        let legacy = serde_json::json!({
            "tunnel": {"ssh_host": "h", "remote_spec": "172.19.0.1:8090:127.0.0.1:8080"}
        });
        let t = config_tunnel(&legacy);
        assert_eq!(t.ssh_port, 22);
        assert_eq!(t.keepalive_secs, 30);
        assert_eq!(t.restart_delay_secs, 10);
        assert!(!t.autostart);
        let empty = config_tunnel(&serde_json::json!({}));
        assert_eq!(empty.ssh_port, 22);
        assert!(!empty.autostart);

        let saved: Vec<ManagedTunnel> = serde_json::from_value(serde_json::json!([
            {"id": 7, "ssh_host": "h", "remote_spec": "172.19.0.1:8091:127.0.0.1:8080"}
        ]))
        .unwrap();
        assert_eq!(saved[0].ssh_port, 22);
        assert_eq!(saved[0].keepalive_secs, 30);
        assert_eq!(saved[0].restart_delay_secs, 10);
        assert!(!saved[0].autostart);

        let flags: AutostartFlags = serde_json::from_value(serde_json::json!({})).unwrap();
        assert!(!flags.basalt_autostart);
        assert!(!flags.autostart_with_windows);

        let base = serde_json::json!({
            "tunnel": {"ssh_host": "h", "autostart": true},
            "tunnels": [{"id": 4, "ssh_host": "h", "remote_spec": "1.2.3.4:1:127.0.0.1:2", "autostart": true}],
            "basalt_autostart": true,
            "autostart_with_windows": true,
        });
        let incoming = serde_json::json!({
            "tunnel": {"ssh_host": "h2"},
            "tunnels": [{"id": 4, "ssh_host": "h", "remote_spec": "1.2.3.4:1:127.0.0.1:2"}],
            "basalt_autostart": false,
        });
        let merged = merge_clean_settings(&base, &incoming);
        assert_eq!(merged["tunnel"]["autostart"], true);
        assert_eq!(merged["tunnel"]["ssh_host"], "h2");
        assert_eq!(merged["tunnels"][0]["id"], 4);
        assert_eq!(merged["tunnels"][0]["autostart"], true);
        assert_eq!(merged["basalt_autostart"], false);
        assert_eq!(merged["autostart_with_windows"], true);
    }

    #[test]
    fn settings_store_persists_tunnel_and_app_autostart() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static SEQ: AtomicUsize = AtomicUsize::new(1);
        let dir = test_dir(&format!("autostart-persist-{}", SEQ.fetch_add(1, Ordering::SeqCst)));
        let cfg_path = dir.join("config.json");
        let sec_path = dir.join("api_key");
        let logger = test_logger();
        let events = Events::noop();
        let mut store = SettingsStore::load(&cfg_path, &sec_path, &logger);
        store.set_primary_tunnel_autostart(true, &logger, &events).unwrap();
        store.set_config_bool("basalt_autostart", true, &logger, &events).unwrap();
        store.set_config_bool("autostart_with_windows", true, &logger, &events).unwrap();
        let saved = ManagedTunnel {
            id: 3,
            ssh_host: "h".into(),
            ssh_port: 2222,
            remote_spec: "1.2.3.4:8090:127.0.0.1:8080".into(),
            keepalive_secs: 15,
            restart_delay_secs: 5,
            restart_max_attempts: 2,
            autostart: true,
        };
        store.upsert_saved_tunnel(&saved, &logger, &events).unwrap();
        let view = store.settings_view();
        assert_eq!(view["tunnel"]["autostart"], true);
        assert_eq!(view["tunnels"][0]["id"], 3);
        assert_eq!(view["tunnels"][0]["autostart"], true);
        assert_eq!(view["basalt_autostart"], true);
        assert_eq!(view["autostart_with_windows"], true);
        store.set_saved_tunnel_autostart(3, false, &logger, &events).unwrap();
        drop(store);

        let reloaded = SettingsStore::load(&cfg_path, &sec_path, &logger);
        let cfg = reloaded.config();
        assert!(primary_autostart(cfg));
        let flags: AutostartFlags = serde_json::from_value(cfg.clone()).unwrap();
        assert!(flags.basalt_autostart);
        assert!(flags.autostart_with_windows);
        let saved = saved_tunnels(cfg);
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].id, 3);
        assert!(!saved[0].autostart);
        assert_eq!(saved[0].restart_delay_secs, 5);
        remove_dir(&dir);
    }

    #[test]
    fn restore_saved_tunnels_preserves_ids_and_avoids_collisions() {
        let cfg = serde_json::json!({"tunnels": [
            {"id": 3, "ssh_host": "h", "ssh_port": 2222, "remote_spec": "1.2.3.4:8090:127.0.0.1:8080"},
            {"id": 7, "ssh_host": "h", "remote_spec": "1.2.3.4:8091:127.0.0.1:8080", "autostart": true},
            {"id": 7, "ssh_host": "h", "remote_spec": "1.2.3.4:8092:127.0.0.1:8080"}
        ]});
        let mut reg = TunnelRegistry::default();
        reg.next_id = 5;
        restore_saved_tunnels(&mut reg, &cfg, &test_logger());
        assert_eq!(reg.extra.iter().map(|t| t.id).collect::<Vec<_>>(), vec![3, 7]);
        assert_eq!(reg.extra[1].launch.remote, "1.2.3.4:8091:127.0.0.1:8080");
        assert!(reg.next_id >= 7);
        let new_id = reg.add(
            Arc::new(Mutex::new(TunnelState::default())),
            TunnelLaunch {
                host: "h".into(),
                port: 22,
                remote: "1.2.3.4:8093:127.0.0.1:8080".into(),
                keepalive: 30,
                delay_secs: 10,
                max_attempts: 0,
            },
        );
        assert!(new_id > 7);
        let saved = saved_tunnels(&cfg);
        assert_eq!(next_saved_tunnel_id(&saved, reg.next_id), new_id + 1);
    }

    fn fake_tunnel_process(pid: u32, remote: &str, uptime_secs: u64) -> TunnelProcess {
        TunnelProcess {
            pid,
            host: "h".into(),
            ssh_port: 22,
            remote_spec: remote.into(),
            keepalive_secs: 30,
            uptime_secs,
        }
    }

    #[test]
    fn adopt_target_matches_primary_saved_or_new_by_listen_key() {
        let cfg = serde_json::json!({
            "tunnel": {"ssh_host": "h", "remote_spec": "10.0.0.1:8090:127.0.0.1:80"},
            "tunnels": [{"id": 2, "ssh_host": "h", "remote_spec": "10.0.0.1:8091:127.0.0.1:80"}]
        });
        assert_eq!(
            adopt_target_for_remote(&cfg, &fake_tunnel_process(1, "10.0.0.1:8090:9.9.9.9:22", 5)),
            AdoptTarget::Primary
        );
        assert_eq!(
            adopt_target_for_remote(&cfg, &fake_tunnel_process(1, "10.0.0.1:8091:9.9.9.9:22", 5)),
            AdoptTarget::Extra(2)
        );
        assert_eq!(
            adopt_target_for_remote(&cfg, &fake_tunnel_process(1, "10.0.0.1:8092:9.9.9.9:22", 5)),
            AdoptTarget::New
        );
    }

    #[test]
    fn list_dedup_merges_orphan_into_matching_inactive_managed_entry() {
        let mut tunnels = vec![
            serde_json::json!({"id": 0, "pid": null, "remote_spec": "10.0.0.1:8090:127.0.0.1:80"}),
            serde_json::json!({"id": 1, "pid": 1234, "remote_spec": "10.0.0.1:8091:127.0.0.1:80"}),
        ];
        let mut managed = HashSet::new();
        managed.insert(1234u32);
        let scanned = vec![
            fake_tunnel_process(10, "10.0.0.1:8090:1.2.3.4:22", 5),
            fake_tunnel_process(11, "10.0.0.1:8091:1.2.3.4:22", 6),
            fake_tunnel_process(12, "10.0.0.1:8092:1.2.3.4:22", 7),
            fake_tunnel_process(1234, "10.0.0.1:8091:1.2.3.4:22", 8),
        ];
        merge_external_into_managed(&mut tunnels, scanned, &managed);
        assert_eq!(tunnels.len(), 4);
        assert_eq!(tunnels[0]["external_pid"], 10);
        assert_eq!(tunnels[0]["external_uptime_secs"], 5);
        assert!(tunnels[1].get("external_pid").is_none());
        assert_eq!(tunnels[2]["pid"], 11);
        assert_eq!(tunnels[3]["pid"], 12);
    }

    #[test]
    fn startup_plan_selects_basalt_and_autostart_tunnels_only() {
        let cfg = serde_json::json!({
            "basalt_autostart": true,
            "tunnel": {
                "ssh_host": "h",
                "remote_spec": "1.2.3.4:8090:127.0.0.1:80",
                "autostart": true
            },
            "tunnels": [
                {"id": 2, "ssh_host": "h", "remote_spec": "1.2.3.4:8091:127.0.0.1:80", "autostart": true},
                {"id": 3, "ssh_host": "h", "remote_spec": "1.2.3.4:8092:127.0.0.1:80", "autostart": false}
            ]
        });
        let (basalt, plan) = startup_tunnel_plan(&cfg);
        assert!(basalt);
        assert_eq!(plan, vec![StartupTunnel::Primary, StartupTunnel::Saved(2)]);
        let invalid = serde_json::json!({
            "tunnel": {"remote_spec": "1.2.3.4:8090:127.0.0.1:80", "autostart": true}
        });
        assert!(startup_tunnel_plan(&invalid).1.is_empty());
        assert_eq!(startup_tunnel_plan(&serde_json::json!({})), (false, vec![]));
    }

    #[test]
    fn saved_tunnels_preserve_malformed_entries_on_rewrite_and_merge() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static SEQ: AtomicUsize = AtomicUsize::new(1);
        let dir = test_dir(&format!("malformed-tunnels-{}", SEQ.fetch_add(1, Ordering::SeqCst)));
        let cfg_path = dir.join("config.json");
        let sec_path = dir.join("api_key");
        let logger = test_logger();
        let events = Events::noop();
        std::fs::write(
            &cfg_path,
            serde_json::json!({"tunnels": [
                {"id": 2, "ssh_host": "h", "remote_spec": "1.2.3.4:8090:127.0.0.1:80"},
                {"id": 5, "broken": true},
                "garbage"
            ]})
            .to_string(),
        )
        .unwrap();
        let mut store = SettingsStore::load(&cfg_path, &sec_path, &logger);
        assert_eq!(
            saved_tunnels(store.config()).iter().map(|t| t.id).collect::<Vec<_>>(),
            vec![2]
        );
        let entry = ManagedTunnel {
            id: 6,
            ssh_host: "h".into(),
            ssh_port: 22,
            remote_spec: "1.2.3.4:8091:127.0.0.1:80".into(),
            keepalive_secs: 30,
            restart_delay_secs: 10,
            restart_max_attempts: 0,
            autostart: false,
        };
        store.upsert_saved_tunnel(&entry, &logger, &events).unwrap();
        store.set_saved_tunnel_autostart(6, true, &logger, &events).unwrap();
        store.remove_saved_tunnel(2, &logger, &events).unwrap();
        let raw = store.config()["tunnels"].as_array().unwrap();
        assert!(raw.iter().any(|v| v.get("id") == Some(&serde_json::json!(5))));
        assert!(raw.iter().any(|v| v == "garbage"));
        let ids: Vec<u64> = saved_tunnels(store.config()).iter().map(|t| t.id).collect();
        assert_eq!(ids, vec![6]);
        assert_eq!(next_tunnel_id(store.config(), 0), 7);
        drop(store);

        let base = serde_json::json!([
            {"id": 2, "ssh_host": "h", "remote_spec": "1.2.3.4:8090:127.0.0.1:80", "autostart": true},
            {"id": 5, "broken": true},
            {"id": 3, "ssh_host": "h", "remote_spec": "1.2.3.4:8092:127.0.0.1:80", "autostart": true}
        ]);
        let incoming = serde_json::json!([
            {"id": 2, "ssh_host": "h2", "remote_spec": "1.2.3.4:8090:127.0.0.1:80"},
            {"id": 999, "ssh_host": "h9", "remote_spec": "1.2.3.4:8099:127.0.0.1:80"},
            {"id": 0, "ssh_host": "h0", "remote_spec": "1.2.3.4:8098:127.0.0.1:80"}
        ]);
        let merged = merge_saved_tunnels_for_form(Some(&base), &incoming).unwrap();
        let arr = merged.as_array().unwrap();
        assert_eq!(arr[0]["id"], 2);
        assert_eq!(arr[0]["ssh_host"], "h2");
        assert_eq!(arr[0]["autostart"], true);
        assert_eq!(arr[1]["id"], 6);
        assert_eq!(arr[2]["id"], 7);
        assert!(arr.iter().all(|v| v.get("id") != Some(&serde_json::json!(999))));
        assert!(arr.iter().any(|v| v.get("id") == Some(&serde_json::json!(5))));
        assert!(arr.iter().any(|v| v.get("id") == Some(&serde_json::json!(3))));
        remove_dir(&dir);
    }

    #[test]
    fn adopt_target_falls_back_to_new_when_matched_entry_is_invalid() {
        let cfg = serde_json::json!({
            "tunnel": {"remote_spec": "10.0.0.1:8090:127.0.0.1:80"},
            "tunnels": [{"id": 2, "ssh_host": "-bad", "remote_spec": "10.0.0.1:8091:127.0.0.1:80"}]
        });
        assert_eq!(
            adopt_target_for_remote(&cfg, &fake_tunnel_process(1, "10.0.0.1:8090:9.9.9.9:22", 5)),
            AdoptTarget::New
        );
        assert_eq!(
            adopt_target_for_remote(&cfg, &fake_tunnel_process(1, "10.0.0.1:8091:9.9.9.9:22", 5)),
            AdoptTarget::New
        );
    }

    #[test]
    fn saved_tunnels_ignore_zero_and_missing_ids_but_preserve_raw_entries() {
        let cfg = serde_json::json!({
            "tunnels": [
                {"ssh_host": "h", "remote_spec": "10.0.0.1:8090:127.0.0.1:80"},
                {"id": 0, "ssh_host": "h", "remote_spec": "10.0.0.1:8091:127.0.0.1:80"},
                {"id": 4, "ssh_host": "h", "remote_spec": "10.0.0.1:8092:127.0.0.1:80"}
            ]
        });
        assert_eq!(saved_tunnels(&cfg).iter().map(|t| t.id).collect::<Vec<_>>(), vec![4]);
        assert!(parse_saved_tunnel(&cfg["tunnels"][0]).is_none());
        assert!(parse_saved_tunnel(&cfg["tunnels"][1]).is_none());
        assert_eq!(
            adopt_target_for_remote(&cfg, &fake_tunnel_process(1, "10.0.0.1:8091:9.9.9.9:22", 5)),
            AdoptTarget::New
        );
        assert_eq!(
            adopt_target_for_remote(&cfg, &fake_tunnel_process(1, "10.0.0.1:8092:9.9.9.9:22", 5)),
            AdoptTarget::Extra(4)
        );
        let incoming = serde_json::json!([
            {"id": 0, "ssh_host": "h0", "remote_spec": "10.0.0.1:8093:127.0.0.1:80"}
        ]);
        let merged = merge_saved_tunnels_for_form(Some(&cfg["tunnels"]), &incoming).unwrap();
        let arr = merged.as_array().unwrap();
        assert_eq!(arr[0]["id"], 5);
        assert!(arr.iter().any(|v| v.get("id") == Some(&serde_json::json!(0))));
        assert!(arr.iter().any(|v| v.get("id").is_none() && v.get("ssh_host") == Some(&serde_json::json!("h"))));
        assert!(arr.iter().any(|v| v.get("id") == Some(&serde_json::json!(4))));
    }

    #[test]
    fn new_adopted_tunnel_launch_uses_primary_defaults_and_rejects_bad_host() {
        let cfg = serde_json::json!({
            "tunnel": {"restart_delay_secs": 15, "restart_max_attempts": 3}
        });
        let found = fake_tunnel_process(1, "10.0.0.1:8090:127.0.0.1:80", 5);
        let launch = new_adopted_tunnel_launch(&cfg, &found).unwrap();
        assert_eq!(launch.delay_secs, 15);
        assert_eq!(launch.max_attempts, 3);
        assert_eq!(launch.remote, "10.0.0.1:8090:127.0.0.1:80");
        let mut bad = found.clone();
        bad.host = "-bad".into();
        assert!(new_adopted_tunnel_launch(&cfg, &bad).is_err());
        bad.host = "h".into();
        bad.ssh_port = 0;
        assert!(new_adopted_tunnel_launch(&cfg, &bad).is_err());
    }

    #[test]
    fn llmfit_recommend_args_validate_and_build() {
        assert_eq!(
            llmfit_recommend_args(None, None, None).unwrap(),
            vec!["recommend", "--json", "--limit", "5"]
        );
        assert_eq!(
            llmfit_recommend_args(Some(10), Some("coding"), Some("good")).unwrap(),
            vec!["recommend", "--json", "--limit", "10", "--use-case", "coding", "--min-fit", "good"]
        );
        assert_eq!(
            llmfit_recommend_args(Some(3), Some(""), Some("")).unwrap(),
            vec!["recommend", "--json", "--limit", "3"]
        );
        assert!(llmfit_recommend_args(Some(0), None, None).is_err());
        assert!(llmfit_recommend_args(Some(21), None, None).is_err());
        assert!(llmfit_recommend_args(None, Some("evil; rm -rf"), None).is_err());
        assert!(llmfit_recommend_args(None, None, Some("bad")).is_err());
    }

    #[test]
    fn llmfit_parse_json_rejects_bad_output() {
        assert!(parse_llmfit_json("{\"system\": {}}").is_ok());
        assert!(parse_llmfit_json("  ").is_err());
        assert!(parse_llmfit_json("not json").is_err());
    }

    #[test]
    fn find_llmfit_prefers_first_existing_candidate() {
        let tmp = std::env::temp_dir().join(format!("llmfit-find-test-{}", std::process::id()));
        let a = tmp.join("a");
        let b = tmp.join("b");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(b.join("llmfit.exe"), b"x").unwrap();
        let dirs = vec![a.clone(), b.clone()];
        assert_eq!(find_llmfit_in_dirs(dirs.into_iter(), "llmfit.exe"), Some(b.join("llmfit.exe")));
        let dirs = vec![a.clone()];
        assert_eq!(find_llmfit_in_dirs(dirs.into_iter(), "llmfit.exe"), None);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn basalt_blackwell_detection_requires_cuda_blackwell() {
        assert!(basalt_blackwell_system(&serde_json::json!({
            "backend": "CUDA", "gpu_name": "NVIDIA GeForce RTX 5070"
        })));
        assert!(basalt_blackwell_system(&serde_json::json!({
            "backend": "CUDA", "gpus": [{"name": "NVIDIA RTX PRO 6000 Blackwell"}]
        })));
        assert!(!basalt_blackwell_system(&serde_json::json!({
            "backend": "CUDA", "gpu_name": "NVIDIA GeForce RTX 4090"
        })));
        assert!(!basalt_blackwell_system(&serde_json::json!({
            "backend": "ROCm", "gpu_name": "Radeon AI PRO"
        })));
    }

    #[test]
    fn basalt_recommendations_pick_tier_for_5070() {
        let system = serde_json::json!({
            "backend": "CUDA",
            "gpu_name": "NVIDIA GeForce RTX 5070",
            "gpu_vram_gb": 11.9,
            "available_ram_gb": 60.0,
            "total_ram_gb": 63.9,
            "gpus": [{"name": "NVIDIA GeForce RTX 5070", "memory_bandwidth_gbps": 672.0}]
        });
        let recs = basalt_recommendations(Some(&system), None);
        let names: Vec<&str> = recs.iter().map(|r| r["name"].as_str().unwrap()).collect();
        assert_eq!(names, vec!["Qwen4-35B-A3B: STQ 2.750 bpw (12 GB)", "Muse-Glimmer-1.5-30B: STQ 2.50 bpw"]);
        let qwen = &recs[0];
        assert_eq!(qwen["parameter_count"], "35B");
        assert_eq!(qwen["params_b"], 35.0);
        assert_eq!(qwen["disk_size_gb"], 27.5);
        assert_eq!(qwen["memory_required_gb"], 11.9);
        assert_eq!(qwen["total_memory_gb"], 16.06);
        assert_eq!(qwen["moe_offloaded_gb"], 4.16);
        assert_eq!(qwen["runtime_label"], "Basalt");
        assert_eq!(qwen["usable_context"], 131072);
        assert_eq!(qwen["estimated_tps"], 152.6);
        assert_eq!(qwen["format"], "basalt");
        assert!(qwen["notes"][0].as_str().unwrap().contains("STQ-2.750bpw-12GB.basalt"));
        assert!(qwen["notes"].as_array().unwrap().iter().any(|n| n.as_str().unwrap().contains("Часть экспертов (~4.2 GB)")));
        let muse = &recs[1];
        assert!(muse["notes"].as_array().unwrap().iter().any(|n| n.as_str().unwrap().contains("Часть весов (~1.4 GB)")));
        assert!(recs.iter().all(|r| r["name"] != "Qwen3.8-27B: NVFP4"));
    }

    #[test]
    fn basalt_recommendations_filter_use_case_and_hardware() {
        let big = serde_json::json!({
            "backend": "CUDA",
            "gpu_name": "NVIDIA GeForce RTX 5090",
            "gpu_vram_gb": 31.8,
            "available_ram_gb": 120.0,
            "gpus": [{"name": "NVIDIA GeForce RTX 5090", "memory_bandwidth_gbps": 1792.0}]
        });
        let all = basalt_recommendations(Some(&big), None);
        let names: Vec<&str> = all.iter().map(|r| r["name"].as_str().unwrap()).collect();
        assert!(names.contains(&"Qwen3.8-27B: NVFP4"));
        assert!(names.contains(&"Gemma-4-26B-A4B: NVFP4-F8"));
        assert!(names.contains(&"Gemma-4-12B: F8"));
        let vision = basalt_recommendations(Some(&big), Some("multimodal"));
        assert!(vision.iter().all(|r| r["name"] != "Gemma-4-12B: F8"));
        assert!(basalt_recommendations(Some(&big), Some("embedding")).is_empty());
        let non_blackwell = serde_json::json!({
            "backend": "CUDA", "gpu_name": "NVIDIA GeForce RTX 4090", "gpu_vram_gb": 24.0, "total_ram_gb": 64.0
        });
        assert!(basalt_recommendations(Some(&non_blackwell), None).is_empty());
        assert!(basalt_recommendations(None, None).is_empty());
    }
}
