# Spec delta: basalt / round9-bugreport-dll-check

База: канон openspec/specs/basalt/spec.md (REQ-basalt-001..027).
MODIFIED: REQ-basalt-019. ADDED: REQ-basalt-028.

## MODIFIED requirements

- REQ-basalt-019: на Windows при непустом `basalt_env_path`, если ни один
  существующий каталог префикса (кроме записей с `%VAR%`) не содержит обеих
  DLL `cublas64_13.dll` и `cublasLt64_13.dll`, `start_basalt` отклоняется до
  spawn русской ошибкой с именами недостающих DLL и примером
  `<папка basalt>\.venv\Lib\site-packages\nvidia\cu13\bin\x86_64`;
  пустой PATH-префикс не проверяется.

## ADDED requirements

- REQ-basalt-028 (багрепорт): команда `submit_bug_report(comment)` собирает
  отчёт `{schema:1, app_version, os, arch, timestamp_ms, comment, settings,
  server, tunnel, logs}`; `settings` = `settings_view` без `basalt_api_key`,
  `server` = `build_server_info` (с health), `tunnel` = `tunnel_state_json`.
  Секреты: `state.secrets` + `secrets_from_effective(effective_config)` +
  сохранённый `api_key`; `redact_log_line` применяется рекурсивно ко всем
  строкам JSON и комментарию, markdown строится из уже отредактированного
  отчёта. JSON сохраняется в
  `<config_dir>/basalt-manager/bugreports/bugreport-<timestamp_ms>.json`
  (каталог 0700, файл 0600 на Unix); ошибка записи возвращается в поле
  `file_error`, не блокируя отправку.
  Отправка `create_issue_remote`: 0) при заданном на сборке
  `BASALT_REPORT_URL` отчёт POST-ится JSON `{title, body, app_version}` с
  заголовком `X-Report-Key` (если задан `BASALT_REPORT_KEY`) на relay;
  Cloudflare Worker `relay/report-worker.js` проверяет ключ, размер <= 600000
  байт, создаёт issue с label `bug` через серверный `GITHUB_TOKEN` и
  возвращает `{issue_url}`. 1) `gh issue create --repo
  mytab0r/basalt-manager --title "Багрепорт: <первая строка комментария до 60
  символов> (v<версия>)" --body-file -` со stdin, скрытым окном, таймаутами
  10с/30с, `GH_PROMPT_DISABLED=1`, `NO_COLOR=1`; успех = URL issue из stdout.
  2) иначе GitHub REST API `POST https://api.github.com/repos/mytab0r/basalt-manager/issues`
  (Bearer-токен из `GH_TOKEN`/`GITHUB_TOKEN`, иначе `gh auth token`, иначе
  `git credential fill` для `github.com` с `GIT_TERMINAL_PROMPT=0`,
  `GCM_INTERACTIVE=never`; labels `["bug"]`, timeout 20с).
  Ручной `submit_bug_report`: успех -> `mode="issue"`; иначе
  `github_issue_url`: `https://github.com/mytab0r/basalt-manager/issues/new?title=...&labels=bug&body=...`
  не длиннее 7000 байт (тело усекается по границе UTF-8 символа с пометкой о
  сокращении), URL открывается в браузере (`cmd /C start ""`, `open`,
  `xdg-open`) -> `mode="browser"`, `opened`, `open_error`. Ответ содержит
  `issue_url`, `github_url`, `file`, `file_error`, `opened`, `open_error`,
  `markdown`.
  Автоотчёт (`spawn_auto_report`): триггеры: ошибка `start_basalt`, ошибка
  `start_tunnel`, события `basalt-crashed`, `basalt-restart-failed`,
  `tunnel-restart-failed`. Gate: не более одного in-flight; cooldown 1 час на
  ключ триггера и 120с глобально. Сборка тем же `collect_bug_report`;
  сохранение JSON; тихая отправка `create_issue_remote`. Без браузера,
  диалогов и буфера; при неудаче отправки остаётся локальный JSON. В лог
  пишется `Автоотчёт отправлен: <url>` либо `Автоотчёт сохранён локально:
  <path>`.
  UI: кнопка «Багрепорт» в футере рядом с «Логи»; drawer `role="dialog"
  aria-modal="true"` с textarea «Что случилось», предупреждением о редакции
  секретов, кнопкой «Отправить багрепорт» (loading `aria-busy`, error
  `role="alert"`), результатом (`role="status"`): созданный issue или
  «открыт GitHub + Submit new issue», состояние копирования полного markdown
  в буфер, ссылка, путь файла и ошибки; focus trap, Escape, возврат фокуса на
  кнопку.

## Acceptance examples

- Given в логах/настройках/комментарии есть `sk-super-secret-123` и он же в
  `state.secrets`.
  When `submit_bug_report`.
  Then ни JSON-файл, ни markdown, ни заголовок не содержат секрет; вместо него
  `[REDACTED]`.

- Given отчёт длиннее 7000 байт после URL-кодирования и `create_issue_remote` недоступен (ручной вызов).
  When строится ссылка `issues/new`.
  Then длина URL <= 7000, разрез по границе UTF-8 символа, в теле пометка о
  сокращении; полный markdown возвращён в ответе и копируется UI в буфер.

- Given Windows, `basalt_env_path` указывает на существующий каталог без
  `cublas64_13.dll` или `cublasLt64_13.dll`.
  When Start.
  Then ошибка до spawn с упоминанием `basalt_env_path` и имён недостающих
  DLL, процесс не запускается. При пустом `basalt_env_path` проверка пропускается.

- Given `create_issue_remote` недоступен и сработал триггер автоотчёта.
  When `spawn_auto_report`.
  Then браузер не открывается, отчёт сохранён локальным JSON, в логе запись о
  локальном сохранении; повторный триггер в пределах cooldown игнорируется.
