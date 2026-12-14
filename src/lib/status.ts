export interface StatusInfo {
  status: "stopped" | "online" | "offline" | "running" | "restarting" | "external";
  uptime?: number;
  isExternal?: boolean;
}

// Basalt: online:<s> | online-ext:<s> | offline:<s> | stopped.
export function parseBasaltStatus(s: string): StatusInfo {
  if (s.startsWith("online-ext:")) return { status: "external", uptime: 0, isExternal: true };
  if (s.startsWith("online:")) return { status: "online", uptime: parseInt(s.split(":")[1]) || 0 };
  if (s.startsWith("offline:")) return { status: "offline", uptime: parseInt(s.split(":")[1]) || 0 };
  return { status: "stopped" };
}

// Tunnel: running:<s> | restarting | stopped. Never renamed to a Basalt state.
export function parseTunnelStatus(s: string): StatusInfo {
  if (s.startsWith("running:")) return { status: "running", uptime: parseInt(s.split(":")[1]) || 0 };
  if (s === "restarting") return { status: "restarting" };
  return { status: "stopped" };
}

function eventObject(payload: unknown): Record<string, unknown> | null {
  return payload !== null && typeof payload === "object" && !Array.isArray(payload)
    ? (payload as Record<string, unknown>)
    : null;
}

export function formatTunnelRestarting(payload: unknown): string {
  const raw = eventObject(payload)?.delay_secs;
  const delay = typeof raw === "number" && Number.isFinite(raw) ? raw : 10;
  return `Туннель упал, перезапуск через ${delay} секунд...`;
}

export function formatTunnelRestartFailed(payload: unknown): string {
  const raw = eventObject(payload)?.attempts;
  if (typeof raw === "number" && Number.isFinite(raw)) {
    return `Туннель не восстановился после ${raw} попыток`;
  }
  return "Туннель не восстановился";
}
