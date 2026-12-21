# Round 9: Багрепорт из приложения + проверка DLL (0.2.10)

Change: round9-bugreport-dll-check

## Why

Владелец не хочет вручную фотографировать ошибки и пересказывать их в чат: отчёт
должен сам собирать логи, настройки и статусы и попадать туда, где его прочитает
любой агент, работающий с проектом (GitHub Issues публичного репозитория).

На Windows `start_basalt` при существующем, но неверном каталоге в
`basalt_env_path` всё ещё уходил в crash-loop: basalt.exe падал с диалогом про
отсутствующую `cublasLt64_13.dll`.

## What changes

- `submit_bug_report(comment)` собирает `app_version`, `os`, `arch`,
  `timestamp_ms`, комментарий, `settings_view` (без `basalt_api_key`),
  статус Basalt (health + `last_error`), статус туннеля и все строки лог-буфера.
  Редакция: секреты из `state.secrets`, effective config и сохранённого
  `api_key`; `redact_log_line` применяется к каждой строке JSON и markdown.
  JSON сохраняется в `<config_dir>/basalt-manager/bugreports/bugreport-<ts>.json`
  (0700 каталог, 0600 файл на Unix).
- Автоотчёт (фон): при ошибке `start_basalt`, падении Basalt
  (`basalt-crashed`), исчерпании автоперезапуска (`basalt-restart-failed`),
  `tunnel-restart-failed` и ошибке `start_tunnel` запускается
  `spawn_auto_report`: сбор отчёта, тихая отправка через `create_issue_remote`,
  при недоступности отправки только локальное сохранение JSON (без браузера,
  диалогов и буфера). Дедупликация: один отчёт in-flight, cooldown 1 час на
  ключ триггера и 120с глобально. Успех/локальное сохранение пишутся в лог.
- Отправка `create_issue_remote`: 0) если на этапе сборки заданы
  `BASALT_REPORT_URL` и опционально `BASALT_REPORT_KEY` (публичный ключ
  клиента, не GitHub-токен), отчёт уходит POST-ом на relay
  (`relay/report-worker.js`, Cloudflare Worker); токен GitHub хранится только
  в секрете Worker (`GITHUB_TOKEN`), клиент кредов не требует. 1) `gh issue create --repo
  mytab0r/basalt-manager --title ... --body-file -` (stdin, скрытое окно,
  таймауты 10с/30с, `GH_PROMPT_DISABLED=1`, `NO_COLOR=1`); 2) GitHub REST API
  `POST /repos/mytab0r/basalt-manager/issues` (labels `["bug"]`, timeout 20с) с
  токеном из `GH_TOKEN`/`GITHUB_TOKEN`, `gh auth token` или
  `git credential fill` для `github.com` (`GIT_TERMINAL_PROMPT=0`,
  `GCM_INTERACTIVE=never`, таймаут 6с).
- Ручной `submit_bug_report`: если `create_issue_remote` не сработал, открывает
  prefilled ссылку `https://github.com/mytab0r/basalt-manager/issues/new?title=...&labels=bug&body=...`
  (тело урезается до 7000 байт URL с пометкой). UI копирует полный markdown в
  буфер, показывает путь файла, ссылку, ошибки сохранения/открытия.
- UI: кнопка «Багрепорт» в нижнем статус-баре рядом с «Логи»; drawer
  `role="dialog"` с textarea комментария, состояниями loading/error/success,
  focus trap и Escape.
- Windows Start: если `basalt_env_path` непуст и ни один каталог (кроме
  `%VAR%`) не содержит `cublasLt64_13.dll`, запуск отклоняется до spawn
  русской ошибкой с примером пути. Пустой PATH-префикс не проверяется.

## Out of scope

- Собственный сервер/релей для приёма отчётов.
- Проверка конкретной DLL на не-Windows платформах.

## Acceptance

- `cargo test --lib` (151 passed), `tsc`, `vite build`, node-чеки,
  `check_no_emoji src/`.
- Юнит-тесты: редакция секретов в отчёте и усечение URL по границе символа;
  проверка наличия `cublasLt64_13.dll` в PATH-префиксе.
