import { useState, useEffect, useCallback, useRef, useMemo } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import { Input } from "@/components/ui/input";
import { Listbox } from "@/components/ui/listbox";
import { Tooltip } from "@/components/ui/tooltip";
import {
  parseBasaltStatus,
  parseTunnelStatus,
  formatTunnelRestarting,
  formatTunnelRestartFailed,
  type StatusInfo,
} from "@/lib/status";
import { schemaFields, type SchemaField } from "@/lib/basaltSchema";
import {
  setAtPath,
  getAtPath,
  collectRawLeaves,
  deriveExplicitManualConfig,
  parseFieldInput,
  validateModelsEntries,
  isSecretKey,
  registryKey,
  CLI_ONLY_KEYS,
  type ConfigLeaf,
  type FieldSpec,
} from "@/lib/config";
import {
  Play, Square, AlertCircle, Search, Download,
  HardDrive, Cpu, ArrowUpCircle, Server, Network, FolderOpen, Sun, Moon, Settings as SettingsIcon, Info, X, ChevronDown, Loader2, RefreshCw
} from "lucide-react";

interface ModelInfo {
  id: string;
  name: string;
  downloads: number;
  likes: number;
  downloaded?: boolean;
  exact_match?: boolean;
  local_file?: string | null;
}

interface ModelGroup {
  family: string;
  downloads: number;
  downloaded: boolean;
  models: ModelInfo[];
}

interface CatalogResponse {
  groups: ModelGroup[];
  local_scan_error: string | null;
}

interface ModelsDirInfo {
  path: string;
  exists: boolean;
}

interface LaunchPreview {
  exe: string;
  dir: string | null;
  args: string[];
  display: string;
  used_fallback: boolean;
  redacted: boolean;
  effective_config: string | null;
  ignored_manual_flags: string[];
}

interface ModelFile {
  rfilename: string;
  size_bytes: number;
}

interface LogLine {
  seq: number;
  source: "basalt" | "ssh";
  stream: "stdout" | "stderr";
  text: string;
}

interface FilePickerState {
  modelId: string;
  requestSeq: number;
  files: ModelFile[];
  loading: boolean;
  error: string | null;
  selected: string | null;
}

interface ConfigStamp {
  mtime_ms: number;
  size: number;
}

interface BasaltConfigFile {
  path: string;
  value: unknown;
  stamp: ConfigStamp;
}

interface DownloadProgress {
  model_id: string;
  downloaded: number;
  total: number;
  percent: number;
  file_name?: string;
}

interface LocalModelInfo {
  name: string;
  size_bytes: number;
}

interface SshHost {
  name: string;
  host: string | null;
  port: number | null;
  user: string | null;
}

interface TunnelSettings {
  ssh_host: string;
  ssh_port: number;
  remote_spec: string;
  keepalive_secs: number;
  restart_delay_secs: number;
  restart_max_attempts: number;
}

interface AppSettings {
  basalt_path?: string;
  basalt_config_dir?: string;
  basalt_config_file?: string;
  basalt_api_key?: string;
  basalt_env_path?: string;
  basalt_url?: string;
  basalt_extra_args?: string;
  models_dir?: string;
  tunnel?: Partial<TunnelSettings>;
  selected_model?: string;
}

type Tab = "server" | "models" | "settings";

function formatUptime(seconds: number): string {
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  const s = seconds % 60;
  if (h > 0) return `${h}h ${m}m ${s}s`;
  if (m > 0) return `${m}m ${s}s`;
  return `${s}s`;
}

function formatBytes(bytes: number): string {
  if (bytes === 0) return "0 B";
  const k = 1024;
  const sizes = ["B", "KB", "MB", "GB"];
  const i = Math.floor(Math.log(Math.max(bytes, 1)) / Math.log(k));
  return `${parseFloat((bytes / Math.pow(k, i)).toFixed(1))} ${sizes[Math.min(i, sizes.length - 1)]}`;
}

// Human error messages (F-9.2): map invoke/network/parse errors to readable Russian text
function humanError(error: unknown, context: string): string {  const msg = error instanceof Error ? error.message : String(error);
  const lower = msg.toLowerCase();

  // Log full error for debugging, show human text to user
  console.error(`[Error] ${context}:`, error);

  if (lower.includes("failed to fetch") || lower.includes("network") || lower.includes("econnrefused")) {
    return `${context}: не удалось подключиться к серверу. Проверьте интернет или попробуйте позже.`;
  }
  if (lower.includes("json") || lower.includes("parse") || lower.includes("serde")) {
    return `${context}: сервер вернул неверный ответ. Попробуйте позже.`;
  }
  if (lower.includes("typeerror") || lower.includes("invoke")) {
    return `${context}: произошла ошибка приложения. Попробуйте ещё раз или перезапустите приложение.`;
  }
  if (msg.length < 80 && !lower.includes("at ") && !lower.includes("error:")) {
    return `${context}: ${msg}`;
  }
  return `${context}: произошла неожиданная ошибка. Попробуйте ещё раз.`;
}

function maskSecret(v: string): string {
  return v.length < 12 ? "****" : `${v.slice(0, 3)}...${v.slice(-4)}`;
}

function isAbsolutePath(p: string): boolean {
  return /^([A-Za-z]:[\\/]|\/)/.test(p);
}

function parseIntegerStrict(v: string): number | null {
  const t = v.trim();
  if (!/^-?\d+$/.test(t)) return null;
  const n = Number(t);
  return Number.isSafeInteger(n) ? n : null;
}

const DEFAULT_TUNNEL: TunnelSettings = {
  ssh_host: "",
  ssh_port: 2222,
  remote_spec: "172.19.0.1:8090:127.0.0.1:8080",
  keepalive_secs: 30,
  restart_delay_secs: 10,
  restart_max_attempts: 0,
};

function modelStem(name: string): string {
  const base = name.replace(/\.basalt$/i, "");
  return base.split("/").pop() || base;
}

function formatLogLine(line: LogLine): string {
  return `[${line.source}/${line.stream}] ${line.text}`;
}

function fieldTextValue(value: unknown): string {
  if (value === null || value === undefined) return "";
  if (Array.isArray(value)) return JSON.stringify(value, null, 2);
  if (typeof value === "boolean") return value ? "true" : "false";
  if (typeof value === "object") return JSON.stringify(value, null, 2);
  return String(value);
}

function buildConfigTexts(value: unknown, fields: ReturnType<typeof schemaFields>): Record<string, string> {
  const texts: Record<string, string> = {};
  for (const field of fields) {
    const got = getAtPath(value, field.segments);
    if (!got.present) continue;
    if (field.kind === "boolean" || field.kind === "enum" || field.kind === "const" || field.kind === "null") continue;
    if ((field.kind === "anyOf" || field.kind === "multi") && got.value === null) continue;
    texts[field.path] = fieldTextValue(got.value);
  }
  const covered = new Set(fields.map((f) => f.path));
  for (const leaf of collectRawLeaves(value, covered)) {
    if (leaf.type === "boolean" || leaf.type === "null") continue;
    texts[leaf.path] = fieldTextValue(leaf.value);
  }
  return texts;
}

function normalizeLocalModels(data: unknown): LocalModelInfo[] {
  if (!Array.isArray(data)) return [];
  return data.map((item) => {
    if (typeof item === "string") {
      return { name: item, size_bytes: 0 };
    }
    if (item && typeof item === "object") {
      const o = item as Record<string, unknown>;
      return {
        name: String(o.name ?? ""),
        size_bytes: typeof o.size_bytes === "number" ? o.size_bytes : 0,
      };
    }
    return { name: String(item), size_bytes: 0 };
  }).filter((m) => m.name);
}

function App() {
  const [tab, setTab] = useState<Tab>("server");
  const [basaltStatus, setBasaltStatus] = useState<StatusInfo>({ status: "stopped" });
  const [tunnelStatus, setTunnelStatus] = useState<StatusInfo>({ status: "stopped" });
  const [lastEvent, setLastEvent] = useState<string | null>(null);

  // Per-action busy states (F-9.1)
  const [busyBasaltStart, setBusyBasaltStart] = useState(false);
  const [busyBasaltStop, setBusyBasaltStop] = useState(false);
  const [busyTunnelStart, setBusyTunnelStart] = useState(false);
  const [busyTunnelStop, setBusyTunnelStop] = useState(false);
  const [busySearch, setBusySearch] = useState(false);
  const [busyDownloadId, setBusyDownloadId] = useState<string | null>(null);
  const [busySave, setBusySave] = useState(false);
  const [busySelectModel, setBusySelectModel] = useState<string | null>(null);
  const [checkingUpdate, setCheckingUpdate] = useState(false);

  // Theme toggle
  const [isDark, setIsDark] = useState(() => {
    if (typeof document !== "undefined") {
      return document.documentElement.getAttribute("data-theme") === "dark";
    }
    return window.matchMedia("(prefers-color-scheme: dark)").matches;
  });

  const toggleTheme = () => {
    const newTheme = isDark ? "light" : "dark";
    document.documentElement.setAttribute("data-theme", newTheme);
    localStorage.setItem("theme", newTheme);
    setIsDark(!isDark);
  };

  // Toast auto-hide (F-4.4)
  const toastTimerRef = useRef<ReturnType<typeof setTimeout>>();
  const showEvent = useCallback((msg: string) => {
    setLastEvent(msg);
    if (toastTimerRef.current) clearTimeout(toastTimerRef.current);
    toastTimerRef.current = setTimeout(() => setLastEvent(null), 5000);
  }, []);

  // Models
  const [browseGroups, setBrowseGroups] = useState<ModelGroup[]>([]);
  const [searchQuery, setSearchQuery] = useState("");
  const [searchResults, setSearchResults] = useState<ModelInfo[] | null>(null);
  const [expandedGroup, setExpandedGroup] = useState<string | null>(null);
  const [localModels, setLocalModels] = useState<LocalModelInfo[]>([]);
  const [selectedModel, setSelectedModel] = useState<string | null>(null);
  const [downloadProgress, setDownloadProgress] = useState<DownloadProgress | null>(null);
  const [browseLoading, setBrowseLoading] = useState(false);
  const [browseError, setBrowseError] = useState<string | null>(null);
  const [downloadStatusText, setDownloadStatusText] = useState<string | null>(null);

  // File picker for multi-file repos (REQ-basalt-016)
  const [picker, setPicker] = useState<FilePickerState | null>(null);
  const pickerSeqRef = useRef(0);
  const downloadButtonRefs = useRef<Record<string, HTMLButtonElement | null>>({});

  // Process logs (REQ-basalt-020)
  const [logLines, setLogLines] = useState<LogLine[]>([]);
  const logLastSeqRef = useRef<number | null>(null);
  const logPollBusyRef = useRef(false);
  const logContainerRef = useRef<HTMLDivElement>(null);
  const logAtBottomRef = useRef(true);

  // Settings
  const [settings, setSettings] = useState<AppSettings>({});
  const [settingsLoaded, setSettingsLoaded] = useState(false);
  const [settingsError, setSettingsError] = useState<string | null>(null);
  const [tunnel, setTunnel] = useState<TunnelSettings>(DEFAULT_TUNNEL);
  const [sshPortStr, setSshPortStr] = useState<string>(String(DEFAULT_TUNNEL.ssh_port));
  const [keepaliveStr, setKeepaliveStr] = useState<string>(String(DEFAULT_TUNNEL.keepalive_secs));
  const [restartDelayStr, setRestartDelayStr] = useState<string>(String(DEFAULT_TUNNEL.restart_delay_secs));
  const [restartMaxStr, setRestartMaxStr] = useState<string>(String(DEFAULT_TUNNEL.restart_max_attempts));
  const [showApiKey, setShowApiKey] = useState(false);
  const [lastDownloadedFile, setLastDownloadedFile] = useState<string | null>(null);
  const lastDownloadedFileRef = useRef<string | null>(null);
  const [sshHosts, setSshHosts] = useState<SshHost[]>([]);
  const [sshHostsLoading, setSshHostsLoading] = useState(false);
  const [sshHostsError, setSshHostsError] = useState<string | null>(null);
  const [sshHostsLoaded, setSshHostsLoaded] = useState(false);
  const [selectedSshHost, setSelectedSshHost] = useState<string>("");

  // Launch preview (REQ-basalt-008)
  const [preview, setPreview] = useState<LaunchPreview | null>(null);
  const [previewPending, setPreviewPending] = useState(true);
  const [previewError, setPreviewError] = useState<string | null>(null);
  const previewSeq = useRef(0);

  // Models dir + catalog degradation (REQ-basalt-011/012/014)
  const [modelsDirInfo, setModelsDirInfo] = useState<ModelsDirInfo | null>(null);
  const [modelsDirError, setModelsDirError] = useState<string | null>(null);
  const [localScanError, setLocalScanError] = useState<string | null>(null);
  const [browseLoaded, setBrowseLoaded] = useState(false);
  const lastModelsDirRef = useRef<string | null>(null);
  // Only the loaded/saved models_dir triggers a scan, never an unsaved keystroke.
  const [appliedModelsDir, setAppliedModelsDir] = useState<string | null>(null);

  // Basalt config panel (REQ-basalt-010/015)
  const [configPath, setConfigPath] = useState("");
  const [configTarget, setConfigTarget] = useState("");
  const [configValue, setConfigValue] = useState<unknown>(null);
  const [configStamp, setConfigStamp] = useState<ConfigStamp | null>(null);
  const [configOriginal, setConfigOriginal] = useState("");
  const [configError, setConfigError] = useState<string | null>(null);
  const [configLoading, setConfigLoading] = useState(false);
  const [configSaving, setConfigSaving] = useState(false);
  const [configDirty, setConfigDirty] = useState(false);
  const [configText, setConfigText] = useState<Record<string, string>>({});
  const [configLeafErrors, setConfigLeafErrors] = useState<Record<string, string>>({});
  const [secretsShown, setSecretsShown] = useState<Record<string, boolean>>({});
  const [configShowAll, setConfigShowAll] = useState(false);
  const [configSearch, setConfigSearch] = useState("");
  const configLoadedPathRef = useRef("");
  const configLoadedRequestRef = useRef("");
  const configLoadSeqRef = useRef(0);

  // Snapshot for dirty check (F-4.3)
  const [settingsSnapshot, setSettingsSnapshot] = useState<{
    settings: AppSettings;
    tunnel: TunnelSettings;
    sshPortStr: string;
    keepaliveStr: string;
    restartDelayStr: string;
    restartMaxStr: string;
  } | null>(null);

  const refreshStatuses = useCallback(async () => {
    try {
      const [basalt, tunnelStatus] = await Promise.all([
        invoke<string>("get_basalt_status"),
        invoke<string>("get_tunnel_status"),
      ]);
      setBasaltStatus(parseBasaltStatus(basalt));
      setTunnelStatus(parseTunnelStatus(tunnelStatus));
    } catch (error) {
      console.error("Failed to get status:", error);
    }
  }, []);

  const loadSettings = useCallback(async () => {
    try {
      const s = await invoke<AppSettings>("get_settings");
      const tunnelVal: TunnelSettings = { ...DEFAULT_TUNNEL, ...(s.tunnel || {}) };
      setSettings(s);
      setTunnel(tunnelVal);
      setSshPortStr(String(tunnelVal.ssh_port));
      setKeepaliveStr(String(tunnelVal.keepalive_secs));
      setRestartDelayStr(String(tunnelVal.restart_delay_secs));
      setRestartMaxStr(String(tunnelVal.restart_max_attempts));
      setSettingsSnapshot({
        settings: s,
        tunnel: tunnelVal,
        sshPortStr: String(tunnelVal.ssh_port),
        keepaliveStr: String(tunnelVal.keepalive_secs),
        restartDelayStr: String(tunnelVal.restart_delay_secs),
        restartMaxStr: String(tunnelVal.restart_max_attempts),
      });
      setSettingsLoaded(true);
      setSettingsError(null);
      setAppliedModelsDir(s.models_dir ?? "");
      return s;
    } catch (error) {
      setSettingsError(humanError(error, "Не удалось загрузить настройки"));
      setSettingsLoaded(false);
      return null;
    }
  }, []);

  const loadLocalModels = useCallback(async (modelsDir?: string) => {
    try {
      const [info, data] = await Promise.all([
        invoke<ModelsDirInfo>("get_models_dir", { modelsDir: modelsDir ?? null }),
        invoke<unknown>("list_local_models", { modelsDir: modelsDir ?? null }),
      ]);
      setModelsDirInfo(info);
      setModelsDirError(null);
      setLocalModels(normalizeLocalModels(data));
    } catch (error) {
      setModelsDirError(humanError(error, "Не удалось загрузить список моделей"));
    }
  }, []);

  const loadCatalog = useCallback(async (modelsDir?: string) => {
    setBrowseLoading(true);
    try {
      const res = await invoke<CatalogResponse>("browse_models", { modelsDir: modelsDir ?? null });
      setBrowseGroups(res.groups);
      setLocalScanError(res.local_scan_error);
      setBrowseError(null);
      setBrowseLoaded(true);
    } catch (e) {
      setLocalScanError(null);
      setBrowseError(humanError(e, "Не удалось загрузить список моделей"));
    } finally {
      setBrowseLoading(false);
    }
  }, []);

  useEffect(() => {
    let cancelled = false;
    const unlistenCrash = listen<string>("basalt-crashed", (event) => {
      showEvent(`Basalt упал: ${event.payload}. Автоматический перезапуск...`);
    });
    const unlistenRestarted = listen<string>("basalt-restarted", () => {
      showEvent("Basalt перезапущен автоматически.");
    });
    const unlistenFailed = listen<string>("basalt-restart-failed", (event) => {
      showEvent(`Авто-перезапуск не удался: ${event.payload}`);
    });
    const unlistenProgress = listen<DownloadProgress>("download-progress", (event) => {
      setDownloadProgress(event.payload);
      if (event.payload.percent >= 100 && event.payload.file_name) {
        setLastDownloadedFile(event.payload.file_name);
        lastDownloadedFileRef.current = event.payload.file_name;
      }
    });
    const unlistenTunnelFailed = listen<unknown>("tunnel-restart-failed", (event) => {
      showEvent(formatTunnelRestartFailed(event.payload));
    });
    const unlistenTunnelRestarting = listen<unknown>("tunnel-restarting", (event) => {
      showEvent(formatTunnelRestarting(event.payload));
    });
    const unlistenConfigCorrupted = listen<string>("config-corrupted", () => {
      showEvent("Файл настроек повреждён, восстановлен из бэкапа");
      void loadSettings();
    });

    refreshStatuses();
    const interval = setInterval(refreshStatuses, 3000);

    loadLocalModels();
    invoke<string | null>("get_selected_model").then(setSelectedModel).catch(console.error);
    loadSettings();

    return () => {
      cancelled = true;
      void cancelled;
      unlistenCrash.then((fn) => fn());
      unlistenRestarted.then((fn) => fn());
      unlistenFailed.then((fn) => fn());
      unlistenProgress.then((fn) => fn());
      unlistenTunnelFailed.then((fn) => fn());
      unlistenTunnelRestarting.then((fn) => fn());
      unlistenConfigCorrupted.then((fn) => fn());
      clearInterval(interval);
    };
  }, [refreshStatuses, loadLocalModels, loadSettings, showEvent]);

  // Load model groups when models tab opens (F-5.5: inline error/retry)
  useEffect(() => {
    if (tab === "models" && !browseLoaded && !browseError && !browseLoading) {
      void loadCatalog(appliedModelsDir ?? undefined);
    }
  }, [tab, browseLoaded, browseError, browseLoading, appliedModelsDir, loadCatalog]);

  const retryBrowse = () => {
    setBrowseError(null);
    void loadCatalog(appliedModelsDir ?? undefined);
  };

  // Reload models dir + local list and reset the catalog when the saved dir
  // changes (REQ-basalt-011), not on every keystroke of the input.
  useEffect(() => {
    if (!settingsLoaded || appliedModelsDir === null) return;
    const dir = appliedModelsDir;
    if (lastModelsDirRef.current === dir) return;
    lastModelsDirRef.current = dir;
    setBrowseGroups([]);
    setBrowseLoaded(false);
    setLocalScanError(null);
    void loadLocalModels(dir || undefined);
  }, [settingsLoaded, appliedModelsDir, loadLocalModels]);

  // Preview is computed by the backend from the same settings object Start uses.
  useEffect(() => {
    const seq = ++previewSeq.current;
    setPreviewPending(true);
    setPreviewError(null);
    const timer = setTimeout(() => {
      invoke<LaunchPreview>("preview_basalt_launch", { config: settings })
        .then((p) => {
          if (seq !== previewSeq.current) return;
          setPreview(p);
          setPreviewError(null);
        })
        .catch((e) => {
          if (seq !== previewSeq.current) return;
          setPreview(null);
          setPreviewError(humanError(e, "Не удалось построить предпросмотр"));
        })
        .finally(() => {
          if (seq === previewSeq.current) setPreviewPending(false);
        });
    }, 250);
    return () => clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [
    settings.basalt_path,
    settings.basalt_config_dir,
    settings.basalt_config_file,
    settings.basalt_api_key,
    settings.basalt_env_path,
    settings.basalt_extra_args,
  ]);

  // Process logs polling (REQ-basalt-020): 1s, accumulate by seq.
  useEffect(() => {
    if (tab !== "server") return;
    let cancelled = false;
    const poll = async () => {
      if (logPollBusyRef.current) return;
      logPollBusyRef.current = true;
      try {
        const since = logLastSeqRef.current;
        const lines = await invoke<LogLine[]>("get_logs", { sinceSeq: since });
        if (cancelled || !Array.isArray(lines)) return;
        const fresh = lines.filter(
          (line) => logLastSeqRef.current === null || line.seq > logLastSeqRef.current,
        );
        if (fresh.length === 0) return;
        const maxSeq = Math.max(...fresh.map((line) => line.seq));
        logLastSeqRef.current =
          logLastSeqRef.current === null ? maxSeq : Math.max(logLastSeqRef.current, maxSeq);
        setLogLines((prev) => {
          const map = new Map<number, LogLine>();
          for (const line of prev) map.set(line.seq, line);
          for (const line of fresh) map.set(line.seq, line);
          return [...map.values()].sort((a, b) => a.seq - b.seq).slice(-2000);
        });
      } catch (error) {
        console.error("Failed to get logs:", error);
      } finally {
        logPollBusyRef.current = false;
      }
    };
    void poll();
    const interval = setInterval(() => {
      void poll();
    }, 1000);
    return () => {
      cancelled = true;
      clearInterval(interval);
    };
  }, [tab]);

  useEffect(() => {
    const el = logContainerRef.current;
    if (el && logAtBottomRef.current) el.scrollTop = el.scrollHeight;
  }, [logLines]);

  // Lazy-load SSH hosts when Settings tab mounts (F-3.3)
  const loadSshHosts = useCallback(async () => {
    if (sshHostsLoaded) return;
    setSshHostsLoading(true);
    setSshHostsError(null);
    try {
      const hosts = await invoke<SshHost[]>("list_ssh_hosts");
      setSshHosts(hosts);
      setSshHostsLoaded(true);
    } catch (error) {
      setSshHostsError(humanError(error, "Не удалось прочитать ssh config"));
      // Error not cached: sshHostsLoaded stays false, retry available
    } finally {
      setSshHostsLoading(false);
    }
  }, [sshHostsLoaded]);

  useEffect(() => {
    if (tab === "settings" && !sshHostsLoaded && !sshHostsLoading) {
      loadSshHosts();
    }
  }, [tab, sshHostsLoaded, sshHostsLoading, loadSshHosts]);

  const handleRetrySshHosts = () => {
    setSshHostsLoaded(false);
    setTimeout(() => loadSshHosts(), 0);
  };

  // ---------- Basalt config panel (REQ-basalt-010/015/021) ----------
  const derivedEffectiveConfig = deriveExplicitManualConfig(settings);
  const freshPreview = !previewPending && !previewError ? preview : null;
  const effectiveConfigPath = freshPreview
    ? (freshPreview.effective_config ?? derivedEffectiveConfig)
    : derivedEffectiveConfig;
  const resolvedConfigPath = configPath || effectiveConfigPath;
  // Save is only allowed for the file actually loaded for the current path.
  const configPathsMatch =
    configTarget !== "" &&
    resolvedConfigPath !== "" &&
    (resolvedConfigPath === configTarget || resolvedConfigPath === configLoadedRequestRef.current);

  const configSchemaFields = useMemo(
    () => (configValue === null ? [] : schemaFields(configValue)),
    [configValue],
  );
  const configModelError = configValue === null ? null : validateModelsEntries(configValue);
  const configVersionGot = configValue === null ? { present: false, value: undefined } : getAtPath(configValue, ["version"]);
  const configVersionMismatch = configVersionGot.present && configVersionGot.value !== 2;
  const configCoveredPaths = useMemo(() => new Set(configSchemaFields.map((field) => field.path)), [configSchemaFields]);
  const rawConfigLeaves = useMemo(
    () => (configValue === null ? [] : collectRawLeaves(configValue, configCoveredPaths)),
    [configValue, configCoveredPaths],
  );

  const loadConfigFile = useCallback(async (path: string) => {
    if (!path) return;
    const seq = ++configLoadSeqRef.current;
    configLoadedPathRef.current = path;
    configLoadedRequestRef.current = path;
    setConfigLoading(true);
    setConfigError(null);
    try {
      const file = await invoke<BasaltConfigFile>("read_basalt_config", { path });
      if (seq !== configLoadSeqRef.current) return;
      setConfigTarget(file.path);
      setConfigValue(file.value);
      setConfigStamp(file.stamp);
      setConfigOriginal(JSON.stringify(file.value));
      setConfigText(buildConfigTexts(file.value, schemaFields(file.value)));
      setConfigLeafErrors({});
      setConfigDirty(false);
      setSecretsShown({});
      setConfigShowAll(false);
      setConfigSearch("");
    } catch (error) {
      if (seq !== configLoadSeqRef.current) return;
      setConfigError(humanError(error, "Не удалось прочитать конфиг"));
      setConfigValue(null);
      setConfigStamp(null);
      setConfigTarget("");
    } finally {
      if (seq === configLoadSeqRef.current) setConfigLoading(false);
    }
  }, []);

  useEffect(() => {
    if (tab !== "settings" || !settingsLoaded) return;
    const path = resolvedConfigPath;
    if (!path || configLoadedPathRef.current === path) return;
    // Debounce so typing a folder/path does not read a partial path per keystroke.
    const timer = setTimeout(() => {
      if (configLoadedPathRef.current === path) return;
      void loadConfigFile(path);
    }, 400);
    return () => clearTimeout(timer);
  }, [tab, settingsLoaded, resolvedConfigPath, loadConfigFile]);

  const pickConfigFile = async () => {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const file = await open({ multiple: false, filters: [{ name: "JSON", extensions: ["json"] }] });
    if (file) {
      setConfigPath(file as string);
      void loadConfigFile(file as string);
    }
  };

  const applyConfigLeaf = (segments: (string | number)[], pathKey: string, raw: unknown) => {
    setConfigLeafErrors((prev) => {
      const copy = { ...prev };
      delete copy[pathKey];
      return copy;
    });
    const next = setAtPath(configValue, segments, raw);
    setConfigValue(next);
    setConfigDirty(JSON.stringify(next) !== configOriginal);
  };

  const setConfigLeafError = (pathKey: string, message: string | null) => {
    setConfigLeafErrors((prev) => {
      const copy = { ...prev };
      if (message) copy[pathKey] = message;
      else delete copy[pathKey];
      return copy;
    });
  };

  const onConfigTextChange = (
    spec: FieldSpec & { segments: (string | number)[] },
    text: string,
  ) => {
    const key = spec.path;
    const existing = getAtPath(configValue, spec.segments);
    setConfigText((prev) => ({ ...prev, [key]: text }));
    const result = parseFieldInput(spec, text, existing);
    if (result.skip) {
      setConfigLeafError(key, null);
      return;
    }
    if (!result.ok) {
      setConfigLeafError(key, result.error ?? "Неверное значение");
      return;
    }
    if (
      spec.registryPath === "models[].model" &&
      !existing.present &&
      (typeof result.value !== "string" || result.value.trim() === "")
    ) {
      setConfigLeafError(key, "Укажите файл модели (.basalt)");
      return;
    }
    applyConfigLeaf(spec.segments, key, result.value);
  };

  const handleSaveConfig = async () => {
    if (!configPathsMatch || !configStamp || configValue === null) return;
    if (Object.keys(configLeafErrors).length > 0 || configModelError) return;
    if (configVersionMismatch) {
      const ok = window.confirm(
        `Версия конфига ${String(configVersionGot.value)} не совпадает с вендоренной схемой (2). Сохранить?`,
      );
      if (!ok) return;
    }
    setConfigSaving(true);
    setConfigError(null);
    try {
      const stamp = await invoke<ConfigStamp>("write_basalt_config", {
        path: configTarget,
        value: configValue,
        stamp: configStamp,
      });
      setConfigStamp(stamp);
      setConfigOriginal(JSON.stringify(configValue));
      setConfigDirty(false);
    } catch (error) {
      setConfigError(humanError(error, "Не удалось записать конфиг"));
    } finally {
      setConfigSaving(false);
    }
  };

  // Per-action handlers (F-9.1)
  const runBasaltStart = async () => {
    setBusyBasaltStart(true);
    try {
      // Same settings object as the preview: unsaved edits launch exactly what was shown.
      const result = await invoke<string>("start_basalt", { config: settings });
      showEvent(result);
      refreshStatuses();
    } catch (error) {
      showEvent(humanError(error, "Basalt не запустился"));
    } finally {
      setBusyBasaltStart(false);
    }
  };

  const runBasaltStop = async () => {
    setBusyBasaltStop(true);
    try {
      const result = await invoke<string>("stop_basalt");
      showEvent(result);
      refreshStatuses();
    } catch (error) {
      showEvent(humanError(error, "Не удалось остановить Basalt"));
    } finally {
      setBusyBasaltStop(false);
    }
  };

  const runTunnelStart = async () => {
    setBusyTunnelStart(true);
    try {
      // Same contract as Start Basalt: launch exactly the form values, not the disk copy.
      const port = parseInt(sshPortStr, 10);
      const keepalive = parseInt(keepaliveStr, 10);
      const delay = parseIntegerStrict(restartDelayStr);
      const maxAttempts = parseIntegerStrict(restartMaxStr);
      const result = await invoke<string>("start_tunnel", {
        config: {
          tunnel: {
            ...tunnel,
            ssh_port: Number.isFinite(port) ? port : tunnel.ssh_port,
            keepalive_secs: Number.isFinite(keepalive) ? keepalive : tunnel.keepalive_secs,
            restart_delay_secs: delay !== null ? delay : tunnel.restart_delay_secs,
            restart_max_attempts: maxAttempts !== null ? maxAttempts : tunnel.restart_max_attempts,
          },
        },
      });
      showEvent(result);
      refreshStatuses();
    } catch (error) {
      showEvent(humanError(error, "Не удалось запустить туннель"));
    } finally {
      setBusyTunnelStart(false);
    }
  };

  const runTunnelStop = async () => {
    setBusyTunnelStop(true);
    try {
      const result = await invoke<string>("stop_tunnel");
      showEvent(result);
      refreshStatuses();
    } catch (error) {
      showEvent(humanError(error, "Не удалось остановить туннель"));
    } finally {
      setBusyTunnelStop(false);
    }
  };

  const handleSearch = async () => {
    if (!searchQuery.trim()) {
      setSearchResults(null);
      return;
    }
    setBusySearch(true);
    try {
      const results = await invoke<ModelInfo[]>("search_models", { query: searchQuery });
      setSearchResults(results);
    } catch (error) {
      showEvent(humanError(error, "Поиск не удался"));
    } finally {
      setBusySearch(false);
    }
  };

  const openFilePicker = async (modelId: string) => {
    const requestSeq = ++pickerSeqRef.current;
    setPicker({ modelId, requestSeq, files: [], loading: true, error: null, selected: null });
    setDownloadStatusText(null);
    try {
      const files = await invoke<ModelFile[]>("list_model_files", { modelId });
      setPicker((prev) =>
        prev && prev.requestSeq === requestSeq && prev.modelId === modelId
          ? { ...prev, files: Array.isArray(files) ? files : [], loading: false }
          : prev,
      );
    } catch (error) {
      setPicker((prev) =>
        prev && prev.requestSeq === requestSeq && prev.modelId === modelId
          ? {
              ...prev,
              loading: false,
              error: humanError(error, "Не удалось получить список файлов"),
            }
          : prev,
      );
    }
  };

  const closeFilePicker = () => {
    const modelId = picker?.modelId;
    setPicker(null);
    pickerSeqRef.current += 1;
    if (modelId) {
      downloadButtonRefs.current[modelId]?.focus();
    }
  };

  const selectPickerFile = (rfilename: string) => {
    setPicker((prev) => (prev ? { ...prev, selected: rfilename } : prev));
  };

  const handleDownload = async (modelId: string, rfilename: string) => {
    const modelsDir = appliedModelsDir ?? null;
    const run = (overwrite: boolean) =>
      invoke<string>("download_model", { modelId, rfilename, modelsDir, overwrite });

    setBusyDownloadId(modelId);
    setDownloadProgress(null);
    setLastDownloadedFile(null);
    lastDownloadedFileRef.current = null;
    setDownloadStatusText(`Скачивание ${rfilename}...`);
    try {
      try {
        await run(false);
      } catch (error) {
        const msg = error instanceof Error ? error.message : String(error);
        if (!msg.includes("Файл уже есть")) throw error;
        if (!window.confirm(`${msg}. Скачать заново?`)) {
          setDownloadStatusText("Скачивание отменено, файл не изменён");
          return;
        }
        await run(true);
      }
      // Final download-progress event (percent=100) arrives before invoke resolves; ref holds the real filename.
      setDownloadStatusText(`Скачано ${lastDownloadedFileRef.current ?? lastDownloadedFile ?? rfilename}`);
      setPicker((prev) => (prev && prev.modelId === modelId ? null : prev));
      await loadLocalModels(appliedModelsDir ?? undefined);
      // Refresh the catalog so badges reflect the new file.
      setBrowseGroups([]);
      setBrowseLoaded(false);
      setBrowseError(null);
    } catch (error) {
      setDownloadStatusText(humanError(error, "Скачивание не удалось"));
    } finally {
      setBusyDownloadId(null);
      // ponytail: keep progress visible on success/error, clear only after next download starts
    }
  };

  const handleClearLogs = async () => {
    try {
      await invoke("clear_logs");
      setLogLines([]);
      logAtBottomRef.current = true;
    } catch (error) {
      showEvent(humanError(error, "Не удалось очистить логи"));
    }
  };

  const handleCopyLogs = async () => {
    if (logLines.length === 0) return;
    try {
      await navigator.clipboard.writeText(logLines.map(formatLogLine).join("\n"));
      showEvent("Логи скопированы");
    } catch {
      showEvent("Не удалось скопировать логи в буфер обмена");
    }
  };

  const handleLogScroll = () => {
    const el = logContainerRef.current;
    if (!el) return;
    logAtBottomRef.current = el.scrollHeight - el.scrollTop - el.clientHeight < 4;
  };

  const handleSelectModel = async (modelId: string) => {
    setBusySelectModel(modelId);
    try {
      await invoke("select_model", { modelId });
      setSelectedModel(modelId);
      showEvent(`Выбрана модель: ${modelId}`);
    } catch (error) {
      showEvent(humanError(error, "Не удалось выбрать модель"));
    } finally {
      setBusySelectModel(null);
    }
  };

  const handleCheckUpdate = async () => {
    setCheckingUpdate(true);
    showEvent("Проверка обновлений...");
    try {
      const result = await invoke<string | null>("check_update");
      showEvent(result ?? "Установлена последняя версия");
    } catch (error) {
      showEvent(humanError(error, "Проверка обновлений не удалась"));
    } finally {
      setCheckingUpdate(false);
    }
  };

  // Dirty check (F-4.3): compare current form to snapshot
  const isDirty = settingsSnapshot ? (
    JSON.stringify(settings) !== JSON.stringify(settingsSnapshot.settings) ||
    JSON.stringify(tunnel) !== JSON.stringify({ ...settingsSnapshot.tunnel, ssh_port: parseInt(settingsSnapshot.sshPortStr, 10) || 0 }) ||
    sshPortStr !== settingsSnapshot.sshPortStr ||
    keepaliveStr !== settingsSnapshot.keepaliveStr ||
    restartDelayStr !== settingsSnapshot.restartDelayStr ||
    restartMaxStr !== settingsSnapshot.restartMaxStr
  ) : false;

  const keepaliveError = !keepaliveStr.trim()
    ? "Укажите keepalive (0 = отключить)"
    : (() => {
        const n = parseInt(keepaliveStr, 10);
        return isNaN(n) || n < 0 || n > 3600 ? "Keepalive должен быть от 0 до 3600 секунд" : undefined;
      })();

  const restartDelayError = (() => {
    if (!restartDelayStr.trim()) return "Укажите задержку перезапуска (1-3600 с)";
    const n = parseIntegerStrict(restartDelayStr);
    if (n === null) return "Задержка перезапуска должна быть целым числом";
    if (n < 1) return "Задержка перезапуска: минимум 1 с";
    if (n > 3600) return "Задержка перезапуска должна быть не больше 3600 с";
    return undefined;
  })();

  const restartMaxError = (() => {
    if (!restartMaxStr.trim()) return "Укажите максимум попыток (0 = без лимита)";
    const n = parseIntegerStrict(restartMaxStr);
    if (n === null) return "Максимум попыток должен быть целым числом";
    if (n < 0 || n > 1000) return "Максимум попыток должен быть от 0 до 1000";
    return undefined;
  })();

  const handleSaveSettings = async () => {
    // Validate ssh_port (F-4.5)
    const portNum = parseInt(sshPortStr, 10);
    if (!sshPortStr.trim() || isNaN(portNum) || portNum < 1 || portNum > 65535) {
      showEvent("Не удалось сохранить: укажите корректный порт SSH (1-65535).");
      return;
    }

    if (keepaliveError) {
      showEvent(`Не удалось сохранить: ${keepaliveError}`);
      return;
    }
    if (restartDelayError) {
      showEvent(`Не удалось сохранить: ${restartDelayError}`);
      return;
    }
    if (restartMaxError) {
      showEvent(`Не удалось сохранить: ${restartMaxError}`);
      return;
    }
    const keepalive = parseInt(keepaliveStr, 10);
    const restartDelay = parseIntegerStrict(restartDelayStr) ?? tunnel.restart_delay_secs;
    const restartMax = parseIntegerStrict(restartMaxStr) ?? tunnel.restart_max_attempts;

    setBusySave(true);
    try {
      // Send only editable fields: selected_model is owned by select_model and
      // must survive a settings Save (REQ-basalt-005 merge).
      await invoke("save_settings", {
        settings: {
          basalt_path: settings.basalt_path,
          basalt_config_dir: settings.basalt_config_dir,
          basalt_config_file: settings.basalt_config_file,
          basalt_api_key: settings.basalt_api_key,
          basalt_env_path: settings.basalt_env_path,
          basalt_url: settings.basalt_url,
          basalt_extra_args: settings.basalt_extra_args,
          models_dir: settings.models_dir,
          tunnel: {
            ssh_host: tunnel.ssh_host,
            ssh_port: portNum,
            remote_spec: tunnel.remote_spec,
            keepalive_secs: keepalive,
            restart_delay_secs: restartDelay,
            restart_max_attempts: restartMax,
          },
        },
      });
      // Update snapshot after successful save
      const newTunnel = {
        ...tunnel,
        ssh_port: portNum,
        keepalive_secs: keepalive,
        restart_delay_secs: restartDelay,
        restart_max_attempts: restartMax,
      };
      setTunnel(newTunnel);
      setKeepaliveStr(String(keepalive));
      setRestartDelayStr(String(restartDelay));
      setRestartMaxStr(String(restartMax));
      setSettingsSnapshot({
        settings: { ...settings },
        tunnel: newTunnel,
        sshPortStr: String(portNum),
        keepaliveStr: String(keepalive),
        restartDelayStr: String(restartDelay),
        restartMaxStr: String(restartMax),
      });
      showEvent("Настройки сохранены");
      // The applied dir effect reloads Models only when the saved dir changed.
      setAppliedModelsDir(settings.models_dir ?? "");
    } catch (error) {
      showEvent(humanError(error, "Не удалось сохранить"));
    } finally {
      setBusySave(false);
    }
  };

  const handleSelectSshHost = (hostName: string) => {
    setSelectedSshHost(hostName);
    const h = sshHosts.find((x) => x.name === hostName);
    if (h) {
      const hostStr = h.user ? `${h.user}@${h.host || h.name}` : (h.host || h.name);
      setTunnel((prev) => ({ ...prev, ssh_host: hostStr }));
      if (h.port) {
        setSshPortStr(String(h.port));
      }
    }
  };

  const isWindowsHost = typeof navigator !== "undefined" && navigator.userAgent.includes("Windows");
  const basaltRunning = basaltStatus.status === "online" || basaltStatus.status === "offline" || basaltStatus.status === "external";
  const basaltOnline = basaltStatus.status === "online";
  const basaltExternal = basaltStatus.status === "external";
  const manualKeyInArgs = /(^|\s)--api-key(?:=|\s)/i.test(settings.basalt_extra_args || "");
  const tunnelRunning = tunnelStatus.status === "running";
  const tunnelRestarting = tunnelStatus.status === "restarting";
  // Backoff keeps the supervisor alive, so Stop must stay available.
  const tunnelActive = tunnelRunning || tunnelRestarting;

  const statusBadge = (status: StatusInfo, running: boolean) => {
    if (status.isExternal) return <Badge variant="warning">Внешний процесс</Badge>;
    if (!running) return <Badge variant="danger">Оффлайн</Badge>;
    return status.status === "online"
      ? <Badge variant="success">Онлайн</Badge>
      : <Badge variant="danger">Сервер не отвечает</Badge>;
  };

  const tunnelBadge = (status: StatusInfo) => {
    if (status.status === "running") return <Badge variant="success">Активен</Badge>;
    if (status.status === "restarting") return <Badge variant="warning">Перезапускается</Badge>;
    return <Badge variant="neutral">Не запущен</Badge>;
  };

  // Tabs keyboard (F-8.1): Left/Right/Home/End, roving tabindex handled in render
  const tabs: [Tab, string, typeof Server][] = [
    ["server", "Сервер", Server],
    ["models", "Модели", Cpu],
    ["settings", "Настройки", SettingsIcon],
  ];

  const handleTabKeyDown = (e: React.KeyboardEvent, currentIndex: number) => {
    const lastIndex = tabs.length - 1;
    let nextIndex: number | null = null;
    if (e.key === "ArrowRight" || e.key === "ArrowDown") nextIndex = (currentIndex + 1) % tabs.length;
    else if (e.key === "ArrowLeft" || e.key === "ArrowUp") nextIndex = (currentIndex - 1 + tabs.length) % tabs.length;
    else if (e.key === "Home") nextIndex = 0;
    else if (e.key === "End") nextIndex = lastIndex;
    if (nextIndex !== null) {
      e.preventDefault();
      const nextTab = tabs[nextIndex][0];
      setTab(nextTab);
      // Focus the new tab
      requestAnimationFrame(() => {
        document.getElementById(`tab-${nextTab}`)?.focus();
      });
    }
  };

  const textareaClass =
    "min-w-0 w-full rounded-md border border-edge bg-card px-3 py-2 text-sm text-ink font-mono placeholder:text-muted focus:outline-none focus:ring-2 focus:ring-accent focus:ring-offset-2 focus:ring-offset-page";

  const renderSchemaRow = (field: SchemaField, got: { present: boolean; value: unknown }) => {
    const key = field.path;
    const secret = isSecretKey(key);
    const shown = !!secretsShown[key];
    const error = configLeafErrors[key];
    const label = field.label;
    const ariaLabel = `${label} (${field.path})`;
    const textValue = configText[key] ?? (got.present ? fieldTextValue(got.value) : "");
    const setValue = (raw: unknown) => applyConfigLeaf(field.segments, key, raw);
    const onText = (value: string) => onConfigTextChange(field, value);
    const cliOnly = CLI_ONLY_KEYS.has(field.registryPath);

    let control: React.ReactNode;
    if (field.kind === "boolean") {
      control = (
        <label className="flex items-center gap-2 text-sm text-ink">
          <input
            type="checkbox"
            className="h-4 w-4"
            aria-label={ariaLabel}
            checked={got.present ? Boolean(got.value) : false}
            onChange={(e) => setValue(e.target.checked)}
          />
          {got.present ? (got.value ? "Включено" : "Выключено") : "не задано"}
        </label>
      );
    } else if (field.kind === "const") {
      control = got.present ? (
        <Input type="text" aria-label={ariaLabel} value={String(got.value)} readOnly disabled />
      ) : (
        <Button variant="secondary" size="sm" onClick={() => setValue(field.constValue)}>
          Задать {String(field.constValue)}
        </Button>
      );
    } else if (field.kind === "enum") {
      const enumValues = field.enumValues ?? [];
      const idx = got.present ? enumValues.findIndex((ev) => ev === got.value) : -1;
      const options = enumValues.map((ev, i) => ({
        value: String(i),
        label: typeof ev === "string" ? ev : String(ev),
      }));
      control = (
        <Listbox
          value={idx >= 0 ? String(idx) : ""}
          options={options}
          onChange={(v) => {
            const i = Number(v);
            if (Number.isInteger(i) && i >= 0 && i < enumValues.length) setValue(enumValues[i]);
          }}
          placeholder="не задано"
          ariaLabel={ariaLabel}
        />
      );
    } else if (field.kind === "anyOf" && got.present && Array.isArray(got.value)) {
      control = (
        <>
          <textarea
            className={textareaClass}
            rows={3}
            aria-label={ariaLabel}
            aria-invalid={error ? "true" : "false"}
            value={textValue}
            onChange={(e) => onText(e.target.value)}
            placeholder="[]"
          />
          {error && <p className="text-sm text-error" role="alert">{error}</p>}
        </>
      );
    } else if (field.kind === "array") {
      control = (
        <>
          <textarea
            className={textareaClass}
            rows={3}
            aria-label={ariaLabel}
            aria-invalid={error ? "true" : "false"}
            value={textValue}
            onChange={(e) => onText(e.target.value)}
            placeholder="[]"
          />
          {error && <p className="text-sm text-error" role="alert">{error}</p>}
        </>
      );
    } else if (field.kind === "null" || (field.kind === "multi" && got.present && got.value === null)) {
      control = <Input type="text" aria-label={ariaLabel} value="null" readOnly disabled />;
    } else if (field.kind === "number" || field.kind === "integer") {
      control = (
        <Input
          type="number"
          aria-label={ariaLabel}
          value={textValue}
          onChange={(e) => onText(e.target.value)}
          error={error}
        />
      );
    } else if (field.kind === "string" || field.kind === "multi" || field.kind === "anyOf") {
      control = (
        <Input
          type="text"
          aria-label={ariaLabel}
          value={secret && !shown ? maskSecret(textValue) : textValue}
          readOnly={secret && !shown}
          onChange={(e) => onText(e.target.value)}
          error={error}
        />
      );
    } else {
      control = <Input type="text" aria-label={ariaLabel} value={textValue} readOnly disabled />;
    }

    return (
      <div key={key} className="flex flex-col gap-1 rounded-md border border-edge p-3">
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-sm font-medium text-ink">{label}</span>
          <span className="text-xs font-mono text-muted break-all">{field.path}</span>
          {!got.present && <span className="text-xs text-muted">не задано</span>}
          {cliOnly && (
            <span className="text-xs text-warning">только CLI, в файле не работает</span>
          )}
          {secret && (
            <Button
              variant="ghost"
              size="sm"
              aria-pressed={shown}
              aria-label={shown ? `Скрыть ${label}` : `Показать ${label}`}
              onClick={() => setSecretsShown((prev) => ({ ...prev, [key]: !shown }))}
            >
              {shown ? "Скрыть" : "Показать"}
            </Button>
          )}
        </div>
        <p className="text-xs text-muted break-words">{field.hint}</p>
        {!field.hasDescription && field.hint !== field.description && (
          <p className="text-xs text-muted break-words">{field.description}</p>
        )}
        {cliOnly && (
          <p className="text-xs text-warning">Basalt отвергнет неизвестный ключ в файле.</p>
        )}
        {control}
      </div>
    );
  };

  const renderRawRow = (leaf: ConfigLeaf) => {
    const key = leaf.path;
    const cliOnly = CLI_ONLY_KEYS.has(registryKey(key));
    const secret = isSecretKey(key);
    const shown = !!secretsShown[key];
    const error = configLeafErrors[key];
    const ariaLabel = key;
    const textValue = configText[key] ?? fieldTextValue(leaf.value);
    const spec: FieldSpec & { segments: (string | number)[] } = {
      path: key,
      registryPath: key,
      kind:
        leaf.type === "array"
          ? "array"
          : leaf.type === "number"
            ? "number"
            : leaf.type === "boolean"
              ? "boolean"
              : leaf.type === "null"
                ? "null"
                : "string",
      segments: leaf.segments,
    };
    const setValue = (raw: unknown) => applyConfigLeaf(leaf.segments, key, raw);
    const onText = (value: string) => onConfigTextChange(spec, value);

    let control: React.ReactNode;
    if (leaf.type === "boolean") {
      control = (
        <label className="flex items-center gap-2 text-sm text-ink">
          <input
            type="checkbox"
            className="h-4 w-4"
            aria-label={ariaLabel}
            checked={Boolean(leaf.value)}
            onChange={(e) => setValue(e.target.checked)}
          />
          {leaf.value ? "Включено" : "Выключено"}
        </label>
      );
    } else if (leaf.type === "null") {
      control = <Input type="text" aria-label={ariaLabel} value="null" readOnly disabled />;
    } else if (leaf.type === "array") {
      control = (
        <>
          <textarea
            className={textareaClass}
            rows={3}
            aria-label={ariaLabel}
            aria-invalid={error ? "true" : "false"}
            value={textValue}
            onChange={(e) => onText(e.target.value)}
          />
          {error && <p className="text-sm text-error" role="alert">{error}</p>}
        </>
      );
    } else if (leaf.type === "number") {
      control = (
        <Input
          type="number"
          aria-label={ariaLabel}
          value={textValue}
          onChange={(e) => onText(e.target.value)}
          error={error}
        />
      );
    } else {
      control = (
        <Input
          type="text"
          aria-label={ariaLabel}
          value={secret && !shown ? maskSecret(textValue) : textValue}
          readOnly={secret && !shown}
          onChange={(e) => onText(e.target.value)}
          error={error}
        />
      );
    }

    return (
      <div key={`raw:${key}`} className="flex flex-col gap-1 rounded-md border border-edge p-3">
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-sm font-medium text-ink font-mono break-all">{key}</span>
          {cliOnly && <span className="text-xs text-warning">только CLI, в файле не работает</span>}
          {secret && (
            <Button
              variant="ghost"
              size="sm"
              aria-pressed={shown}
              aria-label={shown ? `Скрыть ${key}` : `Показать ${key}`}
              onClick={() => setSecretsShown((prev) => ({ ...prev, [key]: !shown }))}
            >
              {shown ? "Скрыть" : "Показать"}
            </Button>
          )}
        </div>
        <p className="text-xs text-muted">
          {cliOnly
            ? "Ключ только для CLI, в файле не работает."
            : "Ключ отсутствует в вендоренной схеме; сохраняется как есть."}
        </p>
        {cliOnly && (
          <p className="text-xs text-warning">Basalt отвергнет неизвестный ключ в файле.</p>
        )}
        {control}
      </div>
    );
  };

  return (
    <div className="flex flex-col h-screen overflow-hidden relative">
      {/* Header: fixed */}
      <header className="flex items-center justify-between gap-2 px-4 py-3 border-b border-edge shrink-0">
        <h1 className="text-[2.5rem] leading-tight font-semibold tracking-tight">Basalt Manager</h1>
        <div className="flex items-center gap-2">
          <Button
            variant="ghost"
            size="icon"
            aria-label="Проверить обновления"
            onClick={handleCheckUpdate}
            disabled={checkingUpdate}
          >
            {checkingUpdate ? (
              <Loader2 className="h-4 w-4 animate-spin" aria-hidden="true" />
            ) : (
              <ArrowUpCircle className="h-4 w-4" aria-hidden="true" />
            )}
          </Button>
          <Button
            variant="ghost"
            size="icon"
            aria-label={isDark ? "Переключить на светлую тему" : "Переключить на тёмную тему"}
            aria-pressed={isDark}
            onClick={toggleTheme}
          >
            {isDark ? (
              <Sun className="h-4 w-4" aria-hidden="true" />
            ) : (
              <Moon className="h-4 w-4" aria-hidden="true" />
            )}
          </Button>
        </div>
      </header>

      {/* Event toast: overlay, does not shift layout (F-4.4) */}
      {lastEvent && (
        <div
          role="status"
          className="absolute top-16 left-4 right-4 z-[70] flex items-start gap-2 rounded-md border border-edge bg-raised px-3 py-2 text-sm text-ink shadow-lg sm:left-auto sm:max-w-md"
        >
          <AlertCircle className="h-4 w-4 mt-0.5 shrink-0 text-warning" aria-hidden="true" />
          <span className="flex-1">{lastEvent}</span>
          <Button variant="ghost" size="icon" aria-label="Скрыть уведомление" onClick={() => setLastEvent(null)}>
            <X className="h-3 w-3" aria-hidden="true" />
          </Button>
        </div>
      )}

      {/* Tabs */}
      <nav className="flex gap-1 px-4 pt-3 shrink-0" role="tablist" aria-label="Разделы">
        {tabs.map(([id, label, Icon], idx) => (
          <button
            key={id}
            id={`tab-${id}`}
            role="tab"
            aria-selected={tab === id}
            aria-controls={`panel-${id}`}
            tabIndex={tab === id ? 0 : -1}
            onClick={() => setTab(id)}
            onKeyDown={(e) => handleTabKeyDown(e, idx)}
            className={`flex items-center gap-1.5 rounded-md px-3 py-1.5 text-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent focus-visible:ring-offset-2 focus-visible:ring-offset-page ${tab === id ? "bg-accent/15 text-ink font-medium" : "text-muted hover:text-ink"}`}
          >
            <Icon className="h-4 w-4" aria-hidden="true" />
            {label}
          </button>
        ))}
      </nav>

      {/* Content: only this scrolls */}
      <main className="flex-1 overflow-y-auto px-4 py-4 min-h-0">
        {tab === "server" && (
          <div id="panel-server" role="tabpanel" aria-labelledby="tab-server" className="flex flex-col gap-4">
            {/* Basalt card: lead, larger (F-2.0) */}
            <section className="rounded-lg border border-edge bg-card p-6 flex flex-col gap-3 shadow-sm">
              <div className="flex items-center justify-between">
                <div>
                  <h2 className="text-xl font-semibold">Basalt Server</h2>
                  <p className="text-sm text-muted mt-1">
                    {basaltExternal
                      ? "Запущен вне приложения. Остановка недоступна."
                      : basaltRunning
                        ? `${basaltOnline ? "Отвечает" : "Не отвечает на health check"}${basaltStatus.uptime ? ` · ${formatUptime(basaltStatus.uptime)}` : ""}`
                        : "Остановлен"}
                  </p>
                </div>
                {statusBadge(basaltStatus, basaltRunning)}
              </div>

              {selectedModel && (
                <div className="text-sm">
                  <span className="font-medium">Выбранная модель: </span>
                  <span className="font-mono">{modelStem(selectedModel)}</span>
                  <p className="text-muted text-xs mt-1">
                    {effectiveConfigPath ? (
                      <>
                        Модели задаются в конфиге Basalt: <span className="font-mono break-all">{effectiveConfigPath}</span>
                      </>
                    ) : (
                      <>
                        Модель не передаётся автоматически. Добавьте <code className="font-mono">--model {modelStem(selectedModel)}</code> в дополнительные аргументы запуска в Настройках.
                      </>
                    )}
                  </p>
                </div>
              )}

              {basaltRunning ? (
                <Button
                  onClick={runBasaltStop}
                  disabled={busyBasaltStop || basaltExternal}
                  variant="destructive"
                  className="w-full h-12 text-base"
                  aria-busy={busyBasaltStop}
                  aria-describedby={basaltExternal ? "basalt-external-hint" : undefined}
                >
                  {busyBasaltStop ? (
                    <Loader2 className="h-5 w-5 animate-spin" aria-hidden="true" />
                  ) : (
                    <Square className="h-5 w-5" aria-hidden="true" />
                  )}
                  {busyBasaltStop ? "Остановка..." : "Остановить"}
                </Button>
              ) : (
                <Button
                  onClick={runBasaltStart}
                  disabled={busyBasaltStart || !settingsLoaded || previewPending || !preview || !!previewError}
                  className="w-full h-12 text-base"
                  aria-busy={busyBasaltStart}
                  aria-describedby={
                    !settingsLoaded
                      ? "start-loading-hint"
                      : previewPending
                        ? "start-preview-hint"
                        : previewError
                          ? "start-preview-error"
                          : undefined
                  }
                >
                  {busyBasaltStart ? (
                    <Loader2 className="h-5 w-5 animate-spin" aria-hidden="true" />
                  ) : (
                    <Play className="h-5 w-5" aria-hidden="true" />
                  )}
                  {!settingsLoaded ? "Загрузка настроек..." : previewPending ? "Предпросмотр обновляется..." : busyBasaltStart ? "Запуск..." : "Запустить"}
                </Button>
              )}
              {!settingsLoaded && (
                <p id="start-loading-hint" className="text-sm text-muted">Загрузка настроек...</p>
              )}
              {settingsLoaded && previewPending && (
                <p id="start-preview-hint" className="text-sm text-muted">
                  Дождитесь обновления предпросмотра: запуск с устаревшей командой невозможен.
                </p>
              )}
              {settingsLoaded && !previewPending && previewError && (
                <p id="start-preview-error" className="text-sm text-error" role="alert">
                  {previewError}
                </p>
              )}
              {basaltExternal && (
                <p id="basalt-external-hint" className="text-sm text-muted">
                  Процесс запущен вне приложения, остановить отсюда нельзя.
                </p>
              )}
            </section>

            {/* Tunnel card: quieter (F-2.0) */}
            <section className="rounded-lg border border-edge bg-card p-4 flex flex-col gap-3">
              <div className="flex items-center justify-between">
                <div>
                  <h2 className="font-medium">Туннель</h2>
                  <p className="text-sm text-muted">
                    {tunnelRestarting
                      ? "Перезапускается, ssh-хост недоступен"
                      : tunnelRunning
                        ? `Активен · ${formatUptime(tunnelStatus.uptime || 0)}`
                        : "Не запущен"}
                  </p>
                </div>
                {tunnelBadge(tunnelStatus)}
              </div>

              {tunnelActive ? (
                <Button
                  onClick={runTunnelStop}
                  disabled={busyTunnelStop}
                  variant="destructive"
                  className="w-full"
                  aria-busy={busyTunnelStop}
                >
                  {busyTunnelStop ? (
                    <Loader2 className="h-4 w-4 animate-spin" aria-hidden="true" />
                  ) : (
                    <Square className="h-4 w-4" aria-hidden="true" />
                  )}
                  {busyTunnelStop ? "Остановка..." : "Остановить"}
                </Button>
              ) : (
                <Button
                  onClick={runTunnelStart}
                  disabled={busyTunnelStart || !tunnel.ssh_host}
                  className="w-full"
                  aria-busy={busyTunnelStart}
                  aria-describedby={!tunnel.ssh_host ? "tunnel-no-host-hint" : undefined}
                >
                  {busyTunnelStart ? (
                    <Loader2 className="h-4 w-4 animate-spin" aria-hidden="true" />
                  ) : (
                    <Play className="h-4 w-4" aria-hidden="true" />
                  )}
                  {busyTunnelStart ? "Запуск..." : "Запустить"}
                </Button>
              )}
              {!tunnelActive && !tunnel.ssh_host && (
                <p id="tunnel-no-host-hint" className="text-sm text-muted">
                  SSH-хост не настроен. Укажите его во вкладке «Настройки».
                </p>
              )}
              {!tunnelActive && tunnel.ssh_host && (
                <p className="text-sm text-muted">
                  Приложение видит только туннели, запущенные им. Ваш внешний туннель (через скрипт) здесь не отображается.
                </p>
              )}
            </section>

            {/* Process logs (REQ-basalt-020) */}
            <section
              role="region"
              aria-label="Лог процессов"
              aria-live="off"
              className="rounded-lg border border-edge bg-card p-4 flex flex-col gap-3"
            >
              <div className="flex items-center justify-between gap-2">
                <h2 className="font-medium">Логи</h2>
                <div className="flex gap-2">
                  <Button
                    variant="secondary"
                    size="sm"
                    aria-label="Копировать логи"
                    disabled={logLines.length === 0}
                    onClick={handleCopyLogs}
                  >
                    Копировать
                  </Button>
                  <Button
                    variant="secondary"
                    size="sm"
                    aria-label="Очистить логи"
                    disabled={logLines.length === 0}
                    onClick={handleClearLogs}
                  >
                    Очистить
                  </Button>
                </div>
              </div>
              <div
                ref={logContainerRef}
                onScroll={handleLogScroll}
                tabIndex={0}
                className="rounded-md border border-edge bg-sunken p-2 max-h-64 overflow-auto font-mono text-xs whitespace-pre-wrap break-all"
              >
                {logLines.length === 0 ? (
                  <p className="text-muted">
                    {basaltExternal
                      ? "Basalt запущен вне приложения: его stdout/stderr здесь недоступен."
                      : "Логов пока нет"}
                  </p>
                ) : (
                  logLines.map((line) => (
                    <div key={line.seq}>{formatLogLine(line)}</div>
                  ))
                )}
              </div>
            </section>

            {/* Summary footer (F-2.5) */}
            <footer className="rounded-md border border-edge bg-sunken px-3 py-2 text-xs font-mono text-muted">
              <span>Basalt: {basaltExternal ? "внешний" : basaltRunning ? (basaltOnline ? "онлайн" : "не отвечает") : "остановлен"}</span>
              {" · "}
              <span>Туннель: {tunnelRestarting ? "перезапускается" : tunnelRunning ? "активен" : "не запущен"}</span>
              {selectedModel && (
                <>
                  {" · "}
                  <span>Модель: {modelStem(selectedModel)}</span>
                </>
              )}
            </footer>
          </div>
        )}

        {tab === "models" && (
          <div id="panel-models" role="tabpanel" aria-labelledby="tab-models" className="flex flex-col gap-4">
            {/* Downloaded models first (F-5.1) */}
            <section className="flex flex-col gap-2" aria-label="Скачанные модели">
              <div className="flex items-center gap-2">
                <HardDrive className="h-4 w-4 text-muted" aria-hidden="true" />
                <h2 className="text-sm font-medium">Скачанные модели</h2>
              </div>
              {modelsDirInfo && (
                <p className="text-xs text-muted">
                  Папка моделей: <span className="font-mono break-all">{modelsDirInfo.path}</span>
                </p>
              )}
              {modelsDirError && (
                <p className="text-sm text-error" role="alert">{modelsDirError}</p>
              )}
              {localModels.length === 0 && !modelsDirError ? (
                <div className="rounded-md border border-edge bg-sunken p-4 text-center">
                  <p className="text-sm text-muted">
                    Скачанных моделей нет. Положите .basalt сюда:{" "}
                    <span className="font-mono break-all">{modelsDirInfo?.path ?? "папка загрузок/basalt-models"}</span>. Примечание: старые .gguf игнорируются, Basalt использует .basalt.
                  </p>
                </div>
              ) : (
                <div className="flex flex-col gap-2">
                  {localModels.map((model) => (
                    <div
                      key={model.name}
                      className={`flex items-center justify-between gap-2 rounded-md border p-2.5 ${selectedModel === model.name ? "border-accent bg-accent/10" : "border-edge bg-sunken"}`}
                    >
                      <div className="flex-1 min-w-0">
                        <span className="text-sm truncate block">{model.name}</span>
                        {model.size_bytes > 0 && (
                          <span className="text-xs text-muted">{formatBytes(model.size_bytes)}</span>
                        )}
                      </div>
                      {selectedModel === model.name ? (
                        <Badge variant="success">Выбрана</Badge>
                      ) : (
                        <Button
                          size="sm"
                          onClick={() => handleSelectModel(model.name)}
                          disabled={busySelectModel === model.name}
                          aria-busy={busySelectModel === model.name}
                        >
                          {busySelectModel === model.name ? (
                            <Loader2 className="h-4 w-4 animate-spin" aria-hidden="true" />
                          ) : null}
                          Выбрать
                        </Button>
                      )}
                    </div>
                  ))}
                </div>
              )}
            </section>

            {/* Search */}
            <div className="flex gap-2">
              <label htmlFor="model-search" className="sr-only">Поиск моделей</label>
              <Input
                id="model-search"
                type="text"
                placeholder="Поиск (qwen, llama...)"
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                onKeyDown={(e) => e.key === "Enter" && handleSearch()}
                className="flex-1"
              />
              <Button onClick={handleSearch} disabled={busySearch} aria-label="Искать" aria-busy={busySearch}>
                {busySearch ? (
                  <Loader2 className="h-4 w-4 animate-spin" aria-hidden="true" />
                ) : (
                  <Search className="h-4 w-4" aria-hidden="true" />
                )}
              </Button>
            </div>

            {/* Download progress (F-5.3) */}
            {downloadProgress && (
              <div className="rounded-md border border-edge bg-sunken p-3" role="region" aria-label="Прогресс скачивания">
                <p className="text-sm font-medium mb-2">
                  {downloadProgress.total === 0
                    ? `Скачивание: ${formatBytes(downloadProgress.downloaded)}`
                    : `Скачивание: ${downloadProgress.percent.toFixed(1)}%`}
                </p>
                {downloadProgress.total === 0 ? (
                  <div className="w-full bg-edge rounded-full h-2 overflow-hidden" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={undefined} aria-label="Скачивание, размер неизвестен">
                    <div className="bg-accent h-full w-1/3 animate-pulse" />
                  </div>
                ) : (
                  <div className="w-full bg-edge rounded-full h-2" role="progressbar" aria-valuenow={Math.round(downloadProgress.percent)} aria-valuemin={0} aria-valuemax={100}>
                    <div className="bg-accent h-2 rounded-full transition-all" style={{ width: `${downloadProgress.percent}%` }} />
                  </div>
                )}
                <p className="text-xs text-muted mt-1">
                  {formatBytes(downloadProgress.downloaded)} / {downloadProgress.total > 0 ? formatBytes(downloadProgress.total) : "размер неизвестен"}
                </p>
              </div>
            )}
            {downloadStatusText && !downloadProgress && (
              <p className="text-sm text-muted" role="status">{downloadStatusText}</p>
            )}
            {downloadStatusText && downloadProgress && (
              <p className="text-sm text-muted" role="status">{downloadStatusText}</p>
            )}

            {localScanError && (
              <p className="text-sm text-warning" role="status">Локальные файлы не проверены: {localScanError}</p>
            )}

            {/* Search results OR grouped browse */}
            {searchResults !== null ? (
              <div className="flex flex-col gap-2">
                <p className="text-sm font-medium text-muted">
                  {searchResults.length > 0 ? `Найдено: ${searchResults.length}` : "Ничего не найдено"}
                </p>
                {searchResults.map((model) => (
                  <ModelRow
                    key={model.id}
                    model={model}
                    onPick={openFilePicker}
                    picker={picker && picker.modelId === model.id ? picker : null}
                    onSelectFile={selectPickerFile}
                    onDownloadPicked={handleDownload}
                    onClosePicker={closeFilePicker}
                    busyId={busyDownloadId}
                    setDownloadButtonRef={(el) => {
                      downloadButtonRefs.current[model.id] = el;
                    }}
                  />
                ))}
              </div>
            ) : browseError ? (
              <div className="rounded-md border border-edge bg-sunken p-4 text-center" role="alert">
                <p className="text-sm text-ink mb-2">{browseError}</p>
                <Button variant="secondary" size="sm" onClick={retryBrowse}>
                  <RefreshCw className="h-3 w-3" aria-hidden="true" />
                  Попробовать снова
                </Button>
              </div>
            ) : browseLoading || !browseLoaded ? (
              <div className="flex flex-col gap-2" aria-label="Загрузка каталога моделей" aria-busy="true">
                {[1, 2, 3].map((i) => (
                  <div key={i} className="rounded-md border border-edge bg-sunken p-3 animate-pulse">
                    <div className="h-4 w-3/4 bg-edge rounded mb-2" />
                    <div className="h-3 w-1/2 bg-edge rounded" />
                  </div>
                ))}
                <p className="text-sm text-muted text-center sr-only">Загрузка списка моделей...</p>
              </div>
            ) : (
              browseGroups.length === 0 ? (
                <div className="rounded-md border border-edge bg-sunken p-4 text-center">
                  <p className="text-sm text-muted">Каталог пуст: подходящих моделей Basalt не нашлось.</p>
                </div>
              ) : (
              <div className="flex flex-col gap-2">
                {browseGroups.map((group) => (
                  <div key={group.family} className="rounded-md border border-edge">
                    <button
                      className="w-full flex items-center justify-between px-3 py-2.5 text-left hover:bg-raised focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent"
                      onClick={() => setExpandedGroup(expandedGroup === group.family ? null : group.family)}
                      aria-expanded={expandedGroup === group.family}
                    >
                      <div className="min-w-0">
                        <p className="text-sm font-medium truncate">{group.family}</p>
                        <p className="text-xs text-muted">
                          {group.models.length} вариантов · {group.downloads.toLocaleString()} загрузок
                        </p>
                        {group.downloaded && (
                          <Badge variant="success">Скачано</Badge>
                        )}
                      </div>
                      <span className="text-muted text-xs shrink-0 ml-2 flex items-center gap-1">
                        {expandedGroup === group.family ? "Свернуть" : "Развернуть"}
                        <ChevronDown className={`h-3 w-3 transition-transform ${expandedGroup === group.family ? "rotate-180" : ""}`} aria-hidden="true" />
                      </span>
                    </button>
                    {expandedGroup === group.family && (
                      <div className="border-t border-edge flex flex-col gap-1.5 p-2">
                        {group.models.map((model) => (
                          <ModelRow
                            key={model.id}
                            model={model}
                            onPick={openFilePicker}
                            picker={picker && picker.modelId === model.id ? picker : null}
                            onSelectFile={selectPickerFile}
                            onDownloadPicked={handleDownload}
                            onClosePicker={closeFilePicker}
                            busyId={busyDownloadId}
                            compact
                            setDownloadButtonRef={(el) => {
                              downloadButtonRefs.current[model.id] = el;
                            }}
                          />
                        ))}
                      </div>
                    )}
                  </div>
                ))}
              </div>
              )
            )}
          </div>
        )}

        {tab === "settings" && (
          <div id="panel-settings" role="tabpanel" aria-labelledby="tab-settings" className="flex flex-col gap-4 pb-24">
            {!settingsLoaded && settingsError ? (
              <div className="rounded-md border border-edge bg-sunken p-4" role="alert">
                <p className="text-sm text-ink mb-2">{settingsError}</p>
                <Button variant="secondary" size="sm" onClick={loadSettings}>
                  <RefreshCw className="h-3 w-3" aria-hidden="true" />
                  Попробовать снова
                </Button>
              </div>
            ) : (
              <>
                <section className="rounded-lg border border-edge p-4 flex flex-col gap-3">
                  <h2 className="font-medium">Basalt</h2>
                  <div className="flex flex-col gap-1">
                    <div className="flex items-center gap-1">
                      <span className="text-sm text-muted">Путь к исполняемому файлу</span>
                      <Tooltip content="Путь к бинарю basalt-server. Оставьте пустым для поиска в PATH.">
                        <Button variant="ghost" size="icon" aria-label="Подсказка: путь к исполняемому файлу" className="h-6 w-6">
                          <Info className="h-3 w-3" aria-hidden="true" />
                        </Button>
                      </Tooltip>
                    </div>
                    <div className="flex gap-2">
                      <Input
                        type="text"
                        aria-label="Путь к исполняемому файлу Basalt"
                        value={settings.basalt_path || ""}
                        onChange={(e) => setSettings({ ...settings, basalt_path: e.target.value })}
                        placeholder="basalt-server"
                        disabled={!settingsLoaded}
                        className="flex-1"
                      />
                      <Button
                        variant="secondary"
                        size="icon"
                        aria-label="Выбрать исполняемый файл"
                        disabled={!settingsLoaded}
                        onClick={async () => {
                          const { open } = await import("@tauri-apps/plugin-dialog");
                          const file = await open({
                            multiple: false,
                            filters: navigator.userAgent.includes("Windows")
                              ? [{ name: "Executable", extensions: ["exe"] }]
                              : undefined,
                          });
                          if (file) setSettings({ ...settings, basalt_path: file as string });
                        }}
                      >
                        <FolderOpen className="h-4 w-4" aria-hidden="true" />
                      </Button>
                    </div>
                  </div>
                  <div className="flex flex-col gap-1">
                    <div className="flex items-center gap-1">
                      <span className="text-sm text-muted">Папка с конфигом Basalt (рабочая директория)</span>
                      <Tooltip content="Рабочая папка, из которой запускается Basalt. Папка, где Basalt ищет свои файлы конфигурации.">
                        <Button variant="ghost" size="icon" aria-label="Подсказка: папка с конфигом" className="h-6 w-6">
                          <Info className="h-3 w-3" aria-hidden="true" />
                        </Button>
                      </Tooltip>
                    </div>
                    <div className="flex gap-2">
                      <Input
                        type="text"
                        aria-label="Папка с конфигом Basalt (рабочая директория)"
                        value={settings.basalt_config_dir || ""}
                        onChange={(e) => {
                          setSettings({ ...settings, basalt_config_dir: e.target.value });
                          // Choosing a folder means "use <dir>/basalt_config.json".
                          setConfigPath("");
                          configLoadedPathRef.current = "";
                        }}
                        placeholder="C:\\path\\to\\basalt"
                        disabled={!settingsLoaded}
                        className="flex-1"
                      />
                      <Button
                        variant="secondary"
                        size="icon"
                        aria-label="Выбрать папку"
                        disabled={!settingsLoaded}
                        onClick={async () => {
                          const { open } = await import("@tauri-apps/plugin-dialog");
                          const dir = await open({ directory: true });
                          if (dir) {
                            setSettings({ ...settings, basalt_config_dir: dir as string });
                            setConfigPath("");
                            configLoadedPathRef.current = "";
                          }
                        }}
                      >
                        <FolderOpen className="h-4 w-4" aria-hidden="true" />
                      </Button>
                    </div>
                  </div>
                  <div className="flex flex-col gap-1">
                    <div className="flex items-center gap-1">
                      <span className="text-sm text-muted">Файл конфига Basalt (--config)</span>
                      <Tooltip content="Путь к basalt_config.json, который передаётся как --config. Пусто: берётся ручной --config из аргументов или basalt_config.json в папке конфига.">
                        <Button variant="ghost" size="icon" aria-label="Подсказка: файл конфига Basalt" className="h-6 w-6">
                          <Info className="h-3 w-3" aria-hidden="true" />
                        </Button>
                      </Tooltip>
                    </div>
                    <div className="flex gap-2">
                      <Input
                        type="text"
                        aria-label="Файл конфига Basalt (--config)"
                        value={settings.basalt_config_file || ""}
                        onChange={(e) => {
                          setSettings({ ...settings, basalt_config_file: e.target.value });
                          setConfigPath("");
                          configLoadedPathRef.current = "";
                        }}
                        placeholder="C:\\path\\to\\basalt_config.json"
                        disabled={!settingsLoaded}
                        className="flex-1"
                      />
                      <Button
                        variant="secondary"
                        size="icon"
                        aria-label="Выбрать файл конфига Basalt"
                        disabled={!settingsLoaded}
                        onClick={async () => {
                          const { open } = await import("@tauri-apps/plugin-dialog");
                          const file = await open({ multiple: false, filters: [{ name: "JSON", extensions: ["json"] }] });
                          if (file) {
                            setSettings({ ...settings, basalt_config_file: file as string });
                            setConfigPath("");
                            configLoadedPathRef.current = "";
                          }
                        }}
                      >
                        <FolderOpen className="h-4 w-4" aria-hidden="true" />
                      </Button>
                    </div>
                  </div>
                  <div className="flex flex-col gap-1">
                    <div className="flex items-center gap-1">
                      <span className="text-sm text-muted">API-ключ Basalt</span>
                      <Tooltip content="При заполненном поле ключ передаётся через временный файл --api-key-file и не попадает в аргументы, предпросмотр и логи. Ручные --api-key в аргументах игнорируются.">
                        <Button variant="ghost" size="icon" aria-label="Подсказка: API-ключ Basalt" className="h-6 w-6">
                          <Info className="h-3 w-3" aria-hidden="true" />
                        </Button>
                      </Tooltip>
                    </div>
                    <div className="flex gap-2">
                      <Input
                        type={showApiKey ? "text" : "password"}
                        aria-label="API-ключ Basalt"
                        value={settings.basalt_api_key || ""}
                        onChange={(e) => setSettings({ ...settings, basalt_api_key: e.target.value })}
                        placeholder="sk-..."
                        autoComplete="off"
                        disabled={!settingsLoaded}
                        className="flex-1"
                      />
                      <Button
                        variant="secondary"
                        size="sm"
                        aria-pressed={showApiKey}
                        aria-label={showApiKey ? "Скрыть API-ключ" : "Показать API-ключ"}
                        disabled={!settingsLoaded}
                        onClick={() => setShowApiKey((v) => !v)}
                      >
                        {showApiKey ? "Скрыть" : "Показать"}
                      </Button>
                    </div>
                    <p className="text-xs text-muted">
                      Ключ передаётся только через файл --api-key-file, значение не попадает в argv.
                    </p>
                  </div>
                  <div className="flex flex-col gap-1">
                    <div className="flex items-center gap-1">
                      <span className="text-sm text-muted">PATH-префикс для запуска (basalt_env_path)</span>
                      <Tooltip content="Каталоги добавляются в начало PATH при запуске и перезапуске. Несколько путей разделяйте разделителем ОС.">
                        <Button variant="ghost" size="icon" aria-label="Подсказка: PATH-префикс" className="h-6 w-6">
                          <Info className="h-3 w-3" aria-hidden="true" />
                        </Button>
                      </Tooltip>
                    </div>
                    <div className="flex gap-2">
                      <Input
                        type="text"
                        aria-label="PATH-префикс для запуска"
                        value={settings.basalt_env_path || ""}
                        onChange={(e) => setSettings({ ...settings, basalt_env_path: e.target.value })}
                        placeholder={isWindowsHost ? "C:\\venv\\nvidia\\cu13\\bin\\x86_64" : "/opt/venv/bin"}
                        disabled={!settingsLoaded}
                        className="flex-1"
                      />
                      <Button
                        variant="secondary"
                        size="icon"
                        aria-label="Выбрать папку для PATH-префикса"
                        disabled={!settingsLoaded}
                        onClick={async () => {
                          const { open } = await import("@tauri-apps/plugin-dialog");
                          const dir = await open({ directory: true });
                          if (dir) setSettings({ ...settings, basalt_env_path: dir as string });
                        }}
                      >
                        <FolderOpen className="h-4 w-4" aria-hidden="true" />
                      </Button>
                    </div>
                    <p className="text-xs text-muted">
                      Разделитель путей: {isWindowsHost ? ";" : ":"}. Пример: {isWindowsHost ? "C:\\venv\\nvidia\\cu13\\bin\\x86_64" : "/opt/venv/bin"}.
                    </p>
                  </div>
                  <div className="flex flex-col gap-1">
                    <div className="flex items-center gap-1">
                      <span className="text-sm text-muted">Папка моделей</span>
                      <Tooltip content="Куда качать и где искать .basalt. Пусто = папка загрузок/basalt-models. Basalt должен искать модели в этой папке.">
                        <Button variant="ghost" size="icon" aria-label="Подсказка: папка моделей" className="h-6 w-6">
                          <Info className="h-3 w-3" aria-hidden="true" />
                        </Button>
                      </Tooltip>
                    </div>
                    <div className="flex gap-2">
                      <Input
                        type="text"
                        aria-label="Папка моделей"
                        value={settings.models_dir || ""}
                        onChange={(e) => setSettings({ ...settings, models_dir: e.target.value })}
                        placeholder="Папка загрузок/basalt-models"
                        disabled={!settingsLoaded}
                        className="flex-1"
                      />
                      <Button
                        variant="secondary"
                        size="icon"
                        aria-label="Выбрать папку моделей"
                        disabled={!settingsLoaded}
                        onClick={async () => {
                          const { open } = await import("@tauri-apps/plugin-dialog");
                          const dir = await open({ directory: true });
                          if (dir) setSettings({ ...settings, models_dir: dir as string });
                        }}
                      >
                        <FolderOpen className="h-4 w-4" aria-hidden="true" />
                      </Button>
                    </div>
                    <p className="text-xs text-muted">Пусто: папка загрузок/basalt-models.</p>
                  </div>
                  <div className="flex flex-col gap-1">
                    <div className="flex items-center gap-1">
                      <span className="text-sm text-muted">URL health check</span>
                      <Tooltip content="Адрес, по которому приложение проверяет, отвечает ли Basalt. Обычно http://127.0.0.1:8080/health.">
                        <Button variant="ghost" size="icon" aria-label="Подсказка: URL health check" className="h-6 w-6">
                          <Info className="h-3 w-3" aria-hidden="true" />
                        </Button>
                      </Tooltip>
                    </div>
                    <Input
                      type="text"
                      aria-label="URL health check"
                      value={settings.basalt_url || "http://127.0.0.1:8080/health"}
                      onChange={(e) => setSettings({ ...settings, basalt_url: e.target.value })}
                      disabled={!settingsLoaded}
                    />
                  </div>
                  <div className="flex flex-col gap-1">
                    <div className="flex items-center gap-1">
                      <span className="text-sm text-muted">Дополнительные аргументы запуска</span>
                      <Tooltip content={<span>Аргументы передаются бинарю при запуске и авто-перезапуске. Кавычки поддерживаются: <code className="font-mono">--api-key "sk-..."</code>. Путь с пробелами берите в кавычки. Зависит от сборки Basalt.</span>}>
                        <Button variant="ghost" size="icon" aria-label="Подсказка: дополнительные аргументы запуска" className="h-6 w-6">
                          <Info className="h-3 w-3" aria-hidden="true" />
                        </Button>
                      </Tooltip>
                    </div>
                    <Input
                      type="text"
                      aria-label="Дополнительные аргументы запуска"
                      value={settings.basalt_extra_args || ""}
                      onChange={(e) => setSettings({ ...settings, basalt_extra_args: e.target.value })}
                      placeholder="--ctx-size 8192 --threads 8"
                      disabled={!settingsLoaded}
                    />
                    <p className="text-xs text-muted">
                      Кавычки поддерживаются. Путь с пробелами берите в кавычки.
                    </p>
                    {manualKeyInArgs && (
                      <p className="text-sm text-warning" role="alert">
                        В аргументах указан --api-key: ключ попадает в командную строку и виден в списке процессов.
                        Перенесите его в поле «API-ключ». Тогда он передаётся через файл.
                      </p>
                    )}
                  </div>
                  <div className="flex flex-col gap-1">
                    <span className="text-sm text-muted">Команда запуска (предпросмотр)</span>
                    <pre
                      className="rounded-md border border-edge bg-sunken p-2 text-xs font-mono whitespace-pre-wrap break-all"
                      aria-live="polite"
                    >
                      {previewPending ? "вычисляется..." : freshPreview?.display ?? ""}
                    </pre>
                    {previewError && <p className="text-sm text-error" role="alert">{previewError}</p>}
                    {freshPreview?.used_fallback && (
                      <p className="text-sm text-warning" role="alert">
                        Кавычки не закрыты: параметры разобраны без учёта кавычек
                      </p>
                    )}
                    {freshPreview?.ignored_manual_flags?.some((f) => f.startsWith("--api-key")) && (
                      <p className="text-sm text-warning" role="status">
                        Ручной ключ в аргументах игнорируется, используется поле
                      </p>
                    )}
                    {freshPreview?.ignored_manual_flags?.includes("--config") && (
                      <p className="text-sm text-warning" role="status">
                        Ручной --config игнорируется, используется effective config
                      </p>
                    )}
                    {freshPreview?.redacted && (
                      <p className="text-xs text-muted">Значение ключа в аргументах заменено на [REDACTED].</p>
                    )}
                    <p className="text-xs text-muted">
                      Эффективный конфиг передаётся как --config; при нём --model и --alias отклоняются.
                    </p>
                    {freshPreview && !freshPreview.dir && <p className="text-xs text-muted">cwd наследуется.</p>}
                    {freshPreview?.dir && !isAbsolutePath(freshPreview.exe) && (
                      <p className="text-xs text-muted">
                        На Windows относительный путь exe резолвится от cwd приложения, а не от папки конфига.
                      </p>
                    )}
                  </div>
                </section>

                <section className="rounded-lg border border-edge p-4 flex flex-col gap-3">
                  <h2 className="font-medium">Конфиг Basalt</h2>
                  <div className="flex flex-col gap-1">
                    <span className="text-sm text-muted">Файл конфига</span>
                    <div className="flex flex-wrap gap-2">
                      <Input
                        type="text"
                        aria-label="Файл конфига Basalt"
                        value={resolvedConfigPath}
                        onChange={(e) => {
                          setConfigPath(e.target.value);
                        }}
                        placeholder="Выберите basalt_config.json"
                        disabled={!settingsLoaded}
                        className="flex-1"
                      />
                      <Button variant="secondary" size="icon" aria-label="Выбрать файл конфига" onClick={pickConfigFile} disabled={!settingsLoaded}>
                        <FolderOpen className="h-4 w-4" aria-hidden="true" />
                      </Button>
                      <Button
                        variant="secondary"
                        size="sm"
                        onClick={() => {
                          if (resolvedConfigPath) {
                            configLoadedPathRef.current = "";
                            void loadConfigFile(resolvedConfigPath);
                          }
                        }}
                        disabled={!resolvedConfigPath || configLoading}
                        aria-busy={configLoading}
                      >
                        <RefreshCw className="h-3 w-3" aria-hidden="true" />
                        Обновить
                      </Button>
                    </div>
                  </div>
                  {!resolvedConfigPath ? (
                    <p className="text-sm text-muted">Укажите папку конфига или выберите файл.</p>
                  ) : configLoading ? (
                    <p className="text-sm text-muted" role="status">Чтение конфига...</p>
                  ) : configError ? (
                    <p className="text-sm text-error" role="alert">{configError}</p>
                  ) : configValue !== null ? (
                    <>
                      {configDirty && <p className="text-sm text-muted" role="status">Есть несохранённые изменения</p>}
                      {configVersionMismatch && (
                        <p className="text-sm text-warning" role="alert">
                          Версия конфига {String(configVersionGot.value)} не совпадает с вендоренной схемой (2). Сохранение потребует подтверждения.
                        </p>
                      )}
                      {configModelError && (
                        <p className="text-sm text-error" role="alert">{configModelError}</p>
                      )}
                      <Input
                        type="text"
                        aria-label="Поиск по ключам конфига"
                        placeholder="Поиск по ключам и описанию"
                        value={configSearch}
                        onChange={(e) => setConfigSearch(e.target.value)}
                      />
                      {(() => {
                        const query = configSearch.trim().toLowerCase();
                        const schemaRows = configSchemaFields.map((field) => ({
                          field,
                          got: getAtPath(configValue, field.segments),
                        }));
                        const visibleSchema = schemaRows.filter(({ field, got }) => {
                          if (query) {
                            return `${field.path} ${field.label} ${field.hint}`.toLowerCase().includes(query);
                          }
                          return configShowAll || got.present;
                        });
                        const hiddenCount = schemaRows.filter(({ got }) => !got.present).length;
                        const visibleRaw = rawConfigLeaves.filter(
                          (leaf) => !query || leaf.path.toLowerCase().includes(query),
                        );
                        return (
                          <>
                            <div className="flex flex-wrap items-center justify-between gap-2">
                              <span className="text-xs text-muted">
                                Ключей схемы: {configSchemaFields.length}, показано: {visibleSchema.length + visibleRaw.length}
                              </span>
                              {!query && hiddenCount > 0 && !configShowAll && (
                                <Button
                                  variant="secondary"
                                  size="sm"
                                  onClick={() => setConfigShowAll(true)}
                                >
                                  Показать все ({configSchemaFields.length})
                                </Button>
                              )}
                              {configShowAll && !query && (
                                <Button
                                  variant="secondary"
                                  size="sm"
                                  onClick={() => setConfigShowAll(false)}
                                >
                                  Скрыть пустые
                                </Button>
                              )}
                            </div>
                            {visibleSchema.length === 0 && visibleRaw.length === 0 ? (
                              <p className="text-sm text-muted">Ничего не найдено.</p>
                            ) : (
                              <div className="flex flex-col gap-2">
                                {visibleSchema.map(({ field, got }) => renderSchemaRow(field, got))}
                                {visibleRaw.map((leaf) => renderRawRow(leaf))}
                              </div>
                            )}
                          </>
                        );
                      })()}
                      {(Object.keys(configLeafErrors).length > 0 || configModelError) && (
                        <p className="text-sm text-error" role="alert">Исправьте ошибки в полях перед сохранением.</p>
                      )}
                      <Button
                        variant="secondary"
                        onClick={handleSaveConfig}
                        disabled={
                          configSaving ||
                          !configPathsMatch ||
                          Object.keys(configLeafErrors).length > 0 ||
                          !!configModelError
                        }
                        aria-busy={configSaving}
                      >
                        {configSaving ? <Loader2 className="h-4 w-4 animate-spin" aria-hidden="true" /> : null}
                        {configSaving ? "Сохранение..." : "Сохранить конфиг"}
                      </Button>
                      {!configPathsMatch && configValue !== null && (
                        <p className="text-sm text-muted" role="status">
                          Путь изменён: дождитесь чтения файла или нажмите «Обновить».
                        </p>
                      )}
                      <p className="text-xs text-muted">
                        Файл будет переформатирован: порядок ключей и отступы могут измениться. Если Basalt запущен, изменения применятся после перезапуска; сервер может перезаписать файл. Эффективный конфиг передаётся как --config.
                      </p>
                      <p className="text-xs text-muted">
                        Строгий JSON: комментарии // не поддерживаются и будут потеряны при сохранении.
                      </p>
                    </>
                  ) : (
                    <p className="text-sm text-muted" role="status">Чтение конфига...</p>
                  )}
                </section>

                <section className="rounded-lg border border-edge p-4 flex flex-col gap-3">
                  <h2 className="font-medium flex items-center gap-2">
                    <Network className="h-4 w-4 text-muted" aria-hidden="true" />
                    Reverse SSH туннель
                  </h2>
                  <p className="text-sm text-muted">
                    Формат remote spec: <code className="text-xs bg-sunken rounded px-1">172.19.0.1:8090:127.0.0.1:8080</code> (удалённый порт:локальный адрес)
                  </p>
                  <div className="flex flex-col gap-1">
                    <div className="flex items-center gap-1">
                      <span className="text-sm text-muted">Хосты из ~/.ssh/config</span>
                      <Tooltip content="Список читается из файла ~/.ssh/config при открытии этого раздела. Выберите хост, чтобы заполнить поля хоста и порта ниже.">
                        <Button variant="ghost" size="icon" aria-label="Подсказка: хосты из ssh config" className="h-6 w-6">
                          <Info className="h-3 w-3" aria-hidden="true" />
                        </Button>
                      </Tooltip>
                    </div>
                    <Listbox
                      value={selectedSshHost}
                      options={sshHosts.map((h) => ({ value: h.name, label: h.name }))}
                      onChange={handleSelectSshHost}
                      placeholder="Выбрать хост..."
                      ariaLabel="Хосты из ~/.ssh/config"
                      loading={sshHostsLoading}
                      error={sshHostsError || undefined}
                      emptyMessage="В ~/.ssh/config нет хостов, заполните вручную"
                      retryAction={handleRetrySshHosts}
                      disabled={!settingsLoaded}
                    />
                  </div>
                  <div className="grid grid-cols-3 gap-2">
                    <div className="col-span-2">
                      <Input
                        label="SSH хост (user@host)"
                        type="text"
                        value={tunnel.ssh_host}
                        onChange={(e) => setTunnel({ ...tunnel, ssh_host: e.target.value })}
                        placeholder="root@167.99.134.201"
                        disabled={!settingsLoaded}
                      />
                    </div>
                    <Input
                      label="Порт"
                      type="number"
                      value={sshPortStr}
                      onChange={(e) => setSshPortStr(e.target.value)}
                      disabled={!settingsLoaded}
                    />
                  </div>
                  <div className="flex flex-col gap-1">
                    <div className="flex items-center gap-1">
                      <span className="text-sm text-muted">Remote spec (-R)</span>
                      <Tooltip content="Проброс в формате [bind:]remote_port:host:hostport. Пример: 172.19.0.1:8090:127.0.0.1:8080.">
                        <Button variant="ghost" size="icon" aria-label="Подсказка: remote spec" className="h-6 w-6">
                          <Info className="h-3 w-3" aria-hidden="true" />
                        </Button>
                      </Tooltip>
                    </div>
                    <Input
                      type="text"
                      aria-label="Remote spec (-R)"
                      value={tunnel.remote_spec}
                      onChange={(e) => setTunnel({ ...tunnel, remote_spec: e.target.value })}
                      placeholder="172.19.0.1:8090:127.0.0.1:8080"
                      disabled={!settingsLoaded}
                    />
                  </div>
                  <div className="flex flex-col gap-1">
                    <div className="flex items-center gap-1">
                      <span className="text-sm text-muted">Keepalive (секунды)</span>
                      <Tooltip content="Интервал ServerAliveInterval для ssh. 0 отключает keepalive. Диапазон 0-3600 секунд.">
                        <Button variant="ghost" size="icon" aria-label="Подсказка: keepalive" className="h-6 w-6">
                          <Info className="h-3 w-3" aria-hidden="true" />
                        </Button>
                      </Tooltip>
                    </div>
                    <Input
                      type="number"
                      id="keepalive-input"
                      aria-label="Keepalive (секунды)"
                      value={keepaliveStr}
                      onChange={(e) => setKeepaliveStr(e.target.value)}
                      placeholder="30"
                      disabled={!settingsLoaded}
                      error={keepaliveError}
                    />
                  </div>
                  <div className="grid grid-cols-1 sm:grid-cols-2 gap-2 items-start">
                    <div className="flex flex-col gap-1">
                      <div className="flex items-center gap-1">
                        <span className="text-sm text-muted">Задержка перезапуска (с)</span>
                        <Tooltip content="Фиксированная пауза между перезапусками ssh. Диапазон 1-3600 секунд.">
                          <Button variant="ghost" size="icon" aria-label="Подсказка: задержка перезапуска" className="h-6 w-6">
                            <Info className="h-3 w-3" aria-hidden="true" />
                          </Button>
                        </Tooltip>
                      </div>
                      <Input
                        type="number"
                        id="restart-delay-input"
                        aria-label="Задержка перезапуска (с)"
                        min={1}
                        max={3600}
                        value={restartDelayStr}
                        onChange={(e) => setRestartDelayStr(e.target.value)}
                        placeholder="10"
                        disabled={!settingsLoaded}
                        error={restartDelayError}
                      />
                    </div>
                    <div className="flex flex-col gap-1">
                      <div className="flex items-center gap-1">
                        <span className="text-sm text-muted">Максимум попыток (0 = без лимита)</span>
                        <Tooltip content="Сколько последовательных коротких сессий ssh допускается до остановки. 0 = без лимита. Диапазон 0-1000.">
                          <Button variant="ghost" size="icon" aria-label="Подсказка: максимум попыток" className="h-6 w-6">
                            <Info className="h-3 w-3" aria-hidden="true" />
                          </Button>
                        </Tooltip>
                      </div>
                      <Input
                        type="number"
                        id="restart-max-input"
                        aria-label="Максимум попыток (0 = без лимита)"
                        min={0}
                        max={1000}
                        value={restartMaxStr}
                        onChange={(e) => setRestartMaxStr(e.target.value)}
                        placeholder="0"
                        disabled={!settingsLoaded}
                        error={restartMaxError}
                      />
                    </div>
                  </div>
                </section>
              </>
            )}
          </div>
        )}
      </main>

      {/* Sticky save bar (F-4.1) */}
      {tab === "settings" && (
        <div className="sticky bottom-0 border-t border-edge bg-page p-3 shrink-0">
          <div className="flex flex-col gap-2">
            {isDirty && (
              <p className="text-sm text-muted" role="status">Есть несохранённые изменения</p>
            )}
            <Button
              onClick={handleSaveSettings}
              disabled={!settingsLoaded || busySave}
              className="w-full"
              aria-busy={busySave}
              aria-describedby={!settingsLoaded ? "save-disabled-hint" : undefined}
            >
              {busySave ? (
                <Loader2 className="h-4 w-4 animate-spin" aria-hidden="true" />
              ) : null}
              {busySave ? "Сохранение..." : "Сохранить настройки"}
            </Button>
            {!settingsLoaded && !settingsError && (
              <p id="save-disabled-hint" className="text-xs text-muted">Загрузка настроек...</p>
            )}
          </div>
        </div>
      )}
    </div>
  );
}

function ModelRow({
  model,
  onPick,
  picker,
  onSelectFile,
  onDownloadPicked,
  onClosePicker,
  busyId,
  compact,
  setDownloadButtonRef,
}: {
  model: ModelInfo;
  onPick: (id: string) => void;
  picker?: FilePickerState | null;
  onSelectFile: (rfilename: string) => void;
  onDownloadPicked: (modelId: string, rfilename: string) => void;
  onClosePicker: () => void;
  busyId?: string | null;
  compact?: boolean;
  setDownloadButtonRef: (el: HTMLButtonElement | null) => void;
}) {
  const isBusy = busyId === model.id;
  return (
    <div className="flex flex-col gap-2">
      <div className={`flex items-center justify-between gap-2 ${compact ? "px-2" : ""} rounded-md border border-edge bg-sunken ${compact ? "p-2" : "p-3"}`}>
        <div className="flex-1 min-w-0">
          <p className="text-sm font-medium truncate">{model.id}</p>
          <p className="text-xs text-muted">
            {model.downloads.toLocaleString()} загрузок
            {typeof model.likes === "number" && model.likes > 0 ? ` · ${model.likes.toLocaleString()} лайков` : ""}
          </p>
        </div>
        {model.downloaded && (
          <Tooltip
            content={
              <span>
                {model.local_file ? `Локальный файл: ${model.local_file}. ` : ""}
                {model.exact_match
                  ? "Файл найден в папке моделей."
                  : "Совпадение по семейству: локально может лежать другой вариант (quant)."}
              </span>
            }
          >
            <Badge
              variant="success"
              tabIndex={0}
              role="note"
              aria-label={`${model.exact_match ? "Скачано" : "Есть в семействе"}: ${model.local_file ?? ""}`}
            >
              {model.exact_match ? "Скачано" : "Есть в семействе"}
            </Badge>
          </Tooltip>
        )}
        <Button
          ref={setDownloadButtonRef}
          size="sm"
          variant="secondary"
          onClick={() => onPick(model.id)}
          disabled={isBusy}
          aria-label={`Скачать ${model.id}`}
          aria-busy={isBusy}
        >
          {isBusy ? (
            <Loader2 className="h-4 w-4 animate-spin" aria-hidden="true" />
          ) : (
            <Download className="h-4 w-4" aria-hidden="true" />
          )}
        </Button>
      </div>
      {picker && (
        <ModelFilePicker
          picker={picker}
          busy={isBusy}
          onSelectFile={onSelectFile}
          onDownloadPicked={onDownloadPicked}
          onClose={onClosePicker}
        />
      )}
    </div>
  );
}

function ModelFilePicker({
  picker,
  busy,
  onSelectFile,
  onDownloadPicked,
  onClose,
}: {
  picker: FilePickerState;
  busy: boolean;
  onSelectFile: (rfilename: string) => void;
  onDownloadPicked: (modelId: string, rfilename: string) => void;
  onClose: () => void;
}) {
  const optionRefs = useRef<(HTMLButtonElement | null)[]>([]);
  const [focusedIndex, setFocusedIndex] = useState(0);

  useEffect(() => {
    if (picker.loading || picker.files.length === 0) return;
    const selectedIndex = picker.selected
      ? picker.files.findIndex((f) => f.rfilename === picker.selected)
      : 0;
    const idx = selectedIndex >= 0 ? selectedIndex : 0;
    setFocusedIndex(idx);
    requestAnimationFrame(() => optionRefs.current[idx]?.focus());
  }, [picker.loading, picker.files, picker.selected]);

  useEffect(() => {
    const handleDocumentKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
      }
    };
    document.addEventListener("keydown", handleDocumentKeyDown);
    return () => document.removeEventListener("keydown", handleDocumentKeyDown);
  }, [onClose]);

  const handleKeyDown = (e: React.KeyboardEvent) => {
    const len = picker.files.length;
    if (len === 0) return;
    const idx = Math.min(Math.max(focusedIndex, 0), len - 1);
    const focusAt = (next: number) => {
      const clamped = ((next % len) + len) % len;
      setFocusedIndex(clamped);
      optionRefs.current[clamped]?.focus();
    };
    if (e.key === "ArrowDown" || e.key === "ArrowRight") {
      e.preventDefault();
      focusAt(idx + 1);
    } else if (e.key === "ArrowUp" || e.key === "ArrowLeft") {
      e.preventDefault();
      focusAt(idx - 1);
    } else if (e.key === "Home") {
      e.preventDefault();
      focusAt(0);
    } else if (e.key === "End") {
      e.preventDefault();
      focusAt(len - 1);
    } else if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      onSelectFile(picker.files[idx].rfilename);
    }
  };

  return (
    <div className="rounded-md border border-edge bg-card p-3 flex flex-col gap-2">
      {picker.loading ? (
        <p className="text-sm text-muted" role="status">Загрузка файлов...</p>
      ) : picker.error ? (
        <p className="text-sm text-error" role="alert">{picker.error}</p>
      ) : picker.files.length === 0 ? (
        <p className="text-sm text-muted" role="status">В репозитории нет .basalt файлов</p>
      ) : (
        <>
          <p className="text-sm text-muted">Выберите файл модели для {picker.modelId}:</p>
          <div
            role="radiogroup"
            aria-label="Файл модели"
            onKeyDown={handleKeyDown}
            className="flex flex-col gap-1"
          >
            {picker.files.map((file, index) => {
              const checked = picker.selected === file.rfilename;
              return (
                <button
                  key={file.rfilename}
                  ref={(el) => {
                    optionRefs.current[index] = el;
                  }}
                  type="button"
                  role="radio"
                  aria-checked={checked}
                  tabIndex={index === focusedIndex ? 0 : -1}
                  onFocus={() => setFocusedIndex(index)}
                  onClick={() => {
                    setFocusedIndex(index);
                    onSelectFile(file.rfilename);
                  }}
                  className={`w-full flex items-center gap-2 rounded-md border px-3 py-2 text-left focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent ${checked ? "border-accent bg-accent/10" : "border-edge hover:bg-sunken"}`}
                >
                  <span
                    className={`h-4 w-4 shrink-0 rounded-full border flex items-center justify-center ${checked ? "border-accent" : "border-strong"}`}
                    aria-hidden="true"
                  >
                    {checked && <span className="h-2 w-2 rounded-full bg-accent" />}
                  </span>
                  <span className="flex-1 min-w-0">
                    <span className="block text-sm text-ink break-all">{file.rfilename}</span>
                    <span className="block text-xs text-muted">
                      {file.size_bytes > 0 ? formatBytes(file.size_bytes) : "размер неизвестен"}
                    </span>
                  </span>
                </button>
              );
            })}
          </div>
        </>
      )}
      <div className="flex flex-wrap gap-2">
        {!picker.loading && !picker.error && picker.files.length > 0 && (
          <Button
            size="sm"
            onClick={() => {
              if (picker.selected) onDownloadPicked(picker.modelId, picker.selected);
            }}
            disabled={!picker.selected || busy}
            aria-busy={busy}
          >
            {busy ? (
              <Loader2 className="h-4 w-4 animate-spin" aria-hidden="true" />
            ) : (
              <Download className="h-4 w-4" aria-hidden="true" />
            )}
            {busy ? "Скачивание..." : "Скачать выбранный"}
          </Button>
        )}
        <Button size="sm" variant="secondary" onClick={onClose}>
          Закрыть
        </Button>
      </div>
    </div>
  );
}

export default App;
