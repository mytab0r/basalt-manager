import assert from "node:assert/strict";
import {
  SETTINGS_GROUPS,
  FIELD_GROUP,
  GROUP_FIELDS,
  settingsFieldDomId,
  buildSettingsValues,
  computeGroupDirty,
  overallDirty,
  groupErrors,
  firstErrorGroup,
  validateSettingsForm,
} from "../src/lib/settingsGroups.ts";

// Five sub-tabs with unique ids and labels.
assert.equal(SETTINGS_GROUPS.length, 5);
assert.deepEqual(SETTINGS_GROUPS.map((g) => g.id), ["launch", "tunnel", "config", "models", "advanced"]);
assert.deepEqual(
  SETTINGS_GROUPS.map((g) => g.label),
  ["Запуск", "Туннель", "Конфиг Basalt", "Модели", "Дополнительно"],
);
assert.equal(new Set(SETTINGS_GROUPS.map((g) => g.id)).size, 5);

// Every mapped field belongs to its group and every group field is mapped back.
for (const [field, group] of Object.entries(FIELD_GROUP)) {
  assert.ok(SETTINGS_GROUPS.some((g) => g.id === group), `${field} -> ${group}`);
}
for (const group of SETTINGS_GROUPS) {
  for (const field of GROUP_FIELDS[group.id]) assert.equal(FIELD_GROUP[field], group.id);
}

// DOM ids are unique and stable.
const ids = Object.keys(FIELD_GROUP).map((f) => settingsFieldDomId(f));
assert.equal(new Set(ids).size, ids.length);
assert.equal(settingsFieldDomId("tunnel.ssh_port"), "settings-field-tunnel-ssh_port");

// Base form values.
const baseInput = {
  settings: {
    basalt_path: "basalt-server",
    basalt_config_dir: "/cfg",
    basalt_config_file: "/cfg/basalt_config.json",
    basalt_env_path: "/env",
    basalt_extra_args: "--threads 8",
    models_dir: "/models",
    basalt_url: "http://127.0.0.1:8080/health",
  },
  tunnel: { ssh_host: "root@host", remote_spec: "172.19.0.1:8090:127.0.0.1:8080" },
  sshPortStr: "2222",
  keepaliveStr: "30",
  restartDelayStr: "10",
  restartMaxStr: "0",
};
const base = buildSettingsValues(baseInput);

// Dirty per group + overall.
const changedTunnel = buildSettingsValues({ ...baseInput, sshPortStr: "2223" });
let dirty = computeGroupDirty(changedTunnel, base, "", false);
assert.deepEqual(dirty, {
  launch: false,
  tunnel: true,
  config: false,
  models: false,
  advanced: false,
});
assert.equal(overallDirty(dirty), true);

const changedLaunch = buildSettingsValues({ ...baseInput, settings: { ...baseInput.settings, basalt_path: "other" } });
assert.deepEqual(computeGroupDirty(changedLaunch, base), {
  launch: true,
  tunnel: false,
  config: false,
  models: false,
  advanced: false,
});

const changedModels = buildSettingsValues({ ...baseInput, settings: { ...baseInput.settings, models_dir: "/m" } });
assert.equal(computeGroupDirty(changedModels, base).models, true);

const changedBasaltAutostart = buildSettingsValues({
  ...baseInput,
  settings: { ...baseInput.settings, basalt_autostart: true },
});
assert.equal(computeGroupDirty(changedBasaltAutostart, base).launch, true);
const changedAppAutostart = buildSettingsValues({
  ...baseInput,
  settings: { ...baseInput.settings, autostart_with_windows: true },
});
assert.equal(computeGroupDirty(changedAppAutostart, base).launch, true);

// API key input and clear flag mark the advanced group dirty.
assert.equal(computeGroupDirty(base, base, "sk-new", false).advanced, true);
assert.equal(computeGroupDirty(base, base, "", true).advanced, true);
assert.deepEqual(computeGroupDirty(base, base, "", false), {
  launch: false,
  tunnel: false,
  config: false,
  models: false,
  advanced: false,
});
assert.equal(overallDirty(computeGroupDirty(base, null, "x", false)), false);

// Client validation: valid form, then each field.
assert.deepEqual(
  validateSettingsForm({ sshPortStr: "2222", keepaliveStr: "0", restartDelayStr: "1", restartMaxStr: "1000" }),
  {},
);
const bad = validateSettingsForm({ sshPortStr: "0", keepaliveStr: "-1", restartDelayStr: "abc", restartMaxStr: "1001" });
assert.ok(bad["tunnel.ssh_port"]);
assert.ok(bad["tunnel.keepalive_secs"]);
assert.ok(bad["tunnel.restart_delay_secs"]);
assert.ok(bad["tunnel.restart_max_attempts"]);
assert.ok(validateSettingsForm({ sshPortStr: "1.5", keepaliveStr: "30", restartDelayStr: "10", restartMaxStr: "0" })["tunnel.ssh_port"]);
assert.ok(validateSettingsForm({ sshPortStr: "", keepaliveStr: "30", restartDelayStr: "10", restartMaxStr: "0" })["tunnel.ssh_port"]);

// Errors by group + first group/field in tab order.
const errorsByGroup = groupErrors(bad);
assert.deepEqual(Object.keys(errorsByGroup), ["tunnel"]);
assert.deepEqual(Object.keys(errorsByGroup.tunnel).sort(), [
  "tunnel.keepalive_secs",
  "tunnel.restart_delay_secs",
  "tunnel.restart_max_attempts",
  "tunnel.ssh_port",
]);
assert.deepEqual(firstErrorGroup(bad), { group: "tunnel", field: "tunnel.ssh_port" });
assert.equal(firstErrorGroup({}), null);

console.log("settings groups OK");
