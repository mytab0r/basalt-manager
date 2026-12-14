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
