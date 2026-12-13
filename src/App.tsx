import { useState, useEffect, useCallback, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import { Input } from "@/components/ui/input";
import { Listbox } from "@/components/ui/listbox";
import { Tooltip } from "@/components/ui/tooltip";
import {
  Play, Square, AlertCircle, Search, Download,
  HardDrive, Cpu, ArrowUpCircle, Server, Network, FolderOpen, Sun, Moon, Settings as SettingsIcon, Info, X, ChevronDown, Loader2, RefreshCw
} from "lucide-react";

interface StatusInfo {
  status: "stopped" | "online" | "offline" | "running" | "external";
  uptime?: number;
  isExternal?: boolean;
}

interface ModelInfo {
  id: string;
  name: string;
  downloads: number;
  likes: number;
}

interface ModelGroup {
  family: string;
  downloads: number;
  models: ModelInfo[];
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
  tunnel?: Partial<TunnelSettings>;
  selected_model?: string;
}

type Tab = "server" | "models" | "settings";

function parseStatus(s: string): StatusInfo {
  if (s.startsWith("online-ext:")) return { status: "external", uptime: 0, isExternal: true };
  if (s.startsWith("online:")) return { status: "online", uptime: parseInt(s.split(":")[1]) || 0 };
  if (s.startsWith("offline:")) return { status: "offline", uptime: parseInt(s.split(":")[1]) || 0 };
  if (s.startsWith("running:")) return { status: "online", uptime: parseInt(s.split(":")[1]) || 0 };
  return { status: "stopped" };
}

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
function humanError(error: unknown, context: string): string {
  const msg = error instanceof Error ? error.message : String(error);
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
      setBasaltStatus(parseStatus(basalt));
      setTunnelStatus(parseStatus(tunnelStatus));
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
      return s;
    } catch (error) {
      setSettingsError(humanError(error, "Не удалось загрузить настройки"));
      setSettingsLoaded(false);
      return null;
    }
  }, []);

  const loadLocalModels = useCallback(async () => {
    try {
      const data = await invoke<unknown>("list_local_models");
      setLocalModels(normalizeLocalModels(data));
    } catch (error) {
      console.error("Failed to load local models:", error);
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
    if (tab === "models" && browseGroups.length === 0 && !browseError && !browseLoading) {
      setBrowseLoading(true);
      invoke<ModelGroup[]>("browse_models")
        .then((groups) => {
          setBrowseGroups(groups);
          setBrowseError(null);
        })
        .catch((e) => {
          setBrowseError(humanError(e, "Не удалось загрузить список моделей"));
        })
        .finally(() => setBrowseLoading(false));
    }
  }, [tab, browseGroups.length, browseError, browseLoading]);

  const retryBrowse = () => {
    setBrowseError(null);
    setBrowseLoading(true);
    invoke<ModelGroup[]>("browse_models")
      .then((groups) => {
        setBrowseGroups(groups);
        setBrowseError(null);
      })
      .catch((e) => {
        setBrowseError(humanError(e, "Не удалось загрузить список моделей"));
      })
      .finally(() => setBrowseLoading(false));
  };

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

  // Per-action handlers (F-9.1)
  const runBasaltStart = async () => {
    setBusyBasaltStart(true);
    try {
      const result = await invoke<string>("start_basalt");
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
      const result = await invoke<string>("start_tunnel");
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
    setBusyDownloadId(modelId);
    setDownloadProgress(null);
    setLastDownloadedFile(null);
    lastDownloadedFileRef.current = null;
    setDownloadStatusText(`Скачивание ${modelId}...`);
    try {
      await invoke("download_model", { modelId });
      // Final download-progress event (percent=100) arrives before invoke resolves; ref holds the real filename.
      setDownloadStatusText(`Скачано ${lastDownloadedFileRef.current ?? lastDownloadedFile ?? modelId}`);
      await loadLocalModels();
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
      await invoke("save_settings", {
        settings: {
          ...settings,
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

  const statusBadge = (status: StatusInfo, running: boolean) => {
    if (status.isExternal) return <Badge variant="warning">Внешний процесс</Badge>;
    if (!running) return <Badge variant="danger">Оффлайн</Badge>;
    return status.status === "online"
      ? <Badge variant="success">Онлайн</Badge>
      : <Badge variant="danger">Сервер не отвечает</Badge>;
  };

  const tunnelBadge = (status: StatusInfo) => {
    return status.status === "running"
      ? <Badge variant="success">Активен</Badge>
      : <Badge variant="neutral">Не запущен</Badge>;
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
                  disabled={busyBasaltStart}
                  className="w-full h-12 text-base"
                  aria-busy={busyBasaltStart}
                >
                  {busyBasaltStart ? (
                    <Loader2 className="h-5 w-5 animate-spin" aria-hidden="true" />
                  ) : (
                    <Play className="h-5 w-5" aria-hidden="true" />
                  )}
                  {busyBasaltStart ? "Запуск..." : "Запустить"}
                </Button>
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
                    {tunnelRunning
                      ? `Активен · ${formatUptime(tunnelStatus.uptime || 0)}`
                      : "Не запущен"}
                  </p>
                </div>
                {tunnelBadge(tunnelStatus)}
              </div>

              {tunnelRunning ? (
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
              {tunnelStatus.status !== "running" && !tunnel.ssh_host && (
                <p id="tunnel-no-host-hint" className="text-sm text-muted">
                  SSH-хост не настроен. Укажите его во вкладке «Настройки».
                </p>
              )}
              {tunnelStatus.status !== "running" && tunnel.ssh_host && (
                <p className="text-sm text-muted">
                  Приложение видит только туннели, запущенные им. Ваш внешний туннель (через скрипт) здесь не отображается.
                </p>
              )}
            </section>

            {/* Summary footer (F-2.5) */}
            <footer className="rounded-md border border-edge bg-sunken px-3 py-2 text-xs font-mono text-muted">
              <span>Basalt: {basaltExternal ? "внешний" : basaltRunning ? (basaltOnline ? "онлайн" : "не отвечает") : "остановлен"}</span>
              {" · "}
              <span>Туннель: {tunnelRunning ? "активен" : "не запущен"}</span>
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
              {localModels.length === 0 ? (
                <div className="rounded-md border border-edge bg-sunken p-4 text-center">
                  <p className="text-sm text-muted">Скачанных моделей нет. Скачайте модель ниже или через поиск.</p>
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
            ) : browseLoading || browseGroups.length === 0 ? (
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
                    <Input
                      type="text"
                      value={settings.basalt_path || ""}
                      onChange={(e) => setSettings({ ...settings, basalt_path: e.target.value })}
                      placeholder="basalt-server"
                      disabled={!settingsLoaded}
                    />
                  </div>
                  <div className="flex flex-col gap-1">
                    <div className="flex items-center gap-1">
                      <span className="text-sm text-muted">Папка с конфигом Basalt (рабочая директория)</span>
                      <Tooltip content="Рабочая папка, из которой запускается Basalt. Нужна, если бинарь ищет рядом файлы конфига и моделей.">
                        <Button variant="ghost" size="icon" aria-label="Подсказка: папка с конфигом" className="h-6 w-6">
                          <Info className="h-3 w-3" aria-hidden="true" />
                        </Button>
                      </Tooltip>
                    </div>
                    <div className="flex gap-2">
                      <Input
                        type="text"
                        value={settings.basalt_config_dir || ""}
                        onChange={(e) => setSettings({ ...settings, basalt_config_dir: e.target.value })}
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
                          if (dir) setSettings({ ...settings, basalt_config_dir: dir as string });
                        }}
                      >
                        <FolderOpen className="h-4 w-4" aria-hidden="true" />
                      </Button>
                    </div>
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
                      value={settings.basalt_url || "http://127.0.0.1:8080/health"}
                      onChange={(e) => setSettings({ ...settings, basalt_url: e.target.value })}
                      disabled={!settingsLoaded}
                    />
                  </div>
                  <div className="flex flex-col gap-1">
                    <div className="flex items-center gap-1">
                      <span className="text-sm text-muted">Дополнительные аргументы запуска</span>
                      <Tooltip content={<span>Аргументы передаются бинарю при запуске и авто-перезапуске. Пример: <code className="font-mono">--ctx-size 8192 --threads 8</code>. Зависит от сборки Basalt. Без кавычек; значения с пробелами не поддерживаются.</span>}>
                        <Button variant="ghost" size="icon" aria-label="Подсказка: дополнительные аргументы запуска" className="h-6 w-6">
                          <Info className="h-3 w-3" aria-hidden="true" />
                        </Button>
                      </Tooltip>
                    </div>
                    <Input
                      type="text"
                      value={settings.basalt_extra_args || ""}
                      onChange={(e) => setSettings({ ...settings, basalt_extra_args: e.target.value })}
                      placeholder="--ctx-size 8192 --threads 8"
                      disabled={!settingsLoaded}
                    />
                    <p className="text-xs text-muted">Без кавычек; значения с пробелами не поддерживаются.</p>
                  </div>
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
