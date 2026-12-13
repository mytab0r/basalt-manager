import { useState, useEffect, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import {
  Play, Square, AlertCircle, Search, Download,
  HardDrive, Cpu, ArrowUpCircle, Settings, Server, Network, FolderOpen,
} from "lucide-react";

interface StatusInfo {
  status: "stopped" | "online" | "offline" | "running";
  uptime?: number;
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
  tunnel?: Partial<TunnelSettings>;
  selected_model?: string;
}

type Tab = "server" | "models" | "settings";

function parseStatus(s: string): StatusInfo {
  if (s.startsWith("online:")) return { status: "online", uptime: parseInt(s.split(":")[1]) };
  if (s.startsWith("offline:")) return { status: "offline", uptime: parseInt(s.split(":")[1]) };
  if (s.startsWith("running:")) return { status: "online", uptime: parseInt(s.split(":")[1]) };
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
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  return `${parseFloat((bytes / Math.pow(k, i)).toFixed(1))} ${sizes[i]}`;
}

const DEFAULT_TUNNEL: TunnelSettings = {
  ssh_host: "",
  ssh_port: 2222,
  remote_spec: "172.19.0.1:8090:127.0.0.1:8080",
  keepalive_secs: 30,
};

function App() {
  const [tab, setTab] = useState<Tab>("server");
  const [basaltStatus, setBasaltStatus] = useState<StatusInfo>({ status: "stopped" });
  const [tunnelStatus, setTunnelStatus] = useState<StatusInfo>({ status: "stopped" });
  const [loading, setLoading] = useState(false);
  const [lastEvent, setLastEvent] = useState<string | null>(null);

  // Models
  const [browseGroups, setBrowseGroups] = useState<ModelGroup[]>([]);
  const [searchQuery, setSearchQuery] = useState("");
  const [searchResults, setSearchResults] = useState<ModelInfo[] | null>(null);
  const [expandedGroup, setExpandedGroup] = useState<string | null>(null);
  const [localModels, setLocalModels] = useState<string[]>([]);
  const [selectedModel, setSelectedModel] = useState<string | null>(null);
  const [downloadProgress, setDownloadProgress] = useState<DownloadProgress | null>(null);

  // Settings
  const [settings, setSettings] = useState<AppSettings>({});
  const [tunnel, setTunnel] = useState<TunnelSettings>(DEFAULT_TUNNEL);
  const [sshHosts, setSshHosts] = useState<SshHost[]>([]);
  const [checkingUpdate, setCheckingUpdate] = useState(false);

  const refreshStatuses = useCallback(async () => {
    try {
      const [basalt, tunnel] = await Promise.all([
        invoke<string>("get_basalt_status"),
        invoke<string>("get_tunnel_status"),
      ]);
      setBasaltStatus(parseStatus(basalt));
      setTunnelStatus(parseStatus(tunnel));
    } catch (error) {
      console.error("Failed to get status:", error);
    }
  }, []);

  useEffect(() => {
    const unlistenCrash = listen<string>("basalt-crashed", (event) => {
      setLastEvent(`Basalt упал: ${event.payload}. Автоматический перезапуск...`);
    });
    const unlistenRestarted = listen<string>("basalt-restarted", () => {
      setLastEvent("Basalt перезапущен автоматически.");
    });
    const unlistenFailed = listen<string>("basalt-restart-failed", (event) => {
      setLastEvent(`Авто-перезапуск не удался: ${event.payload}`);
    });
    const unlistenProgress = listen<DownloadProgress>("download-progress", (event) => {
      setDownloadProgress(event.payload);
    });
    const unlistenTunnelFailed = listen<string>("tunnel-restart-failed", (event) => {
      setLastEvent(`Туннель не восстановился: ${event.payload}`);
    });
    const unlistenTunnelRestarting = listen<string>("tunnel-restarting", () => {
      setLastEvent("Туннель упал, перезапуск через 10 секунд...");
    });

    refreshStatuses();
    const interval = setInterval(refreshStatuses, 3000);

    invoke<string[]>("list_local_models").then(setLocalModels).catch(console.error);
    invoke<string | null>("get_selected_model").then(setSelectedModel).catch(console.error);
    invoke<AppSettings>("get_settings")
      .then((s) => {
        setSettings(s);
        setTunnel({ ...DEFAULT_TUNNEL, ...(s.tunnel || {}) });
      })
      .catch(console.error);

    return () => {
      unlistenCrash.then((fn) => fn());
      unlistenRestarted.then((fn) => fn());
      unlistenFailed.then((fn) => fn());
      unlistenProgress.then((fn) => fn());
      unlistenTunnelFailed.then((fn) => fn());
      unlistenTunnelRestarting.then((fn) => fn());
      clearInterval(interval);
    };
  }, [refreshStatuses]);

  // Load model groups when models tab opens
  useEffect(() => {
    if (tab === "models" && browseGroups.length === 0) {
      invoke<ModelGroup[]>("browse_models")
        .then(setBrowseGroups)
        .catch((e) => setLastEvent(`Не удалось загрузить список моделей: ${e}`));
    }
  }, [tab, browseGroups.length]);

  const run = async (command: string, onError?: string) => {
    setLoading(true);
    try {
      const result = await invoke<string>(command);
      setLastEvent(result);
      refreshStatuses();
    } catch (error) {
      setLastEvent(onError ? `${onError}: ${error}` : `Ошибка: ${error}`);
    } finally {
      setLoading(false);
    }
  };

  const handleSearch = async () => {
    if (!searchQuery.trim()) {
      setSearchResults(null);
      return;
    }
    setLoading(true);
    try {
      const results = await invoke<ModelInfo[]>("search_models", { query: searchQuery });
      setSearchResults(results);
    } catch (error) {
      setLastEvent(`Поиск не удался: ${error}`);
    } finally {
      setLoading(false);
    }
  };

  const handleDownload = async (modelId: string) => {
    setLoading(true);
    setLastEvent(`Скачивание ${modelId}...`);
    try {
      await invoke("download_model", { modelId });
      setLastEvent(`Модель ${modelId} скачана`);
      const models = await invoke<string[]>("list_local_models");
      setLocalModels(models);
    } catch (error) {
      setLastEvent(`Скачивание не удалось: ${error}`);
    } finally {
      setLoading(false);
      setDownloadProgress(null);
    }
  };

  const handleSelectModel = async (modelId: string) => {
    try {
      await invoke("select_model", { modelId });
      setSelectedModel(modelId);
      setLastEvent(`Выбрана модель: ${modelId}`);
    } catch (error) {
      setLastEvent(`Не удалось выбрать модель: ${error}`);
    }
  };

  const handleCheckUpdate = async () => {
    setCheckingUpdate(true);
    setLastEvent("Проверка обновлений...");
    try {
      const result = await invoke<string | null>("check_update");
      setLastEvent(result ?? "Установлена последняя версия");
    } catch (error) {
      setLastEvent(`Проверка обновлений не удалась: ${error}`);
    } finally {
      setCheckingUpdate(false);
    }
  };

  const handleSaveSettings = async () => {
    try {
      await invoke("save_settings", {
        settings: {
          ...settings,
          tunnel: {
            ssh_host: tunnel.ssh_host,
            ssh_port: tunnel.ssh_port,
            remote_spec: tunnel.remote_spec,
            keepalive_secs: tunnel.keepalive_secs,
          },
        },
      });
      setTab("server");
      setLastEvent("Настройки сохранены. Дальше: вкладка «Сервер» → «Запустить».");
    } catch (error) {
      setLastEvent(`Не удалось сохранить: ${error}`);
    }
  };

  const handlePickSshHost = async () => {
    try {
      const hosts = await invoke<SshHost[]>("list_ssh_hosts");
      setSshHosts(hosts);
      if (hosts.length === 0) {
        setLastEvent("В ~/.ssh/config нет хостов, заполните вручную");
      }
    } catch (error) {
      setLastEvent(`Не удалось прочитать ssh config: ${error}`);
    }
  };

  const basaltRunning = basaltStatus.status === "online" || basaltStatus.status === "offline";
  const basaltOnline = basaltStatus.status === "online";

  const statusBadge = (status: string, running: boolean) => {
    if (!running) return <Badge variant="danger">Оффлайн</Badge>;
    return status === "online"
      ? <Badge variant="success">Онлайн</Badge>
      : <Badge variant="danger">Сервер не отвечает</Badge>;
  };

  return (
    <div className="flex flex-col h-screen overflow-hidden">
      {/* Header: fixed */}
      <header className="flex items-center justify-between gap-2 px-4 py-3 border-b border-edge shrink-0">
        <h1 className="text-lg font-semibold tracking-tight">Basalt Manager</h1>
        <div className="flex items-center gap-2">
          <Button
            variant="ghost"
            size="icon"
            aria-label="Проверить обновления"
            onClick={handleCheckUpdate}
            disabled={checkingUpdate}
          >
            <ArrowUpCircle className="h-4 w-4" aria-hidden="true" />
          </Button>
          <Button
            variant={tab === "settings" ? "secondary" : "ghost"}
            size="icon"
            aria-label="Настройки"
            onClick={() => setTab(tab === "settings" ? "server" : "settings")}
          >
            <Settings className="h-4 w-4" aria-hidden="true" />
          </Button>
        </div>
      </header>

      {/* Event toast */}
      {lastEvent && (
        <div
          role="status"
          className="flex items-start gap-2 mx-4 mt-3 rounded-md border border-edge bg-raised px-3 py-2 text-sm text-ink shrink-0"
        >
          <AlertCircle className="h-4 w-4 mt-0.5 shrink-0 text-warning" aria-hidden="true" />
          <span className="flex-1">{lastEvent}</span>
          <Button variant="ghost" size="icon" aria-label="Скрыть уведомление" onClick={() => setLastEvent(null)}>
            <Square className="h-3 w-3" aria-hidden="true" />
          </Button>
        </div>
      )}

      {/* Tabs */}
      <nav className="flex gap-1 px-4 pt-3 shrink-0" role="tablist">
        {([
          ["server", "Сервер", Server],
          ["models", "Модели", Cpu],
        ] as [Tab, string, typeof Server][]).map(([id, label, Icon]) => (
          <button
            key={id}
            role="tab"
            aria-selected={tab === id}
            onClick={() => setTab(id)}
            className={`flex items-center gap-1.5 rounded-md px-3 py-1.5 text-sm ${
              tab === id ? "bg-accent/15 text-ink font-medium" : "text-muted hover:text-ink"
            }`}
          >
            <Icon className="h-4 w-4" aria-hidden="true" />
            {label}
          </button>
        ))}
      </nav>

      {/* Content: only this scrolls */}
      <main className="flex-1 overflow-y-auto px-4 py-4 min-h-0">
        {tab === "server" && (
          <div className="flex flex-col gap-4">
            <section className="rounded-lg border border-edge p-4 flex flex-col gap-3">
              <div className="flex items-center justify-between">
                <div>
                  <h2 className="font-medium">Basalt Server</h2>
                  <p className="text-sm text-muted">
                    {basaltRunning
                      ? `${basaltOnline ? "Отвечает" : "Не отвечает на health check"}${basaltStatus.uptime ? ` · ${formatUptime(basaltStatus.uptime)}` : ""}`
                      : "Остановлен"}
                  </p>
                </div>
                {statusBadge(basaltStatus.status, basaltRunning)}
              </div>
              {basaltRunning ? (
                <Button onClick={() => run("stop_basalt")} disabled={loading} variant="destructive" className="self-start">
                  <Square className="h-4 w-4" aria-hidden="true" />
                  Остановить
                </Button>
              ) : (
                <Button onClick={() => run("start_basalt")} disabled={loading} className="self-start">
                  <Play className="h-4 w-4" aria-hidden="true" />
                  Запустить
                </Button>
              )}
            </section>

            <section className="rounded-lg border border-edge p-4 flex flex-col gap-3">
              <div className="flex items-center justify-between">
                <div>
                  <h2 className="font-medium">Туннель</h2>
                  <p className="text-sm text-muted">
                    {tunnelStatus.status === "running"
                      ? `Активен · ${formatUptime(tunnelStatus.uptime || 0)}`
                      : "Не запущен"}
                  </p>
                </div>
                {tunnelStatus.status === "running"
                  ? <Button onClick={() => run("stop_tunnel")} disabled={loading} variant="destructive">
                      <Square className="h-4 w-4" aria-hidden="true" />
                      Остановить
                    </Button>
                  : <Button onClick={() => run("start_tunnel", "Не удалось запустить туннель")} disabled={loading}>
                      <Play className="h-4 w-4" aria-hidden="true" />
                      Запустить
                    </Button>}
              </div>
              {tunnelStatus.status !== "running" && !tunnel.ssh_host && (
                <p className="text-sm text-muted">
                  SSH-хост не настроен. Укажите его во вкладке «Настройки».
                </p>
              )}
              {tunnelStatus.status !== "running" && tunnel.ssh_host && (
                <p className="text-sm text-muted">
                  Приложение видит только туннели, запущенные им. Ваш внешний туннель (через скрипт) здесь не отображается.
                </p>
              )}
            </section>
          </div>
        )}

        {tab === "models" && (
          <div className="flex flex-col gap-4">
            {/* Search */}
            <div className="flex gap-2">
              <input
                type="text"
                placeholder="Поиск (qwen, llama...)"
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                onKeyDown={(e) => e.key === "Enter" && handleSearch()}
                className="flex-1 min-w-0 rounded-md border border-edge bg-sunken px-3 py-2 text-sm text-ink placeholder:text-muted focus:outline-none focus:ring-2 focus:ring-accent"
              />
              <Button onClick={handleSearch} disabled={loading} aria-label="Искать">
                <Search className="h-4 w-4" aria-hidden="true" />
              </Button>
            </div>

            {/* Download progress */}
            {downloadProgress && (
              <div className="rounded-md border border-edge bg-sunken p-3">
                <p className="text-sm font-medium mb-2">
                  Скачивание: {downloadProgress.percent.toFixed(1)}%
                </p>
                <div className="w-full bg-edge rounded-full h-2">
                  <div className="bg-accent h-2 rounded-full transition-all" style={{ width: `${downloadProgress.percent}%` }} />
                </div>
                <p className="text-xs text-muted mt-1">
                  {formatBytes(downloadProgress.downloaded)} / {formatBytes(downloadProgress.total)}
                </p>
              </div>
            )}

            {/* Search results OR grouped browse */}
            {searchResults !== null ? (
              <div className="flex flex-col gap-2">
                <p className="text-sm font-medium text-muted">
                  {searchResults.length > 0 ? `Найдено: ${searchResults.length}` : "Ничего не найдено"}
                </p>
                {searchResults.map((model) => (
                  <ModelRow key={model.id} model={model} onDownload={handleDownload} disabled={loading} />
                ))}
              </div>
            ) : (
              <>
                {browseGroups.length === 0 ? (
                  <p className="text-sm text-muted py-4 text-center">Загрузка списка моделей...</p>
                ) : (
                  <div className="flex flex-col gap-2">
                    {browseGroups.map((group) => (
                      <div key={group.family} className="rounded-md border border-edge">
                        <button
                          className="w-full flex items-center justify-between px-3 py-2.5 text-left hover:bg-raised"
                          onClick={() => setExpandedGroup(expandedGroup === group.family ? null : group.family)}
                          aria-expanded={expandedGroup === group.family}
                        >
                          <div className="min-w-0">
                            <p className="text-sm font-medium truncate">{group.family}</p>
                            <p className="text-xs text-muted">
                              {group.models.length} вариантов · {group.downloads.toLocaleString()} загрузок
                            </p>
                          </div>
                          <span className="text-muted text-xs shrink-0 ml-2">
                            {expandedGroup === group.family ? "Свернуть" : "Развернуть"}
                          </span>
                        </button>
                        {expandedGroup === group.family && (
                          <div className="border-t border-edge flex flex-col gap-1.5 p-2">
                            {group.models.map((model) => (
                              <ModelRow key={model.id} model={model} onDownload={handleDownload} disabled={loading} compact />
                            ))}
                          </div>
                        )}
                      </div>
                    ))}
                  </div>
                )}
              </>
            )}

            {/* Local models */}
            {localModels.length > 0 && (
              <div className="flex flex-col gap-2 pt-2 border-t border-edge">
                <div className="flex items-center gap-2">
                  <HardDrive className="h-4 w-4 text-muted" aria-hidden="true" />
                  <p className="text-sm font-medium">Локальные модели:</p>
                </div>
                {localModels.map((model) => (
                  <div
                    key={model}
                    className={`flex items-center justify-between rounded-md border p-2.5 ${
                      selectedModel === model ? "border-accent bg-accent/10" : "border-edge bg-sunken"
                    }`}
                  >
                    <span className="text-sm truncate flex-1 min-w-0">{model}</span>
                    {selectedModel === model ? (
                      <Badge variant="success">Выбрана</Badge>
                    ) : (
                      <Button size="sm" onClick={() => handleSelectModel(model)}>Выбрать</Button>
                    )}
                  </div>
                ))}
              </div>
            )}
          </div>
        )}

        {tab === "settings" && (
          <div className="flex flex-col gap-4">
            <section className="rounded-lg border border-edge p-4 flex flex-col gap-3">
              <h2 className="font-medium">Basalt</h2>
              <label className="flex flex-col gap-1 text-sm">
                <span className="text-muted">Путь к исполняемому файлу</span>
                <div className="flex gap-2">
                  <input
                    type="text"
                    value={settings.basalt_path || ""}
                    onChange={(e) => setSettings({ ...settings, basalt_path: e.target.value })}
                    placeholder="basalt-server"
                    className="flex-1 min-w-0 rounded-md border border-edge bg-sunken px-3 py-2 text-sm text-ink focus:outline-none focus:ring-2 focus:ring-accent"
                  />
                </div>
              </label>
              <label className="flex flex-col gap-1 text-sm">
                <span className="text-muted">Папка с конфигом Basalt (рабочая директория)</span>
                <div className="flex gap-2">
                  <input
                    type="text"
                    value={settings.basalt_config_dir || ""}
                    onChange={(e) => setSettings({ ...settings, basalt_config_dir: e.target.value })}
                    placeholder="C:\path\to\basalt"
                    className="flex-1 min-w-0 rounded-md border border-edge bg-sunken px-3 py-2 text-sm text-ink focus:outline-none focus:ring-2 focus:ring-accent"
                  />
                  <Button
                    variant="secondary"
                    size="icon"
                    aria-label="Выбрать папку"
                    onClick={async () => {
                      const { open } = await import("@tauri-apps/plugin-dialog");
                      const dir = await open({ directory: true });
                      if (dir) setSettings({ ...settings, basalt_config_dir: dir as string });
                    }}
                  >
                    <FolderOpen className="h-4 w-4" aria-hidden="true" />
                  </Button>
                </div>
              </label>
              <label className="flex flex-col gap-1 text-sm">
                <span className="text-muted">URL health check</span>
                <input
                  type="text"
                  value={settings.basalt_url || "http://127.0.0.1:8080/health"}
                  onChange={(e) => setSettings({ ...settings, basalt_url: e.target.value })}
                  className="rounded-md border border-edge bg-sunken px-3 py-2 text-sm text-ink focus:outline-none focus:ring-2 focus:ring-accent"
                />
              </label>
            </section>

            <section className="rounded-lg border border-edge p-4 flex flex-col gap-3">
              <h2 className="font-medium flex items-center gap-2">
                <Network className="h-4 w-4 text-muted" aria-hidden="true" />
                Reverse SSH туннель
              </h2>
              <p className="text-sm text-muted">
                Формат remote spec: <code className="text-xs bg-sunken rounded px-1">172.19.0.1:8090:127.0.0.1:8080</code> (удалённый порт:локальный адрес)
              </p>
              <label className="flex flex-col gap-1 text-sm">
                <span className="text-muted">Хосты из ~/.ssh/config</span>
                <div className="flex gap-2">
                  <select
                    value=""
                    onChange={async (e) => {
                      const h = sshHosts.find((x) => x.name === e.target.value);
                      if (h) {
                        setTunnel({
                          ...tunnel,
                          ssh_host: h.user ? `${h.user}@${h.host || h.name}` : (h.host || h.name),
                          ssh_port: h.port || tunnel.ssh_port,
                        });
                      }
                    }}
                    className="flex-1 min-w-0 rounded-md border border-edge bg-sunken px-3 py-2 text-sm text-ink focus:outline-none focus:ring-2 focus:ring-accent"
                  >
                    <option value="">Выбрать хост...</option>
                    {sshHosts.map((h) => (
                      <option key={h.name} value={h.name}>{h.name}</option>
                    ))}
                  </select>
                  <Button variant="secondary" onClick={handlePickSshHost} aria-label="Обновить список хостов">
                    <Search className="h-4 w-4" aria-hidden="true" />
                  </Button>
                </div>
              </label>
              <div className="grid grid-cols-3 gap-2">
                <label className="flex flex-col gap-1 text-sm col-span-2">
                  <span className="text-muted">SSH хост (user@host)</span>
                  <input
                    type="text"
                    value={tunnel.ssh_host}
                    onChange={(e) => setTunnel({ ...tunnel, ssh_host: e.target.value })}
                    placeholder="root@167.99.134.201"
                    className="rounded-md border border-edge bg-sunken px-3 py-2 text-sm text-ink focus:outline-none focus:ring-2 focus:ring-accent"
                  />
                </label>
                <label className="flex flex-col gap-1 text-sm">
                  <span className="text-muted">Порт</span>
                  <input
                    type="number"
                    value={tunnel.ssh_port}
                    onChange={(e) => setTunnel({ ...tunnel, ssh_port: parseInt(e.target.value) || 22 })}
                    className="rounded-md border border-edge bg-sunken px-3 py-2 text-sm text-ink focus:outline-none focus:ring-2 focus:ring-accent"
                  />
                </label>
              </div>
              <label className="flex flex-col gap-1 text-sm">
                <span className="text-muted">Remote spec (-R)</span>
                <input
                  type="text"
                  value={tunnel.remote_spec}
                  onChange={(e) => setTunnel({ ...tunnel, remote_spec: e.target.value })}
                  placeholder="172.19.0.1:8090:127.0.0.1:8080"
                  className="rounded-md border border-edge bg-sunken px-3 py-2 text-sm text-ink focus:outline-none focus:ring-2 focus:ring-accent"
                />
              </label>
            </section>

            <Button onClick={handleSaveSettings} className="self-start">
              Сохранить настройки
            </Button>
          </div>
        )}
      </main>
    </div>
  );
}

function ModelRow({ model, onDownload, disabled, compact }: {
  model: ModelInfo;
  onDownload: (id: string) => void;
  disabled: boolean;
  compact?: boolean;
}) {
  return (
    <div className={`flex items-center justify-between gap-2 ${compact ? "px-2" : ""} rounded-md border border-edge bg-sunken ${compact ? "p-2" : "p-3"}`}>
      <div className="flex-1 min-w-0">
        <p className="text-sm font-medium truncate">{model.id}</p>
        <p className="text-xs text-muted">{model.downloads.toLocaleString()} загрузок</p>
      </div>
      <Button size="sm" variant="secondary" onClick={() => onDownload(model.id)} disabled={disabled} aria-label={`Скачать ${model.id}`}>
        <Download className="h-4 w-4" aria-hidden="true" />
      </Button>
    </div>
  );
}

export default App;