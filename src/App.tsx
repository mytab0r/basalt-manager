import { useState, useEffect, useCallback, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import { Input } from "@/components/ui/input";
import { Listbox } from "@/components/ui/listbox";
import { Tooltip } from "@/components/ui/tooltip";
import { parseBasaltStatus, parseTunnelStatus, type StatusInfo } from "@/lib/status";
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
}

interface AppSettings {
  basalt_path?: string;
  basalt_config_dir?: string;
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

interface ConfigLeaf {
  path: string;
  segments: (string | number)[];
  value: unknown;
  type: "string" | "number" | "boolean" | "null";
}

function flattenLeaves(value: unknown, segments: (string | number)[] = []): ConfigLeaf[] {
  if (value !== null && typeof value === "object") {
    const entries: [string | number, unknown][] = Array.isArray(value)
      ? value.map((v, i) => [i, v] as [number, unknown])
      : Object.entries(value as Record<string, unknown>);
    return entries.flatMap(([k, v]) => flattenLeaves(v, [...segments, k]));
  }
  const path = segments.reduce<string>(
    (acc, seg) => (typeof seg === "number" ? `${acc}[${seg}]` : acc ? `${acc}.${seg}` : String(seg)),
    "",
  );
  const type = value === null ? "null" : typeof value === "number" ? "number" : typeof value === "boolean" ? "boolean" : "string";
  return [{ path, segments, value, type }];
}

function setAtPath(root: unknown, segments: (string | number)[], next: unknown): unknown {
  if (segments.length === 0) return next;
  const [head, ...rest] = segments;
  if (Array.isArray(root)) {
    const copy = root.slice();
    copy[head as number] = setAtPath(copy[head as number], rest, next);
    return copy;
  }
  const obj = { ...(root as Record<string, unknown>) };
  obj[head as string] = setAtPath(obj[head as string], rest, next);
  return obj;
}

const CONFIG_REGISTRY: Record<string, { label: string; hint: string }> = {
  "version": { label: "Версия", hint: "Версия формата конфига." },
  "server.host": { label: "Хост сервера", hint: "Адрес, на котором слушает сервер." },
  "server.port": { label: "Порт сервера", hint: "Порт основного сервера." },
  "server.web-port": { label: "Порт веб-интерфейса", hint: "Порт веб-интерфейса Basalt." },
  "server.max-loaded-models": { label: "Максимум загруженных моделей", hint: "Сколько моделей сервер держит загруженными одновременно." },
  "server.health-loading": { label: "Health check при загрузке", hint: "Отвечать на health check во время загрузки модели." },
  "models[].model": { label: "Файл модели", hint: "Путь к файлу модели." },
  "models[].alias": { label: "Имя модели", hint: "Имя модели для запросов." },
  "models[].gpu": { label: "GPU", hint: "GPU-устройства для этой модели." },
  "models[].gpu-mode": { label: "Режим GPU", hint: "Режим распределения модели по GPU." },
  "models[].max-running": { label: "Максимум запросов", hint: "Максимум одновременных запросов к модели." },
  "engine.max-context": { label: "Максимальный контекст", hint: "Максимальный размер контекста." },
  "engine.kv": { label: "Тип KV-кэша", hint: "Тип KV-кэша, например q8_0." },
};

const CLI_ONLY_KEYS = new Set(["server.api-key", "server.config"]);

function registryKey(path: string): string {
  return path.replace(/\[\d+\]/g, "[]");
}

function isSecretKey(path: string): boolean {
  const last = path.split(".").pop() ?? path;
  return /api[-_]?key|token|secret|password/i.test(last);
}

const DEFAULT_TUNNEL: TunnelSettings = {
  ssh_host: "",
  ssh_port: 2222,
  remote_spec: "172.19.0.1:8090:127.0.0.1:8080",
  keepalive_secs: 30,
};

function modelStem(name: string): string {
  const base = name.replace(/\.gguf$/i, "");
  return base.split("/").pop() || base;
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

  // Settings
  const [settings, setSettings] = useState<AppSettings>({});
  const [settingsLoaded, setSettingsLoaded] = useState(false);
  const [settingsError, setSettingsError] = useState<string | null>(null);
  const [tunnel, setTunnel] = useState<TunnelSettings>(DEFAULT_TUNNEL);
  const [sshPortStr, setSshPortStr] = useState<string>(String(DEFAULT_TUNNEL.ssh_port));
  const [keepaliveStr, setKeepaliveStr] = useState<string>(String(DEFAULT_TUNNEL.keepalive_secs));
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
  const [configNumStr, setConfigNumStr] = useState<Record<string, string>>({});
  const [configLeafErrors, setConfigLeafErrors] = useState<Record<string, string>>({});
  const [secretsShown, setSecretsShown] = useState<Record<string, boolean>>({});
  const configLoadedPathRef = useRef("");

  // Snapshot for dirty check (F-4.3)
  const [settingsSnapshot, setSettingsSnapshot] = useState<{
    settings: AppSettings;
    tunnel: TunnelSettings;
    sshPortStr: string;
    keepaliveStr: string;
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
      setSettingsSnapshot({
        settings: s,
        tunnel: tunnelVal,
        sshPortStr: String(tunnelVal.ssh_port),
        keepaliveStr: String(tunnelVal.keepalive_secs),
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
    const unlistenTunnelFailed = listen<string>("tunnel-restart-failed", (event) => {
      showEvent(`Туннель не восстановился: ${event.payload}`);
    });
    const unlistenTunnelRestarting = listen<string>("tunnel-restarting", () => {
      showEvent("Туннель упал, перезапуск через 10 секунд...");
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
    const timer = setTimeout(() => {
      invoke<LaunchPreview>("preview_basalt_launch", { config: settings })
        .then((p) => {
          if (seq !== previewSeq.current) return;
          setPreview(p);
          setPreviewError(null);
        })
        .catch((e) => {
          if (seq !== previewSeq.current) return;
          setPreviewError(humanError(e, "Не удалось построить предпросмотр"));
        })
        .finally(() => {
          if (seq === previewSeq.current) setPreviewPending(false);
        });
    }, 250);
    return () => clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [settings.basalt_path, settings.basalt_config_dir, settings.basalt_extra_args]);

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

  // ---------- Basalt config panel (REQ-basalt-010/015) ----------
  const resolvedConfigPath = configPath || (settings.basalt_config_dir
    ? `${settings.basalt_config_dir.replace(/[\\/]+$/, "")}/basalt_config.json`
    : "");
  // Save is only allowed for the file actually loaded; after a successful read
  // configPath is the canonical path, so they match.
  const configPathsMatch = resolvedConfigPath !== "" && resolvedConfigPath === configTarget;

  const loadConfigFile = useCallback(async (path: string) => {
    if (!path) return;
    setConfigLoading(true);
    setConfigError(null);
    try {
      const file = await invoke<BasaltConfigFile>("read_basalt_config", { path });
      setConfigTarget(file.path);
      // Show the canonical path so Save targets exactly the loaded file.
      setConfigPath(file.path);
      configLoadedPathRef.current = file.path;
      setConfigValue(file.value);
      setConfigStamp(file.stamp);
      setConfigOriginal(JSON.stringify(file.value));
      const nums: Record<string, string> = {};
      for (const leaf of flattenLeaves(file.value)) {
        if (leaf.type === "number") nums[leaf.path] = String(leaf.value);
      }
      setConfigNumStr(nums);
      setConfigLeafErrors({});
      setConfigDirty(false);
      setSecretsShown({});
    } catch (error) {
      setConfigError(humanError(error, "Не удалось прочитать конфиг"));
      setConfigValue(null);
      setConfigStamp(null);
      setConfigTarget("");
    } finally {
      setConfigLoading(false);
    }
  }, []);

  useEffect(() => {
    if (tab !== "settings" || !settingsLoaded) return;
    const path = configPath || (settings.basalt_config_dir
      ? `${settings.basalt_config_dir.replace(/[\\/]+$/, "")}/basalt_config.json`
      : "");
    if (!path || configLoadedPathRef.current === path) return;
    // Debounce so typing a folder/path does not read a partial path per keystroke.
    const timer = setTimeout(() => {
      if (configLoadedPathRef.current === path) return;
      configLoadedPathRef.current = path;
      void loadConfigFile(path);
    }, 400);
    return () => clearTimeout(timer);
  }, [tab, settingsLoaded, settings.basalt_config_dir, configPath, loadConfigFile]);

  const pickConfigFile = async () => {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const file = await open({ multiple: false, filters: [{ name: "JSON", extensions: ["json"] }] });
    if (file) {
      setConfigPath(file as string);
      configLoadedPathRef.current = file as string;
      void loadConfigFile(file as string);
    }
  };

  const updateLeaf = (leaf: ConfigLeaf, raw: unknown) => {
    const next = setAtPath(configValue, leaf.segments, raw);
    setConfigValue(next);
    setConfigDirty(JSON.stringify(next) !== configOriginal);
  };

  const onNumberChange = (leaf: ConfigLeaf, text: string) => {
    setConfigNumStr((prev) => ({ ...prev, [leaf.path]: text }));
    const n = Number(text);
    const bad = text.trim() === "" || !Number.isFinite(n);
    setConfigLeafErrors((prev) => {
      const copy = { ...prev };
      if (bad) copy[leaf.path] = "Укажите число";
      else delete copy[leaf.path];
      return copy;
    });
    if (!bad) updateLeaf(leaf, n);
  };

  const handleSaveConfig = async () => {
    if (!configPathsMatch || !configStamp || configValue === null) return;
    if (Object.keys(configLeafErrors).length > 0) return;
    setConfigSaving(true);
    setConfigError(null);
    try {
      const stamp = await invoke<ConfigStamp>("write_basalt_config", {
        path: resolvedConfigPath,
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
      const result = await invoke<string>("start_tunnel", {
        config: {
          tunnel: {
            ...tunnel,
            ssh_port: Number.isFinite(port) ? port : tunnel.ssh_port,
            keepalive_secs: Number.isFinite(keepalive) ? keepalive : tunnel.keepalive_secs,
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

  const handleDownload = async (modelId: string) => {
    const modelsDir = appliedModelsDir ?? null;
    const run = (overwrite: boolean) =>
      invoke("download_model", { modelId, modelsDir, overwrite });

    setBusyDownloadId(modelId);
    setDownloadProgress(null);
    setLastDownloadedFile(null);
    lastDownloadedFileRef.current = null;
    setDownloadStatusText(`Скачивание ${modelId}...`);
    try {
      try {
        await run(false);
      } catch (error) {
        const msg = error instanceof Error ? error.message : String(error);
        if (!msg.includes("Файл уже есть")) throw error;
        if (!window.confirm("Файл уже есть, скачать заново?")) {
          setDownloadStatusText("Скачивание отменено, файл не изменён");
          return;
        }
        await run(true);
      }
      // Final download-progress event (percent=100) arrives before invoke resolves; ref holds the real filename.
      setDownloadStatusText(`Скачано ${lastDownloadedFileRef.current ?? lastDownloadedFile ?? modelId}`);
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
    keepaliveStr !== settingsSnapshot.keepaliveStr
  ) : false;

  const keepaliveError = !keepaliveStr.trim()
    ? "Укажите keepalive (0 = отключить)"
    : (() => {
        const n = parseInt(keepaliveStr, 10);
        return isNaN(n) || n < 0 || n > 3600 ? "Keepalive должен быть от 0 до 3600 секунд" : undefined;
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
    const keepalive = parseInt(keepaliveStr, 10);

    setBusySave(true);
    try {
      // Send only editable fields: selected_model is owned by select_model and
      // must survive a settings Save (REQ-basalt-005 merge).
      await invoke("save_settings", {
        settings: {
          basalt_path: settings.basalt_path,
          basalt_config_dir: settings.basalt_config_dir,
          basalt_url: settings.basalt_url,
          basalt_extra_args: settings.basalt_extra_args,
          models_dir: settings.models_dir,
          tunnel: {
            ssh_host: tunnel.ssh_host,
            ssh_port: portNum,
            remote_spec: tunnel.remote_spec,
            keepalive_secs: keepalive,
          },
        },
      });
      // Update snapshot after successful save
      const newTunnel = { ...tunnel, ssh_port: portNum, keepalive_secs: keepalive };
      setTunnel(newTunnel);
      setKeepaliveStr(String(keepalive));
      setSettingsSnapshot({
        settings: { ...settings },
        tunnel: newTunnel,
        sshPortStr: String(portNum),
        keepaliveStr: String(keepalive),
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

  const basaltRunning = basaltStatus.status === "online" || basaltStatus.status === "offline" || basaltStatus.status === "external";
  const basaltOnline = basaltStatus.status === "online";
  const basaltExternal = basaltStatus.status === "external";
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
                    Модель не передаётся автоматически. Добавьте <code className="font-mono">--model {modelStem(selectedModel)}</code> в дополнительные аргументы запуска в Настройках.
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
                  disabled={busyBasaltStart || !settingsLoaded || previewPending}
                  className="w-full h-12 text-base"
                  aria-busy={busyBasaltStart}
                  aria-describedby={!settingsLoaded ? "start-loading-hint" : previewPending ? "start-preview-hint" : undefined}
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
              {localModels.length === 0 ? (
                <div className="rounded-md border border-edge bg-sunken p-4 text-center">
                  <p className="text-sm text-muted">
                    Скачанных моделей нет. Положите .gguf сюда:{" "}
                    <span className="font-mono break-all">{modelsDirInfo?.path ?? "папка загрузок/basalt-models"}</span>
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
                  <ModelRow key={model.id} model={model} onDownload={handleDownload} busyId={busyDownloadId} />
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
                      </div>
                      <span className="text-muted text-xs shrink-0 ml-2 flex items-center gap-1">
                        {expandedGroup === group.family ? "Свернуть" : "Развернуть"}
                        <ChevronDown className={`h-3 w-3 transition-transform ${expandedGroup === group.family ? "rotate-180" : ""}`} aria-hidden="true" />
                      </span>
                    </button>
                    {expandedGroup === group.family && (
                      <div className="border-t border-edge flex flex-col gap-1.5 p-2">
                        {group.models.map((model) => (
                          <ModelRow key={model.id} model={model} onDownload={handleDownload} busyId={busyDownloadId} compact />
                        ))}
                      </div>
                    )}
                  </div>
                ))}
              </div>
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
                      <span className="text-sm text-muted">Папка моделей</span>
                      <Tooltip content="Куда качать и где искать .gguf. Пусто = папка загрузок/basalt-models. Basalt должен искать модели в этой папке.">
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
                      Кавычки поддерживаются: <code className="font-mono">--api-key "sk-..."</code>. Путь с пробелами берите в кавычки.
                    </p>
                  </div>
                  <div className="flex flex-col gap-1">
                    <span className="text-sm text-muted">Команда запуска (предпросмотр)</span>
                    <pre
                      className="rounded-md border border-edge bg-sunken p-2 text-xs font-mono whitespace-pre-wrap break-all"
                      aria-live="polite"
                    >
                      {previewPending && !preview ? "вычисляется..." : preview?.display ?? ""}
                    </pre>
                    {previewError && <p className="text-sm text-error" role="alert">{previewError}</p>}
                    {preview?.used_fallback && (
                      <p className="text-sm text-warning" role="alert">
                        Кавычки не закрыты: параметры разобраны без учёта кавычек
                      </p>
                    )}
                    <p className="text-xs text-muted">
                      Путь конфига не передаётся как --config: он используется только как рабочая директория.
                    </p>
                    {preview && !preview.dir && <p className="text-xs text-muted">cwd наследуется.</p>}
                    {preview?.dir && !isAbsolutePath(preview.exe) && (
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
                    <div className="flex gap-2">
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
                      <div className="flex flex-col gap-2">
                        {flattenLeaves(configValue).map((leaf) => {
                          const reg = CONFIG_REGISTRY[registryKey(leaf.path)];
                          const cliOnly = CLI_ONLY_KEYS.has(registryKey(leaf.path));
                          const secret = isSecretKey(leaf.path);
                          const shown = !!secretsShown[leaf.path];
                          const label = reg?.label ?? leaf.path;
                          return (
                            <div key={leaf.path} className="flex flex-col gap-1">
                              <div className="flex items-center gap-1">
                                <span className="text-sm text-muted">{label}</span>
                                {(reg || cliOnly) && (
                                  <Tooltip content={reg ? reg.hint : "Ключ только для CLI."}>
                                    <Button variant="ghost" size="icon" aria-label={`Подсказка: ${label}`} className="h-6 w-6">
                                      <Info className="h-3 w-3" aria-hidden="true" />
                                    </Button>
                                  </Tooltip>
                                )}
                                {cliOnly && <span className="text-xs text-muted">(только CLI)</span>}
                                {secret && (
                                  <Button
                                    variant="ghost"
                                    size="sm"
                                    aria-pressed={shown}
                                    onClick={() => setSecretsShown({ ...secretsShown, [leaf.path]: !shown })}
                                  >
                                    {shown ? "Скрыть" : "Показать"}
                                  </Button>
                                )}
                              </div>
                              {leaf.type === "boolean" ? (
                                <label className="flex items-center gap-2 text-sm text-ink">
                                  <input
                                    type="checkbox"
                                    className="h-4 w-4"
                                    aria-label={`${label} (${leaf.path})`}
                                    checked={Boolean(leaf.value)}
                                    onChange={(e) => updateLeaf(leaf, e.target.checked)}
                                  />
                                  {leaf.value ? "Включено" : "Выключено"}
                                </label>
                              ) : leaf.type === "number" ? (
                                <Input
                                  type="number"
                                  aria-label={`${label} (${leaf.path})`}
                                  value={configNumStr[leaf.path] ?? String(leaf.value)}
                                  onChange={(e) => onNumberChange(leaf, e.target.value)}
                                  error={configLeafErrors[leaf.path]}
                                />
                              ) : leaf.type === "null" ? (
                                <Input type="text" aria-label={`${label} (${leaf.path})`} value="null" readOnly disabled />
                              ) : (
                                <Input
                                  type="text"
                                  aria-label={`${label} (${leaf.path})`}
                                  value={secret && !shown ? maskSecret(String(leaf.value)) : String(leaf.value)}
                                  readOnly={secret && !shown}
                                  onChange={(e) => updateLeaf(leaf, e.target.value)}
                                />
                              )}
                            </div>
                          );
                        })}
                      </div>
                      {Object.keys(configLeafErrors).length > 0 && (
                        <p className="text-sm text-error" role="alert">Исправьте числа перед сохранением.</p>
                      )}
                      <Button
                        variant="secondary"
                        onClick={handleSaveConfig}
                        disabled={configSaving || !configPathsMatch || Object.keys(configLeafErrors).length > 0}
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
                        Файл будет переформатирован: порядок ключей и отступы могут измениться. Если Basalt запущен, изменения применятся после перезапуска; сервер может перезаписать файл. Менеджер не передаёт --config; файл применится, только если сборка Basalt читает его сама.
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

function ModelRow({ model, onDownload, busyId, compact }: {
  model: ModelInfo;
  onDownload: (id: string) => void;
  busyId?: string | null;
  compact?: boolean;
}) {
  const isBusy = busyId === model.id;
  return (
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
        size="sm"
        variant="secondary"
        onClick={() => onDownload(model.id)}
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
  );
}

export default App;
