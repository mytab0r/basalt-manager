# Recheck gate#2 critic, ux-fixes-round3

Дата: 2026-12-14. Ветка: feat/ux-fixes-round3 (worktree). Коммит: f63734b.
Повод: закрытие 5 majors из `reviews/gate2-critic-2026-12-14.md`.
Скоуп: только TUN-02, TUN-03, reap-гонка Basalt, guard Basalt, CI, прогоны,
быстрый скан диффа. Minors 6-9 прошлого отчёта вне скоупа. Код не менялся.

## Прогоны (реальные цифры)

| Команда | Результат |
|---|---|
| `cd src-tauri && cargo test --locked --offline` | `test result: ok. 66 passed; 0 failed; 0 ignored` (lib 66, main 0, doc 0); исполнение 0.20s |
| холодный `cargo test --locked --offline --no-run` (форс-перекомпиляция) | exit 0, 1m40s |
| то же при `mv dist` вне дерева | exit 0: `generate_context!` компилируется без `../dist` |
| `node scripts/check_status_parse.mjs` | `status parse OK`, exit 0 |
| `npx tsc --noEmit` | exit 0 |
| `python yaml.safe_load(.github/workflows/ci.yml)` | `yaml OK` |

## Пункты 1-5: что проверено

| # | Пункт | Вердикт | Evidence |
|---|---|---|---|
| 1 | TUN-02: счёт последовательных коротких сессий, сброс после 60s, лимит 10, fail+stopped, без busy-wait | PASS | `lib.rs:133-148` (`tunnel_next_attempt`), `lib.rs:596-669`; сброс только при `session >= 60s` (`:142-148,618-619`); spawn-ошибка тоже инкрементит (`:663-666`); fail -> `tunnel-restart-failed` + `active=false` + `started_at=None` -> статус `stopped` (`:623-629,704-712`); ожидание/бэкофф на `sleep(1s)`, busy-wait нет. Тест `tunnel_attempts_count_consecutive_short_sessions` проверяет именно семантику функции (reset после 60s, накопление коротких) |
| 2 | TUN-03: `tunnel_running` под замком по `try_wait`, мёртвый child чистится, статус без `active` | PASS (с регрессией UI, находка 1) | `lib.rs:150-161,704-712`; dead child -> `stopped`, не `running` (тест `tunnel_status_follows_child_not_active`) |
| 3 | Reap-гонка: `reap_basalt` единственный `try_wait`, статус читает snapshot | PASS | `get_basalt_status` не делает `try_wait` (`lib.rs:512-517`); `basalt_status_snapshot` только читает (`:212-219`); `reap_basalt` забирает exit ровно раз (`:221-231`); тест `basalt_poll_cannot_steal_exit_from_monitor` (20 опросов, child жив, reap один раз, `active` остаётся) |
| 4 | Guard Basalt: `active`, backoff держит, Stop в backoff, второй Start -> Err, атомарность | PASS (узкая гонка, находка 2) | `lib.rs:202-210,262-287` (проверка+spawn+присвоение под одним замком); backoff держит `active` (`:323-399`); Stop в backoff -> `Ok` (`:408-427`); тесты `basalt_start_refused_during_backoff`, `basalt_second_start_keeps_single_child` |
| 5 | CI: `cargo test --locked` исполняется, шаг в валидном job, yaml, без дублей | PASS (заметка 4) | `ci.yml:99-104` в job `test`; `--offline --locked` зелёный => lock актуален; cargo test только в `test`, в `check` только `cargo check`; yaml валиден |
| 6 | Прогоны | PASS | таблица выше |
| 7 | Скан диффа: panic/unwrap/error/async-lock | PASS | в неп-тестовом коде новых `unwrap/expect/panic` нет (только `Mutex::lock().unwrap()`, существующий паттерн); `let _ = new_child.start_kill()` best-effort; `stop_*` дропают guard перед `kill().await`; `get_basalt_status` дропает guard перед health-await; deadlock не найден |

## Находки

## Находка 1: в restart-backoff туннеля Stop недоступен, а Start показан и возвращает ошибку
- Gate: review (регрессия от фикса TUN-03)
- Риск: major
- Доказательство: при мёртвом ssh `tunnel_running` чистит child и статус становится
  `stopped` (`lib.rs:150-161,704-712`), хотя супервизор жив и `active=true`
  (`lib.rs:618-669`, бэкофф до 60s). Фронт считает `tunnelRunning` только по
  `status === "running"` (`src/App.tsx:868`) и рисует либо Stop, либо Start
  (`src/App.tsx:1069-1099`). В бэкоффе: Stop скрыт, Start виден, клик ->
  `start_tunnel` отклоняет по `active` -> тост "Туннель уже запущен"
  (`lib.rs:573-577`). То есть на типичном host-down пользователь до ~10 минут не
  может ни остановить супервизор, ни запустить туннель, а подпись "Не запущен"
  неверна (супервизор активно ретраит).
- Альтернатива: вернуть третье состояние `restarting` (читать `active` только чтобы
  отличить "stopped" от "restarting", но не для `running`), на фронте в этом
  состоянии показывать Stop и держать Start disabled. Rejected текущий
  child-only вариант: убирает stale `running:N s`, но теряет сигнал "идёт перезапуск"
  и возможность отмены. Именно `restarting` предлагался в прошлой находке 2.
- Статус: open

## Находка 2: узкая гонка stale-монитора Basalt может перезаписать новый child
- Gate: review (остаток от находки 4 прошлого отчёта)
- Риск: minor (окно миллисекундное, но класс = прежний orphan)
- Доказательство: монитор после проверки `!b.active` (`lib.rs:354-360`) вызывает
  `restart_cmd.spawn()` без замка, затем берёт замок и проверяет только `!b.active ||
  b.manually_stopped` (`lib.rs:371-379`), назначая `b.child = Some(new_child)`
  (`:379`). Если пользователь успел сделать Stop (active=false) и Start
  (active=true, child=Some(childB)) ровно в окне spawn->assign, стейл-монитор видит
  `active=true` и перезаписывает `childB` своим `new_child`: `childB` осиротевает,
  появляются два монитора на одном child (возвращается класс кражи exit).
  Окно = длительность `spawn()` (миллисекунды); для человека маловероятно.
- Альтернатива: добавить в условие `|| b.child.is_some()` (если child уже есть,
  это чужой старт -> `start_kill` и return). Правка в одну строку.
- Статус: open

## Находка 3: монитор Basalt одноразовый (pre-existing, не регрессия f63734b)
- Gate: review
- Риск: minor (ограничение, не блокер recheck)
- Доказательство: после успешного авто-рестарта `break` выходит из `while`, а
  `tokio::spawn`-блок заканчивается (`lib.rs:347-402`): у перезапущенного child
  больше нет монитора. Второе падение не даёт `basalt-crashed`/рестарта, child
  остаётся `Some` до ручного Stop. Статус при этом `offline` (health false), не
  `running`, и Stop в UI доступен (`basaltRunning` включает `offline`,
  `src/App.tsx:865`), поэтому "залипания в running" нет: требование пункта 3
  выполнено. Это было и в родителе (`f63734b^`), не внесено фиксом.
- Альтернатива: обернуть наблюдение/рестарт в внешний `loop`, чтобы монитор жил
  весь срок `active`. Отложить как отдельный minor.
- Статус: open (pre-existing)

## Находка 4: job `test` в CI не настраивает Rust toolchain/cache
- Gate: review
- Риск: minor
- Доказательство: `.github/workflows/ci.yml:76-104`; в `test` нет
  `dtolnay/rust-toolchain` и `Swatinem/rust-cache`, которые есть в `check`
  (`:38-45`). `cargo test --locked` полагается на предустановленный Rust образа
  `ubuntu-latest`. На hosted-раннере он есть, поэтому шаг, скорее всего, исполнится,
  но версия не запинена и не совпадает с `check`. Локально не воспроизводимо
  (здесь проверен только `--offline --locked`, зелёный). Отсутствие `npm run build`
  в `test` НЕ ломает сборку: `generate_context!` компилируется без `../dist`
  (проверено переносом `dist`).
- Альтернатива: добавить в `test` те же `Setup Rust` + `rust-cache`, что в `check`.
- Статус: open

## Находка 5: интеграция TUN-02 (событие fail + остановка супервизора) без автотеста
- Gate: review
- Риск: minor (покрытие)
- Доказательство: тест `tunnel_attempts_count_consecutive_short_sessions` проверяет
  только чистую функцию `tunnel_next_attempt` (`lib.rs:142-148`); переход
  `attempts > 10` -> `tunnel-restart-failed` + `active=false` + `stopped`
  (`lib.rs:623-629`) проверен только чтением кода (нужен `AppHandle` для emit).
  Семантика функции покрыта, сквозной сценарий нет.
- Альтернатива: вынести решение "пора сдаваться" в чистую функцию и покрыть тестом,
  либо прогнать супервизор с фейковым emit-каналом. Не блокер.
- Статус: open

## Прочее (не регрессии)

- Warning `unused variable: app` в `spawn_stderr_drain` (`lib.rs:184`) остаётся,
  предсуществующий.
- В бэкоффе Basalt Stop в UI доступен (`offline` -> `basaltRunning`), Start скрыт:
  асимметрии с туннелем нет. Находка 1 касается только туннеля.

## Итого: PASS-WITH-NOTES

Пять целевых пунктов закрыты: TUN-02 реально считает последовательные короткие
сессии и упирается в лимит с `stopped`; TUN-03 больше не показывает stale
`running`; reap-гонка Basalt устранена (статус без `try_wait`, тест 20 опросов);
guard Basalt покрывает backoff и второй старт; CI исполняет `cargo test --locked`
и status-parse, lock актуален, yaml валиден. Тесты: 66 passed / 0 failed, tsc и
status-parse зелёные.

Блокеров нет. Находка 1 (major, регрессия TUN-03) рекомендована к правке до
архива: статус `restarting` вернёт Stop во время бэкоффа и уберёт вводящий в
заблуждение Start. Находка 2 (узкая гонка stale-монитора) чинится одной строкой.
Находки 3-5: minor, не блокируют.
