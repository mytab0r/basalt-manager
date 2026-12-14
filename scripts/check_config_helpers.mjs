import assert from "node:assert/strict";
import {
  setAtPath,
  getAtPath,
  flattenLeaves,
  isSecretKey,
  manualConfigPath,
  deriveExplicitManualConfig,
  parseFieldInput,
  validateArrayValue,
  validateModelsEntries,
  pathString,
} from "../src/lib/config.ts";

// setAtPath creates {} / [] / models[0]
assert.deepEqual(setAtPath({}, ["models", 0, "model"], "m.basalt"), { models: [{ model: "m.basalt" }] });
assert.deepEqual(setAtPath({ models: [] }, ["models", 0, "model"], "m.basalt"), {
  models: [{ model: "m.basalt" }],
});
assert.deepEqual(setAtPath({}, ["server", "debug"], true), { server: { debug: true } });
assert.deepEqual(setAtPath({}, ["engine", "control-vector-layer-range"], ["a", "b"]), {
  engine: { "control-vector-layer-range": ["a", "b"] },
});
assert.deepEqual(
  setAtPath({ models: [{ model: "a.basalt", alias: "x" }] }, ["models", 0, "alias"], "y"),
  { models: [{ model: "a.basalt", alias: "y" }] },
);
assert.deepEqual(
  setAtPath({ models: [{ model: "a.basalt" }] }, ["models", 1, "model"], "b.basalt"),
  { models: [{ model: "a.basalt" }, { model: "b.basalt" }] },
);

// getAtPath distinguishes absent from present
assert.deepEqual(getAtPath({ server: { port: 8080 } }, ["server", "port"]), { present: true, value: 8080 });
assert.deepEqual(getAtPath({}, ["server", "port"]), { present: false, value: undefined });
assert.deepEqual(getAtPath({ models: [] }, ["models", 0, "model"]), { present: false, value: undefined });

// flattenLeaves nested paths
const leaves = flattenLeaves({ server: { port: 1 }, models: [{ model: "m.basalt" }] });
assert.deepEqual(leaves.map((l) => l.path), ["server.port", "models[0].model"]);
assert.equal(pathString(["models", 0, "model"]), "models[0].model");

// isSecretKey is an exact set, not a substring
for (const k of ["server.api-key", "server.api_key", "apikey", "x.token", "secret", "password", "passwd"]) {
  assert.equal(isSecretKey(k), true, `secret: ${k}`);
}
for (const k of ["server.tokenizer", "engine.tokens-file", "server.fit-max-tokens", "server.host"]) {
  assert.equal(isSecretKey(k), false, `not secret: ${k}`);
}

// Effective config display helpers (explicit / manual)
assert.equal(deriveExplicitManualConfig({ basalt_config_file: " a.json ", basalt_extra_args: "--config b.json" }), "a.json");
assert.equal(deriveExplicitManualConfig({ basalt_extra_args: 'serve --config "other file.json" --port 1' }), "other file.json");
assert.equal(deriveExplicitManualConfig({ basalt_extra_args: "--config=other.json" }), "other.json");
assert.equal(deriveExplicitManualConfig({ basalt_extra_args: "--config --port 1" }), "");
assert.equal(manualConfigPath("--config"), "");

// Field value rules
const multiNumber = { path: "server.port", registryPath: "server.port", kind: "multi", types: ["string", "number"] };
assert.deepEqual(parseFieldInput(multiNumber, "123", { present: false, value: undefined }), { ok: true, value: "123" });
assert.deepEqual(parseFieldInput(multiNumber, "123", { present: true, value: "old" }), { ok: true, value: "123" });
assert.deepEqual(parseFieldInput(multiNumber, "8080", { present: true, value: 80 }), { ok: true, value: 8080 });
assert.equal(parseFieldInput(multiNumber, "abc", { present: true, value: 80 }).ok, false);
assert.equal(parseFieldInput(multiNumber, "Infinity", { present: true, value: 80 }).ok, false);
assert.equal(parseFieldInput(multiNumber, "yes", { present: true, value: true }).ok, false);
assert.deepEqual(parseFieldInput(multiNumber, "false", { present: true, value: true }), { ok: true, value: false });
assert.equal(parseFieldInput(multiNumber, "1", { present: true, value: null }).ok, false);

const multiBool = { path: "x", registryPath: "x", kind: "multi", types: ["boolean", "string", "number"] };
assert.deepEqual(parseFieldInput(multiBool, "true", { present: true, value: false }), { ok: true, value: true });
assert.equal(parseFieldInput(multiBool, "maybe", { present: true, value: false }).ok, false);
assert.deepEqual(parseFieldInput(multiBool, "7", { present: true, value: 1 }), { ok: true, value: 7 });

const integerField = { path: "server.vision", registryPath: "server.vision", kind: "multi", types: ["string", "integer", "null"] };
assert.deepEqual(parseFieldInput(integerField, "2", { present: true, value: 1 }), { ok: true, value: 2 });
assert.equal(parseFieldInput(integerField, "1.5", { present: true, value: 1 }).ok, false);
assert.deepEqual(parseFieldInput(integerField, "cpu", { present: true, value: "gpu" }), { ok: true, value: "cpu" });

const kvPool = { path: "engine.kv-pool", registryPath: "engine.kv-pool", kind: "anyOf", types: [], anyOfHasConstTrue: true };
assert.deepEqual(parseFieldInput(kvPool, "true", { present: false, value: undefined }), { ok: true, value: true });
assert.deepEqual(parseFieldInput(kvPool, "300000", { present: false, value: undefined }), { ok: true, value: "300000" });
assert.deepEqual(parseFieldInput(kvPool, "300000", { present: true, value: 100 }), { ok: true, value: 300000 });
assert.equal(parseFieldInput(kvPool, "x", { present: true, value: 100 }).ok, false);
assert.deepEqual(parseFieldInput(kvPool, "false", { present: true, value: true }), { ok: true, value: false });
assert.equal(parseFieldInput(kvPool, "x", { present: true, value: true }).ok, false);

const anyArray = { path: "engine.gpu", registryPath: "engine.gpu", kind: "anyOf", types: [], anyOfArray: true, anyOfArrayItemTypes: ["number"] };
assert.deepEqual(parseFieldInput(anyArray, "[0, 1]", { present: true, value: [0] }), { ok: true, value: [0, 1] });
assert.equal(parseFieldInput(anyArray, "{bad", { present: true, value: [0] }).ok, false);
assert.equal(parseFieldInput(anyArray, "{}", { present: true, value: [0] }).ok, false);
assert.equal(parseFieldInput(anyArray, '"x"', { present: true, value: [0] }).ok, false);
assert.equal(parseFieldInput(anyArray, '["x"]', { present: true, value: [0] }).ok, false);
assert.equal(parseFieldInput(anyArray, "[1]", { present: true, value: [0] }).ok, true);

const arrayField = { path: "engine.control-vector-layer-range", registryPath: "engine.control-vector-layer-range", kind: "array", types: [], arrayItemTypes: ["string", "number"] };
assert.deepEqual(parseFieldInput(arrayField, '["a", 1]', { present: false, value: undefined }), { ok: true, value: ["a", 1] });
assert.equal(parseFieldInput(arrayField, '["a", null]', { present: false, value: undefined }).ok, false);
assert.equal(parseFieldInput(arrayField, "not json", { present: false, value: undefined }).ok, false);
assert.equal(parseFieldInput(arrayField, "[]", { present: true, value: [1] }).ok, false, "shrink existing array");
assert.equal(parseFieldInput(arrayField, '[1, "x"]', { present: true, value: [1] }).ok, false, "append wrong type");
assert.equal(parseFieldInput(arrayField, "[1, 2]", { present: true, value: [1] }).ok, true);

// validateArrayValue: element types and append rules
assert.equal(validateArrayValue(["a"], ["number"], null), "Элемент 0 должен быть типа number");
assert.equal(validateArrayValue([1, "a"], ["number"], [1]), "Элемент 1 должен быть типа number");
assert.equal(validateArrayValue(["a"], ["string", "number"], [1]), "Тип элемента 0 изменён");
assert.equal(validateArrayValue([1, "a"], ["string", "number"], [1]), "Новый элемент 1 должен быть типа number");
assert.equal(validateArrayValue([1, 2], ["string", "number"], [1]), null);

// number/integer/string controls
assert.deepEqual(parseFieldInput({ path: "x", registryPath: "x", kind: "integer" }, "2", { present: true, value: 1 }), { ok: true, value: 2 });
assert.equal(parseFieldInput({ path: "x", registryPath: "x", kind: "integer" }, "1.5", { present: true, value: 1 }).ok, false);
assert.equal(parseFieldInput({ path: "x", registryPath: "x", kind: "number" }, "", { present: true, value: 1 }).ok, false);
assert.deepEqual(parseFieldInput({ path: "x", registryPath: "x", kind: "string" }, "", { present: false, value: undefined }), { ok: true, skip: true });
assert.deepEqual(parseFieldInput({ path: "x", registryPath: "x", kind: "string" }, "v", { present: false, value: undefined }), { ok: true, value: "v" });

// Models array rules
assert.equal(validateModelsEntries({ models: [] }), null);
assert.equal(validateModelsEntries({ models: [{ model: "m.basalt" }] }), null);
assert.equal(validateModelsEntries({ models: undefined }), null);
assert.ok(validateModelsEntries({ models: [{ model: "  " }] }));
assert.ok(validateModelsEntries({ models: ["m.basalt"] }));
assert.ok(validateModelsEntries({ models: [{ alias: "a" }] }));
assert.ok(validateModelsEntries({ models: "nope" }));

console.log("config helpers OK");
