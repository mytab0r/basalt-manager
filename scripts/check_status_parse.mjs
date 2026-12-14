import assert from "node:assert/strict";
import {
  parseBasaltStatus,
  parseTunnelStatus,
  formatTunnelRestarting,
  formatTunnelRestartFailed,
} from "../src/lib/status.ts";

// Basalt vocabulary
assert.deepEqual(parseBasaltStatus("online:12s"), { status: "online", uptime: 12 });
assert.deepEqual(parseBasaltStatus("online-ext:0s"), { status: "external", uptime: 0, isExternal: true });
assert.deepEqual(parseBasaltStatus("offline:0s"), { status: "offline", uptime: 0 });
assert.deepEqual(parseBasaltStatus("stopped"), { status: "stopped" });

// Tunnel keeps its own vocabulary: running must not be renamed to online.
assert.deepEqual(parseTunnelStatus("running:12s"), { status: "running", uptime: 12 });
// Backoff: supervisor alive, ssh dead. Distinct from stopped so Stop stays shown.
assert.deepEqual(parseTunnelStatus("restarting"), { status: "restarting" });
assert.deepEqual(parseTunnelStatus("stopped"), { status: "stopped" });

// Event payload formatting must not leak [object Object].
assert.equal(
  formatTunnelRestarting({ delay_secs: 15 }),
  "Туннель упал, перезапуск через 15 секунд...",
);
assert.equal(formatTunnelRestarting({}), "Туннель упал, перезапуск через 10 секунд...");
assert.equal(formatTunnelRestarting(null), "Туннель упал, перезапуск через 10 секунд...");
assert.equal(
  formatTunnelRestartFailed({ attempts: 3, delay_secs: 10 }),
  "Туннель не восстановился после 3 попыток",
);
assert.equal(formatTunnelRestartFailed({}), "Туннель не восстановился");
assert.ok(!formatTunnelRestartFailed({ attempts: 2, delay_secs: 5 }).includes("[object Object]"));

console.log("status parse OK");
