# Gate#2 critic (post-code), ux-fixes-round3

Дата: 2026-12-14. Ветка: feat/ux-fixes-round3 (worktree).
Поверхность: `git diff main...HEAD`, все 7 blocker + 7 major из
`reviews/usecase-audit-*.md`, и новые дефекты, внесённые фиксами.
Код не менялся. Живой Tauri-прогон невозможен (нет дисплея), поэтому
lifecycle-поведение проверено по коду; внешний HF API проверен живыми curl.

## Прогон (реальные цифры)

| Команда | Результат |
|---|---|
| `cd src-tauri && cargo test --offline` | `test result: ok. 61 passed; 0 failed` (0.03s); 3 suites |
| `node scripts/check_status_parse.mjs` | `status parse OK`, exit 0 |
| `npx tsc --noEmit` | exit 0 |
| `curl -s 'https://huggingface.co/api/models/unsloth/Qwen3-8B-GGUF?blobs=true'` | 200, 31 sibling, `has_size=True`, 25 gguf, largest `Qwen3-8B-BF16.gguf` 16388044384 |
| `curl 'https://huggingface.co/api/models/unsloth%2FQwen3-8B-GGUF?blobs=true'` | 400 `repo name includes an url-encoded slash` |
| `curl 'https://huggingface.co/api/models/unsloth/Qwen3-8B-GGUF'` (без blobs) | 200, `has_size=False` |
| `curl -I .../resolve/main/Qwen3-8B-Q8_0.gguf` | 302 (файл есть) |
| `curl -I .../resolve/main/unsloth_Qwen3-8B-GGUF.gguf` (fallback) | 404 |
| `cargo test` warning | `unused variable: app` в `spawn_stderr_drain` (предсуществующее, не регрессия) |

CI-факт: `.github/workflows/ci.yml:101` запускает
`cargo test --locked --no-run` (только компиляция тестов), а
`scripts/check_status_parse.mjs` не подключён ни в `package.json`, ни в CI.

## Findings

## Находка 1: TUN-02 не починен: попытки сбрасываются на любом успешном spawn, host-down крутится вечно
- Gate: review
- Риск: major
- Доказательство: `src-tauri/src/lib.rs:580-590` - в `Ok(spawn_ssh)` стоит
  `attempts = 0`, хотя spawn успешен и при мёртвом хосте (ssh падает уже
  после spawn). 10-попыточный бюджет считает только ошибки `Command::spawn`
  (нет бинаря ssh), а не падения ssh. При недоступном хосте цикл
  бесконечный, `tunnel-restart-failed` (`:552-558`) недостижим.
- Альтернатива: считать попытки по "быстрым" падениям (сбрасывать
  `attempts` только после N секунд живой сессии) или не сбрасывать вовсе до
  явного Stop. Rejected текущий вариант: он не даёт заявленного "10 попыток
  и видимый failed".
- Статус: open

## Находка 2: TUN-03 не починен: статус туннеля считается по active, а не по child
- Gate: review
- Риск: major
- Доказательство: `src-tauri/src/lib.rs:633-644` reap-ит мёртвый child
  (`:636-639`), но строка статуса строится по `tunnel.active` (`:641-644`),
  который при рестарт-петле всегда true. Мёртвый ssh показывает "running:N s",
  Stop доступен. С находкой 1 это "вечный Активен" для host-down - ровно
  исходный симптом TUN-03.
- Альтернатива: отдавать `restarting` отдельным состоянием или считать
  running по child + backoff-флагу с явной семантикой. Rejected текущий:
  комментарий "dead ssh never reads as running" не соответствует коду.
- Статус: open

## Находка 3: get_basalt_status забирает exit у монитора: авто-рестарт и crash-toast теряются
- Gate: review
- Риск: major (внесено фиксом SYS-03)
- Доказательство: монитор ждёт child каждые 500 мс и выходит без рестарта,
  если child стал `None` (`src-tauri/src/lib.rs:240-249`); в это же время
  `get_basalt_status` (опрос каждые 3 с, `src/App.tsx:441`) сам делает
  `try_wait` и обнуляет child (`src-tauri/src/lib.rs:438-446`). Если опрос
  статуса успел первым (окно до 500 мс, ~8-17% падений), монитор видит
  `None` -> `return`: нет `basalt-crashed`, нет рестарта, tray остаётся
  зелёным, статус "stopped".
- Альтернатива: не чистить child в `get_basalt_status` (только вычислять
  `spawned` через `try_wait` без записи), либо один общий reconcile с явным
  признаком "кто владеет exit". Rejected текущий: два владельца одного
  `Option<Child>`.
- Статус: open

## Находка 4: guard двойного старта Basalt не покрывает backoff: второй процесс и потеря ссылки
- Gate: review
- Риск: major (SYS-03 закрыт частично)
- Доказательство: `start_basalt` проверяет только `child.is_some()`
  (`src-tauri/src/lib.rs:208-210`); во время backoff child уже None
  (`:253-262`), статус показывает "stopped", UI рисует Start
  (`src/App.tsx:1024`). Старт из UI спавнит процесс, а старый монитор после
  `sleep` спавнит второй и перезаписывает `b.child`
  (`src-tauri/src/lib.rs:305-321`) - первый процесс orphan, двойной запуск.
  Для туннеля этот класс закрыт флагом `active` (`:507-511`), для Basalt нет.
- Альтернатива: добавить `restarting/active` в `BasaltState`, включить в
  guard и в статус (Start disabled до конца backoff), и проверить
  `child.is_some()/manually_stopped` под тем же замком перед присвоением.
- Статус: open

## Находка 5: у lifecycle-фиксов нет ни одного автотеста; self-check не в CI
- Gate: review
- Риск: major (процесс)
- Доказательство: в `mod tests` нет тестов на `stop_basalt` после старта
  (fake-exe), на reap в `get_basalt_status`, на `active`/второй старт
  супервизора, на сброс попыток. Единственный новый тест
  `scripts/check_status_parse.mjs` не подключён к `package.json`/CI; CI
  выполняет `cargo test --no-run`, то есть тесты не запускаются
  (`.github/workflows/ci.yml:101`). Находки 1-4 существующими тестами не
  ловятся.
- Альтернатива: fake-exe юнит-тесты состояния (child ownership, backoff
  guard, reap) и запуск `cargo test` + `node scripts/check_status_parse.mjs`
  в CI.
- Статус: open

## Находка 6: tunnel uptime не сбрасывается после рестарта, текст тоста неверен
- Gate: review
- Риск: minor
- Доказательство: при relaunch не обновляется `started_at`
  (`src-tauri/src/lib.rs:588-590`), `running:N s` считает от первого старта;
  тост "перезапуск через 10 секунд" (`src/App.tsx:434`) показан на каждой
  попытке, а задержка растёт `10*attempts` (`src-tauri/src/lib.rs:563`).
- Альтернатива: `guard.started_at = Some(Instant::now())` при успешном
  relaunch; текст без числа.
- Статус: open

## Находка 7: get_model_info по-прежнему кодирует слэш и получает 400
- Gate: review
- Риск: minor
- Доказательство: `src-tauri/src/lib.rs:998` использует
  `urlencoding::encode(&model_id)`; живой замер: encoded slash -> 400.
  Команда зарегистрирована (`:30`), но фронтом не вызывается. A01 её не
  касается, но тот же класс бага остался в дереве.
- Альтернатива: raw slash, как в `model_files_url` (`:1048-1050`), либо
  удалить мёртвую команду.
- Статус: open

## Находка 8: шардированный GGUF скачивается одним шардом
- Gate: review
- Риск: minor
- Доказательство: `pick_largest_gguf` (`src-tauri/src/lib.rs:1053-1070`)
  выбирает один самый большой sibling; для разбитых репозиториев
  (`...-00001-of-00002.gguf`) это один шард, не полная модель. Формально
  совпадает с REQ-basalt-016 ("самый большой sibling"), практически даёт
  нерабочий файл.
- Альтернатива: detect `-\d{5}-of-\d{5}` и качать все шарды; или явно
  записать ограничение. Отложено (minor).
- Статус: open

## Находка 9: мьютекс Basalt держится через tray-вызов и spawn; форматирование
- Gate: review
- Риск: minor
- Доказательство: `start_basalt` держит guard с `:198` до конца функции,
  включая `update_tray_icon` (`:227`) и `tokio::spawn` (`:237`);
  `spawn_stderr_drain` получает неиспользуемый `app` (warning). Плюс две
  однострочные склейки: `src/App.tsx:118` (`{  const msg`) и
  `src-tauri/src/lib.rs:1707` (`{    if let`). Не ломает поведение.
- Альтернатива: отпускать guard после присвоения child; префикс `_app`.
- Статус: open

## Что проверено и признано починенным

| # | Sev | Проверка | Evidence |
|---|---|---|---|
| TUN-01 | blocker | PASS: отдельные парсеры; потребители ждут `running`; тест | `src/lib/status.ts:14-18`, `src/App.tsx:349-350,868,879`; `node scripts/check_status_parse.mjs` -> OK |
| SYS-03 | blocker | PASS в steady-state: child не забирается, Stop убивает, tray quit убивает; НО находки 3,4 | `src-tauri/src/lib.rs:69-73,208-227,342-351,438-451` |
| A01 | blocker | PASS: `?blobs=true`, raw slash, largest by size, имя из rfilename; live-замеры | `:1046-1122`; curl выше; тест `download_url_targets_largest_sibling` |
| F-01 | blocker | PASS: effect зависит от папки/пути, debounce 400 мс, ref сбрасывается; цикла нет (после load `configPath==ref`) | `src/App.tsx:542-587,1369-1374` |
| F-02 | blocker | PASS: Save пишет в `resolvedConfigPath`, кнопка disabled при `!configPathsMatch`, canonicalize после чтения | `src/App.tsx:538-543,548-560,618-632,1610-1620` |
| F-03 | blocker | PASS: шлются только 6 редактируемых полей, merge сохраняет `selected_model`, тест | `src/App.tsx:800-846`; `src-tauri/src/lib.rs:1707-1773,1987-1995`; `cargo test` 61/61 |
| F-04 | blocker | PASS: `aria-label`/`label` у всех полей и листьев (уникальные, с JSON-path); tooltip открывается по focus и закрывается Escape | `src/App.tsx:1310-1665`, `src/components/ui/tooltip.tsx:54-100`, `input.tsx:19-31` |
| A02 | major | PASS по кейсам: A3B равен кванту, 8B != 30B, shard срезан; тесты не подогнаны | `src-tauri/src/lib.rs:751-806`; тесты `family_key_keeps_size_strips_quant`, `family_key_normalizes_org_tag`, `normalize_strips_shard_suffix` |
| A03/F-05 | major | PASS: скан только по `appliedModelsDir` (загруженный/сохранённый), не по keystroke | `src/App.tsx:316-318,369-372,474-484,845` |
| TUN-04 | major | PASS: `active` покрывает backoff, второй старт -> Err, Stop доступен | `src-tauri/src/lib.rs:507-511,604-623` |
| TUN-05 | major | PASS: `start_tunnel(config)` из формы; супервизор рестартует из `launch`; restart Basalt использует захваченные exe/args/dir | `src/App.tsx:669-689`; `src-tauri/src/lib.rs:503-521,576-590` |
| FLOW-01 | major | PASS: `start_basalt` запоминает URL, `get_basalt_status` берёт saved, диск только при None; тест `status_lines_and_source` | `src-tauri/src/lib.rs:152-166,423-436,455-464` |

Отдельно: статус-лексика едина во всём фронте (`src/App.tsx:868,879,1100,1105`),
старых `status === "online"` для туннеля не осталось; `tsc` чистый.

## Ограничения проверки

- Нет живого Tauri/webview: Stop/quit/tray/supervisor проверены чтением кода,
  не рантаймом. Fake-exe теста, который просил аудит, в дереве нет.
- Windows-ветка (`two_phase_rename`, `\\?\` canonicalize) не исполнялась.
- A02/A01 проверены юнит-тестами и живым HF API; вкус/рендер вне gate#2.

## Итого: FAIL (rework)

Все 7 blocker реально закрыты, 5 из 7 major закрыты. Блокируют приём:
TUN-02 и TUN-03 не достигают заявленной семантики (находки 1, 2), а фиксы
SYS-03/TUN-02 внесли два новых major (находки 3, 4) и оставлены без
автотестов (находка 5). Минимальный разворот: не чистить child в
`get_basalt_status`; флаг restarting для Basalt; сбрасывать tunnel `attempts`
только после устойчивой сессии; статус туннеля из child+backoff; тесты
lifecycle и запуск тестов в CI.
