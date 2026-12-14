import schema from "../data/basalt_config.schema.json" with { type: "json" };

export const FALLBACK_DESCRIPTION = "Описание отсутствует в схеме.";

export const RU_HINTS: Record<string, { label: string; hint: string }> = {
  "version": { label: "Версия", hint: "Версия формата конфига (вендоренная схема: 2)." },
  "server.host": { label: "Хост сервера", hint: "Адрес, на котором слушает сервер. 0.0.0.0 открывает сеть, не ставьте без api-key." },
  "server.port": { label: "Порт сервера", hint: "Порт API-сервера." },
  "server.web-host": { label: "Хост веб-интерфейса", hint: "Адрес страницы управления. Нужен web-port." },
  "server.web-port": { label: "Порт веб-интерфейса", hint: "Порт страницы и её API. Пусто: общий порт с server.port." },
  "server.max-loaded-models": { label: "Максимум загруженных моделей", hint: "Сколько моделей сервер держит загруженными одновременно." },
  "server.health-loading": { label: "Health check при загрузке", hint: "Код ответа health check, пока модель загружается." },
  "server.max-payload-mib": { label: "Максимальный размер запроса (МиБ)", hint: "Предел размера тела запроса в МиБ." },
  "server.max-queue": { label: "Максимум очереди", hint: "Сколько запросов ждут в очереди." },
  "server.lazy": { label: "Ленивая загрузка", hint: "Запускать без загруженной модели и грузить по первому запросу." },
  "server.debug": { label: "Отладка", hint: "Строка лога на каждый запрос и сырой текст модели." },
  "server.open": { label: "Открывать страницу", hint: "Открыть веб-страницу после готовности сервера." },
  "server.allowed-host": { label: "Разрешённые Host", hint: "Дополнительное имя Host; \"*\" отключает проверку." },
  "server.cors-origin": { label: "CORS origin", hint: "Origin веб-страниц, которым разрешены вызовы /v1/*." },
  "models[].model": { label: "Файл модели", hint: "Путь к файлу модели .basalt." },
  "models[].alias": { label: "Имя модели", hint: "Имя модели в API." },
  "models[].gpu": { label: "GPU", hint: "Номера GPU (как в nvidia-smi) или all." },
  "models[].gpu-mode": { label: "Режим GPU", hint: "Режим распределения модели по GPU." },
  "models[].max-running": { label: "Максимум запросов", hint: "Максимум одновременно работающих запросов к модели." },
  "models[].vision": { label: "Vision", hint: "GPU для vision-сайдкара или cpu." },
  "models[].kv": { label: "Тип KV-кэша", hint: "Тип KV-кэша модели, например int8, nvfp4 или q8_0." },
  "models[].max-context": { label: "Максимальный контекст", hint: "Максимальный размер контекста модели." },
  "models[].temperature": { label: "Температура", hint: "Температура сэмплирования по умолчанию." },
  "models[].top-p": { label: "Top-p", hint: "Порог nucleus sampling." },
  "engine.kv": { label: "Тип KV-кэша", hint: "Тип KV-кэша для всех моделей." },
  "engine.max-context": { label: "Максимальный контекст", hint: "Максимальный контекст для всех моделей." },
  "engine.vram-reserve-mib": { label: "Резерв VRAM (МиБ)", hint: "Сколько VRAM не использовать." },
  "engine.expert-cache": { label: "Кэш экспертов", hint: "Размер кэша экспертов в МиБ." },
  "engine.resident-experts": { label: "Постоянные эксперты", hint: "Сколько экспертов держать в VRAM." },
  "engine.conversation-cache-disk-mib": { label: "Дисковый кэш диалогов (МиБ)", hint: "Лимит дискового кэша диалогов в МиБ." },
};

export type SchemaFieldKind =
  | "boolean"
  | "number"
  | "integer"
  | "string"
  | "null"
  | "enum"
  | "const"
  | "anyOf"
  | "array"
  | "multi";

export interface SchemaField {
  path: string;
  registryPath: string;
  segments: (string | number)[];
  kind: SchemaFieldKind;
  types: string[];
  enumValues?: unknown[];
  constValue?: unknown;
  anyOfArray: boolean;
  anyOfArrayItemTypes: string[];
  anyOfHasConstTrue: boolean;
  arrayItemTypes: string[];
  description: string;
  hasDescription: boolean;
  label: string;
  hint: string;
}

type Node = Record<string, unknown>;

const SCHEMA = schema as unknown as Node;

function typeList(t: unknown): string[] {
  if (typeof t === "string") return [t];
  if (Array.isArray(t)) return t.filter((x): x is string => typeof x === "string");
  return [];
}

function segmentsPath(segments: (string | number)[]): string {
  return segments.reduce<string>(
    (acc, seg) => (typeof seg === "number" ? `${acc}[${seg}]` : acc ? `${acc}.${seg}` : String(seg)),
    "",
  );
}

export function resolveSchemaNode(node: unknown, root: Node = SCHEMA): Node {
  if (!node || typeof node !== "object" || Array.isArray(node)) return {};
  let out: Node = { ...(node as Node) };
  if (typeof out.$ref === "string") {
    const name = out.$ref.replace(/^#\/\$defs\//, "");
    const defs = root.$defs && typeof root.$defs === "object" ? (root.$defs as Node) : {};
    const resolved = resolveSchemaNode(defs[name], root);
    const own: Node = { ...out };
    delete own.$ref;
    out = { ...resolved, ...own };
  }
  if (Array.isArray(out.allOf)) {
    const merged: Node = { ...out };
    const allOf = out.allOf as unknown[];
    delete merged.allOf;
    const props: Node = {
      ...(merged.properties && typeof merged.properties === "object" ? (merged.properties as Node) : {}),
    };
    for (const part of allOf) {
      const r = resolveSchemaNode(part, root);
      if (r.properties && typeof r.properties === "object") {
        Object.assign(props, r.properties as Node);
      }
      if (typeof r.description === "string" && typeof merged.description !== "string") {
        merged.description = r.description;
      }
      if (typeof r.type === "string" && typeof merged.type !== "string") {
        merged.type = r.type;
      }
      if (Array.isArray(r.required)) {
        const req = new Set<string>([
          ...(Array.isArray(merged.required) ? (merged.required as string[]) : []),
          ...(r.required as string[]),
        ]);
        merged.required = [...req];
      }
    }
    if (Object.keys(props).length > 0) merged.properties = props;
    out = merged;
  }
  if (out.items && typeof out.items === "object" && !Array.isArray(out.items)) {
    out = { ...out, items: resolveSchemaNode(out.items, root) };
  }
  return out;
}

function makeField(segments: (string | number)[], rawNode: unknown): SchemaField {
  const n = resolveSchemaNode(rawNode);
  const path = segmentsPath(segments);
  const registryPath = path.replace(/\[\d+\]/g, "[]");
  const declaredTypes = typeList(n.type);
  let kind: SchemaFieldKind = "string";
  let enumValues: unknown[] | undefined;
  let constValue: unknown;
  let anyOfArray = false;
  let anyOfArrayItemTypes: string[] = [];
  let anyOfHasConstTrue = false;
  let arrayItemTypes: string[] = [];

  if (Object.prototype.hasOwnProperty.call(n, "const")) {
    kind = "const";
    constValue = n.const;
  } else if (Array.isArray(n.enum)) {
    kind = "enum";
    enumValues = n.enum as unknown[];
  } else if (Array.isArray(n.anyOf)) {
    kind = "anyOf";
    for (const branchRaw of n.anyOf as unknown[]) {
      const b = resolveSchemaNode(branchRaw);
      if (Object.prototype.hasOwnProperty.call(b, "const") && b.const === true) {
        anyOfHasConstTrue = true;
      }
      const bt = typeList(b.type);
      if (bt.includes("array")) {
        anyOfArray = true;
        const items = b.items && typeof b.items === "object" ? resolveSchemaNode(b.items) : null;
        anyOfArrayItemTypes = typeList(items?.type);
      }
    }
  } else if (Array.isArray(n.type)) {
    kind = "multi";
  } else if (n.type === "array") {
    kind = "array";
    const items = n.items && typeof n.items === "object" ? resolveSchemaNode(n.items) : null;
    arrayItemTypes = typeList(items?.type);
  } else if (
    n.type === "boolean" ||
    n.type === "number" ||
    n.type === "integer" ||
    n.type === "string" ||
    n.type === "null"
  ) {
    kind = n.type;
  }

  const rawDesc = typeof n.description === "string" ? n.description : "";
  const hasDescription = rawDesc.trim() !== "";
  const description = hasDescription ? rawDesc : FALLBACK_DESCRIPTION;
  const ru = RU_HINTS[registryPath];
  return {
    path,
    registryPath,
    segments,
    kind,
    types: declaredTypes,
    enumValues,
    constValue,
    anyOfArray,
    anyOfArrayItemTypes,
    anyOfHasConstTrue,
    arrayItemTypes,
    description,
    hasDescription,
    label: ru?.label ?? path,
    hint: ru?.hint ?? description,
  };
}

function collectObjectFields(
  prefix: (string | number)[],
  properties: Node,
  out: SchemaField[],
): void {
  for (const [key, rawChild] of Object.entries(properties)) {
    const child = resolveSchemaNode(rawChild);
    const segments = [...prefix, key];
    if (child.properties && typeof child.properties === "object" && !Array.isArray(child.properties)) {
      collectObjectFields(segments, child.properties as Node, out);
    } else {
      out.push(makeField(segments, rawChild));
    }
  }
}

export function schemaFields(config?: unknown): SchemaField[] {
  const root = resolveSchemaNode(SCHEMA);
  const props = root.properties && typeof root.properties === "object" ? (root.properties as Node) : {};
  const out: SchemaField[] = [];

  if (props.version !== undefined) out.push(makeField(["version"], props.version));

  const server = resolveSchemaNode(props.server);
  if (server.properties && typeof server.properties === "object") {
    collectObjectFields(["server"], server.properties as Node, out);
  }

  const engine = resolveSchemaNode(props.engine);
  if (engine.properties && typeof engine.properties === "object") {
    collectObjectFields(["engine"], engine.properties as Node, out);
  }

  const modelsNode = resolveSchemaNode(props.models);
  const item = modelsNode.items && typeof modelsNode.items === "object" ? resolveSchemaNode(modelsNode.items) : null;

  let count = 1;
  const rawConfig =
    config !== null && typeof config === "object" && !Array.isArray(config) ? (config as Node) : null;
  const modelsValue = rawConfig?.models;
  if (Array.isArray(modelsValue) && modelsValue.length > 0) count = modelsValue.length;

  if (item?.properties && typeof item.properties === "object") {
    for (let i = 0; i < count; i++) {
      collectObjectFields(["models", i], item.properties as Node, out);
    }
  }
  return out;
}
