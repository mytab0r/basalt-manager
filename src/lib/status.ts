export interface StatusInfo {
  status: "stopped" | "online" | "offline" | "running" | "restarting" | "starting" | "external";
  uptime?: number;
  isExternal?: boolean;
}

// Legacy Basalt status string: online:<s> | online-ext:<s> | offline:<s> | stopped.
export function parseBasaltStatus(s: string): StatusInfo {
  if (s.startsWith("online-ext:")) return { status: "external", uptime: 0, isExternal: true };
  if (s.startsWith("online:")) return { status: "online", uptime: parseInt(s.split(":")[1]) || 0 };
  if (s.startsWith("offline:")) return { status: "offline", uptime: parseInt(s.split(":")[1]) || 0 };
  return { status: "stopped" };
}

// Legacy tunnel status string: starting | running:<s> | restarting | stopped.
export function parseTunnelStatus(s: string): StatusInfo {
  if (s === "starting") return { status: "starting" };
  if (s.startsWith("running:")) return { status: "running", uptime: parseInt(s.split(":")[1]) || 0 };
  if (s === "restarting") return { status: "restarting" };
  return { status: "stopped" };
}

export type TunnelStateName = "starting" | "running" | "restarting" | "failed" | "stopped";

export interface TunnelState {
  state: TunnelStateName;
  pid?: number;
  uptime_secs: number;
  attempts: number;
  delay_secs: number;
  next_retry_in_secs?: number;
  last_error?: string;
}

export interface ListedTunnel extends TunnelState {
  id: number | null;
  managed: boolean;
  adopted: boolean;
  autostart: boolean;
  host?: string;
  ssh_port?: number;
  remote_spec?: string;
  keepalive_secs?: number;
  external_pid?: number;
  external_uptime_secs?: number;
}

export interface TunnelList {
  tunnels: ListedTunnel[];
  scanError?: string;
}

export type ServerStateName = "running" | "external" | "offline" | "stopped";

export interface ServerInfo {
  state: ServerStateName;
  spawned: boolean;
  external: boolean;
  health_ok: boolean;
  pid?: number;
  uptime_secs: number;
  url: string;
  selected_model?: string;
  logs_available: boolean;
  last_error?: string;
}

export const DEFAULT_TUNNEL_STATE: TunnelState = {
  state: "stopped",
  uptime_secs: 0,
  attempts: 0,
  delay_secs: 0,
};

export const DEFAULT_SERVER_INFO: ServerInfo = {
  state: "stopped",
  spawned: false,
  external: false,
  health_ok: false,
  uptime_secs: 0,
  url: "",
  logs_available: false,
};

function eventObject(payload: unknown): Record<string, unknown> | null {
  return payload !== null && typeof payload === "object" && !Array.isArray(payload)
    ? (payload as Record<string, unknown>)
    : null;
}

function numberOr(value: unknown, fallback: number): number {
  return typeof value === "number" && Number.isFinite(value) ? value : fallback;
}

function optionalNumber(value: unknown): number | undefined {
  return typeof value === "number" && Number.isFinite(value) ? value : undefined;
}

function optionalString(value: unknown): string | undefined {
  return typeof value === "string" && value.length > 0 ? value : undefined;
}

function boolOr(value: unknown, fallback: boolean): boolean {
  return typeof value === "boolean" ? value : fallback;
}

export function parseTunnelState(payload: unknown): TunnelState {
  const o = eventObject(payload);
  const rawState = o?.state;
  const state: TunnelStateName =
    rawState === "starting" ||
    rawState === "running" ||
    rawState === "restarting" ||
    rawState === "failed" ||
    rawState === "stopped"
      ? rawState
      : "stopped";
  const pid = optionalNumber(o?.pid);
  const next = optionalNumber(o?.next_retry_in_secs);
  const lastError = optionalString(o?.last_error);
  return {
    state,
    ...(pid !== undefined ? { pid } : {}),
    uptime_secs: numberOr(o?.uptime_secs, 0),
    attempts: numberOr(o?.attempts, 0),
    delay_secs: numberOr(o?.delay_secs, 0),
    ...(next !== undefined ? { next_retry_in_secs: next } : {}),
    ...(lastError !== undefined ? { last_error: lastError } : {}),
  };
}

export function parseTunnelList(payload: unknown): TunnelList {
  const o = eventObject(payload);
  const rawTunnels = Array.isArray(o?.tunnels) ? o.tunnels : [];
  const tunnels = rawTunnels.map((item): ListedTunnel => {
    const src = eventObject(item);
    const base = parseTunnelState(item);
    const rawId = src?.id;
    const id = typeof rawId === "number" && Number.isFinite(rawId) ? rawId : null;
    const host = optionalString(src?.host);
    const remote = optionalString(src?.remote_spec);
    const sshPort = optionalNumber(src?.ssh_port);
    const keepalive = optionalNumber(src?.keepalive_secs);
    const externalPid = optionalNumber(src?.external_pid);
    const externalUptime = optionalNumber(src?.external_uptime_secs);
    return {
      ...base,
      id,
      managed: boolOr(src?.managed, false),
      adopted: boolOr(src?.adopted, false),
      autostart: boolOr(src?.autostart, false),
      ...(host !== undefined ? { host } : {}),
      ...(sshPort !== undefined ? { ssh_port: sshPort } : {}),
      ...(remote !== undefined ? { remote_spec: remote } : {}),
      ...(keepalive !== undefined ? { keepalive_secs: keepalive } : {}),
      ...(externalPid !== undefined ? { external_pid: externalPid } : {}),
      ...(externalUptime !== undefined ? { external_uptime_secs: externalUptime } : {}),
    };
  });
  const scanError = optionalString(o?.scan_error);
  return {
    tunnels,
    ...(scanError !== undefined ? { scanError } : {}),
  };
}

export function parseServerInfo(payload: unknown): ServerInfo {
  const o = eventObject(payload);
  const rawState = o?.state;
  const state: ServerStateName =
    rawState === "running" || rawState === "external" || rawState === "offline" || rawState === "stopped"
      ? rawState
      : "stopped";
  const pid = optionalNumber(o?.pid);
  const selectedModel = optionalString(o?.selected_model);
  const lastError = optionalString(o?.last_error);
  return {
    state,
    spawned: boolOr(o?.spawned, false),
    external: boolOr(o?.external, false),
    health_ok: boolOr(o?.health_ok, false),
    ...(pid !== undefined ? { pid } : {}),
    uptime_secs: numberOr(o?.uptime_secs, 0),
    url: typeof o?.url === "string" ? o.url : "",
    ...(selectedModel !== undefined ? { selected_model: selectedModel } : {}),
    logs_available: boolOr(o?.logs_available, false),
    ...(lastError !== undefined ? { last_error: lastError } : {}),
  };
}

export function formatUptime(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds || 0));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = s % 60;
  if (h > 0) return `${h}h ${m}m ${sec}s`;
  if (m > 0) return `${m}m ${sec}s`;
  return `${sec}s`;
}

function formatPidUptime(pid: number | undefined, uptimeSecs: number): string {
  const parts: string[] = [];
  if (typeof pid === "number" && pid > 0) parts.push(`PID ${pid}`);
  parts.push(formatUptime(uptimeSecs));
  return parts.join(", ");
}

export function formatTunnelState(state: TunnelState, pendingStart: boolean = false): string {
  if (pendingStart || state.state === "starting") return "Подключение...";
  switch (state.state) {
    case "running":
      return `Запущен (${formatPidUptime(state.pid, state.uptime_secs)})`;
    case "restarting": {
      const secs = Math.max(0, Math.round(state.next_retry_in_secs ?? state.delay_secs ?? 0));
      return `Перезапуск через ${secs} с (попытка ${state.attempts ?? 0})`;
    }
    case "failed":
      return state.last_error ? `Ошибка: ${state.last_error}` : "Ошибка";
    default:
      return "Остановлен";
  }
}

export function formatServerState(info: ServerInfo): string {
  switch (info.state) {
    case "external":
      return info.health_ok ? "Внешний процесс (health OK)" : "Внешний процесс (health не отвечает)";
    case "running":
      return info.health_ok ? `Онлайн (${formatPidUptime(info.pid, info.uptime_secs)})` : "Не отвечает";
    case "offline":
      return "Не отвечает";
    default:
      return "Остановлен";
  }
}

// Discard a status response only if a newer sequence already applied.
export function shouldApplyStatusSeq(seq: number, appliedSeq: number): boolean {
  return seq >= appliedSeq;
}

export function serverHealth(info: ServerInfo): "online" | "offline" | null {
  if (info.state === "stopped") return null;
  if (info.state === "offline") return "offline";
  return info.health_ok ? "online" : "offline";
}

export interface TunnelUiState {
  state: TunnelStateName;
  starting: boolean;
  running: boolean;
  restarting: boolean;
  failed: boolean;
  stopped: boolean;
  active: boolean;
  canStart: boolean;
  canStop: boolean;
  label: string;
  attempts: number;
  delaySecs: number;
  nextRetryInSecs?: number;
  lastError?: string;
  pid?: number;
  uptimeSecs: number;
}

function normalizeTunnelInput(input: TunnelState | StatusInfo): TunnelState {
  if ("state" in input && typeof input.state === "string") return input;
  const legacy = input as StatusInfo;
  if (legacy.status === "starting") return { ...DEFAULT_TUNNEL_STATE, state: "starting" };
  if (legacy.status === "running") {
    return { ...DEFAULT_TUNNEL_STATE, state: "running", uptime_secs: legacy.uptime ?? 0 };
  }
  if (legacy.status === "restarting") return { ...DEFAULT_TUNNEL_STATE, state: "restarting" };
  return { ...DEFAULT_TUNNEL_STATE };
}

export function deriveTunnelUi(input: TunnelState | StatusInfo, pendingStart: boolean): TunnelUiState {
  const base = normalizeTunnelInput(input);
  const state: TunnelStateName = pendingStart ? "starting" : base.state;
  const starting = state === "starting";
  const running = state === "running";
  const restarting = state === "restarting";
  const failed = state === "failed";
  const stopped = state === "stopped";
  const active = starting || running || restarting;
  return {
    state,
    starting,
    running,
    restarting,
    failed,
    stopped,
    active,
    canStart: !active,
    canStop: active,
    label: formatTunnelState(base, pendingStart),
    attempts: base.attempts,
    delaySecs: base.delay_secs,
    ...(base.next_retry_in_secs !== undefined ? { nextRetryInSecs: base.next_retry_in_secs } : {}),
    ...(base.last_error !== undefined ? { lastError: base.last_error } : {}),
    ...(base.pid !== undefined ? { pid: base.pid } : {}),
    uptimeSecs: base.uptime_secs,
  };
}

export interface ServerUiState {
  state: ServerStateName;
  label: string;
  online: boolean;
  external: boolean;
  processPresent: boolean;
  canStop: boolean;
  canStart: boolean;
  logsHint: string | null;
  logsAvailable: boolean;
  pid?: number;
  uptimeSecs: number;
  url: string;
  selectedModel?: string;
  lastError?: string;
}

export function deriveServerUi(info: ServerInfo): ServerUiState {
  const external = info.external || info.state === "external";
  const running = info.state === "running";
  const processPresent = info.spawned || running || external;
  const logsHint =
    external || (!info.spawned && info.health_ok)
      ? "stdout/stderr недоступны: процесс запущен вне приложения"
      : null;
  return {
    state: info.state,
    label: formatServerState(info),
    online: running && info.health_ok,
    external,
    processPresent,
    // A spawned process can always be stopped, even if health is already down (crash loop).
    canStop: info.spawned,
    canStart: !processPresent,
    logsHint,
    logsAvailable: info.logs_available,
    ...(info.pid !== undefined ? { pid: info.pid } : {}),
    uptimeSecs: info.uptime_secs,
    url: info.url,
    ...(info.selected_model !== undefined ? { selectedModel: info.selected_model } : {}),
    ...(info.last_error !== undefined ? { lastError: info.last_error } : {}),
  };
}

export function formatTunnelRestarting(payload: unknown): string {
  const obj = eventObject(payload);
  const rawDelay = obj?.delay_secs;
  const delay = typeof rawDelay === "number" && Number.isFinite(rawDelay) ? rawDelay : 10;
  const rawAttempts = obj?.attempts;
  const attemptPart =
    typeof rawAttempts === "number" && Number.isFinite(rawAttempts)
      ? ` (попытка ${rawAttempts})`
      : "";
  return `Туннель перезапускается через ${delay} с${attemptPart}`;
}

export function formatTunnelRestartFailed(payload: unknown): string {
  const raw = eventObject(payload)?.attempts;
  if (typeof raw === "number" && Number.isFinite(raw)) {
    return `Туннель не восстановился после ${raw} попыток`;
  }
  return "Туннель не восстановился";
}
