import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { schemaFields, RU_HINTS, FALLBACK_DESCRIPTION } from "../src/lib/basaltSchema.ts";

const SCHEMA_SHA256 = "918f75c04c4b34e5d9c2306328db52c19a825fdaa6170cdd76a618ae6641863f";
const schemaBytes = readFileSync(new URL("../src/data/basalt_config.schema.json", import.meta.url));
assert.equal(createHash("sha256").update(schemaBytes).digest("hex"), SCHEMA_SHA256, "schema sha256");

const expectedNoDesc = [
  "engine.diag-gpu-ref",
  "engine.diag-gpu-trace",
  "engine.diag-sleep-refuse",
  "models[].diag-gpu-ref",
  "models[].diag-gpu-trace",
  "models[].diag-sleep-refuse",
  "version",
];

// Independent walk of the raw vended JSON (no schemaFields): block counts and
// rows without description must agree with the resolver output below.
const raw = JSON.parse(schemaBytes.toString("utf8"));
const defs = raw.$defs ?? {};
const allOfProps = (container) => {
  const props = {};
  for (const part of container?.allOf ?? []) {
    const name = typeof part.$ref === "string" ? part.$ref.split("/").pop() : "";
    const def = name ? defs[name] : null;
    if (def?.properties) Object.assign(props, def.properties);
  }
  return props;
};
const rawEntries = [];
if (raw.properties.version) rawEntries.push({ path: "version", node: raw.properties.version });
for (const [k, v] of Object.entries(raw.properties.server?.properties ?? {})) {
  rawEntries.push({ path: `server.${k}`, node: v });
}
const engineRawProps = {
  ...(raw.properties.engine?.properties ?? {}),
  ...allOfProps(raw.properties.engine),
};
for (const [k, v] of Object.entries(engineRawProps)) rawEntries.push({ path: `engine.${k}`, node: v });
const modelsItem = raw.properties.models?.items ?? {};
const modelsRawProps = { ...(modelsItem.properties ?? {}), ...allOfProps(modelsItem) };
for (const [k, v] of Object.entries(modelsRawProps)) {
  rawEntries.push({ path: `models[0].${k}`, node: v });
}
const rawBlocks = { version: 0, server: 0, engine: 0, models: 0 };
for (const { path } of rawEntries) {
  if (path === "version") rawBlocks.version++;
  else if (path.startsWith("server.")) rawBlocks.server++;
  else if (path.startsWith("engine.")) rawBlocks.engine++;
  else if (path.startsWith("models[0].")) rawBlocks.models++;
}
assert.deepEqual(rawBlocks, { version: 1, server: 43, engine: 162, models: 164 }, "raw JSON 1/43/162/164");
const rawNoDesc = rawEntries
  .filter(({ node }) => typeof node.description !== "string" || node.description.trim() === "")
  .map(({ path }) => path.replace(/^models\[0\]\./, "models[]."))
  .sort();
assert.deepEqual(rawNoDesc, expectedNoDesc, "raw JSON exactly 7 no-description rows");

const fields = schemaFields({});
assert.equal(fields.length, 370, "total paths");

const names = new Set(fields.map((f) => f.path.split(".").pop().replace(/\[\d+\]/g, "[]")));
assert.equal(names.size, 208, "unique names");

const blocks = { version: 0, server: 0, engine: 0, models: 0 };
for (const f of fields) {
  if (f.path === "version") blocks.version++;
  else if (f.path.startsWith("server.")) blocks.server++;
  else if (f.path.startsWith("engine.")) blocks.engine++;
  else if (f.path.startsWith("models[0].")) blocks.models++;
}
assert.deepEqual(blocks, { version: 1, server: 43, engine: 162, models: 164 }, "block layout 1/43/162/164");

assert.equal(schemaFields({ models: [] }).length, 370, "empty models template = 370");
assert.equal(schemaFields({ models: [{ model: "a.basalt" }] }).length, 206 + 164, "N=1 = 206 + 164");
assert.equal(schemaFields({ models: [{}, {}, {}] }).length, 206 + 164 * 3, "N=3 = 206 + 164*N");

const byKind = (kind) => fields.filter((f) => f.kind === kind);
const enumFields = byKind("enum");
const enumNames = new Set(enumFields.map((f) => f.path.split(".").pop().replace(/\[\d+\]/g, "[]")));
assert.equal(enumFields.length, 15, "enum paths");
assert.equal(enumNames.size, 9, "enum names");

const anyFields = byKind("anyOf");
const anyNames = new Set(anyFields.map((f) => f.path.split(".").pop().replace(/\[\d+\]/g, "[]")));
assert.equal(anyFields.length, 11, "anyOf paths");
assert.equal(anyNames.size, 8, "anyOf names");

const multiFields = byKind("multi");
assert.equal(multiFields.length, 259, "multi-type paths");
const multiCounts = {};
for (const f of multiFields) {
  const key = f.types.join("|");
  multiCounts[key] = (multiCounts[key] || 0) + 1;
}
assert.deepEqual(
  multiCounts,
  {
    "string|number": 245,
    "boolean|string|number": 10,
    "string|integer": 2,
    "string|integer|null": 2,
  },
  "multi-type breakdown 245/10/2/2",
);

const arrayPaths = byKind("array").map((f) => f.path).sort();
assert.deepEqual(
  arrayPaths,
  ["engine.control-vector-layer-range", "models[0].control-vector-layer-range"],
  "array paths",
);

const constFields = byKind("const");
assert.equal(constFields.length, 1, "const paths");
assert.equal(constFields[0].path, "version", "const path is version");
assert.equal(constFields[0].constValue, 2, "version const is 2");

const noDesc = fields.filter((f) => !f.hasDescription);
assert.deepEqual(
  noDesc.map((f) => f.registryPath).sort(),
  expectedNoDesc,
  "exactly 7 no-description rows",
);
for (const f of noDesc) {
  assert.equal(f.description, FALLBACK_DESCRIPTION, `fallback description for ${f.registryPath}`);
}

const expectedRuHints = [
  "version",
  "server.host",
  "server.port",
  "server.web-host",
  "server.web-port",
  "server.max-loaded-models",
  "server.health-loading",
  "server.max-payload-mib",
  "server.max-queue",
  "server.lazy",
  "server.debug",
  "server.open",
  "server.allowed-host",
  "server.cors-origin",
  "models[].model",
  "models[].alias",
  "models[].gpu",
  "models[].gpu-mode",
  "models[].max-running",
  "models[].vision",
  "models[].kv",
  "models[].max-context",
  "models[].temperature",
  "models[].top-p",
  "engine.kv",
  "engine.max-context",
  "engine.vram-reserve-mib",
  "engine.expert-cache",
  "engine.resident-experts",
  "engine.conversation-cache-disk-mib",
];
assert.deepEqual(Object.keys(RU_HINTS).sort(), [...expectedRuHints].sort(), "30 RU_HINTS keys");
const registryPaths = new Set(fields.map((f) => f.registryPath));
for (const key of expectedRuHints) {
  assert.ok(registryPaths.has(key), `RU_HINTS key exists in schema: ${key}`);
  assert.ok(RU_HINTS[key].label.trim().length > 0, `label for ${key}`);
  assert.ok(RU_HINTS[key].hint.trim().length > 0, `hint for ${key}`);
}

console.log(`OK ${names.size} names / ${fields.length} rows`);
