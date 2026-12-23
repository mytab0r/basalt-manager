import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}

// Human error messages (F-9.2): map invoke/network/parse errors to readable Russian text
export function humanError(error: unknown, context: string): string {
  const msg = error instanceof Error ? error.message : String(error);
  const lower = msg.toLowerCase();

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
  // Backend strings are already Russian and may be long (e.g. tunnel conflict
  // with PID and next step). Only stack traces and JS exception names are raw.
  const friendly = msg.trim();
  const looksRaw =
    /^(TypeError|ReferenceError|SyntaxError|Error):/.test(friendly) ||
    /\bat\s+\S+:\d+:\d+/.test(friendly) ||
    lower.includes("error:");
  if (friendly && !looksRaw) return `${context}: ${friendly}`;
  return `${context}: произошла неожиданная ошибка. Попробуйте ещё раз.`;
}
