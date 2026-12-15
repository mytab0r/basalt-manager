# Gate #2 tester: round6-robust-ui (final rerun after F1-F9)

Worktree: /mnt/data/projects/basalt-manager/.claude/worktrees/round6-robust-ui
Version: 0.2.8 (package.json, src-tauri/Cargo.toml, src-tauri/tauri.conf.json, README.md)
Verdict: FAIL (3 blockers, 1 minor)

## Real gate output

- `CARGO_TARGET_DIR=/tmp/basalt-r6-test cargo test --offline --locked`: `test result: ok. 141 passed; 0 failed; 0 ignored; finished in 0.30s`; doc-tests 0; EXIT=0.
- `CARGO_TARGET_DIR=/tmp/basalt-r6-test cargo check --offline --locked`: `Finished dev profile ... in 1m 31s`; CHECK=0.
- `npx tsc --noEmit`: TSC=0.
- `npm run build`: BUILD=0, 1598 modules, dist CSS 40.15 kB, JS 328.12 kB, built in 52.31s.
- `node --experimental-strip-types scripts/check_status_parse.mjs`: `status parse OK`, RC=0.
- `check_logs_merge.mjs`: `logs merge OK`, RC=0 (including `[Basalt/stdout]`, `[SSH/stderr]`, `[Приложение/stdout]`, copy format).
- `check_settings_groups.mjs`: `settings groups OK`, RC=0.
- `check_basalt_schema.mjs`: `OK 208 names / 370 rows`, RC=0.
- `check_config_helpers.mjs`: `config helpers OK`, RC=0.
- `python3 scripts/lint_hardcodes.py src/`: Scanned 18/18, `OK: no hardcoded values found.`, RC=0.
- `python3 scripts/check_no_emoji.py src/`: Scanned 19 files, `OK: no emoji ... and no em or en dash.`, RC=0.
- `python3 scripts/validate_tokens.py tokens/`: `Parsed 14/14 token files, 475 tokens defined. OK`, RC=0.
- `node scripts/build_tokens.mjs --out /tmp/r6-tokens.css`: `wrote 265 light + 74 dark color vars`, RC=0; `cmp src/tokens.css /tmp/r6-tokens.css`: CMP=0.
- `python3 scripts/validate_contrast.py`: RC=0, required light 17/17 PASS, required dark 19/19 PASS; advisory light tertiary 2.19:1 warn (known), default border advisory 19.24:1/19.90:1 (alpha parse known).

## Fix verification F1-F9

- F1 PASS: `drain_stream` stores `logger.line(...)` redacted into `last_stderr` (src-tauri/src/lib.rs:451-457); supervisor records `stderr_tail` as `last_error` on short break (1077-1099); test `tunnel_break_keeps_stderr_tail_and_uptime_follows_child` passes. `tunnel_supervisor_failed_and_spawn_error_logs_redacted` verifies no `sk-secret123`.
- F2 PASS: adopt resets `spawned_at` and `guard.started_at = Some(now)` (1165-1172); test asserts `uptime_secs == 0` after respawn.
- F3 PASS: `fastPoll` includes `serverInfo.state === "offline"`, `busyBasaltStart`, `busyBasaltStop`, tunnel busy/starting/restarting (src/App.tsx:595-604).
- F4 PASS: input adds `!error && "border-strong hover:border-ink"` (src/components/ui/input.tsx:38); tokens/build pass.
- F5 PARTIAL: supervisor and start success texts/stream now match design §13 exact strings and always stderr (`src-tauri/src/lib.rs:1077,1116,1187,1199,1332`), tests pass. Gap: initial `spawn_fn` error in `start_tunnel_with` (1260-1272) and early-exit failure (1370-1385) set `last_error`/return Err but never call `logger.app`, while design §13 line 385 says app-logs in `supervisor/start` and REQ-tunnel-009 lists spawn error event.
- F6 FAIL: Stop pressed during in-flight `start_tunnel` sets `pendingTunnelStopRef` via closure with stale `busyTunnelStart === true` (src/App.tsx:948-952). In `runTunnelStart` finally, `setBusyTunnelStart(false)` is async React state; `await runTunnelStop()` (941-943) still sees the old `busyTunnelStart` value in its closure and takes the defer branch again, leaving `pendingTunnelStopRef = true` and never calling `invoke("stop_tunnel")`. Scenario: click Start, click Stop before 2s probe returns; tunnel remains active, contrary to REQ-ui-005/REQ-tunnel-007 cancel contract.
- F7 PASS: `statusSeqRef` increments per refresh and stale responses return early before state updates (src/App.tsx:435,441-447).
- F8 PASS (static config): CI installs `x86_64-pc-windows-msvc` target and runs `cargo check --locked --target x86_64-pc-windows-msvc` (.github/workflows/ci.yml:30-55). Live Windows check not run.
- F9 PASS: `saveError` rendered in sticky settings footer with role alert (src/App.tsx:2838-2842); external empty-state text matches design §13 (src/App.tsx:2945).
- F4fl PASS: `logsHint` is non-null only for external / `!spawned && health_ok` (`src/lib/status.ts:270-273`); check_status_parse asserts external hint and no hint for spawned running.

## Blockers

1. FAIL (blocker): F6 pending stop during Start broken due stale closure `busyTunnelStart` in `runTunnelStop` (src/App.tsx:941-952). Fix: after start resolves, invoke stop directly without re-checking stale state, or check a ref (e.g. set `busyTunnelStartRef`) / pass force flag.
2. FAIL (blocker): `get_tunnel_status` compatibility string omits `failed`. Spec REQ-tunnel-007 (openspec/changes/round6-robust-ui/specs/ssh-tunnel/spec.md:24-27) and design line 183 require `tunnel_status_line(running, active, starting, failed, uptime)` returning `failed`; implementation `tunnel_status_line` still 4 args and returns `stopped` when `failed == true` (src-tauri/src/lib.rs:1407-1418, 1440-1447). `get_tunnel_state` correctly returns `failed`, but compatibility command contract is violated.
3. FAIL (blocker): docs/feature-map stale after F5. `openspec/feature-map.md:148,150,152` still names old texts (`Туннель: соединение потеряно, перезапуск`, `Туннель: соединение восстановлено (PID: N)`, `Туннель: не удалось запустить ssh: ...`, `Туннель остановлен: исчерпаны попытки перезапуска`), while code/design §13 use exact new texts `Туннель: соединение потеряно`, `Туннель восстановлен (PID N)`, `Туннель: ошибка запуска ssh: ...`, `Туннель: попытки исчерпаны (N)`.

## Minor

- FAIL (minor): start tunnel spawn/early-exit errors are not written to Logger.app (see F5). Either log there per design or narrow design/spec wording to supervisor-only.

## Not checked

- Windows live console window and CDP/UI render checks: not verified in this environment (static code/CI config only).
- No live SSH host or live Basalt binary run.
- `tasks.md` checkboxes remain all `[ ]` (count `[x]` = 0), including T15/T16; archive-ready pending checkbox update and blockers above.
