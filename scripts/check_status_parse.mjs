import assert from "node:assert/strict";
import { parseBasaltStatus, parseTunnelStatus } from "../src/lib/status.ts";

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

console.log("status parse OK");
