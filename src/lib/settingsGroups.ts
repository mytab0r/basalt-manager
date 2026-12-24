export type SettingsGroupId = "launch" | "tunnel" | "config" | "models" | "advanced";

export interface SettingsGroup {
  id: SettingsGroupId;
  label: string;
}

export const SETTINGS_GROUPS: readonly SettingsGroup[] = [
  { id: "launch", label: "Запуск" },
  { id: "tunnel", label: "Туннель" },
  { id: "config", label: "Конфиг Basalt" },
  { id: "models", label: "Модели" },
  { id: "advanced", label: "Дополнительно" },
];

export interface SettingsValues {
  basalt_path: string;
  basalt_config_dir: string;
  basalt_config_file: string;
  basalt_env_path: string;
  basalt_extra_args: string;
  basalt_autostart: string;
  autostart_with_windows: string;
  models_dir: string;
  basalt_url: string;
  "tunnel.ssh_host": string;
  "tunnel.ssh_port": string;
  "tunnel.remote_spec": string;
  "tunnel.keepalive_secs": string;
  "tunnel.restart_delay_secs": string;
  "tunnel.restart_max_attempts": string;
}

export type SettingsField = keyof SettingsValues | "basalt_api_key" | "basalt_api_key_clear";

export const FIELD_GROUP: Record<SettingsField, SettingsGroupId> = {
  basalt_path: "launch",
  basalt_config_dir: "launch",
  basalt_config_file: "launch",
  basalt_autostart: "launch",
  autostart_with_windows: "launch",
  basalt_env_path: "advanced",
  basalt_extra_args: "advanced",
  basalt_api_key: "advanced",
  basalt_api_key_clear: "advanced",
  models_dir: "models",
  basalt_url: "models",
  "tunnel.ssh_host": "tunnel",
  "tunnel.ssh_port": "tunnel",
  "tunnel.remote_spec": "tunnel",
  "tunnel.keepalive_secs": "tunnel",
  "tunnel.restart_delay_secs": "tunnel",
  "tunnel.restart_max_attempts": "tunnel",
};

export const GROUP_FIELDS: Record<SettingsGroupId, SettingsField[]> = {
  launch: [
    "basalt_path",
    "basalt_config_dir",
    "basalt_config_file",
    "basalt_autostart",
    "autostart_with_windows",
  ],
  tunnel: [
    "tunnel.ssh_host",
    "tunnel.ssh_port",
    "tunnel.remote_spec",
    "tunnel.keepalive_secs",
    "tunnel.restart_delay_secs",
    "tunnel.restart_max_attempts",
  ],
  config: [],
  models: ["models_dir", "basalt_url"],
  advanced: ["basalt_api_key", "basalt_env_path", "basalt_extra_args"],
};

export function settingsFieldDomId(field: SettingsField): string {
  return `settings-field-${field.replace(/\./g, "-")}`;
}

export interface SettingsValuesInput {
  settings: {
    basalt_path?: string;
    basalt_config_dir?: string;
    basalt_config_file?: string;
    basalt_env_path?: string;
    basalt_extra_args?: string;
    basalt_autostart?: boolean;
    autostart_with_windows?: boolean;
    models_dir?: string;
    basalt_url?: string;
  };
  tunnel: {
    ssh_host: string;
    remote_spec: string;
  };
  sshPortStr: string;
  keepaliveStr: string;
  restartDelayStr: string;
  restartMaxStr: string;
}

export function buildSettingsValues(input: SettingsValuesInput): SettingsValues {
  const s = input.settings;
  return {
    basalt_path: s.basalt_path ?? "",
    basalt_config_dir: s.basalt_config_dir ?? "",
    basalt_config_file: s.basalt_config_file ?? "",
    basalt_env_path: s.basalt_env_path ?? "",
    basalt_extra_args: s.basalt_extra_args ?? "",
    basalt_autostart: String(s.basalt_autostart ?? false),
    autostart_with_windows: String(s.autostart_with_windows ?? false),
    models_dir: s.models_dir ?? "",
    basalt_url: s.basalt_url ?? "",
    "tunnel.ssh_host": input.tunnel.ssh_host,
    "tunnel.ssh_port": input.sshPortStr,
    "tunnel.remote_spec": input.tunnel.remote_spec,
    "tunnel.keepalive_secs": input.keepaliveStr,
    "tunnel.restart_delay_secs": input.restartDelayStr,
    "tunnel.restart_max_attempts": input.restartMaxStr,
  };
}

export type SettingsDirty = Record<SettingsGroupId, boolean>;

export function computeGroupDirty(
  current: SettingsValues,
  snapshot: SettingsValues | null,
  apiKeyInput: string = "",
  apiKeyClear: boolean = false,
): SettingsDirty {
  const dirty = {} as SettingsDirty;
  for (const group of SETTINGS_GROUPS) {
    let changed = false;
    if (snapshot) {
      for (const field of GROUP_FIELDS[group.id]) {
        if (field === "basalt_api_key" || field === "basalt_api_key_clear") continue;
        if (current[field] !== snapshot[field]) {
          changed = true;
          break;
        }
      }
      if (group.id === "advanced") {
        if (apiKeyInput.length > 0 || apiKeyClear) changed = true;
      }
    }
    dirty[group.id] = changed;
  }
  return dirty;
}

export function overallDirty(dirty: SettingsDirty): boolean {
  return SETTINGS_GROUPS.some((g) => dirty[g.id]);
}

export type SettingsErrors = Partial<Record<SettingsField, string>>;
export type ErrorsByGroup = Partial<Record<SettingsGroupId, SettingsErrors>>;

export function groupErrors(errors: SettingsErrors): ErrorsByGroup {
  const byGroup: ErrorsByGroup = {};
  for (const [field, message] of Object.entries(errors) as [SettingsField, string][]) {
    if (!message) continue;
    const group = FIELD_GROUP[field];
    if (!group) continue;
    byGroup[group] = { ...(byGroup[group] ?? {}), [field]: message };
  }
  return byGroup;
}

export function firstErrorGroup(errors: SettingsErrors): { group: SettingsGroupId; field: SettingsField } | null {
  for (const group of SETTINGS_GROUPS) {
    for (const field of GROUP_FIELDS[group.id]) {
      if (errors[field]) return { group: group.id, field };
    }
  }
  for (const [field, message] of Object.entries(errors) as [SettingsField, string][]) {
    if (message) return { group: FIELD_GROUP[field], field };
  }
  return null;
}

function parseIntegerStrict(v: string): number | null {
  const t = v.trim();
  if (!/^-?\d+$/.test(t)) return null;
  const n = Number(t);
  return Number.isSafeInteger(n) ? n : null;
}

export interface SettingsValidationInput {
  sshPortStr: string;
  keepaliveStr: string;
  restartDelayStr: string;
  restartMaxStr: string;
}

export function validateSettingsForm(input: SettingsValidationInput): SettingsErrors {
  const errors: SettingsErrors = {};

  if (!input.sshPortStr.trim()) {
    errors["tunnel.ssh_port"] = "Укажите порт SSH (1-65535)";
  } else {
    const n = parseIntegerStrict(input.sshPortStr);
    if (n === null) errors["tunnel.ssh_port"] = "Порт SSH должен быть целым числом";
    else if (n < 1 || n > 65535) errors["tunnel.ssh_port"] = "Порт SSH должен быть от 1 до 65535";
  }

  if (!input.keepaliveStr.trim()) {
    errors["tunnel.keepalive_secs"] = "Укажите keepalive (0 = отключить)";
  } else {
    const n = parseIntegerStrict(input.keepaliveStr);
    if (n === null) errors["tunnel.keepalive_secs"] = "Keepalive должен быть целым числом";
    else if (n < 0 || n > 3600) errors["tunnel.keepalive_secs"] = "Keepalive должен быть от 0 до 3600 секунд";
  }

  if (!input.restartDelayStr.trim()) {
    errors["tunnel.restart_delay_secs"] = "Укажите задержку перезапуска (1-3600 с)";
  } else {
    const n = parseIntegerStrict(input.restartDelayStr);
    if (n === null) errors["tunnel.restart_delay_secs"] = "Задержка перезапуска должна быть целым числом";
    else if (n < 1) errors["tunnel.restart_delay_secs"] = "Задержка перезапуска: минимум 1 с";
    else if (n > 3600) errors["tunnel.restart_delay_secs"] = "Задержка перезапуска должна быть не больше 3600 с";
  }

  if (!input.restartMaxStr.trim()) {
    errors["tunnel.restart_max_attempts"] = "Укажите максимум попыток (0 = без лимита)";
  } else {
    const n = parseIntegerStrict(input.restartMaxStr);
    if (n === null) errors["tunnel.restart_max_attempts"] = "Максимум попыток должен быть целым числом";
    else if (n < 0 || n > 1000) errors["tunnel.restart_max_attempts"] = "Максимум попыток должен быть от 0 до 1000";
  }

  return errors;
}
