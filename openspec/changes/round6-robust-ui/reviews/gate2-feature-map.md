# Gate #2 (post-code), feature-map/use-case регрессия: round6-robust-ui

Дата: 2026-12-16
Worktree: `/mnt/data/projects/basalt-manager/.claude/worktrees/round6-robust-ui` (ветка `feat/round6-robust-ui`, рабочее дерево)
Код не изменялся. Прочитано: `openspec/feature-map.md`, `openspec/specs/*`, дельты
`openspec/changes/round6-robust-ui/{proposal,design,tasks}.md` и `specs/*` (REQ-basalt-022..026,
REQ-tunnel-007..010, REQ-settings-001..003, REQ-ui-001..005, design §13), реализация
(`src/App.tsx`, `src/lib/*`, `src/components/ui/*`, `src/index.css`, `src/tokens.css`, `tokens/*`,
`src-tauri/src/lib.rs`, `scripts/*`, `tests/fixtures/script_parity.json`).
Сверено с `reviews/gate2-tester.md` (автопроверки) независимо по пользовательским сценариям.

## Вердикт

GATE #2 feature-map/use-case: PASS с замечаниями (без Critical).
Ключевые сценарии владельца реализованы; F1 прямо противоречит design §13 / REQ-tunnel-009
(last_error после обрыва ssh) и виден владельцу в типовом сценарии.

## Прогоны (cwd = worktree)

- `npx tsc --noEmit` -> rc=0.
- `node --experimental-strip-types scripts/check_status_parse.mjs` -> `status parse OK`.
- `node --experimental-strip-types scripts/check_logs_merge.mjs` -> `logs merge OK`.
- `node --experimental-strip-types scripts/check_settings_groups.mjs` -> `settings groups OK`.
- `python3 scripts/validate_contrast.py` -> `OK: all required contrast pairs pass WCAG 2.2 minimums.`
- `python3 scripts/lint_hardcodes.py src/` -> OK (18 файлов); `check_no_emoji.py src/` -> OK.
- `node scripts/build_tokens.mjs --out /tmp/r6chk.css && cmp src/tokens.css /tmp/r6chk.css` -> одинаково.
- `cd src-tauri && cargo test --offline --locked` (CARGO_TARGET_DIR=общий target): запуск в фоне,
  фоновый прогон не завершился за отведённое время (exit 144, вывода нет); в gate2-tester тот же прогон = 134 passed (0 failed). Повторно не запускался.

## Сценарии владельца: сверка

| Сценарий | Статус | Evidence |
|---|---|---|
| Windows: туннель не открывает консольное окно | статически OK, живьём НЕ проверено | `hide_console` (CREATE_NO_WINDOW 0x08000000) в `spawn_ssh` `lib.rs:1006-1008`, рестарты supervisor идут через тот же `spawn_fn` (`lib.rs:1138, 1187`), `start_basalt` `lib.rs:578`, restart `lib.rs:688`; `tokio::process::Command::creation_flags` существует (tokio 1.54 src `process/mod.rs:675`) |
| Обрыв ssh -> «Перезапуск через N с (попытка X)» | OK | `lib.rs:1058-1115` (attempts=failures, next_retry_at, delay из захваченного launch); `status.ts:160-163`; poll 1 с (`App.tsx:591-599`); тост один на серию (`lib.rs:1102-1108`), без xN |
| last_error при обрыве ssh | НЕТ в типовом случае | F1 |
| «соединение потеряно» / «соединение восстановлено (PID N)» в app-логах | OK | `lib.rs:1058, 1151-1154`; тест `tunnel_supervisor_logs_exit_and_restored_once` `lib.rs:7443-7493` |
| Повторные потери агрегируются (повтор x N) | Частично | F2 |
| Восстановление -> running с PID/uptime | OK | `lib.rs:1145` (spawned_at/started_at), `tunnel_state_json` `lib.rs:1421-1448` |
| Basalt: онлайн/внешний/не отвечает/остановлен, PID/uptime/URL/модель | OK | `build_server_info` `lib.rs:867-898`; `formatServerState` `status.ts:171-182`; карточка `App.tsx:1694-1792`, footer `App.tsx:2846-2870` |
| Внешний Basalt: пояснение про stdout/stderr | OK | `App.tsx:1712-1714` + `status.ts:270-273`; в drawer текст короче спеки (F5) |
| Live-логи с любой вкладки, source Basalt/SSH/Приложение | OK | poll всегда 1 с `App.tsx:682-688`; `logs.ts:32-48`; drawer `App.tsx:2872-2948` |
| 5 под-вкладок настроек | OK | `settingsGroups.ts:8-14`; `App.tsx:2102-2134` (roving, aria-controls/labelledby, flex-wrap) |
| write-only ключ, clear, migration_error баннер | OK | `App.tsx:2641-2703`, `2143-2153`; `lib.rs:3996-4011` |
| Модели/конфиг/обновления/трей/авто-перезапуск Basalt | OK (без регрессий в diffs) | `git diff main` по соответствующим блокам |
| 280px / клавиатура / aria / тема | статически OK, браузер НЕ проверен | разметка flex-wrap/whitespace-nowrap, focus trap `App.tsx:1076-1122`; contrast-gate зелёный |

## Findings

### F1 (Major): last_error не заполняется после обрыва ssh в supervisor
- Что: в supervisor строки stderr переподключённого ssh уходят только в лог (`spawn_log_drain`
  без shared last, `lib.rs:1141`), а в ветке потери соединения `guard.last_error` не пишется
  (`lib.rs:1058-1074`), сбрасывается лишь при healthy (`lib.rs:1069-1073`). last_error ставится
  только на ошибке spawn (`lib.rs:1164-1172`) и в окне пробы старта (`lib.rs:1334-1343`).
- Почему это дыра: типовая потеря (ssh стартует, через N секунд падает с "Connection reset") даёт
  state=restarting и UI «Перезапуск через N с (попытка X)» без строки ошибки; после `failed`
  с max попытками label `formatTunnelState` (`status.ts:164-165`) сводится к голому "Ошибка",
  потому что last_error=None. design.md §13 требует «last_error заполняется последней redacted
  строкой stderr», REQ-tunnel-009 acceptance: «last_error заполнен».
- Evidence: тесты покрывают только spawn-error и старт-пробу (`lib.rs:7497-7551`, `7553-7588`);
  в `tunnel_supervisor_*` проверка last_error отсутствует для ssh-stderr.
- Fix (направление): отдавать в supervisor `spawn_log_drain_handles` (shared last_stderr) и при
  обнаружении exited писать `guard.last_error = Some(redact_text(...))` из последней строки (или
  из app-строки «соединение потеряно»), тест: ssh `echo boom >&2; sleep 0.2` -> state=restarting,
  last_error содержит boom.

### F2 (Minor): «повтор x N» для app-строки потери соединения работает только подряд
- `logger.app("stderr", "Туннель: соединение потеряно, перезапуск")` (`lib.rs:1058`) пишется при
  каждом обрыве; между обрывами вставляется «восстановлен», поэтому LogBuffer не агрегирует
  (`lib.rs:322-330` сравнение с хвостом), count остаётся 1. Ожидание владельца «повторные потери
  агрегируются (повтор x N)」 выполняется только для подряд идущих одинаковых строк (ssh stderr,
  ошибки spawn). Не проверено на живом ssh: возможно, владелец имел в виду именно ssh-строки.

### F3 (Minor): fastPoll не учитывает серверную часть спеки
- design.md §13 и REQ-ui-005: poll 1 с «пока туннель starting/restarting либо сервер
  переходный/занят». В `App.tsx:591-592` fastPoll = только busyTunnelStart/tunnelStarting/
  starting/restarting. При Start/Stop Basalt (`busyBasaltStart/busyBasaltStop`) и при
  spawned && !health_ok poll остаётся 3 с.

### F4 (Minor): при остановленном Basalt показывается «процесс запущен вне приложения»
- `deriveServerUi` (`status.ts:270-273`): `logsHint = external || !logs_available ? "..." : null`;
  для stopped `logs_available=false`, `App.tsx:1299, 1712-1714` рендерит подсказку. Это дефолтное
  состояние запуска приложения. `check_status_parse.mjs` stopped-variant не проверяет.

### F5 (Minor): empty-state drawer для внешнего Basalt короче спеки
- `App.tsx:2928`: "Basalt запущен вне приложения: вывод недоступен" без второй части REQ-ui-005
  ("его stdout/stderr недоступны; логов приложения-обёртки нет"). Текст спеки сам спорный
  (app-логи при внешнем Basalt бывают), но расхождение с дельтой зафиксировать нужно.

### F6 (Minor): у Input нет визуального hover-состояния
- `input.tsx:38` `!error && "border-strong hover:border-strong"` (было `border-edge hover:border-strong`
  в main). Border на hover не отличается; требование 8 состояний (CLAUDE.md). Статически проверено;
  в браузере не рендерилось.

### F7 (Minor): openspec/feature-map.md не обновлён под round6
- `feature-map.md:7` версия 0.2.4 (факт 0.2.7 в `tauri.conf.json:4`); S-03/S-07/T-09/Flow 2/6/7
  ссылаются на `get_basalt_status`/`get_tunnel_status`, "панель логов только на Server",
  строки App.tsx, которых больше нет (S-07, T-09, Flow 9). Инвентарь возможностей расходится
  с реализацией (нет get_server_info/get_tunnel_state/drawer/под-вкладок/секрета).

### Наблюдение (не finding): pre-existing
- `duration-fast` класс у Input не генерируется Tailwind (0 вхождений в `dist/assets/*.css`),
  был и в main.

## Не проверено статически (нужны Windows/CDP/живой ssh)
- Фактическое отсутствие консольного окна при Start Basalt, запуске/рестарте туннеля (T14, окно).
- Живой ssh: обрыв/восстановление, реальная агрегация строк, таймер countdown в браузере.
- NSIS/installer, Windows-права файла секрета, `.old` recovery на Windows, CDP-прогон из T14.
