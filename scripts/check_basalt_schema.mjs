import assert from "node:assert/strict";
import { schemaFields, RU_HINTS, FALLBACK_DESCRIPTION } from "../src/lib/basaltSchema.ts";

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
const expectedNoDesc = [
  "engine.diag-gpu-ref",
  "engine.diag-gpu-trace",
  "engine.diag-sleep-refuse",
  "models[].diag-gpu-ref",
  "models[].diag-gpu-trace",
  "models[].diag-sleep-refuse",
  "version",
];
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
