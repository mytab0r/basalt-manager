// Pure helpers for the Basalt config panel. Kept free of JSON imports so the
// node helper check can load this file with type stripping.

export type ConfigLeafType = "string" | "number" | "boolean" | "null" | "array";

export interface ConfigLeaf {
  path: string;
  segments: (string | number)[];
  value: unknown;
  type: ConfigLeafType;
}

export interface FieldSpec {
  path: string;
  registryPath: string;
  kind: string;
  types?: string[];
  enumValues?: unknown[];
  constValue?: unknown;
  anyOfArray?: boolean;
  anyOfArrayItemTypes?: string[];
  anyOfHasConstTrue?: boolean;
  arrayItemTypes?: string[];
}

export interface ExistingValue {
  present: boolean;
  value: unknown;
}

export interface ParseResult {
  ok: boolean;
  skip?: boolean;
  value?: unknown;
  error?: string;
}

export const CLI_ONLY_KEYS = new Set(["server.api-key", "server.config"]);

const SECRET_KEYS = new Set([
  "api-key",
  "api_key",
  "apikey",
  "token",
  "secret",
  "password",
  "passwd",
]);

export function pathString(segments: (string | number)[]): string {
  return segments.reduce<string>(
    (acc, seg) => (typeof seg === "number" ? `${acc}[${seg}]` : acc ? `${acc}.${seg}` : String(seg)),
    "",
  );
}

export function registryKey(path: string): string {
  return path.replace(/\[\d+\]/g, "[]");
}

export function isSecretKey(path: string): boolean {
  const last = (path.split(".").pop() ?? path).replace(/\[\d+\]$/, "").toLowerCase();
  return SECRET_KEYS.has(last);
}

function leafType(value: unknown): ConfigLeafType {
  if (value === null) return "null";
  if (Array.isArray(value)) return "array";
  return typeof value === "number" ? "number" : typeof value === "boolean" ? "boolean" : "string";
}

export function flattenLeaves(value: unknown, segments: (string | number)[] = []): ConfigLeaf[] {
  if (Array.isArray(value)) {
    if (value.length === 0) {
      return [{ path: pathString(segments), segments, value, type: "array" }];
    }
    return value.flatMap((v, i) => flattenLeaves(v, [...segments, i]));
  }
  if (value !== null && typeof value === "object") {
    return Object.entries(value as Record<string, unknown>).flatMap(([k, v]) =>
      flattenLeaves(v, [...segments, k]),
    );
  }
  return [{ path: pathString(segments), segments, value, type: leafType(value) }];
}

export function getAtPath(root: unknown, segments: (string | number)[]): ExistingValue {
  let cur = root;
  for (const seg of segments) {
    if (typeof seg === "number") {
      if (!Array.isArray(cur) || seg < 0 || seg >= cur.length) return { present: false, value: undefined };
      cur = cur[seg];
    } else {
      if (cur === null || typeof cur !== "object" || Array.isArray(cur)) return { present: false, value: undefined };
      if (!Object.prototype.hasOwnProperty.call(cur, seg)) return { present: false, value: undefined };
      cur = (cur as Record<string, unknown>)[seg];
    }
  }
  return { present: true, value: cur };
}

export function setAtPath(root: unknown, segments: (string | number)[], next: unknown): unknown {
  if (segments.length === 0) return next;
  const [head, ...rest] = segments;
  if (typeof head === "number") {
    const arr = Array.isArray(root) ? root.slice() : [];
    arr[head] = setAtPath(arr[head], rest, next);
    return arr;
  }
  const obj =
    root !== null && typeof root === "object" && !Array.isArray(root)
      ? { ...(root as Record<string, unknown>) }
      : {};
  obj[head] = setAtPath(obj[head], rest, next);
  return obj;
}

// Unknown keys (raw) are collected by walking the config while pruning any
// path covered by the schema. `models` is recursed so its entries stay covered
// by schema fields; every other array is one JSON textarea leaf.
export function collectRawLeaves(
  value: unknown,
  coveredPaths: Set<string>,
  expandPaths: Set<string> = new Set(["models"]),
): ConfigLeaf[] {
  const out: ConfigLeaf[] = [];
  const walk = (v: unknown, segments: (string | number)[]) => {
    const path = pathString(segments);
    if (segments.length > 0 && coveredPaths.has(path)) return;
    if (Array.isArray(v)) {
      if (expandPaths.has(path)) {
        v.forEach((item, i) => walk(item, [...segments, i]));
      } else {
        out.push({ path, segments, value: v, type: "array" });
      }
      return;
    }
    if (v !== null && typeof v === "object") {
      for (const [k, child] of Object.entries(v as Record<string, unknown>)) {
        walk(child, [...segments, k]);
      }
      return;
    }
    if (segments.length === 0) return;
    out.push({ path, segments, value: v, type: leafType(v) });
  };
  walk(value, []);
  return out;
}

export function parseExtraArgTokens(args: string): string[] {
  const tokens: string[] = [];
  let cur = "";
  let quote: string | null = null;
  let has = false;
  for (const ch of args) {
    if (quote) {
      if (ch === quote) quote = null;
      else cur += ch;
      has = true;
    } else if (ch === '"' || ch === "'") {
      quote = ch;
      has = true;
    } else if (/\s/.test(ch)) {
      if (has) {
        tokens.push(cur);
        cur = "";
        has = false;
      }
    } else {
      cur += ch;
      has = true;
    }
  }
  if (has) tokens.push(cur);
  return tokens;
}

export function manualConfigPath(extraArgs: string | undefined): string {
  if (!extraArgs) return "";
  const tokens = parseExtraArgTokens(extraArgs);
  for (let i = 0; i < tokens.length; i++) {
    const tok = tokens[i];
    if (tok === "--config") {
      const next = tokens[i + 1];
      if (next && !next.startsWith("-") && next !== "") return next;
    } else if (tok.startsWith("--config=")) {
      const v = tok.slice("--config=".length);
      if (v !== "") return v;
    }
  }
  return "";
}

export function deriveExplicitManualConfig(settings: {
  basalt_config_file?: string;
  basalt_extra_args?: string;
}): string {
  const explicit = (settings.basalt_config_file ?? "").trim();
  if (explicit) return explicit;
  return manualConfigPath(settings.basalt_extra_args);
}

function scalarType(value: unknown): string | null {
  if (value === null) return "null";
  if (typeof value === "string") return "string";
  if (typeof value === "boolean") return "boolean";
  if (typeof value === "number" && Number.isFinite(value)) return "number";
  return null;
}

function matchesType(value: unknown, type: string): boolean {
  if (type === "integer") return typeof value === "number" && Number.isInteger(value);
  if (type === "number") return typeof value === "number" && Number.isFinite(value);
  if (type === "string") return typeof value === "string";
  if (type === "boolean") return typeof value === "boolean";
  if (type === "null") return value === null;
  return false;
}

// Frontend mirror of the backend append rule: existing indices keep their JSON
// scalar type, appended elements are scalars of a permitted type (and of the
// original element type when the original array was non-empty).
export function validateArrayValue(
  value: unknown,
  itemTypes: string[] | undefined,
  original: unknown[] | null,
): string | null {
  if (!Array.isArray(value)) return "Укажите JSON-массив";
  if (!itemTypes || itemTypes.length === 0) {
    if (!original) return null;
    for (let i = 0; i < value.length; i++) {
      if (scalarType(value[i]) === null || value[i] === null) return `Элемент ${i} должен быть скалярным`;
    }
    if (original.length > 0) {
      const expected = scalarType(original[0]);
      for (let i = 0; i < original.length; i++) {
        if (scalarType(value[i]) !== scalarType(original[i])) return `Тип элемента ${i} изменён`;
      }
      for (let i = original.length; i < value.length; i++) {
        if (scalarType(value[i]) !== expected) {
          return `Новый элемент ${i} должен быть типа ${expected}`;
        }
      }
    }
    return null;
  }
  for (let i = 0; i < value.length; i++) {
    const item = value[i];
    if (scalarType(item) === null) return `Элемент ${i} должен быть скалярным`;
    if (!itemTypes.some((t) => matchesType(item, t))) {
      return `Элемент ${i} должен быть типа ${itemTypes.join("|")}`;
    }
  }
  if (original) {
    for (let i = 0; i < original.length; i++) {
      if (scalarType(value[i]) !== scalarType(original[i])) return `Тип элемента ${i} изменён`;
    }
    if (original.length > 0) {
      const expected = scalarType(original[0]);
      for (let i = original.length; i < value.length; i++) {
        if (scalarType(value[i]) !== expected) {
          return `Новый элемент ${i} должен быть типа ${expected}`;
        }
      }
    }
  }
  return null;
}

function parseNumber(text: string, integerOnly: boolean): ParseResult {
  const t = text.trim();
  if (t === "") return { ok: false, error: "Укажите число" };
  const n = Number(t);
  if (!Number.isFinite(n)) return { ok: false, error: "Укажите конечное число" };
  if (integerOnly && !Number.isInteger(n)) return { ok: false, error: "Укажите целое число" };
  return { ok: true, value: n };
}

function parseBool(text: string): ParseResult {
  const t = text.trim();
  if (t === "true") return { ok: true, value: true };
  if (t === "false") return { ok: true, value: false };
  return { ok: false, error: "Укажите true или false" };
}

function parseJsonArray(text: string, itemTypes: string[] | undefined, original: unknown[] | null): ParseResult {
  if (text.trim() === "") return { ok: false, error: "Укажите JSON-массив" };
  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch {
    return { ok: false, error: "Невалидный JSON-массив" };
  }
  if (!Array.isArray(parsed)) return { ok: false, error: "Укажите JSON-массив" };
  const err = validateArrayValue(parsed, itemTypes, original);
  if (err) return { ok: false, error: err };
  return { ok: true, value: parsed };
}

export function parseFieldInput(spec: FieldSpec, text: string, existing: ExistingValue): ParseResult {
  const existingArray = existing.present && Array.isArray(existing.value) ? existing.value : null;
  switch (spec.kind) {
    case "anyOf": {
      if (existingArray) return parseJsonArray(text, spec.anyOfArrayItemTypes, existingArray);
      if (existing.present && typeof existing.value === "number") return parseNumber(text, false);
      if (existing.present && typeof existing.value === "boolean") return parseBool(text);
      if (existing.present && existing.value === null) return { ok: false, error: "Значение null нельзя изменить" };
      if (!existing.present && text.trim() === "") return { ok: true, skip: true };
      if (!existing.present && spec.anyOfHasConstTrue && text.trim() === "true") {
        return { ok: true, value: true };
      }
      return { ok: true, value: text };
    }
    case "multi": {
      if (existing.present) {
        if (typeof existing.value === "boolean") return parseBool(text);
        if (typeof existing.value === "number") {
          const integerOnly = (spec.types ?? []).includes("integer") && !(spec.types ?? []).includes("number");
          return parseNumber(text, integerOnly);
        }
        if (existing.value === null) return { ok: false, error: "Значение null нельзя изменить" };
        return { ok: true, value: text };
      }
      if (text === "") return { ok: true, skip: true };
      return { ok: true, value: text };
    }
    case "array": {
      if (!existing.present && text.trim() === "") return { ok: true, skip: true };
      return parseJsonArray(text, spec.arrayItemTypes, existingArray);
    }
    case "number":
    case "integer": {
      if (!existing.present && text.trim() === "") return { ok: true, skip: true };
      return parseNumber(text, spec.kind === "integer");
    }
    case "string": {
      if (!existing.present && text === "") return { ok: true, skip: true };
      return { ok: true, value: text };
    }
    case "null":
      return { ok: false, error: "Значение null нельзя изменить" };
    default:
      return { ok: false, error: "Неподдерживаемый тип поля" };
  }
}

export function validateModelsEntries(config: unknown): string | null {
  if (!config || typeof config !== "object" || Array.isArray(config)) return null;
  const models = (config as Record<string, unknown>).models;
  if (models === undefined) return null;
  if (!Array.isArray(models)) return "Поле models должно быть массивом";
  for (let i = 0; i < models.length; i++) {
    const item = models[i];
    if (!item || typeof item !== "object" || Array.isArray(item)) {
      return `models[${i}] должен быть объектом`;
    }
    const model = (item as Record<string, unknown>).model;
    if (typeof model !== "string" || model.trim() === "") {
      return `Укажите поле model в models[${i}]`;
    }
  }
  return null;
}
