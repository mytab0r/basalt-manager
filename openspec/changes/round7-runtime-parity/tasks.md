# Tasks: round7-runtime-parity

## T1: Tunnel: failed launch vs lost connection (lib.rs)
- [x] Session < TUNNEL_HEALTHY_SESSION: no `Туннель: соединение потеряно`; restart backoff still
      runs; stderr tail kept as `last_error` (crash reason); attempts/streak accounting unchanged.
- [x] Stable session drop: one loss line, stderr tail -> last_error, restart path unchanged.
- [x] `Туннель восстановлен (PID N)` only after a `потеряно` was logged (lost_seen flag).
- [x] Tests updated: `tunnel_break_keeps_stderr_tail_*` uses a 120s-old spawn_instant; all supervisor tests green.

## T2: Stop stays available while Basalt crash-loops (status.ts)
- [x] `deriveServerUi.canStop = info.spawned` (was `spawned && !external`).
- [x] `check_status_parse.mjs`: spawned + health down -> canStop true.

## T3: Log timestamps (lib.rs, logs.ts, check_logs_merge.mjs)
- [x] `LogLine.timestamp: u64` unix ms captured in `LogBuffer::push`; frontend formats `[HH:MM:SS]` in `formatLogLine`.
- [x] Check script asserts the prefix with a fixed timestamp.

## T4: Preview follows every settings edit (App.tsx)
- [x] Preview effect depends on the whole `settings` object and runs after `settingsLoaded`.

## T5: Config editor shows all schema keys by default (App.tsx)
- [x] `configShowAll` default true; reset on file load keeps true; "Скрыть пустые" still available.

## T6: Tooltip flicker (tooltip.tsx)
- [x] Tooltip portal gets `pointer-events-none` so it cannot re-trigger enter/leave on the trigger.

## T7: Gates
- [x] cargo test --lib
- [x] tsc, vite build, node checks, check_no_emoji src/
- [ ] CI, PR, merge, 0.2.9, release, live Windows test (basalt_env_path hint, stop during crash loop, no flap).
