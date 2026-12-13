import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import { Separator } from "@/components/ui/separator";
import { Play, Square, AlertCircle, CheckCircle2, Clock, RefreshCw, Search, Download, HardDrive, Cpu, ArrowUpCircle } from "lucide-react";

interface StatusInfo {
  status: "running" | "stopped";
  uptime?: number;
}

interface ModelInfo {
  id: string;
  name: string;
  downloads: number;
  likes: number;
  pipeline_tag?: string;
}

interface DownloadProgress {
  model_id: string;
  downloaded: number;
  total: number;
  percent: number;
}

function parseStatus(statusStr: string): StatusInfo {
  if (statusStr.startsWith("running:")) {
    const seconds = parseInt(statusStr.split(":")[1]);
    return { status: "running", uptime: seconds };
  }
  return { status: "stopped" };
}

function formatUptime(seconds: number): string {
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor((seconds % 3600) / 60);
  const secs = seconds % 60;

  if (hours > 0) return `${hours}ч ${minutes}м ${secs}с`;
  if (minutes > 0) return `${minutes}м ${secs}с`;
  return `${secs}с`;
}

function formatBytes(bytes: number): string {
  if (bytes === 0) return "0 B";
  const k = 1024;
  const sizes = ["B", "KB", "MB", "GB"];
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  return `${parseFloat((bytes / Math.pow(k, i)).toFixed(1))} ${sizes[i]}`;
}

function App() {
  const [basaltStatus, setBasaltStatus] = useState<StatusInfo>({ status: "stopped" });
  const [tunnelStatus, setTunnelStatus] = useState<StatusInfo>({ status: "stopped" });
  const [loading, setLoading] = useState(false);
  const [lastEvent, setLastEvent] = useState<string | null>(null);

  // Model management state
  const [searchQuery, setSearchQuery] = useState("");
  const [searchResults, setSearchResults] = useState<ModelInfo[]>([]);
  const [localModels, setLocalModels] = useState<string[]>([]);
  const [selectedModel, setSelectedModel] = useState<string | null>(null);
  const [downloadProgress, setDownloadProgress] = useState<DownloadProgress | null>(null);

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

    const poll = async () => {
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
    };
    poll();
    const interval = setInterval(poll, 2000);

    // Load local models and selected model
    invoke<string[]>("list_local_models")
      .then(setLocalModels)
      .catch(console.error);
    invoke<string | null>("get_selected_model")
      .then(setSelectedModel)
      .catch(console.error);

    return () => {
      unlistenCrash.then((fn) => fn());
      unlistenRestarted.then((fn) => fn());
      unlistenFailed.then((fn) => fn());
      unlistenProgress.then((fn) => fn());
      clearInterval(interval);
    };
  }, []);

  const run = async (command: string, onError?: string) => {
    setLoading(true);
    try {
      await invoke(command);
    } catch (error) {
      setLastEvent(onError ? `${onError}: ${error}` : `Ошибка: ${error}`);
    } finally {
      setLoading(false);
    }
  };

  const handleSearch = async () => {
    if (!searchQuery.trim()) return;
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

  const [checkingUpdate, setCheckingUpdate] = useState(false);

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

  const basaltRunning = basaltStatus.status === "running";

  return (
    <div className="min-h-screen p-6 flex flex-col gap-6 max-w-md mx-auto">
      <header className="flex items-center justify-between">
        <h1 className="text-2xl font-bold tracking-tight">Basalt Manager</h1>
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
          <Badge variant={basaltRunning ? "success" : "danger"}>
            {basaltRunning ? "Онлайн" : "Оффлайн"}
          </Badge>
        </div>
      </header>

      {lastEvent && (
        <div
          role="status"
          className="flex items-start gap-2 rounded-md border border-edge bg-raised px-4 py-3 text-sm text-ink"
        >
          <AlertCircle className="h-4 w-4 mt-0.5 shrink-0 text-warning" aria-hidden="true" />
          <span className="flex-1">{lastEvent}</span>
          <Button
            variant="ghost"
            size="icon"
            aria-label="Скрыть уведомление"
            onClick={() => setLastEvent(null)}
          >
            <Square className="h-4 w-4" aria-hidden="true" />
          </Button>
        </div>
      )}

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            {basaltRunning ? (
              <CheckCircle2 className="h-5 w-5 text-success" aria-hidden="true" />
            ) : (
              <AlertCircle className="h-5 w-5 text-error" aria-hidden="true" />
            )}
            Basalt Server
          </CardTitle>
          <CardDescription>
            {basaltRunning
              ? `Работает ${formatUptime(basaltStatus.uptime || 0)}`
              : "Сервер остановлен"}
          </CardDescription>
        </CardHeader>
        <CardContent className="flex flex-col gap-4">
          {basaltRunning ? (
            <Button onClick={() => run("stop_basalt")} disabled={loading} variant="destructive">
              <Square className="h-4 w-4" aria-hidden="true" />
              Остановить
            </Button>
          ) : (
            <Button onClick={() => run("start_basalt", "Не удалось запустить")} disabled={loading}>
              <Play className="h-4 w-4" aria-hidden="true" />
              Запустить
            </Button>
          )}

          {basaltRunning && (
            <div className="flex items-center gap-2 text-sm text-muted">
              <Clock className="h-4 w-4" aria-hidden="true" />
              <span>Аптайм: {formatUptime(basaltStatus.uptime || 0)}</span>
            </div>
          )}
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            {tunnelStatus.status === "running" ? (
              <CheckCircle2 className="h-5 w-5 text-success" aria-hidden="true" />
            ) : (
              <AlertCircle className="h-5 w-5 text-error" aria-hidden="true" />
            )}
            9Router Tunnel
          </CardTitle>
          <CardDescription>
            {tunnelStatus.status === "running"
              ? `Туннель активен ${formatUptime(tunnelStatus.uptime || 0)}`
              : "Туннель не запущен"}
          </CardDescription>
        </CardHeader>
        <CardContent className="flex flex-col gap-4">
          {tunnelStatus.status === "stopped" ? (
            <Button onClick={() => run("start_tunnel", "Не удалось запустить туннель")} disabled={loading}>
              <Play className="h-4 w-4" aria-hidden="true" />
              Запустить
            </Button>
          ) : (
            <Button onClick={() => run("stop_tunnel")} disabled={loading} variant="destructive">
              <Square className="h-4 w-4" aria-hidden="true" />
              Остановить
            </Button>
          )}

          {tunnelStatus.status === "running" && (
            <div className="flex items-center gap-2 text-sm text-muted">
              <Clock className="h-4 w-4" aria-hidden="true" />
              <span>Аптайм: {formatUptime(tunnelStatus.uptime || 0)}</span>
            </div>
          )}
        </CardContent>
      </Card>

      <Separator />

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <Cpu className="h-5 w-5 text-info" aria-hidden="true" />
            Модели
          </CardTitle>
          <CardDescription>
            {selectedModel ? `Выбрана: ${selectedModel}` : "Модель не выбрана"}
          </CardDescription>
        </CardHeader>
        <CardContent className="flex flex-col gap-4">
          <div className="flex gap-2">
            <input
              type="text"
              placeholder="Поиск моделей (qwen, llama...)"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              onKeyPress={(e) => e.key === "Enter" && handleSearch()}
              className="flex-1 rounded-md border border-edge bg-sunken px-3 py-2 text-sm text-ink placeholder:text-muted focus:outline-none focus:ring-2 focus:ring-accent"
            />
            <Button onClick={handleSearch} disabled={loading || !searchQuery.trim()}>
              <Search className="h-4 w-4" aria-hidden="true" />
            </Button>
          </div>

          {searchResults.length > 0 && (
            <div className="flex flex-col gap-2">
              <p className="text-sm font-medium text-muted">Результаты поиска:</p>
              {searchResults.map((model) => (
                <div
                  key={model.id}
                  className="flex items-center justify-between rounded-md border border-edge bg-sunken p-3"
                >
                  <div className="flex-1 min-w-0">
                    <p className="text-sm font-medium truncate">{model.name}</p>
                    <p className="text-xs text-muted">
                      {model.downloads.toLocaleString()} загрузок · {model.likes} лайков
                    </p>
                  </div>
                  <Button
                    size="sm"
                    variant="secondary"
                    onClick={() => handleDownload(model.id)}
                    disabled={loading}
                  >
                    <Download className="h-4 w-4" aria-hidden="true" />
                  </Button>
                </div>
              ))}
            </div>
          )}

          {downloadProgress && (
            <div className="rounded-md border border-edge bg-sunken p-3">
              <p className="text-sm font-medium mb-2">
                Скачивание: {downloadProgress.percent.toFixed(1)}%
              </p>
              <div className="w-full bg-edge rounded-full h-2">
                <div
                  className="bg-accent h-2 rounded-full transition-all"
                  style={{ width: `${downloadProgress.percent}%` }}
                />
              </div>
              <p className="text-xs text-muted mt-1">
                {formatBytes(downloadProgress.downloaded)} / {formatBytes(downloadProgress.total)}
              </p>
            </div>
          )}

          {localModels.length > 0 && (
            <div className="flex flex-col gap-2">
              <div className="flex items-center gap-2">
                <HardDrive className="h-4 w-4 text-muted" aria-hidden="true" />
                <p className="text-sm font-medium">Локальные модели:</p>
              </div>
              {localModels.map((model) => (
                <div
                  key={model}
                  className={`flex items-center justify-between rounded-md border p-3 ${
                    selectedModel === model
                      ? "border-accent bg-accent/10"
                      : "border-edge bg-sunken"
                  }`}
                >
                  <span className="text-sm truncate flex-1">{model}</span>
                  {selectedModel === model ? (
                    <Badge variant="success">Выбрана</Badge>
                  ) : (
                    <Button size="sm" onClick={() => handleSelectModel(model)}>
                      Выбрать
                    </Button>
                  )}
                </div>
              ))}
            </div>
          )}
        </CardContent>
      </Card>

      <Separator />

      <footer className="flex items-center justify-center gap-2 text-sm text-muted">
        <RefreshCw className="h-4 w-4" aria-hidden="true" />
        <span>При падении Basalt перезапустится автоматически</span>
      </footer>
    </div>
  );
}

export default App;