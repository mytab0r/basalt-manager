# Gate #2 (post-code), critic: round6-robust-ui

Дата: 2026-12-16
Worktree: `/mnt/data/projects/basalt-manager/.claude/worktrees/round6-robust-ui`
Ветка: `feat/round6-robust-ui` (diff от `main`, рабочее дерево не закоммичено)
Код не изменялся. Прогон: `CARGO_TARGET_DIR=/tmp/r6-critic-target cargo test --offline --locked`
-> `140 passed; 0 failed`. Живой Windows/CDP не проверялся.

## Находка 1: last_error не заполняется при обрыве ssh (только при ошибке spawn/пробы)
- Gate: review
- Риск: major
- Доказательство: `src-tauri/src/lib.rs:1058` (супервизор пишет только app-лог
  "соединение потеряно"), `lib.rs:1071` (сброс last_error для здоровой сессии),
  `lib.rs:1171` (last_error ставится только при `spawn_fn` Err). `DrainHandles.last_stderr`
  (`lib.rs:1245-1255`) после окна пробы not moved в супервизор: на ветке `ProbeStep::Alive`
  `handles` дропается (`lib.rs:1283-1299`), супервизор его не получает.
- Сценарий: ssh отвалился (host закрыл соединение / Connection refused), delay=10,
  max=0. `get_tunnel_state` во время backoff: `state=restarting`, `attempts=1`,
  `next_retry_in_secs<=10`, `last_error=null`. При следующем успешном spawn
  (`lib.rs:1140-1153`) `last_error` снова `None` — последняя stderr-строка ssh
  потеряна. Нарушен дизайн §13 ("last_error заполняется последней redacted строкой
  stderr/ошибкой spawn/исчерпанием") и acceptance REQ-tunnel-009 ("Then state
  restarting, ... last_error заполнен"); UI в состоянии restarting не показывает
  строку "Ошибка: ..." (`App.tsx:1788-1800`), хотя это самый частый отказ.
- Альтернатива: передать `Arc<Mutex<Option<String>>>` (last_stderr) из
  `spawn_log_drain_handles` в супервизор и на выходе дочернего процесса писать
  redacted хвост в `guard.last_error` (сбрасывать при успешном spawn/healthy) —
  accepted: закрывает и acceptance, и "последней redacted строкой stderr".
  Оставить как есть — rejected: acceptance прямо требует заполненный last_error.
- Статус: open

## Находка 2: uptime туннеля не сбрасывается при перезапуске ssh
- Gate: review
- Риск: minor
- Доказательство: `src-tauri/src/lib.rs:1436` — `uptime_secs` из `state.started_at`
  (ставится один раз в `start_tunnel_with`, `lib.rs:1220`); супервизор при адопции
  нового child (`lib.rs:1140-1153`) обновляет локальный `spawned_at`, но не
  `guard.started_at`. `tunnel_status_of` (`lib.rs:1399`) использует то же поле.
- Сценарий: туннель работал 5 минут, ssh упал, через 10 с поднялся заново с новым
  PID. UI показывает "Запущен (PID 20001, 5m 20s)" — для нового процесса uptime
  фактически 1 с. Пара "PID, uptime" вводит в заблуждение.
- Альтернатива: обновлять `guard.started_at = Some(Instant::now())` в ветке
  успешного adopt (lib.rs:1144) — accepted: одна строка, соответствует смыслу
  "uptime процесса"; либо явно назвать поле временем серии — rejected: UI не
  различает.
- Статус: open

## Находка 3: fastPoll не учитывает переходное состояние сервера
- Gate: review
- Риск: minor
- Доказательство: `src/App.tsx:591-592` — `busyTunnelStart || tunnelStarting ||
  tunnelState.state === "starting" || tunnelState.state === "restarting"`.
  Дизайн §13 / REQ-ui-005: "1000 мс, если tunnel.state in {starting, restarting}
  ИЛИ server.state/busy переходный (spawned && !health_ok, запуск/остановка в
  процессе), иначе 3000 мс". `serverInfo.state === "offline"` (spawned &&
  !health_ok) и `busyBasaltStart/busyBasaltStop` в условие не входят.
- Сценарий: Basalt упал, монитор в backoff 2^N с (active=true, child=None,
  health=false -> state offline). Poll остаётся 3 с: бейдж "Не отвечает",
  появление/исчезновение PID и `last_error` обновляются с задержкой до 3 с;
  переход offline->online после рестарта тоже ловится до 3 с позже.
- Альтернатива: добавить `serverInfo.state === "offline" || busyBasaltStart ||
  busyBasaltStop` в `fastPoll` — accepted: одна строка, точно по спеке; оставить
  как есть — rejected: расхождение с acceptance "при переходных состояниях poll 1 с".
- Статус: open

## Находка 4: у Input пропал hover-стейт
- Gate: review
- Риск: minor
- Доказательство: `src/components/ui/input.tsx:38` —
  `!error && "border-strong hover:border-strong"` (до round6 было
  `border-edge hover:border-strong`). Дизайн §11: "border -> border-strong
  (hover/focus/error сохранить)"; правило проекта: 8 состояний, hover обязателен.
- Сценарий: наведение на любое поле ввода (включая все поля Settings) больше не
  даёт никакого визуального отклика: default и hover совпадают (border-strong).
- Альтернатива: hover менять на `hover:bg-sunken` или `hover:border-ink`
  (различимый переход к `--color-text-primary`/`--color-accent`), оставив
  `border-strong` базой — accepted: сохраняет essential-границу WCAG 1.4.11 и
  возвращает hover; `hover:border-strong` — rejected: это no-op.
- Статус: open

## Находка 5: тексты app-логов и stream туннеля расходятся с дизайном §13/REQ-tunnel-009
- Gate: review
- Риск: minor
- Доказательство: `src-tauri/src/lib.rs:1089` — "Туннель остановлен: исчерпаны
  попытки перезапуска" (дизайн: "Туннель: попытки исчерпаны (N)" — числа нет);
  `lib.rs:1297` и `lib.rs:1153` пишут "запущен"/"восстановлен" с stream `stdout`,
  дизайн §13 предписывает `stream stderr`; `lib.rs:1165` — "не удалось запустить
  ssh" vs дизайн "ошибка запуска ssh".
- Сценарий: пользователь ищет в ящике логов строку "попытки исчерпаны (3)" по
  спеке — видит текст без N; фильтрация/ожидания тестов по stream stderr не
  сходятся (в тестах проверяется только source=app и подстрока).
- Альтернатива: привести строки и stream к дизайну §13 — accepted: единственный
  контракт, по которому писался спек; оставить — rejected: тексты user-visible.
- Статус: open

## Находка 6: гонка optimistic Stop до того, как start_tunnel дошёл до backend
- Gate: review
- Риск: minor
- Доказательство: `src/App.tsx:897-947` — `runTunnelStart` выставляет
  `tunnelStarting=true` до `await invoke("start_tunnel")`; в этом же рендере
  кнопка Stop активна (`App.tsx:1815-1826`, disabled только `busyTunnelStop`).
  `stop_tunnel` (`lib.rs:1350-1366`) при `active=false` возвращает
  `Err("Туннель не запущен")`, `runTunnelStop` показывает error-тост
  ("Не удалось остановить туннель"); затем `start_tunnel` исполняется и
  запускает ssh, а `runTunnelStart` показывает тост "Туннель запущен (PID ...)".
- Сценарий: пользователь нажал Start и мгновенно Stop (в пределах доставки
  первого invoke): тост ошибки, затем туннель всё равно запущен, хотя Stop нажат.
  Спека "Stop в окне -> Ok-отмена" покрывает только окно после входа в backend.
- Альтернатива: в UI при `busyTunnelStart` откладывать Stop до завершения
  старт-вызова (запомнить `pendingStopRef` и вызвать stop_tunnel в `finally`
  после resolve start, либо показывать Stop disabled "Подключение..." с
  отменой после входа в backend) — accepted: устраняет противоречивый тост и
  запущенный после Stop туннель; текущее — rejected: пользователь получает
  обратное действие.
- Статус: open

## Находка 7: refreshStatuses без защиты от устаревших ответов
- Gate: review
- Риск: minor
- Доказательство: `src/App.tsx:439-470` — два invoke (`get_tunnel_state`,
  `get_server_info`) без seq/abort-гарда, `get_server_info` включает health-HTTP
  с таймаутом 3 с (`lib.rs:930` -> `basalt_health_ok` timeout 3 с). При смене
  `fastPoll` effect (`App.tsx:594-599`) перезапускается и делает немедленный
  `refreshStatuses()`; старый in-flight запрос (3 с health) может завершиться
  позже нового (1 с) и перезаписать `serverInfo`/`tunnelState` устаревшим
  состоянием до следующего тика.
- Сценарий: тоннель перешёл в restarting -> fastPoll 1 с; два параллельных
  refresh, старый с долгим health-ответом приходит после нового и откатывает
  UI-состояние на секунду.
- Альтернатива: `statusSeqRef` (как `previewSeq`/`configLoadSeqRef` в этом же
  файле) — accepted: 3 строки; оставить — rejected: мигание устаревшим статусом.
- Статус: open

## Находка 8: CI не компилирует cfg(windows) код
- Gate: review
- Риск: minor
- Доказательство: `.github/workflows/ci.yml:32-33` устанавливает target
  `x86_64-pc-windows-msvc`, но `cargo check` (`ci.yml:47-49`) идёт без
  `--target`, т.е. host-only. Windows-ветки `HideConsole for Command`
  (`lib.rs:20-26`), `std::process::Command` (`lib.rs:28-37`), `is_pid_alive`
  tasklist (`lib.rs:2411-2423`) впервые компилируются только в release.yml
  (windows-latest, по тегу). `hide_console_window_helper_accepts_both_command_types`
  (`lib.rs:7436-7441`) не имеет `cfg(windows)` и на Linux проверяет лишь no-op.
- Сценарий: опечатка/несовместимость API в `#[cfg(windows)]` ветках пройдёт все
  PR-гейты и упадёт только на релизном тэге. Дизайн §13 "Unit-тест cfg(windows)
  проверяет, что helper собирается" фактически не выполнен.
- Альтернатива: отдельный шаг `cargo check --target x86_64-pc-windows-msvc`
  (Linux host, target уже ставится в Setup Rust; либо job на windows-latest) —
  accepted: закрывает целый класс ошибок до тега; оставить — rejected: дизайн
  прямо требовал проверку сборки cfg(windows).
- Статус: open

## Находка 9: пустое состояние внешнего Basalt и inline saveError — расхождения
- Gate: review
- Риск: minor
- Доказательство: `src/App.tsx:2928` — текст "Basalt запущен вне приложения:
  вывод недоступен" vs REQ-ui-005 "Basalt запущен вне приложения: его
  stdout/stderr недоступны; логов приложения-обёртки нет". `App.tsx:1244-1250`
  + `App.tsx:2127` — backend Err показывается inline только в `saveError.group`
  (активная группа на момент ошибки); переключение под-вкладки прячет inline
  (тост живёт 5 с).
- Сценарий: пользователь нажал Сохранить на вкладке "Дополнительно", получил
  backend Err, перешёл на "Туннель" — inline ошибки нет; вернулся — снова видна.
  Тексты empty-state не совпадают со спекой дословно.
- Альтернатива: показывать `saveError` в панели любой группы (или в sticky-баре
  Save) с подписью группы; текст empty-state привести к спеке — accepted: 2
  строки; оставить — rejected: расхождение с REQ-ui-002/005.
- Статус: open

## Находка 10: несостыковка acceptance REQ-tunnel-009 с сохранённой логикой failures
- Gate: review
- Риск: minor (спека)
- Доказательство: `specs/ssh-tunnel/spec.md` acceptance: "после spawn state
  running, attempts=0"; `lib.rs:1145` ставит `guard.attempts = failures`, где
  после короткой сессии `failures = failures + 1` (`tunnel_next_attempt`,
  `lib.rs:231-237`), т.е. attempts=1. `attempts=0` получается только после
  здоровой сессии >= 60 с (`lib.rs:1063-1075`).
- Сценарий: короткий обрыв -> рестарт -> get_tunnel_state: attempts=1, что
  противоречит дословному acceptance-примеру, но соответствует REQ-tunnel-005
  ("failures сбрасывается только после сессии >= 60 с"). Тест
  `tunnel_supervisor_healthy_session_resets_and_fails_after_three_spawn_errors`
  (`lib.rs:7174`) фиксирует attempts=0 только для healthy-кейса.
- Альтернатива: поправить acceptance-пример на "attempts = число коротких
  сессий серии (0 после здоровой)" — accepted: снимает противоречие без
  изменения кода; менять логику failures — rejected: дизайн §7 запрещает.
- Статус: open

## Итого: rework

Причина: Находка 1 (major) — прямая невыполненность acceptance REQ-tunnel-009 и
дизайна §13 (last_error при обрыве ssh). Остальные — minor, но 3-7 стоит
закрыть вместе с правкой. Находка 10 — правка спеки, не кода.

Что проверено: Rust-тесты (140/140), чтение lib.rs (логи/Logger/SettingsStore/
секрет/миграция/tunnel/probe/supervisor/get_server_info/get_tunnel_state/
hide_console), App.tsx (polling, showEvent/health, туннель UI, под-вкладки,
ящик логов, фокус), status.ts/logs.ts/settingsGroups.ts, components/ui,
index.css, tokens, scripts, CI. Не проверялось: живой Windows/CDP, сборка
cfg(windows) (target не установлен локально), живой ssh.

---

# Recheck gate #2 critic (после правок по F1-F10 + feature-map), 2026-12-16

Код заморожен (v0.2.8). Замечание: во время recheck файлы ещё правились
(`lib.rs` 01:47:03, `App.tsx` 01:43:42, `ci.yml` 01:46:51, `README.md` 01:46:06);
итоговые проверки сняты с финального состояния (mtime не менялся 30+ с).
Прогоны (cwd = worktree): `cargo test --offline --locked` -> `143 passed; 0 failed`;
`npx tsc --noEmit` rc=0; `check_status_parse/check_logs_merge/check_settings_groups` OK;
`validate_contrast.py` OK; `check_no_emoji`/`lint_hardcodes` OK; `build_tokens.mjs` +
`cmp src/tokens.css` идентичны.
Ручная проверка F8 на Linux-хосте с target `x86_64-pc-windows-msvc`:
`cargo check --locked --target x86_64-pc-windows-msvc` падает
(`ring v0.17.14` -> cc-rs: `failed to find tool "lib.exe"`); в финальном `ci.yml`
cross-check с ubuntu убран, вместо него отдельный job на `windows-latest` (см. F8).

## Адресная сверка (финальное состояние)

| # | Статус | Evidence |
|---|---|---|
| F1 last_error на обрыве ssh | закрыт | `lib.rs:1049, 1079-1088` shared `last_stderr` + join drain (`initial_stderr_handle`/`stderr_handle`, timeout 500 мс); `lib.rs:1094-1102` healthy >=60с чистит, иначе `guard.last_error = stderr_tail`; `lib.rs:1167-1170` свежий `fresh_last` + `spawn_log_drain_shared` на респауне; `lib.rs:1334` `handles.stderr` передаётся в supervisor; тесты `tunnel_break_keeps_stderr_tail_and_uptime_follows_child` и др. |
| F2 uptime при adopt | закрыт | `lib.rs:1172-1181` (`now` -> `guard.started_at`), `tunnel_state_json` uptime из `started_at` |
| F3 fastPoll | закрыт | `App.tsx:595-602`: `serverInfo.state === "offline" \|\| busyBasaltStart \|\| busyBasaltStop` |
| F4 input hover | закрыт | `src/components/ui/input.tsx:38` `hover:border-ink` (база `border-strong`) |
| F5 тексты/streams | закрыт | `lib.rs:1077, 1116, 1187, 1199, 1262, 1334`: «Туннель: соединение потеряно», «Туннель: попытки исчерпаны (N)», «Туннель восстановлен (PID N)», «Туннель: ошибка запуска ssh: <err>», «Туннель запущен (PID N)», все `logger.app("stderr", ...)`; design §13 и `specs/ssh-tunnel/spec.md` приведены к тем же текстам |
| F6 Stop во время busyTunnelStart | закрыт | `App.tsx:307, 913-967`: `stopTunnelNow` вынесена; `runTunnelStop` при `busyTunnelStart` ставит `pendingTunnelStopRef`, `finally` в `runTunnelStart` вызывает `stopTunnelNow`; catch подавляет error-тост при отложенном Stop; клик Stop идёт из рендера с `busyTunnelStart=true` (guard срабатывает), finally — из замыкания клика Start (`busyTunnelStart=false`), stop реально исполняется |
| F7 statusSeqRef | закрыт | `App.tsx:435, 441, 447` |
| F8 CI windows check | закрыт | `.github/workflows/ci.yml:52-75` — отдельный job `windows-check` (`runs-on: windows-latest`): npm ci + build frontend + `cargo check --locked`; ubuntu cross-check убран (он бы падал на `ring`/`lib.exe`, воспроизведено). На windows-latest MSVC-тулчейн (lib.exe) есть, шаг корректен |
| F9 empty-state / saveError | закрыт | `App.tsx:2929` текст = спеке; saveError в sticky Save-баре с именем группы, inline по группам убран |
| F10 acceptance | закрыт | `specs/ssh-tunnel/spec.md`: `attempts=1` после короткого обрыва, `0` только после healthy >= 60 с; дизайн §13 согласован |
| F4fl logsHint | закрыт | `status.ts:270-273`: `external \|\| (!spawned && health_ok)`; stopped-variant проверен в `check_status_parse.mjs` |
| tunnel_status_line | синхронизировано | `lib.rs:1408` сигнатура с `failed` совпадает с design §13 / REQ-tunnel-007; тесты на `failed` есть |

## Открытые находки

### Н1 (minor, docs): feature-map ST-06 отстаёт от UI
- Gate: review
- Evidence: `openspec/feature-map.md:59` (ST-06) — «ERR (тост/активная группа)»;
  фактически ошибка backend показывается в sticky Save-баре с именем группы
  (`App.tsx` saveError в footer-баре настроек), inline по группам удалён.
- Риск: minor (инвентарь возможностей немного неполон). Остальное по
  feature-map/README/design/spec сверено: Flow 8 тексты, версия 0.2.8, «Туннель»
  в README, пустой state внешнего Basalt, 5 под-вкладок — совпадают.
- Альтернатива: поправить строку ST-06 на «ERR (sticky Save-бар + тост)» — accepted.
- Статус: open

## Итого recheck: PASS (с одной minor doc-находкой)

F1-F10 и F4fl закрыты и подтверждены кодом/тестами (143 passed). Н0 (красный CI)
устранён переходом windows-check на `windows-latest`. Открыт только Н1 (minor,
документация feature-map ST-06), на функциональность и CI не влияет.
