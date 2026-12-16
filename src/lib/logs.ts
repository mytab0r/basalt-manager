export interface LogLine {
  id: number;
  seq: number;
  timestamp: number;
  source: "basalt" | "ssh" | "app";
  stream: string;
  text: string;
  count: number;
}

export const LOG_LIMIT = 2000;

export function mergeLogLines(
  prev: readonly LogLine[],
  incoming: readonly LogLine[],
  limit: number = LOG_LIMIT,
): LogLine[] {
  const map = new Map<number, LogLine>();
  for (const line of prev) map.set(line.id, line);
  for (const line of incoming) map.set(line.id, line);
  const merged = [...map.values()].sort((a, b) => a.seq - b.seq);
  return merged.slice(-limit);
}

export function maxLogSeq(lines: readonly LogLine[]): number | null {
  let max: number | null = null;
  for (const line of lines) {
    if (max === null || line.seq > max) max = line.seq;
  }
  return max;
}

export function logSourceLabel(source: string): string {
  switch (source) {
    case "basalt":
      return "Basalt";
    case "ssh":
      return "SSH";
    case "app":
      return "Приложение";
    default:
      return source;
  }
}

export function formatLogLine(line: LogLine): string {
  const repeat = line.count > 1 ? ` (повтор x ${line.count})` : "";
  const time = new Date(line.timestamp).toLocaleTimeString("ru-RU", {
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
  return `[${time}] [${logSourceLabel(line.source)}/${line.stream}] ${line.text}${repeat}`;
}

export function formatLogsForCopy(lines: readonly LogLine[]): string {
  return lines.map(formatLogLine).join("\n");
}
