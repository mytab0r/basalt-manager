import assert from "node:assert/strict";
import {
  parseBasaltStatus,
  parseTunnelStatus,
  parseTunnelState,
  parseTunnelList,
  parseServerInfo,
  deriveTunnelUi,
  deriveServerUi,
  formatTunnelState,
  formatServerState,
  serverHealth,
  shouldApplyStatusSeq,
  formatTunnelRestarting,
  formatTunnelRestartFailed,
  DEFAULT_TUNNEL_STATE,
  DEFAULT_SERVER_INFO,
} from "../src/lib/status.ts";

// Legacy string parsers stay available.
assert.deepEqual(parseBasaltStatus("online:12s"), { status: "online", uptime: 12 });
assert.deepEqual(parseBasaltStatus("online-ext:0s"), { status: "external", uptime: 0, isExternal: true });
assert.deepEqual(parseBasaltStatus("offline:0s"), { status: "offline", uptime: 0 });
assert.deepEqual(parseBasaltStatus("stopped"), { status: "stopped" });
assert.deepEqual(parseTunnelStatus("starting"), { status: "starting" });
assert.deepEqual(parseTunnelStatus("running:12s"), { status: "running", uptime: 12 });
assert.deepEqual(parseTunnelStatus("restarting"), { status: "restarting" });
assert.deepEqual(parseTunnelStatus("stopped"), { status: "stopped" });

// New object parsers normalize missing/invalid fields.
assert.deepEqual(parseTunnelState({ state: "running", pid: 42, uptime_secs: 65, attempts: 1, delay_secs: 10 }), {
  state: "running",
  pid: 42,
  uptime_secs: 65,
  attempts: 1,
  delay_secs: 10,
});
assert.deepEqual(parseTunnelState({ state: "restarting", next_retry_in_secs: 7, attempts: 2, last_error: "timeout" }), {
  state: "restarting",
  uptime_secs: 0,
  attempts: 2,
  delay_secs: 0,
  next_retry_in_secs: 7,
  last_error: "timeout",
});
assert.equal(parseTunnelState(null).state, "stopped");
assert.equal(parseTunnelState({ state: "bogus" }).state, "stopped");

assert.deepEqual(
  parseServerInfo({
    state: "running",
    spawned: true,
    external: false,
    health_ok: true,
    pid: 10,
    uptime_secs: 5,
    url: "http://127.0.0.1:8080/health",
    selected_model: "m1",
    logs_available: true,
  }),
  {
    state: "running",
    spawned: true,
    external: false,
    health_ok: true,
    pid: 10,
    uptime_secs: 5,
    url: "http://127.0.0.1:8080/health",
    selected_model: "m1",
    logs_available: true,
  },
);
assert.deepEqual(parseServerInfo(null), DEFAULT_SERVER_INFO);

// Tunnel labels: starting/running/restarting countdown/failed/stopped.
const runningTunnel = { state: "running", pid: 42, uptime_secs: 65, attempts: 0, delay_secs: 10 };
assert.equal(formatTunnelState(runningTunnel), "Запущен (PID 42, 1m 5s)");
assert.equal(formatTunnelState({ ...runningTunnel, pid: undefined }), "Запущен (1m 5s)");
assert.equal(formatTunnelState(DEFAULT_TUNNEL_STATE, true), "Подключение...");
assert.equal(formatTunnelState({ ...DEFAULT_TUNNEL_STATE, state: "starting" }), "Подключение...");
assert.equal(
  formatTunnelState({ state: "restarting", uptime_secs: 0, attempts: 2, delay_secs: 10, next_retry_in_secs: 7 }),
  "Перезапуск через 7 с (попытка 2)",
);
assert.equal(
  formatTunnelState({ state: "restarting", uptime_secs: 0, attempts: 1, delay_secs: 10 }),
  "Перезапуск через 10 с (попытка 1)",
);
assert.equal(
  formatTunnelState({ state: "failed", uptime_secs: 0, attempts: 3, delay_secs: 10, last_error: "ssh: timeout" }),
  "Ошибка: ssh: timeout",
);
assert.equal(
  formatTunnelState({ state: "failed", uptime_secs: 0, attempts: 3, delay_secs: 10 }),
  "Ошибка",
);
assert.equal(formatTunnelState(DEFAULT_TUNNEL_STATE), "Остановлен");

// deriveTunnelUi under get_tunnel_state and legacy StatusInfo.
const pending = deriveTunnelUi({ ...DEFAULT_TUNNEL_STATE }, true);
assert.equal(pending.state, "starting");
assert.equal(pending.starting, true);
assert.equal(pending.active, true);
assert.equal(pending.canStop, true);
assert.equal(pending.canStart, false);
assert.equal(pending.label, "Подключение...");

const runningUi = deriveTunnelUi(runningTunnel, false);
assert.equal(runningUi.running, true);
assert.equal(runningUi.active, true);
assert.equal(runningUi.canStop, true);
assert.equal(runningUi.canStart, false);
assert.equal(runningUi.label, "Запущен (PID 42, 1m 5s)");
assert.equal(runningUi.pid, 42);
assert.equal(runningUi.uptimeSecs, 65);

const restartingUi = deriveTunnelUi(
  { state: "restarting", uptime_secs: 0, attempts: 2, delay_secs: 10, next_retry_in_secs: 7 },
  false,
);
assert.equal(restartingUi.restarting, true);
assert.equal(restartingUi.active, true);
assert.equal(restartingUi.attempts, 2);
assert.equal(restartingUi.nextRetryInSecs, 7);
assert.equal(restartingUi.label, "Перезапуск через 7 с (попытка 2)");

const failedUi = deriveTunnelUi(
  { state: "failed", uptime_secs: 0, attempts: 3, delay_secs: 10, last_error: "ssh exit 255" },
  false,
);
assert.equal(failedUi.failed, true);
assert.equal(failedUi.active, false);
assert.equal(failedUi.canStart, true);
assert.equal(failedUi.canStop, false);
assert.equal(failedUi.label, "Ошибка: ssh exit 255");
assert.equal(failedUi.lastError, "ssh exit 255");

const stoppedUi = deriveTunnelUi(DEFAULT_TUNNEL_STATE, false);
assert.equal(stoppedUi.stopped, true);
assert.equal(stoppedUi.active, false);
assert.equal(stoppedUi.canStart, true);
assert.equal(stoppedUi.label, "Остановлен");

const legacyStarting = deriveTunnelUi({ status: "starting" }, false);
assert.equal(legacyStarting.starting, true);
assert.equal(legacyStarting.label, "Подключение...");


// Tunnel manager list parser.
assert.deepEqual(parseTunnelList(null), { tunnels: [] });
assert.deepEqual(
  parseTunnelList({
    scan_error: "ps failed",
    tunnels: [
      {
        id: 0, managed: true, adopted: false, autostart: true, state: "running", pid: 11, uptime_secs: 9,
        attempts: 0, delay_secs: 10, host: "h", ssh_port: 22, remote_spec: "127.0.0.1:8090:127.0.0.1:22",
        keepalive_secs: 15,
      },
      {
        id: 7, managed: true, adopted: true, state: "restarting", pid: 12, attempts: 1,
        external_pid: 77, external_uptime_secs: 123,
      },
      { id: null, managed: false, adopted: false, state: "running", pid: 13, remote_spec: "127.0.0.1:9090:127.0.0.1:22" },
    ],
  }),
  {
    tunnels: [
      {
        state: "running", pid: 11, uptime_secs: 9, attempts: 0, delay_secs: 10, id: 0,
        managed: true, adopted: false, autostart: true, host: "h", ssh_port: 22,
        remote_spec: "127.0.0.1:8090:127.0.0.1:22", keepalive_secs: 15,
      },
      {
        state: "restarting", pid: 12, uptime_secs: 0, attempts: 1, delay_secs: 0, id: 7,
        managed: true, adopted: true, autostart: false, external_pid: 77, external_uptime_secs: 123,
      },
      {
        state: "running", pid: 13, uptime_secs: 0, attempts: 0, delay_secs: 0, id: null,
        managed: false, adopted: false, autostart: false, remote_spec: "127.0.0.1:9090:127.0.0.1:22",
      },
    ],
    scanError: "ps failed",
  },
);

// Invalid external fields are ignored rather than leaked into the UI.
const badExternal = parseTunnelList({
  tunnels: [{ id: 1, managed: true, external_pid: "77", external_uptime_secs: "5" }],
}).tunnels[0];
assert.equal("external_pid" in badExternal, false);
assert.equal("external_uptime_secs" in badExternal, false);

// Server labels: online/external/offline/stopped.
const runningServer = {
  state: "running",
  spawned: true,
  external: false,
  health_ok: true,
  pid: 10,
  uptime_secs: 5,
  url: "http://127.0.0.1:8080/health",
  logs_available: true,
};
assert.equal(formatServerState(runningServer), "Онлайн (PID 10, 5s)");
assert.equal(formatServerState({ ...runningServer, health_ok: false }), "Не отвечает");
assert.equal(
  formatServerState({ ...DEFAULT_SERVER_INFO, state: "external", external: true, health_ok: true, url: "http://x/health", logs_available: false }),
  "Внешний процесс (health OK)",
);
assert.equal(
  formatServerState({ ...DEFAULT_SERVER_INFO, state: "external", external: true, health_ok: false, logs_available: false }),
  "Внешний процесс (health не отвечает)",
);
assert.equal(formatServerState({ ...DEFAULT_SERVER_INFO, state: "offline" }), "Не отвечает");
assert.equal(formatServerState(DEFAULT_SERVER_INFO), "Остановлен");

const runningServerUi = deriveServerUi(runningServer);
assert.equal(runningServerUi.online, true);
assert.equal(runningServerUi.external, false);
assert.equal(runningServerUi.processPresent, true);
assert.equal(runningServerUi.canStop, true);
assert.equal(runningServerUi.canStart, false);
assert.equal(runningServerUi.logsHint, null);
assert.equal(runningServerUi.url, "http://127.0.0.1:8080/health");

const externalUi = deriveServerUi({
  ...DEFAULT_SERVER_INFO,
  state: "external",
  external: true,
  health_ok: true,
  url: "http://127.0.0.1:8080/health",
  logs_available: false,
});
assert.equal(externalUi.external, true);
assert.equal(externalUi.canStop, false);
assert.equal(externalUi.logsHint, "stdout/stderr недоступны: процесс запущен вне приложения");

const noLogsUi = deriveServerUi({ ...runningServer, logs_available: false });
assert.equal(noLogsUi.logsHint, null);
assert.equal(noLogsUi.logsAvailable, false);
const unspawnedHealthyUi = deriveServerUi({ ...DEFAULT_SERVER_INFO, state: "running", spawned: false, health_ok: true });
assert.equal(unspawnedHealthyUi.logsHint, "stdout/stderr недоступны: процесс запущен вне приложения");

const stoppedServerUi = deriveServerUi(DEFAULT_SERVER_INFO);
assert.equal(stoppedServerUi.canStart, true);
assert.equal(stoppedServerUi.canStop, false);
assert.equal(stoppedServerUi.processPresent, false);
assert.equal(stoppedServerUi.logsHint, null);
const offlineServerUi = deriveServerUi({ ...DEFAULT_SERVER_INFO, state: "offline" });
assert.equal(offlineServerUi.logsHint, null);

// A spawned process stays stoppable while it is crash-looping (health down / offline).
const crashedServerUi = deriveServerUi({ ...runningServer, health_ok: false, state: "offline" });
assert.equal(crashedServerUi.canStop, true);

// Health mapping for the deduped offline toast.
assert.equal(serverHealth(runningServer), "online");
assert.equal(serverHealth({ ...runningServer, health_ok: false }), "offline");
assert.equal(serverHealth({ ...DEFAULT_SERVER_INFO, state: "offline" }), "offline");
assert.equal(serverHealth(DEFAULT_SERVER_INFO), null);

// Event payload formatting must not leak [object Object].
assert.equal(
  formatTunnelRestarting({ delay_secs: 15, attempts: 2 }),
  "Туннель перезапускается через 15 с (попытка 2)",
);
assert.equal(formatTunnelRestarting({ delay_secs: 15 }), "Туннель перезапускается через 15 с");
assert.equal(formatTunnelRestarting({}), "Туннель перезапускается через 10 с");
assert.equal(formatTunnelRestarting(null), "Туннель перезапускается через 10 с");
assert.equal(
  formatTunnelRestartFailed({ attempts: 3, delay_secs: 10 }),
  "Туннель не восстановился после 3 попыток",
);
assert.equal(formatTunnelRestartFailed({}), "Туннель не восстановился");
assert.ok(!formatTunnelRestartFailed({ attempts: 2, delay_secs: 5 }).includes("[object Object]"));

// Status polling guard: in-order slow responses apply; stale ones are dropped.
assert.equal(shouldApplyStatusSeq(1, 0), true);
assert.equal(shouldApplyStatusSeq(2, 1), true);
assert.equal(shouldApplyStatusSeq(1, 2), false);

console.log("status parse OK");
