import { useState, useEffect, useCallback, useRef, useMemo } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Button } from "@/components/ui/button";
import { Badge } from "@/components/ui/badge";
import { Input } from "@/components/ui/input";
import { Listbox } from "@/components/ui/listbox";
import { Tooltip } from "@/components/ui/tooltip";
import { humanError } from "@/lib/utils";
import {
  parseTunnelState,
  parseTunnelList,
  parseServerInfo,
  deriveTunnelUi,
  deriveServerUi,
  serverHealth,
  shouldApplyStatusSeq,
  formatTunnelRestarting,
  formatTunnelRestartFailed,
  formatTunnelState,
  formatUptime,
  DEFAULT_TUNNEL_STATE,
  DEFAULT_SERVER_INFO,
  type TunnelState,
  type ListedTunnel,
  type ServerInfo,
} from "@/lib/status";
import {
  mergeLogLines,
  maxLogSeq,
  formatLogLine,
  formatLogsForCopy,
  type LogLine,
} from "@/lib/logs";
import {
  SETTINGS_GROUPS,
  settingsFieldDomId,
  buildSettingsValues,
  computeGroupDirty,
  overallDirty,
  groupErrors,
  firstErrorGroup,
  validateSettingsForm,
  type SettingsGroupId,
  type SettingsField,
  type SettingsErrors,
  type SettingsValues,
} from "@/lib/settingsGroups";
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
  Play, Square, AlertCircle, Search, Download, Send,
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

interface LlmfitSystem {
  total_ram_gb?: number;
  available_ram_gb?: number;
  cpu_cores?: number;
  cpu_name?: string;
  has_gpu?: boolean;
  gpu_vram_gb?: number;
  gpu_name?: string;
  gpu_count?: number;
  unified_memory?: boolean;
  backend?: string;
}

interface LlmfitModel {
  name: string;
  provider?: string;
  parameter_count?: string;
  params_b?: number;
  context_length?: number;
  usable_context?: number;
  fit_level?: string;
  fit_label?: string;
  run_mode_label?: string;
  score?: number;
  estimated_tps?: number;
  runtime_label?: string;
  best_quant?: string;
  disk_size_gb?: number;
  format?: string;
  is_moe?: boolean;
  memory_required_gb?: number;
  memory_available_gb?: number;
  total_memory_gb?: number;
  utilization_pct?: number;
  notes?: string[];
  use_case?: string;
}

interface LlmfitRecommendResponse {
  system?: LlmfitSystem;
  models?: LlmfitModel[];
}

const LLMFIT_USE_CASES: { value: string; label: string }[] = [
  { value: "", label: "Все" },
  { value: "general", label: "Общие" },
  { value: "coding", label: "Кодинг" },
  { value: "reasoning", label: "Рассуждения" },
  { value: "chat", label: "Чат" },
  { value: "multimodal", label: "Мультимодальные" },
  { value: "embedding", label: "Эмбеддинги" },
];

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

interface ToastState {
  key: string | null;
  text: string;
  count: number;
  expiresAt: number;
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
  autostart: boolean;
}

interface AppSettings {
  basalt_path?: string;
  basalt_config_dir?: string;
  basalt_config_file?: string;
  basalt_env_path?: string;
  basalt_url?: string;
  basalt_extra_args?: string;
  basalt_autostart?: boolean;
  autostart_with_windows?: boolean;
  models_dir?: string;
  tunnel?: Partial<TunnelSettings>;
  tunnels?: unknown[];
  selected_model?: string;
  has_api_key?: boolean;
  migration_error?: string | null;
}

interface SaveSettingsResult {
  has_api_key: boolean;
  basalt_extra_args: string;
}

interface BugReportResult {
  mode: "issue" | "browser";
  issue_url: string | null;
  github_url: string;
  opened: boolean;
  open_error?: string | null;
  file: string | null;
  file_error?: string | null;
  markdown: string;
}

function buildLaunchConfig(settings: AppSettings, apiKeyInput: string) {
  return {
    basalt_path: settings.basalt_path,
    basalt_config_dir: settings.basalt_config_dir,
    basalt_config_file: settings.basalt_config_file,
    basalt_env_path: settings.basalt_env_path,
    basalt_url: settings.basalt_url,
    basalt_extra_args: settings.basalt_extra_args,
    models_dir: settings.models_dir,
    ...(apiKeyInput ? { basalt_api_key: apiKeyInput } : {}),
  };
}

type Tab = "server" | "models" | "settings";

function formatBytes(bytes: number): string {
  if (bytes === 0) return "0 B";
  const k = 1024;
  const sizes = ["B", "KB", "MB", "GB"];
  const i = Math.floor(Math.log(Math.max(bytes, 1)) / Math.log(k));
  return `${parseFloat((bytes / Math.pow(k, i)).toFixed(1))} ${sizes[Math.min(i, sizes.length - 1)]}`;
}

const modelWeightsCache = new Map<string, Promise<string | null>>();

function formatModelWeights(files: ModelFile[]): string | null {
  const sizes = files.map((f) => f.size_bytes).filter((n) => n > 0);
  if (sizes.length === 0) return null;
  const min = Math.min(...sizes);
  const max = Math.max(...sizes);
  return min === max
    ? `Веса: ${formatBytes(min)}`
    : `Веса: от ${formatBytes(min)} до ${formatBytes(max)}`;
}

function loadModelWeights(modelId: string): Promise<string | null> {
  let pending = modelWeightsCache.get(modelId);
  if (!pending) {
    pending = invoke<ModelFile[]>("list_model_files", { modelId })
      .then((files) => formatModelWeights(Array.isArray(files) ? files : []))
      .catch(() => {
        modelWeightsCache.delete(modelId);
        return null;
      });
    modelWeightsCache.set(modelId, pending);
  }
  return pending;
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
  autostart: false,
};

function modelStem(name: string): string {
  const base = name.replace(/\.basalt$/i, "");
  return base.split("/").pop() || base;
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

function useModalFocusTrap(
  open: boolean,
  dialogRef: { current: HTMLDivElement | null },
  onClose: () => void,
) {
  useEffect(() => {
    if (!open) return;
    const dialog = dialogRef.current;
    const getFocusable = () => {
      if (!dialog) return [] as HTMLElement[];
      return Array.from(
        dialog.querySelectorAll<HTMLElement>(
          'button:not([disabled]), [href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
        ),
      );
    };
    const raf = requestAnimationFrame(() => {
      const list = getFocusable();
      (list[0] ?? dialog)?.focus();
    });
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        onClose();
        return;
      }
      if (e.key !== "Tab") return;
      const list = getFocusable();
      if (list.length === 0) {
        e.preventDefault();
        dialog?.focus();
        return;
      }
      const first = list[0];
      const last = list[list.length - 1];
      const active = document.activeElement;
      if (e.shiftKey) {
        if (active === first || !dialog?.contains(active)) {
          e.preventDefault();
          last.focus();
        }
      } else if (active === last || !dialog?.contains(active)) {
        e.preventDefault();
        first.focus();
      }
    };
    document.addEventListener("keydown", onKeyDown);
    return () => {
      cancelAnimationFrame(raf);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [open, dialogRef, onClose]);
}

function App() {
  const [tab, setTab] = useState<Tab>("server");
  const [serverInfo, setServerInfo] = useState<ServerInfo>(DEFAULT_SERVER_INFO);
  const [tunnelState, setTunnelState] = useState<TunnelState>(DEFAULT_TUNNEL_STATE);
  const [tunnelList, setTunnelList] = useState<ListedTunnel[] | null>(null);
  const [tunnelScanError, setTunnelScanError] = useState<string | null>(null);
  const [tunnelListError, setTunnelListError] = useState<string | null>(null);
  const [serverInfoLoaded, setServerInfoLoaded] = useState(false);
  const [pollError, setPollError] = useState<string | null>(null);
  const [tunnelStarting, setTunnelStarting] = useState(false);
  const [toast, setToast] = useState<ToastState | null>(null);

  // Per-action busy states (F-9.1)
  const [busyBasaltStart, setBusyBasaltStart] = useState(false);
  const [busyBasaltStop, setBusyBasaltStop] = useState(false);
  const [busyTunnelStart, setBusyTunnelStart] = useState(false);
  const pendingTunnelStopRef = useRef(false);
  const [busyTunnelStop, setBusyTunnelStop] = useState(false);
  const [busyAdoptPid, setBusyAdoptPid] = useState<number | null>(null);
  const [busyManagedId, setBusyManagedId] = useState<number | null>(null);
  const [busyManagedAction, setBusyManagedAction] = useState<"start" | "stop" | "remove" | null>(null);
  const [busyTunnelAutostartId, setBusyTunnelAutostartId] = useState<number | null>(null);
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

  // Toast auto-hide (F-4.4) with optional key-based repeat counter.
  const toastTimerRef = useRef<ReturnType<typeof setTimeout>>();
  const showEvent = useCallback((msg: string, opts?: { key?: string }) => {
    const key = opts?.key ?? null;
    setToast((prev) => {
      const same = key !== null && prev !== null && prev.key === key;
      return {
        key,
        text: same ? prev.text : msg,
        count: same ? prev.count + 1 : 1,
        expiresAt: Date.now() + 5000,
      };
    });
    if (toastTimerRef.current) clearTimeout(toastTimerRef.current);
    toastTimerRef.current = setTimeout(() => setToast(null), 5000);
  }, []);

  // Health transition tracking: one toast per online -> offline transition.
  const prevHealthRef = useRef<"online" | "offline" | null>(null);
  const basaltUrlRef = useRef("http://127.0.0.1:8080/health");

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

  // Process logs (REQ-basalt-020): always polling; the drawer shows them from any tab.
  const [logLines, setLogLines] = useState<LogLine[]>([]);
  const [logsOpen, setLogsOpen] = useState(false);
  const [logLoading, setLogLoading] = useState(true);
  const [logError, setLogError] = useState<string | null>(null);
  const logLastSeqRef = useRef<number | null>(null);
  const logPollBusyRef = useRef(false);
  const logContainerRef = useRef<HTMLDivElement>(null);
  const logAtBottomRef = useRef(true);
  const logsButtonRef = useRef<HTMLButtonElement>(null);
  const logsDialogRef = useRef<HTMLDivElement>(null);

  // Bug report (REQ-basalt-023): logs + settings + status to GitHub Issues.
  const [bugOpen, setBugOpen] = useState(false);
  const [bugComment, setBugComment] = useState("");
  const [bugBusy, setBugBusy] = useState(false);
  const [bugError, setBugError] = useState<string | null>(null);
  const [bugResult, setBugResult] = useState<BugReportResult | null>(null);
  const [bugCopied, setBugCopied] = useState<boolean | null>(null);
  const bugButtonRef = useRef<HTMLButtonElement>(null);
  const bugDialogRef = useRef<HTMLDivElement>(null);

  // Settings
  const [settings, setSettings] = useState<AppSettings>({});
  const [settingsLoaded, setSettingsLoaded] = useState(false);
  const [settingsError, setSettingsError] = useState<string | null>(null);
  const [tunnel, setTunnel] = useState<TunnelSettings>(DEFAULT_TUNNEL);
  const [sshPortStr, setSshPortStr] = useState<string>(String(DEFAULT_TUNNEL.ssh_port));
  const [keepaliveStr, setKeepaliveStr] = useState<string>(String(DEFAULT_TUNNEL.keepalive_secs));
  const [restartDelayStr, setRestartDelayStr] = useState<string>(String(DEFAULT_TUNNEL.restart_delay_secs));
  const [restartMaxStr, setRestartMaxStr] = useState<string>(String(DEFAULT_TUNNEL.restart_max_attempts));
  const [apiKeyInput, setApiKeyInput] = useState("");
  const [apiKeyClear, setApiKeyClear] = useState(false);
  const [settingsGroup, setSettingsGroup] = useState<SettingsGroupId>("launch");
  const [settingsErrors, setSettingsErrors] = useState<SettingsErrors>({});
  const [saveError, setSaveError] = useState<{ group: SettingsGroupId; message: string } | null>(null);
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
  const [envPathNote, setEnvPathNote] = useState<string | null>(null);

  // Models dir + catalog degradation (REQ-basalt-011/012/014)
  const [modelsDirInfo, setModelsDirInfo] = useState<ModelsDirInfo | null>(null);
  const [modelsDirError, setModelsDirError] = useState<string | null>(null);
  const [localScanError, setLocalScanError] = useState<string | null>(null);
  const [browseLoaded, setBrowseLoaded] = useState(false);
  const [hardware, setHardware] = useState<LlmfitSystem | null>(null);
  const [hardwareError, setHardwareError] = useState<string | null>(null);
  const [hardwareLoading, setHardwareLoading] = useState(false);
  const [recommendations, setRecommendations] = useState<LlmfitModel[]>([]);
  const [recError, setRecError] = useState<string | null>(null);
  const [recLoading, setRecLoading] = useState(false);
  const [recUseCase, setRecUseCase] = useState("");
  const [llmfitRefresh, setLlmfitRefresh] = useState(0);
  const llmfitSeqRef = useRef(0);
  const hardwareLoadedRef = useRef(false);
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
  // Every schema key is visible by default: the editor is the docs.
  const [configShowAll, setConfigShowAll] = useState(true);
  const [configSearch, setConfigSearch] = useState("");
  const configLoadedPathRef = useRef("");
  const configLoadedRequestRef = useRef("");
  const configLoadSeqRef = useRef(0);
  const statusSeqRef = useRef(0);
  const statusAppliedSeqRef = useRef(0);

  // Snapshot for dirty check (F-4.3)
  const [settingsSnapshot, setSettingsSnapshot] = useState<SettingsValues | null>(null);

  const refreshStatuses = useCallback(async () => {
    const seq = ++statusSeqRef.current;
    let failed = false;
    const [tunnelResult, serverResult, tunnelListResult] = await Promise.allSettled([
      invoke<TunnelState>("get_tunnel_state"),
      invoke<ServerInfo>("get_server_info"),
      invoke<unknown>("list_tunnels"),
    ]);
    if (!shouldApplyStatusSeq(seq, statusAppliedSeqRef.current)) return;
    statusAppliedSeqRef.current = seq;
    if (tunnelResult.status === "fulfilled") {
      setTunnelState(parseTunnelState(tunnelResult.value));
    } else {
      failed = true;
    }
    if (tunnelListResult.status === "fulfilled") {
      const parsed = parseTunnelList(tunnelListResult.value);
      setTunnelList(parsed.tunnels);
      setTunnelScanError(parsed.scanError ?? null);
      setTunnelListError(null);
    } else {
      failed = true;
      setTunnelListError("Не удалось обновить список туннелей.");
    }
    let health: "online" | "offline" | null = null;
    if (serverResult.status === "fulfilled") {
      const parsed = parseServerInfo(serverResult.value);
      setServerInfo(parsed);
      setServerInfoLoaded(true);
      health = serverHealth(parsed);
    } else {
      failed = true;
      setServerInfo((prev) => ({ ...prev, state: "offline", health_ok: false }));
      health = "offline";
    }
    setPollError(failed ? "Не удалось обновить статус. Повторим автоматически." : null);
    if (health === "online") {
      prevHealthRef.current = "online";
      setToast((prev) => (prev && prev.key === "health-offline" ? null : prev));
    } else if (health === "offline") {
      if (prevHealthRef.current === "online") {
        showEvent(`Basalt не отвечает (${basaltUrlRef.current})`, { key: "health-offline" });
      }
      prevHealthRef.current = "offline";
    } else {
      prevHealthRef.current = null;
    }
  }, [showEvent]);

  const loadSettings = useCallback(async () => {
    try {
      const s = await invoke<AppSettings>("get_settings");
      const loaded: AppSettings = {
        ...s,
        basalt_autostart: Boolean(s.basalt_autostart ?? false),
        autostart_with_windows: Boolean(s.autostart_with_windows ?? false),
      };
      const tunnelVal: TunnelSettings = {
        ...DEFAULT_TUNNEL,
        ...(s.tunnel || {}),
        autostart: Boolean(s.tunnel?.autostart ?? false),
      };
      const nextSshPortStr = String(tunnelVal.ssh_port);
      const nextKeepaliveStr = String(tunnelVal.keepalive_secs);
      const nextRestartDelayStr = String(tunnelVal.restart_delay_secs);
      const nextRestartMaxStr = String(tunnelVal.restart_max_attempts);
      setSettings(loaded);
      setTunnel(tunnelVal);
      setSshPortStr(nextSshPortStr);
      setKeepaliveStr(nextKeepaliveStr);
      setRestartDelayStr(nextRestartDelayStr);
      setRestartMaxStr(nextRestartMaxStr);
      setSettingsSnapshot(
        buildSettingsValues({
          settings: loaded,
          tunnel: tunnelVal,
          sshPortStr: nextSshPortStr,
          keepaliveStr: nextKeepaliveStr,
          restartDelayStr: nextRestartDelayStr,
          restartMaxStr: nextRestartMaxStr,
        }),
      );
      setApiKeyInput("");
      setApiKeyClear(false);
      setSettingsErrors({});
      setSaveError(null);
      basaltUrlRef.current = s.basalt_url?.trim() || "http://127.0.0.1:8080/health";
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
    if (tab !== "models") return;
    const seq = ++llmfitSeqRef.current;
    setRecLoading(true);
    setRecError(null);
    const args: Record<string, unknown> = { limit: 5 };
    if (recUseCase) args.useCase = recUseCase;
    invoke<LlmfitRecommendResponse>("get_model_recommendations", args)
      .then((res) => {
        if (seq !== llmfitSeqRef.current) return;
        setRecommendations(Array.isArray(res?.models) ? res.models : []);
        if (res?.system) setHardware(res.system);
      })
      .catch((e) => {
        if (seq !== llmfitSeqRef.current) return;
        setRecommendations([]);
        setRecError(humanError(e, "Не удалось получить рекомендации"));
      })
      .finally(() => {
        if (seq === llmfitSeqRef.current) setRecLoading(false);
      });
    if (!hardwareLoadedRef.current) {
      setHardwareLoading(true);
      setHardwareError(null);
      invoke<{ system?: LlmfitSystem }>("get_hardware_profile")
        .then((res) => {
          hardwareLoadedRef.current = true;
          if (res?.system) setHardware(res.system);
        })
        .catch((e) => setHardwareError(humanError(e, "Не удалось определить оборудование")))
        .finally(() => setHardwareLoading(false));
    }
  }, [tab, recUseCase, llmfitRefresh]);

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

    loadLocalModels();
    invoke<string | null>("get_selected_model").then(setSelectedModel).catch(() => {});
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
    };
  }, [loadLocalModels, loadSettings, showEvent]);

  // Status polling: 1s while the tunnel is starting/restarting, else 3s.
  const fastPoll =
    busyTunnelStart ||
    tunnelStarting ||
    tunnelState.state === "starting" ||
    tunnelState.state === "restarting" ||
    serverInfo.state === "offline" ||
    busyBasaltStart ||
    busyBasaltStop;
  useEffect(() => {
    void refreshStatuses();
    const interval = setInterval(() => {
      void refreshStatuses();
    }, fastPoll ? 1000 : 3000);
    return () => clearInterval(interval);
  }, [refreshStatuses, fastPoll]);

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
    if (!settingsLoaded) return;
    const seq = ++previewSeq.current;
    setPreviewPending(true);
    setPreviewError(null);
    const timer = setTimeout(() => {
      invoke<LaunchPreview>("preview_basalt_launch", { config: buildLaunchConfig(settings, apiKeyInput) })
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
    settings,
    settingsLoaded,
    apiKeyInput,
  ]);

  // Process logs polling (REQ-basalt-020): always active, 1s, merge by id.
  const pollLogs = useCallback(async () => {
    if (logPollBusyRef.current) return;
    logPollBusyRef.current = true;
    try {
      const since = logLastSeqRef.current;
      const lines = await invoke<LogLine[]>("get_logs", { sinceSeq: since });
      if (Array.isArray(lines)) {
        const maxSeq = maxLogSeq(lines);
        if (maxSeq !== null) {
          logLastSeqRef.current =
            logLastSeqRef.current === null ? maxSeq : Math.max(logLastSeqRef.current, maxSeq);
        }
        if (lines.length > 0) setLogLines((prev) => mergeLogLines(prev, lines));
      }
      setLogError(null);
    } catch (error) {
      setLogError(humanError(error, "Не удалось загрузить логи"));
    } finally {
      setLogLoading(false);
      logPollBusyRef.current = false;
    }
  }, []);

  useEffect(() => {
    void pollLogs();
    const interval = setInterval(() => {
      void pollLogs();
    }, 1000);
    return () => clearInterval(interval);
  }, [pollLogs]);

  useEffect(() => {
    const el = logContainerRef.current;
    if (el && logsOpen && logAtBottomRef.current) el.scrollTop = el.scrollHeight;
  }, [logLines, logsOpen]);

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
      setConfigShowAll(true);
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
      const result = await invoke<string>("start_basalt", { config: buildLaunchConfig(settings, apiKeyInput) });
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

  const stopTunnelNow = async () => {
    setBusyTunnelStop(true);
    try {
      const result = await invoke<string>("stop_tunnel");
      showEvent(result);
    } catch (error) {
      showEvent(humanError(error, "Не удалось остановить туннель"));
    } finally {
      setBusyTunnelStop(false);
      void refreshStatuses();
    }
  };

  const runTunnelStart = async () => {
    setBusyTunnelStart(true);
    // Optimistic: show "Подключение..." and keep Stop reachable during the 2s probe window.
    setTunnelStarting(true);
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
      // Stop during the start window resolves start_tunnel with this Ok string: cancel, no toast.
      if (result !== "Туннель остановлен") showEvent(result);
    } catch (error) {
      if (!pendingTunnelStopRef.current) showEvent(humanError(error, "Не удалось запустить туннель"));
    } finally {
      setBusyTunnelStart(false);
      setTunnelStarting(false);
      if (pendingTunnelStopRef.current) {
        pendingTunnelStopRef.current = false;
        await stopTunnelNow();
      } else void refreshStatuses();
    }
  };

  const runTunnelStop = async () => {
    // Stop pressed while start_tunnel is still in flight: defer until it resolves.
    if (busyTunnelStart) {
      pendingTunnelStopRef.current = true;
      return;
    }
    await stopTunnelNow();
  };

  const runAdoptTunnel = async (pid: number) => {
    setBusyAdoptPid(pid);
    try {
      const result = await invoke<string>("adopt_tunnel", { pid });
      showEvent(result);
    } catch (error) {
      showEvent(humanError(error, "Не удалось взять туннель под управление"));
    } finally {
      setBusyAdoptPid(null);
      void refreshStatuses();
    }
  };

  const runManagedTunnelStart = async (id: number) => {
    setBusyManagedId(id);
    setBusyManagedAction("start");
    try {
      const result = await invoke<string>("start_managed_tunnel", { id });
      showEvent(result);
    } catch (error) {
      showEvent(humanError(error, "Не удалось запустить туннель"));
    } finally {
      setBusyManagedAction(null);
      setBusyManagedId(null);
      void refreshStatuses();
    }
  };

  const runManagedTunnelStop = async (id: number) => {
    setBusyManagedId(id);
    setBusyManagedAction("stop");
    try {
      const result = await invoke<string>("stop_managed_tunnel", { id });
      showEvent(result);
    } catch (error) {
      showEvent(humanError(error, "Не удалось остановить туннель"));
    } finally {
      setBusyManagedAction(null);
      setBusyManagedId(null);
      void refreshStatuses();
    }
  };

  const runManagedTunnelRemove = async (id: number) => {
    setBusyManagedId(id);
    setBusyManagedAction("remove");
    try {
      const result = await invoke<string>("remove_managed_tunnel", { id });
      showEvent(result);
    } catch (error) {
      showEvent(humanError(error, "Не удалось убрать туннель"));
    } finally {
      setBusyManagedAction(null);
      setBusyManagedId(null);
      void refreshStatuses();
    }
  };

  const runTunnelAutostart = async (id: number, enabled: boolean) => {
    if (busyTunnelAutostartId !== null) return;
    setBusyTunnelAutostartId(id);
    try {
      await invoke<void>("set_tunnel_autostart", { id, enabled });
      if (id === 0) setTunnel((prev) => ({ ...prev, autostart: enabled }));
      showEvent(enabled ? "Автозапуск туннеля включён" : "Автозапуск туннеля выключен");
    } catch (error) {
      showEvent(humanError(error, "Не удалось изменить автозапуск туннеля"));
    } finally {
      setBusyTunnelAutostartId(null);
      void refreshStatuses();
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
      // Cursor stays: clear_logs does not reset the backend seq.
      logAtBottomRef.current = true;
    } catch (error) {
      showEvent(humanError(error, "Не удалось очистить логи"));
    }
  };

  const handleCopyLogs = async () => {
    if (logLines.length === 0) return;
    try {
      await navigator.clipboard.writeText(formatLogsForCopy(logLines));
      showEvent("Логи скопированы");
    } catch {
      showEvent("Не удалось скопировать логи в буфер обмена");
    }
  };

  const retryLogs = () => {
    setLogError(null);
    if (logLines.length === 0) setLogLoading(true);
    void pollLogs();
  };

  const openLogsDrawer = () => {
    logAtBottomRef.current = true;
    setLogsOpen(true);
  };

  const closeLogsDrawer = useCallback(() => {
    setLogsOpen(false);
    requestAnimationFrame(() => logsButtonRef.current?.focus());
  }, []);

  useModalFocusTrap(logsOpen, logsDialogRef, closeLogsDrawer);

  const openBugReport = () => {
    setBugError(null);
    setBugResult(null);
    setBugCopied(null);
    setBugOpen(true);
  };

  const closeBugReport = useCallback(() => {
    setBugOpen(false);
    requestAnimationFrame(() => bugButtonRef.current?.focus());
  }, []);

  useModalFocusTrap(bugOpen, bugDialogRef, closeBugReport);

  const submitBugReport = async () => {
    setBugBusy(true);
    setBugError(null);
    setBugResult(null);
    setBugCopied(null);
    try {
      const res = await invoke<BugReportResult>("submit_bug_report", { comment: bugComment });
      if (res.mode === "browser") {
        try {
          await navigator.clipboard.writeText(res.markdown);
          setBugCopied(true);
        } catch {
          setBugCopied(false);
        }
      }
      setBugResult(res);
      setBugComment("");
    } catch (error) {
      setBugError(humanError(error, "Не удалось отправить багрепорт"));
    } finally {
      setBugBusy(false);
    }
  };

  const copyBugLink = async () => {
    if (!bugResult) return;
    try {
      await navigator.clipboard.writeText(bugResult.github_url);
      showEvent("Ссылка на issue скопирована");
    } catch {
      showEvent("Не удалось скопировать ссылку");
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
      setServerInfo((prev) => ({ ...prev, selected_model: modelId }));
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

  // Dirty check (F-4.3): per settings group + overall.
  const currentSettingsValues = buildSettingsValues({
    settings,
    tunnel,
    sshPortStr,
    keepaliveStr,
    restartDelayStr,
    restartMaxStr,
  });
  const groupDirty = computeGroupDirty(currentSettingsValues, settingsSnapshot, apiKeyInput, apiKeyClear);
  const isDirty = overallDirty(groupDirty);
  const errorsByGroup = groupErrors(settingsErrors);

  const clearFieldError = (field: SettingsField) => {
    setSettingsErrors((prev) => {
      if (!(field in prev)) return prev;
      const copy = { ...prev };
      delete copy[field];
      return copy;
    });
  };

  const isWindowsHost = typeof navigator !== "undefined" && navigator.userAgent.includes("Windows");

  const handleSaveSettings = async () => {
    const errors = validateSettingsForm({
      sshPortStr,
      keepaliveStr,
      restartDelayStr,
      restartMaxStr,
    });
    setSettingsErrors(errors);
    setSaveError(null);
    const firstError = firstErrorGroup(errors);
    if (firstError) {
      setSettingsGroup(firstError.group);
      requestAnimationFrame(() => {
        document.getElementById(settingsFieldDomId(firstError.field))?.focus();
      });
      return;
    }

    const portNum = parseInt(sshPortStr.trim(), 10);
    const keepalive = parseInt(keepaliveStr.trim(), 10);
    const restartDelay = parseInt(restartDelayStr.trim(), 10);
    const restartMax = parseInt(restartMaxStr.trim(), 10);
    const basaltAutostart = Boolean(settings.basalt_autostart);
    const autostartWithWindows = Boolean(settings.autostart_with_windows);
    const tunnelAutostart = Boolean(tunnel.autostart);

    setBusySave(true);
    try {
      // Registry autostart is the only side effect outside config.json; apply it
      // first and roll it back if the config save fails. basalt_autostart is
      // persisted atomically by save_settings.
      const prevAppAutostart = Boolean(settings.autostart_with_windows);
      const appAutostartChanged = isWindowsHost && autostartWithWindows !== prevAppAutostart;
      if (appAutostartChanged) {
        await invoke<void>("set_app_autostart", { enabled: autostartWithWindows });
      }
      let result: SaveSettingsResult;
      try {
        // Send only editable fields: selected_model is owned by select_model and
        // must survive a settings Save (REQ-basalt-005 merge).
        result = await invoke<SaveSettingsResult>("save_settings", {
          settings: {
            basalt_path: settings.basalt_path,
            basalt_config_dir: settings.basalt_config_dir,
            basalt_config_file: settings.basalt_config_file,
            basalt_env_path: settings.basalt_env_path,
            basalt_url: settings.basalt_url,
            basalt_extra_args: settings.basalt_extra_args,
            basalt_autostart: basaltAutostart,
            autostart_with_windows: autostartWithWindows,
            models_dir: settings.models_dir,
            ...(apiKeyInput ? { basalt_api_key: apiKeyInput } : {}),
            ...(apiKeyClear ? { basalt_api_key_clear: true } : {}),
            tunnel: {
              ssh_host: tunnel.ssh_host,
              ssh_port: portNum,
              remote_spec: tunnel.remote_spec,
              keepalive_secs: keepalive,
              restart_delay_secs: restartDelay,
              restart_max_attempts: restartMax,
              autostart: tunnelAutostart,
            },
          },
        });
      } catch (error) {
        if (appAutostartChanged) {
          await invoke<void>("set_app_autostart", { enabled: prevAppAutostart }).catch(() => {});
        }
        throw error;
      }
      // Update snapshot after successful save; server returns the cleaned extra args.
      const newTunnel = {
        ...tunnel,
        ssh_port: portNum,
        keepalive_secs: keepalive,
        restart_delay_secs: restartDelay,
        restart_max_attempts: restartMax,
        autostart: tunnelAutostart,
      };
      const nextSshPortStr = String(portNum);
      const nextKeepaliveStr = String(keepalive);
      const nextRestartDelayStr = String(restartDelay);
      const nextRestartMaxStr = String(restartMax);
      const nextSettings: AppSettings = {
        ...settings,
        basalt_autostart: basaltAutostart,
        autostart_with_windows: autostartWithWindows,
        basalt_extra_args:
          typeof result?.basalt_extra_args === "string" ? result.basalt_extra_args : settings.basalt_extra_args,
        has_api_key:
          typeof result?.has_api_key === "boolean" ? result.has_api_key : settings.has_api_key,
        migration_error: null,
      };
      setSettings(nextSettings);
      setTunnel(newTunnel);
      setSshPortStr(nextSshPortStr);
      setKeepaliveStr(nextKeepaliveStr);
      setRestartDelayStr(nextRestartDelayStr);
      setRestartMaxStr(nextRestartMaxStr);
      setApiKeyInput("");
      setApiKeyClear(false);
      setSettingsErrors({});
      setSaveError(null);
      setSettingsSnapshot(
        buildSettingsValues({
          settings: nextSettings,
          tunnel: newTunnel,
          sshPortStr: nextSshPortStr,
          keepaliveStr: nextKeepaliveStr,
          restartDelayStr: nextRestartDelayStr,
          restartMaxStr: nextRestartMaxStr,
        }),
      );
      basaltUrlRef.current = nextSettings.basalt_url?.trim() || "http://127.0.0.1:8080/health";
      showEvent("Настройки сохранены");
      // The applied dir effect reloads Models only when the saved dir changed.
      setAppliedModelsDir(nextSettings.models_dir ?? "");
    } catch (error) {
      const message = humanError(error, "Не удалось сохранить");
      setSaveError({ group: settingsGroup, message });
      showEvent(message);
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

  const manualKeyInArgs = /(^|\s)--api-key(?:=|\s)/i.test(settings.basalt_extra_args || "");
  const serverUi = deriveServerUi(serverInfo);
  const tunnelUi = deriveTunnelUi(tunnelState, tunnelStarting);
  const displayedModel = serverInfo.selected_model ?? selectedModel;
  const healthUrl = serverUi.url || settings.basalt_url?.trim() || "http://127.0.0.1:8080/health";
  const logsHint = serverInfoLoaded ? serverUi.logsHint : null;

  const serverBadge = () => {
    if (serverUi.external) return <Badge variant="warning">Внешний процесс</Badge>;
    if (serverUi.online) return <Badge variant="success">Онлайн</Badge>;
    if (serverUi.state === "stopped") return <Badge variant="neutral">Остановлен</Badge>;
    return <Badge variant="danger">Не отвечает</Badge>;
  };

  const tunnelEntryState = (entry: ListedTunnel) =>
    entry.id === 0 && tunnelStarting ? "starting" : entry.state;
  const tunnelEntryActive = (entry: ListedTunnel) => {
    if (entry.external_pid !== undefined) return true;
    const state = tunnelEntryState(entry);
    return state === "starting" || state === "running" || state === "restarting";
  };
  const allTunnelEntries = tunnelList ?? [];
  const externallyManagedPids = new Set<number>();
  for (const entry of allTunnelEntries) {
    if (entry.managed && entry.external_pid !== undefined) externallyManagedPids.add(entry.external_pid);
  }
  const tunnelEntries = allTunnelEntries.filter(
    (entry) => entry.managed || entry.pid === undefined || !externallyManagedPids.has(entry.pid),
  );
  const activeTunnelCount = tunnelEntries.filter(tunnelEntryActive).length;
  const tunnelEntryBadge = (entry: ListedTunnel) => {
    if (!entry.managed || entry.external_pid !== undefined) {
      return <Badge variant="warning">Внешний процесс</Badge>;
    }
    const state = tunnelEntryState(entry);
    if (state === "starting") return <Badge variant="warning">Подключение...</Badge>;
    if (state === "running") return <Badge variant="success">Активен</Badge>;
    if (state === "restarting") return <Badge variant="warning">Перезапускается</Badge>;
    if (state === "failed") return <Badge variant="danger">Ошибка</Badge>;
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

  const handleSubTabKeyDown = (e: React.KeyboardEvent, currentIndex: number) => {
    const lastIndex = SETTINGS_GROUPS.length - 1;
    let nextIndex: number | null = null;
    if (e.key === "ArrowRight" || e.key === "ArrowDown") {
      nextIndex = (currentIndex + 1) % SETTINGS_GROUPS.length;
    } else if (e.key === "ArrowLeft" || e.key === "ArrowUp") {
      nextIndex = (currentIndex - 1 + SETTINGS_GROUPS.length) % SETTINGS_GROUPS.length;
    } else if (e.key === "Home") {
      nextIndex = 0;
    } else if (e.key === "End") {
      nextIndex = lastIndex;
    }
    if (nextIndex !== null) {
      e.preventDefault();
      const nextGroup = SETTINGS_GROUPS[nextIndex].id;
      setSettingsGroup(nextGroup);
      requestAnimationFrame(() => {
        document.getElementById(`subtab-settings-${nextGroup}`)?.focus();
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
      <header className="flex items-center justify-between gap-2 px-page md:px-page-lg py-3 border-b border-edge shrink-0">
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
      {toast && (
        <div
          role="status"
          className="absolute top-16 left-4 right-4 z-[70] flex items-start gap-2 rounded-md border border-edge bg-raised px-3 py-2 text-sm text-ink shadow-[var(--shadow-lg)] sm:left-auto sm:max-w-md"
        >
          <AlertCircle className="h-4 w-4 mt-0.5 shrink-0 text-warning" aria-hidden="true" />
          <span className="flex-1">
            {toast.count > 1 ? `${toast.text} (x${toast.count})` : toast.text}
          </span>
          <Button variant="ghost" size="icon" aria-label="Скрыть уведомление" onClick={() => setToast(null)}>
            <X className="h-3 w-3" aria-hidden="true" />
          </Button>
        </div>
      )}

      {/* Tabs */}
      <nav className="flex flex-wrap gap-1 px-page md:px-page-lg pt-3 shrink-0" role="tablist" aria-label="Разделы">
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
            className={`flex shrink-0 items-center gap-1.5 whitespace-nowrap rounded-md px-3 py-1.5 text-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent focus-visible:ring-offset-2 focus-visible:ring-offset-page ${tab === id ? "bg-accent/15 text-ink font-medium" : "text-muted hover:text-ink"}`}
          >
            <Icon className="h-4 w-4" aria-hidden="true" />
            {label}
          </button>
        ))}
      </nav>

      {/* Content: only this scrolls */}
      <main className="flex-1 overflow-y-auto px-page md:px-page-lg py-4 min-h-0">
        {tab === "server" && (
          <div id="panel-server" role="tabpanel" aria-labelledby="tab-server" className="flex flex-col gap-section">
            {/* Basalt card: lead, larger (F-2.0) */}
            <section className="rounded-card border border-edge bg-card p-card-lg flex flex-col gap-3 shadow-[var(--shadow-md)]">
              <div className="flex items-center justify-between gap-2">
                <div className="min-w-0">
                  <h2 className="text-xl font-semibold">Basalt Server</h2>
                  <p className="text-sm text-muted mt-1 break-words">{serverUi.label}</p>
                  <p className="text-xs text-muted mt-1 break-all">
                    Health: <span className="font-mono">{healthUrl}</span>
                  </p>
                </div>
                {serverBadge()}
              </div>

              {pollError && (
                <p className="text-sm text-error break-words" role="status">{pollError}</p>
              )}
              {serverUi.lastError && (
                <p className="text-sm text-error break-words">Ошибка: {serverUi.lastError}</p>
              )}
              {logsHint && (
                <p className="text-sm text-muted break-words">{logsHint}</p>
              )}

              {displayedModel && (
                <div className="text-sm">
                  <span className="font-medium">Выбранная модель: </span>
                  <span className="font-mono">{modelStem(displayedModel)}</span>
                  <p className="text-muted text-xs mt-1">
                    {effectiveConfigPath ? (
                      <>
                        Модели задаются в конфиге Basalt: <span className="font-mono break-all">{effectiveConfigPath}</span>
                      </>
                    ) : (
                      <>
                        Модель не передаётся автоматически. Добавьте <code className="font-mono">--model {modelStem(displayedModel)}</code> в дополнительные аргументы запуска в Настройках.
                      </>
                    )}
                  </p>
                </div>
              )}

              {serverUi.processPresent ? (
                <Button
                  onClick={runBasaltStop}
                  disabled={busyBasaltStop || !serverUi.canStop}
                  variant="destructive"
                  className="w-full h-12 text-base"
                  aria-busy={busyBasaltStop}
                  aria-describedby={serverUi.external ? "basalt-external-hint" : undefined}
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
              {serverUi.external && (
                <p id="basalt-external-hint" className="text-sm text-muted">
                  Процесс запущен вне приложения, остановить отсюда нельзя.
                </p>
              )}
            </section>

            {/* Tunnel manager: managed entries plus externally started ssh tunnels */}
            <section className="rounded-card border border-edge bg-card p-card flex flex-col gap-3" aria-label="Туннели">
              <div className="flex items-start justify-between gap-2">
                <div className="min-w-0">
                  <h2 className="font-medium">Туннели</h2>
                  <p className="text-sm text-muted break-words">
                    Управляемые и найденные reverse SSH туннели.
                  </p>
                </div>
                <Button
                  variant="ghost"
                  size="icon"
                  aria-label="Обновить список туннелей"
                  onClick={() => void refreshStatuses()}
                >
                  <RefreshCw className="h-4 w-4" aria-hidden="true" />
                </Button>
              </div>

              {tunnelListError && (
                <p className="text-sm text-error break-words" role="alert">{tunnelListError}</p>
              )}
              {tunnelScanError && (
                <p className="text-xs text-muted break-words">
                  Внешние туннели не просканированы: {tunnelScanError}
                </p>
              )}
              {tunnelList === null && !tunnelListError && (
                <p className="text-sm text-muted">Сканирую туннели...</p>
              )}

              {tunnelEntries.length > 0 && (
                <ul className="flex flex-col gap-3" aria-label="Список туннелей">
                  {tunnelEntries.map((entry) => {
                    const entryId = entry.id;
                    const pid = entry.pid;
                    const state = tunnelEntryState(entry);
                    const active = tunnelEntryActive(entry);
                    const key = entry.managed
                      ? `managed-${entryId ?? "unknown"}`
                      : `external-${pid ?? "unknown"}`;
                    const externalPid = entry.external_pid ?? (!entry.managed ? pid : undefined);
                    const hasExternal = !entry.managed || entry.external_pid !== undefined;
                    const externalUptime =
                      entry.external_uptime_secs ?? (!entry.managed ? entry.uptime_secs : undefined);
                    const externalDetails = [
                      externalPid !== undefined ? `PID ${externalPid}` : null,
                      externalUptime !== undefined ? `работает ${formatUptime(externalUptime)}` : null,
                    ]
                      .filter(Boolean)
                      .join(", ");
                    const hostLine = [
                      entry.host,
                      entry.ssh_port ? `порт ${entry.ssh_port}` : null,
                      entry.keepalive_secs !== undefined ? `keepalive ${entry.keepalive_secs} с` : null,
                    ].filter(Boolean).join(", ");
                    const managedBusy = entryId !== null && busyManagedId === entryId;
                    const managedBlocked = busyManagedId !== null;
                    const autostartBusy = entryId !== null && busyTunnelAutostartId === entryId;
                    const adoptBusy = externalPid !== undefined && busyAdoptPid === externalPid;
                    return (
                      <li key={key} className="rounded-md border border-edge p-3 flex flex-col gap-3">
                        <div className="min-w-0 flex flex-col gap-1">
                          <div className="flex flex-wrap items-center gap-2">
                            <h3 className="text-sm font-medium min-w-0 break-words">
                              {entry.managed
                                ? entryId === 0
                                  ? "Настроенный туннель"
                                  : "Сохранённый туннель"
                                : "Внешний процесс"}
                            </h3>
                            {tunnelEntryBadge(entry)}
                          </div>
                          <p className="text-sm text-muted break-words">
                            {entry.remote_spec ?? tunnel.remote_spec ?? "Remote spec не указан"}
                          </p>
                          {hostLine && (
                            <p className="text-xs text-muted break-all">{hostLine}</p>
                          )}
                          {hasExternal ? (
                            <p className="text-sm break-words">
                              {externalDetails || "Процесс запущен вне приложения"}
                            </p>
                          ) : (
                            <>
                              <p className="text-sm break-words">
                                {formatTunnelState(entry, entryId === 0 && tunnelStarting)}
                              </p>
                              {state === "restarting" && (
                                <p className="text-xs text-muted break-words">
                                  Попытка: {entry.attempts}, следующая через: {entry.next_retry_in_secs ?? entry.delay_secs} с
                                </p>
                              )}
                              {entry.last_error && state !== "failed" && (
                                <p className="text-sm text-error break-words">Ошибка: {entry.last_error}</p>
                              )}
                            </>
                          )}
                        </div>

                        {entry.managed && entryId !== null && (
                          <div className="flex flex-col gap-1">
                            <label
                              htmlFor={`tunnel-autostart-${entryId}`}
                              className="inline-flex w-fit min-h-6 cursor-pointer items-center gap-2 text-sm text-ink"
                            >
                              <input
                                id={`tunnel-autostart-${entryId}`}
                                type="checkbox"
                                className="h-6 w-6 shrink-0 accent-accent"
                                checked={entry.autostart}
                                onChange={(e) => void runTunnelAutostart(entryId, e.target.checked)}
                                disabled={busyTunnelAutostartId !== null}
                                aria-busy={autostartBusy}
                                aria-describedby={`tunnel-autostart-hint-${entryId}`}
                              />
                              <span>Автозапуск</span>
                              {autostartBusy && (
                                <Loader2 className="h-4 w-4 animate-spin" aria-hidden="true" />
                              )}
                            </label>
                            <p id={`tunnel-autostart-hint-${entryId}`} className="text-xs text-muted break-words pl-8">
                              Запускать этот туннель при старте программы.
                            </p>
                          </div>
                        )}

                        {hasExternal ? (
                          <Button
                            onClick={() => {
                              if (externalPid !== undefined) void runAdoptTunnel(externalPid);
                            }}
                            disabled={busyAdoptPid !== null || externalPid === undefined}
                            variant="secondary"
                            className="w-full"
                            aria-busy={adoptBusy}
                          >
                            {adoptBusy ? (
                              <Loader2 className="h-4 w-4 animate-spin" aria-hidden="true" />
                            ) : (
                              <Download className="h-4 w-4" aria-hidden="true" />
                            )}
                            {adoptBusy ? "Беру под управление..." : "Взять под управление"}
                          </Button>
                        ) : entry.managed && entryId === 0 ? (
                          state === "starting" ? (
                            <div className="flex flex-col gap-2 sm:flex-row">
                              <Button
                                onClick={runTunnelStart}
                                disabled={busyTunnelStart || !tunnel.ssh_host || state === "starting"}
                                className="w-full sm:flex-1"
                                aria-busy={busyTunnelStart || state === "starting"}
                              >
                                <Loader2 className="h-4 w-4 animate-spin" aria-hidden="true" />
                                Подключение...
                              </Button>
                              <Button
                                onClick={runTunnelStop}
                                disabled={busyTunnelStop}
                                variant="destructive"
                                className="w-full sm:flex-1"
                                aria-busy={busyTunnelStop}
                              >
                                {busyTunnelStop ? (
                                  <Loader2 className="h-4 w-4 animate-spin" aria-hidden="true" />
                                ) : (
                                  <Square className="h-4 w-4" aria-hidden="true" />
                                )}
                                {busyTunnelStop ? "Остановка..." : "Остановить"}
                              </Button>
                            </div>
                          ) : active ? (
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
                              {busyTunnelStart ? "Подключение..." : "Запустить"}
                            </Button>
                          )
                        ) : entry.managed && entryId !== null ? (
                          active ? (
                            <Button
                              onClick={() => void runManagedTunnelStop(entryId)}
                              disabled={managedBlocked}
                              variant="destructive"
                              className="w-full"
                              aria-busy={managedBusy}
                            >
                              {managedBusy && busyManagedAction === "stop" ? (
                                <Loader2 className="h-4 w-4 animate-spin" aria-hidden="true" />
                              ) : (
                                <Square className="h-4 w-4" aria-hidden="true" />
                              )}
                              {managedBusy && busyManagedAction === "stop" ? "Остановка..." : "Остановить"}
                            </Button>
                          ) : (
                            <div className="flex flex-col gap-2 sm:flex-row">
                              <Button
                                onClick={() => void runManagedTunnelStart(entryId)}
                                disabled={managedBlocked}
                                className="w-full sm:flex-1"
                                aria-busy={managedBusy && busyManagedAction === "start"}
                              >
                                {managedBusy && busyManagedAction === "start" ? (
                                  <Loader2 className="h-4 w-4 animate-spin" aria-hidden="true" />
                                ) : (
                                  <Play className="h-4 w-4" aria-hidden="true" />
                                )}
                                {managedBusy && busyManagedAction === "start" ? "Подключение..." : "Запустить"}
                              </Button>
                              <Button
                                onClick={() => void runManagedTunnelRemove(entryId)}
                                disabled={managedBlocked}
                                variant="destructive"
                                className="w-full sm:flex-1"
                                aria-busy={managedBusy && busyManagedAction === "remove"}
                              >
                                {managedBusy && busyManagedAction === "remove" ? (
                                  <Loader2 className="h-4 w-4 animate-spin" aria-hidden="true" />
                                ) : (
                                  <X className="h-4 w-4" aria-hidden="true" />
                                )}
                                {managedBusy && busyManagedAction === "remove" ? "Убираю..." : "Убрать"}
                              </Button>
                            </div>
                          )
                        ) : null}
                      </li>
                    );
                  })}
                </ul>
              )}

              {!tunnelUi.active && !tunnel.ssh_host && (
                <p id="tunnel-no-host-hint" className="text-sm text-muted">
                  SSH-хост не настроен. Укажите его во вкладке «Настройки».
                </p>
              )}
            </section>
          </div>
        )}

        {tab === "models" && (
          <div id="panel-models" role="tabpanel" aria-labelledby="tab-models" className="flex flex-col gap-section">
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
                <div className="rounded-md border border-edge bg-sunken p-card text-center">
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
                      className={`flex items-center justify-between gap-2 rounded-md border p-2.5 ${displayedModel === model.name ? "border-accent bg-accent/10" : "border-edge bg-sunken"}`}
                    >
                      <div className="flex-1 min-w-0">
                        <span className="text-sm truncate block">{model.name}</span>
                        {model.size_bytes > 0 && (
                          <span className="text-xs text-muted">Веса: {formatBytes(model.size_bytes)}</span>
                        )}
                      </div>
                      {displayedModel === model.name ? (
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

            {/* Hardware and model recommendations (llmfit) */}
            <section className="flex flex-col gap-2" aria-label="Оборудование и рекомендации моделей">
              <div className="flex items-center gap-2">
                <Cpu className="h-4 w-4 text-muted" aria-hidden="true" />
                <h2 className="text-sm font-medium">Оборудование и рекомендации</h2>
                <Button
                  variant="secondary"
                  size="sm"
                  className="ml-auto"
                  onClick={() => {
                    hardwareLoadedRef.current = false;
                    setLlmfitRefresh((n) => n + 1);
                  }}
                  disabled={recLoading || hardwareLoading}
                  aria-busy={recLoading || hardwareLoading}
                  aria-label="Обновить диагностику оборудования"
                >
                  {recLoading || hardwareLoading ? (
                    <Loader2 className="h-4 w-4 animate-spin" aria-hidden="true" />
                  ) : (
                    <RefreshCw className="h-4 w-4" aria-hidden="true" />
                  )}
                  Обновить
                </Button>
              </div>

              {hardwareLoading && !hardware ? (
                <p className="text-sm text-muted" role="status">Определение оборудования...</p>
              ) : hardwareError ? (
                <p className="text-sm text-error" role="alert">{hardwareError}</p>
              ) : hardware ? (
                <div className="rounded-md border border-edge bg-sunken p-card flex flex-col gap-1.5">
                  <div className="flex items-center gap-2 flex-wrap">
                    <span className="text-sm font-medium break-words min-w-0">
                      {hardware.gpu_name ?? (hardware.has_gpu ? "GPU" : "Без GPU")}
                    </span>
                    {hardware.backend && <Badge variant="neutral">{hardware.backend}</Badge>}
                  </div>
                  <p className="text-xs text-muted flex flex-wrap gap-x-3 gap-y-1">
                    {typeof hardware.gpu_vram_gb === "number" && <span>VRAM: {hardware.gpu_vram_gb.toFixed(1)} GB</span>}
                    {typeof hardware.gpu_count === "number" && hardware.gpu_count > 1 && <span>GPU: {hardware.gpu_count}</span>}
                    {typeof hardware.total_ram_gb === "number" && <span>RAM: {hardware.total_ram_gb.toFixed(1)} GB</span>}
                    {hardware.cpu_name && <span className="break-words">{hardware.cpu_name}</span>}
                    {typeof hardware.cpu_cores === "number" && <span>Потоков: {hardware.cpu_cores}</span>}
                  </p>
                </div>
              ) : null}

              <div className="flex gap-2 flex-wrap" role="group" aria-label="Сценарий использования">
                {LLMFIT_USE_CASES.map((u) => (
                  <Button
                    key={u.value || "all"}
                    variant={recUseCase === u.value ? "default" : "secondary"}
                    size="sm"
                    aria-pressed={recUseCase === u.value}
                    onClick={() => setRecUseCase(u.value)}
                  >
                    {u.label}
                  </Button>
                ))}
              </div>

              {recLoading ? (
                <p className="text-sm text-muted flex items-center gap-2" role="status">
                  <Loader2 className="h-4 w-4 animate-spin" aria-hidden="true" />
                  Подбор моделей под оборудование...
                </p>
              ) : recError ? (
                <p className="text-sm text-error" role="alert">{recError}</p>
              ) : recommendations.length === 0 ? (
                <div className="rounded-md border border-edge bg-sunken p-card">
                  <p className="text-sm text-muted">
                    llmfit не нашёл моделей под это оборудование и сценарий. Попробуйте другой сценарий.
                  </p>
                </div>
              ) : (
                <div className="flex flex-col gap-2">
                  {recommendations.map((m, i) => {
                    const paramsLabel = m.parameter_count ?? (typeof m.params_b === "number" ? `${m.params_b}B` : undefined);
                    const ramGb = typeof m.total_memory_gb === "number" && typeof m.memory_required_gb === "number" ? m.total_memory_gb - m.memory_required_gb : 0;
                    return (
                      <div key={`${m.name}-${i}`} className="rounded-md border border-edge bg-sunken p-3 flex flex-col gap-1.5">
                        <div className="flex items-start justify-between gap-2">
                          <p className="text-sm font-medium break-words min-w-0">{m.name}</p>
                          <div className="flex items-center gap-1.5 shrink-0">
                            {m.format === "basalt" && <Badge variant="neutral">Basalt</Badge>}
                            {(m.fit_label || m.fit_level) && (
                              <Badge variant={(m.fit_level ?? "").toLowerCase() === "perfect" ? "success" : (m.fit_level ?? "").toLowerCase() === "good" ? "neutral" : "warning"}>
                                {m.fit_label ?? m.fit_level}
                              </Badge>
                            )}
                          </div>
                        </div>
                        <p className="text-xs text-muted flex flex-wrap gap-x-3 gap-y-1">
                          {paramsLabel && <span>Параметры: {paramsLabel}</span>}
                          {typeof m.disk_size_gb === "number" && <span>Веса: {m.disk_size_gb.toFixed(1)} GB</span>}
                          {m.best_quant && <span>Квантизация: {m.best_quant}</span>}
                          {typeof m.estimated_tps === "number" && <span>~{m.estimated_tps.toFixed(1)} tok/s</span>}
                          {typeof m.total_memory_gb === "number" ? (
                            <span>
                              Память: {m.total_memory_gb.toFixed(1)} GB
                              {ramGb > 0.05 ? ` (в RAM ${ramGb.toFixed(1)} GB)` : ""}
                            </span>
                          ) : typeof m.memory_required_gb === "number" ? (
                            <span>Память: {m.memory_required_gb.toFixed(1)} GB</span>
                          ) : null}
                          {typeof m.usable_context === "number" && <span>Контекст: {m.usable_context.toLocaleString("ru-RU")}</span>}
                          {m.runtime_label && <span>Runtime: {m.runtime_label}</span>}
                          {typeof m.score === "number" && <span>Оценка: {m.score.toFixed(0)}</span>}
                        </p>
                        {Array.isArray(m.notes) && m.notes.length > 0 && (
                          <p className="text-xs text-muted break-words">{m.notes.join(". ")}</p>
                        )}
                      </div>
                    );
                  })}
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
              <div className="rounded-md border border-edge bg-sunken p-card text-center" role="alert">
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
                <div className="rounded-md border border-edge bg-sunken p-card text-center">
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
          <div id="panel-settings" role="tabpanel" aria-labelledby="tab-settings" className="flex flex-col gap-section pb-24">
            {!settingsLoaded && settingsError ? (
              <div className="rounded-card border border-edge bg-sunken p-card" role="alert">
                <p className="text-sm text-ink mb-2">{settingsError}</p>
                <Button variant="secondary" size="sm" onClick={loadSettings}>
                  <RefreshCw className="h-3 w-3" aria-hidden="true" />
                  Попробовать снова
                </Button>
              </div>
            ) : (
              <>
                <div role="tablist" aria-label="Разделы настроек" className="flex flex-wrap gap-1 border-b border-edge pb-2">
                  {SETTINGS_GROUPS.map((group, idx) => {
                    const dirtyGroup = groupDirty[group.id];
                    const groupError = errorsByGroup[group.id];
                    const hasError = !!groupError && Object.keys(groupError).length > 0;
                    return (
                      <button
                        key={group.id}
                        id={`subtab-settings-${group.id}`}
                        role="tab"
                        aria-selected={settingsGroup === group.id}
                        aria-controls={`subpanel-settings-${group.id}`}
                        tabIndex={settingsGroup === group.id ? 0 : -1}
                        onClick={() => setSettingsGroup(group.id)}
                        onKeyDown={(e) => handleSubTabKeyDown(e, idx)}
                        className={`inline-flex flex-wrap items-center gap-1 rounded-md px-3 py-1.5 text-sm whitespace-nowrap focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent focus-visible:ring-offset-2 focus-visible:ring-offset-page ${settingsGroup === group.id ? "bg-accent/15 text-ink font-medium" : "text-muted hover:text-ink"}`}
                      >
                        <span className="whitespace-nowrap">{group.label}</span>
                        {dirtyGroup && <span className="text-xs font-normal text-muted">изменено</span>}
                        {hasError && <span className="text-xs font-normal text-error">ошибка</span>}
                      </button>
                    );
                  })}
                </div>
                {SETTINGS_GROUPS.map((group) => (
                  <div
                    key={group.id}
                    id={`subpanel-settings-${group.id}`}
                    role="tabpanel"
                    aria-labelledby={`subtab-settings-${group.id}`}
                    hidden={settingsGroup !== group.id}
                    className="flex flex-col gap-section"
                  >
                  {group.id === "launch" && (
                    <>
                      {settings.migration_error && (
                        <div role="alert" className="rounded-card border border-error bg-card p-card flex flex-col gap-2">
                          <p className="text-sm text-error">{settings.migration_error}</p>
                          <div>
                            <Button variant="secondary" size="sm" onClick={() => void loadSettings()}>
                              <RefreshCw className="h-3 w-3" aria-hidden="true" />
                              Повторить
                            </Button>
                          </div>
                        </div>
                      )}
                      <section className="rounded-card border border-edge p-card flex flex-col gap-3">
                        <h2 className="font-medium">Запуск</h2>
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
                        <div className="flex flex-col gap-3 border-t border-edge pt-3">
                          {isWindowsHost && (
                            <div className="flex flex-col gap-1">
                              <label
                                htmlFor="settings-field-autostart_with_windows"
                                className="inline-flex w-fit min-h-6 cursor-pointer items-center gap-2 text-sm text-ink"
                              >
                                <input
                                  id="settings-field-autostart_with_windows"
                                  type="checkbox"
                                  className="h-6 w-6 shrink-0 accent-accent disabled:opacity-50"
                                  checked={Boolean(settings.autostart_with_windows)}
                                  onChange={(e) =>
                                    setSettings({ ...settings, autostart_with_windows: e.target.checked })
                                  }
                                  disabled={!settingsLoaded}
                                  aria-describedby="settings-autostart-windows-hint"
                                />
                                <span className="min-w-0 break-words">
                                  Запускать Basalt Manager при входе в Windows
                                </span>
                              </label>
                              <p id="settings-autostart-windows-hint" className="text-xs text-muted break-words pl-8">
                                Добавляет приложение в автозагрузку Windows.
                              </p>
                            </div>
                          )}
                          <div className="flex flex-col gap-1">
                            <label
                              htmlFor="settings-field-basalt_autostart"
                              className="inline-flex w-fit min-h-6 cursor-pointer items-center gap-2 text-sm text-ink"
                            >
                              <input
                                id="settings-field-basalt_autostart"
                                type="checkbox"
                                className="h-6 w-6 shrink-0 accent-accent disabled:opacity-50"
                                checked={Boolean(settings.basalt_autostart)}
                                onChange={(e) =>
                                  setSettings({ ...settings, basalt_autostart: e.target.checked })
                                }
                                disabled={!settingsLoaded}
                                aria-describedby="settings-basalt-autostart-hint"
                              />
                              <span className="min-w-0 break-words">Запускать сервер при старте программы</span>
                            </label>
                            <p id="settings-basalt-autostart-hint" className="text-xs text-muted break-words pl-8">
                              Запускает сервер автоматически при открытии программы.
                            </p>
                          </div>
                        </div>
                      </section>
                    </>
                  )}

                  {group.id === "tunnel" && (
                    <section className="rounded-card border border-edge p-card flex flex-col gap-3">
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
                      <div className="grid grid-cols-1 sm:grid-cols-3 gap-2 items-start">
                        <div className="sm:col-span-2">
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
                          id={settingsFieldDomId("tunnel.ssh_port")}
                          value={sshPortStr}
                          onChange={(e) => {
                            clearFieldError("tunnel.ssh_port");
                            setSshPortStr(e.target.value);
                          }}
                          disabled={!settingsLoaded}
                          error={errorsByGroup.tunnel?.["tunnel.ssh_port"]}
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
                          id={settingsFieldDomId("tunnel.keepalive_secs")}
                          aria-label="Keepalive (секунды)"
                          value={keepaliveStr}
                          onChange={(e) => {
                            clearFieldError("tunnel.keepalive_secs");
                            setKeepaliveStr(e.target.value);
                          }}
                          placeholder="30"
                          disabled={!settingsLoaded}
                          error={errorsByGroup.tunnel?.["tunnel.keepalive_secs"]}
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
                            id={settingsFieldDomId("tunnel.restart_delay_secs")}
                            aria-label="Задержка перезапуска (с)"
                            min={1}
                            max={3600}
                            value={restartDelayStr}
                            onChange={(e) => {
                              clearFieldError("tunnel.restart_delay_secs");
                              setRestartDelayStr(e.target.value);
                            }}
                            placeholder="10"
                            disabled={!settingsLoaded}
                            error={errorsByGroup.tunnel?.["tunnel.restart_delay_secs"]}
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
                            id={settingsFieldDomId("tunnel.restart_max_attempts")}
                            aria-label="Максимум попыток (0 = без лимита)"
                            min={0}
                            max={1000}
                            value={restartMaxStr}
                            onChange={(e) => {
                              clearFieldError("tunnel.restart_max_attempts");
                              setRestartMaxStr(e.target.value);
                            }}
                            placeholder="0"
                            disabled={!settingsLoaded}
                            error={errorsByGroup.tunnel?.["tunnel.restart_max_attempts"]}
                          />
                        </div>
                      </div>
                    </section>
                  )}

                  {group.id === "config" && (
                    <section className="rounded-card border border-edge p-card flex flex-col gap-3">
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
                  )}

                  {group.id === "models" && (
                    <section className="rounded-card border border-edge p-card flex flex-col gap-3">
                      <h2 className="font-medium">Модели</h2>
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
                    </section>
                  )}

                  {group.id === "advanced" && (
                    <>
                      <section className="rounded-card border border-edge p-card flex flex-col gap-3">
                        <h2 className="font-medium">API-ключ</h2>
                        <div className="flex flex-col gap-1">
                          <div className="flex items-center gap-1">
                            <span className="text-sm text-muted">API-ключ Basalt</span>
                            <Tooltip content="Ключ хранится в файле секрета вне config.json и передаётся через временный файл --api-key-file. Поле только для ввода: сохранённый ключ не показывается.">
                              <Button variant="ghost" size="icon" aria-label="Подсказка: API-ключ Basalt" className="h-6 w-6">
                                <Info className="h-3 w-3" aria-hidden="true" />
                              </Button>
                            </Tooltip>
                          </div>
                          <div className="flex flex-wrap items-center gap-2">
                            <div className="min-w-0 flex-1">
                              <Input
                                type="password"
                                id={settingsFieldDomId("basalt_api_key")}
                                aria-label="API-ключ Basalt"
                                value={apiKeyInput}
                                onChange={(e) => {
                                  const value = e.target.value;
                                  setApiKeyInput(value);
                                  if (value && apiKeyClear) setApiKeyClear(false);
                                }}
                                placeholder={apiKeyClear ? "Ключ будет очищен" : settings.has_api_key ? "Ключ сохранён" : "sk-..."}
                                autoComplete="off"
                                disabled={!settingsLoaded}
                              />
                            </div>
                            {apiKeyClear ? (
                              <Button
                                variant="secondary"
                                size="sm"
                                disabled={!settingsLoaded}
                                onClick={() => setApiKeyClear(false)}
                              >
                                Отменить очистку
                              </Button>
                            ) : (
                              (settings.has_api_key || apiKeyInput.length > 0) && (
                                <Button
                                  variant="secondary"
                                  size="sm"
                                  disabled={!settingsLoaded}
                                  onClick={() => {
                                    setApiKeyInput("");
                                    setApiKeyClear(true);
                                  }}
                                >
                                  Очистить ключ
                                </Button>
                              )
                            )}
                          </div>
                          {apiKeyClear && (
                            <p className="text-sm text-warning" role="status">Ключ будет удалён после сохранения.</p>
                          )}
                          <p className="text-xs text-muted">
                            Ключ передаётся только через файл --api-key-file и не попадает в config.json, argv и логи.
                          </p>
                        </div>
                      </section>

                      <section className="rounded-card border border-edge p-card flex flex-col gap-3">
                        <h2 className="font-medium">Дополнительно</h2>
                        <div className="flex flex-col gap-1">
                          <div className="flex items-center gap-1">
                            <span className="text-sm text-muted">PATH-префикс для запуска (basalt_env_path)</span>
                            <Tooltip content="Каталоги добавляются в начало PATH при запуске и перезапуске. Несколько путей разделяйте разделителем ОС. Сюда каталог nvidia cu13 (cublas64_13.dll, cublasLt64_13.dll и прочие DLL): на Windows это <папка basalt>\.venv\Lib\site-packages\nvidia\cu13\bin\x86_64; скрипт владельца его подставляет, без него basalt.exe падает при старте.">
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
                              onChange={(e) => {
                                setEnvPathNote(null);
                                setSettings({ ...settings, basalt_env_path: e.target.value });
                              }}
                              placeholder={isWindowsHost ? "C:\\basalt\\.venv\\Lib\\site-packages\\nvidia\\cu13\\bin\\x86_64" : "/opt/venv/bin"}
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
                                if (!dir) return;
                                try {
                                  const res = await invoke<{ resolved: string | null }>("resolve_env_path_dir", { dir: dir as string });
                                  if (res.resolved) {
                                    setSettings((s) => ({ ...s, basalt_env_path: res.resolved as string }));
                                    setEnvPathNote(`Найдено: ${res.resolved}`);
                                  } else {
                                    setSettings((s) => ({ ...s, basalt_env_path: dir as string }));
                                    setEnvPathNote("В выбранной папке не найден полный nvidia cu13 (cublas64_13.dll и cublasLt64_13.dll). Выберите папку basalt, .venv или сам каталог x86_64.");
                                  }
                                } catch (err) {
                                  setEnvPathNote(humanError(err, "Не удалось разобрать папку"));
                                }
                              }}
                            >
                              <FolderOpen className="h-4 w-4" aria-hidden="true" />
                            </Button>
                          </div>
                          <p className="text-xs text-muted">
                            Разделитель путей: {isWindowsHost ? ";" : ":"}. Можно выбрать любую папку (basalt, .venv, nvidia, x86_64): приложение само найдёт внутри nvidia cu13. Пример: {isWindowsHost ? "C:\\basalt\\.venv\\Lib\\site-packages\\nvidia\\cu13\\bin\\x86_64" : "/opt/venv/bin"}.
                          </p>
                          {envPathNote && (
                            <p className="text-xs text-muted break-words" role="status">{envPathNote}</p>
                          )}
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
                    </>
                  )}
                  </div>
                ))}
              </>
            )}
          </div>
        )}
      </main>

      {/* Sticky save bar (F-4.1) */}
      {tab === "settings" && (
        <div className="border-t border-edge bg-page px-page md:px-page-lg py-3 shrink-0">
          <div className="flex flex-col gap-2">
            {isDirty && (
              <p className="text-sm text-muted" role="status">Есть несохранённые изменения</p>
            )}
            {saveError && (
              <p role="alert" className="text-sm text-error break-words">
                {SETTINGS_GROUPS.find((g) => g.id === saveError.group)?.label ?? "Настройки"}: {saveError.message}
              </p>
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

      {/* Status line: outside scrollable main, visible on every tab */}
      <footer
        aria-label="Статус"
        className="flex flex-wrap items-center gap-x-3 gap-y-1 border-t border-edge bg-page px-page md:px-page-lg py-2 text-xs font-mono text-muted shrink-0"
      >
        <span className="min-w-0 break-words">
          Basalt: {serverUi.label}
        </span>
        <span className="min-w-0 break-words">
          Туннели: {tunnelList === null ? tunnelUi.label : `активных ${activeTunnelCount} из ${tunnelEntries.length}`}
        </span>
        {displayedModel && (
          <span className="min-w-0 break-all">Модель: {modelStem(displayedModel)}</span>
        )}
        <div className="ml-auto flex items-center gap-2">
          <Button
            ref={logsButtonRef}
            variant="ghost"
            size="sm"
            aria-expanded={logsOpen}
            aria-controls="logs-drawer"
            onClick={openLogsDrawer}
          >
            Логи
          </Button>
          <Button
            ref={bugButtonRef}
            variant="ghost"
            size="sm"
            aria-expanded={bugOpen}
            aria-controls="bugreport-drawer"
            onClick={openBugReport}
          >
            Багрепорт
          </Button>
        </div>
      </footer>

      {logsOpen && (
        <div
          className="fixed inset-0 z-[70] flex justify-end bg-[var(--color-surface-overlay)]"
          onClick={(e) => {
            if (e.target === e.currentTarget) closeLogsDrawer();
          }}
        >
          <div
            ref={logsDialogRef}
            id="logs-drawer"
            role="dialog"
            aria-modal="true"
            aria-labelledby="logs-drawer-title"
            tabIndex={-1}
            className="flex h-full w-full max-w-xl flex-col gap-3 border-l border-edge bg-card p-card shadow-[var(--shadow-xl)]"
          >
            <div className="flex items-center justify-between gap-2">
              <h2 id="logs-drawer-title" className="text-lg font-semibold">Логи</h2>
              <Button variant="ghost" size="icon" aria-label="Закрыть логи" onClick={closeLogsDrawer}>
                <X className="h-4 w-4" aria-hidden="true" />
              </Button>
            </div>
            <div className="flex flex-wrap items-center gap-2">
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
            {logError && (
              <div role="alert" className="rounded-md border border-error bg-sunken p-card flex flex-wrap items-center gap-2">
                <p className="text-sm text-error flex-1 min-w-0">{logError}</p>
                <Button variant="secondary" size="sm" onClick={retryLogs}>
                  <RefreshCw className="h-3 w-3" aria-hidden="true" />
                  Повторить
                </Button>
              </div>
            )}
            {logLoading && logLines.length === 0 && !logError ? (
              <p className="text-sm text-muted" role="status">Загрузка логов...</p>
            ) : logLines.length === 0 && !logError ? (
              <div className="rounded-md border border-edge bg-sunken p-card" role="status">
                <p className="text-sm text-muted">
                  {serverUi.external ? "Basalt запущен вне приложения: его stdout/stderr недоступны; логов приложения-обёртки нет" : "Логов пока нет"}
                </p>
              </div>
            ) : logLines.length > 0 ? (
              <div
                ref={logContainerRef}
                onScroll={handleLogScroll}
                tabIndex={0}
                role="log"
                aria-live="off"
                aria-label="Строки логов"
                className="min-h-0 flex-1 overflow-auto rounded-md border border-edge bg-sunken p-card font-mono text-xs whitespace-pre-wrap break-all"
              >
                {logLines.map((line) => (
                  <div key={line.id}>{formatLogLine(line)}</div>
                ))}
              </div>
            ) : null}
          </div>
        </div>
      )}
      {bugOpen && (
        <div
          className="fixed inset-0 z-[70] flex justify-end bg-[var(--color-surface-overlay)]"
          onClick={(e) => {
            if (e.target === e.currentTarget) closeBugReport();
          }}
        >
          <div
            ref={bugDialogRef}
            id="bugreport-drawer"
            role="dialog"
            aria-modal="true"
            aria-labelledby="bugreport-title"
            tabIndex={-1}
            className="flex h-full w-full max-w-xl flex-col gap-3 overflow-y-auto border-l border-edge bg-card p-card shadow-[var(--shadow-xl)]"
          >
            <div className="flex items-center justify-between gap-2">
              <h2 id="bugreport-title" className="text-lg font-semibold">Багрепорт</h2>
              <Button variant="ghost" size="icon" aria-label="Закрыть багрепорт" onClick={closeBugReport}>
                <X className="h-4 w-4" aria-hidden="true" />
              </Button>
            </div>
            <p className="text-sm text-muted">
              Отправляет логи, настройки и статус Basalt и туннеля в GitHub Issues проекта (API-ключи и токены вырезаются). При ошибках запуска, падениях и исчерпании автоперезапуска такой отчёт уходит автоматически в фоне; эта кнопка нужна для ручного отчёта с комментарием. Полный отчёт сохраняется в файл.
            </p>
            <div className="flex flex-col gap-1">
              <label htmlFor="bugreport-comment" className="text-sm font-medium text-ink">
                Что случилось
              </label>
              <textarea
                id="bugreport-comment"
                rows={4}
                value={bugComment}
                onChange={(e) => setBugComment(e.target.value)}
                disabled={bugBusy}
                placeholder="Например: Basalt не стартует, ошибка про DLL..."
                className="min-w-0 w-full resize-y rounded-md border border-edge bg-card px-3 py-2 text-sm text-ink placeholder:text-muted focus:outline-none focus:ring-2 focus:ring-accent focus:ring-offset-2 focus:ring-offset-page"
              />
              <p className="text-xs text-muted">
                Необязательно. Не вставляйте пароли и ключи: они всё равно будут вырезаны.
              </p>
            </div>
            {bugError && (
              <p role="alert" className="text-sm text-error break-words">{bugError}</p>
            )}
            <Button onClick={() => void submitBugReport()} disabled={bugBusy} aria-busy={bugBusy}>
              {bugBusy ? (
                <Loader2 className="h-4 w-4 animate-spin" aria-hidden="true" />
              ) : (
                <Send className="h-4 w-4" aria-hidden="true" />
              )}
              {bugBusy ? "Отправка..." : "Отправить багрепорт"}
            </Button>
            {bugResult && (
              <div role="status" className="flex flex-col gap-2 rounded-md border border-edge bg-sunken p-card text-sm">
                <p className="text-ink">
                  {bugResult.mode === "issue"
                    ? "Issue создан в GitHub."
                    : bugResult.opened
                      ? "Открыт GitHub с описанием: проверьте вкладку браузера и нажмите Submit new issue."
                      : "Браузер открыть не удалось. Скопируйте ссылку и откройте сами."}
                </p>
                {bugResult.mode === "browser" && bugCopied !== null && (
                  <p className={`text-xs break-words ${bugCopied ? "text-muted" : "text-error"}`}>
                    {bugCopied
                      ? "Полный отчёт скопирован в буфер обмена."
                      : "Не удалось скопировать полный отчёт в буфер."}
                  </p>
                )}
                {bugResult.open_error && !bugResult.opened && (
                  <p role="alert" className="text-xs text-error break-words">{bugResult.open_error}</p>
                )}
                <p className="font-mono text-xs text-muted break-all">
                  {bugResult.mode === "issue"
                    ? bugResult.github_url
                    : "https://github.com/mytab0r/basalt-manager/issues/new"}
                </p>
                <div className="flex flex-wrap items-center gap-2">
                  <Button variant="secondary" size="sm" onClick={() => void copyBugLink()}>
                    Копировать ссылку
                  </Button>
                </div>
                {bugResult.file && (
                  <p className="font-mono text-xs text-muted break-all">Файл: {bugResult.file}</p>
                )}
                {bugResult.file_error && (
                  <p role="alert" className="text-xs text-error break-words">
                    Файл не сохранён: {bugResult.file_error}
                  </p>
                )}
              </div>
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
  const [weightsLabel, setWeightsLabel] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    loadModelWeights(model.id).then((label) => {
      if (active) setWeightsLabel(label);
    });
    return () => {
      active = false;
    };
  }, [model.id]);

  return (
    <div className="flex flex-col gap-2">
      <div className={`flex items-center justify-between gap-2 ${compact ? "px-2" : ""} rounded-md border border-edge bg-sunken ${compact ? "p-2" : "p-3"}`}>
        <div className="flex-1 min-w-0">
          <p className="text-sm font-medium truncate">{model.id}</p>
          <p className="text-xs text-muted">
            {model.downloads.toLocaleString()} загрузок
            {typeof model.likes === "number" && model.likes > 0 ? ` · ${model.likes.toLocaleString()} лайков` : ""}
            {weightsLabel ? ` · ${weightsLabel}` : ""}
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
                      Веса: {file.size_bytes > 0 ? formatBytes(file.size_bytes) : "размер неизвестен"}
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
