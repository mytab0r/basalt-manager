# Feature Map: Basalt Manager

Инвентарь видимых пользователю возможностей. Источники: `src/App.tsx` (UI),
`src-tauri/src/lib.rs` (бэкенд-команды и события), `openspec/specs/**` через
spec-delta в `openspec/changes/*/specs/*/spec.md`, `README.md`.

Версия приложения: 0.2.4 (`src-tauri/tauri.conf.json`). README упоминает 0.2.1 (устарело).

Обозначения состояний: L=loading, E=empty, ERR=error, N=none (нет специального состояния).

---

## Группа: Вкладка Server (Basalt Server)

| id | RU имя | Ценность для юзера | Точка входа | Входные данные | Состояния | Известные лимиты | Ссылка на spec |
|----|--------|--------------------|-------------|----------------|-----------|------------------|----------------|
| S-01 | Запустить Basalt | Поднять сервер из UI одной кнопкой | App.tsx:640-652 (handler), 1009-1023 (кнопка); lib.rs:155 (`start_basalt`) | объект настроек из формы (не с диска): `basalt_path`, `basalt_config_dir`, `basalt_config_file`, `basalt_api_key`, `basalt_env_path`, `basalt_extra_args` | L (busyBasaltStart; Start disabled, пока preview pending), ERR (тост) | Путь пустой = `basalt-server` из PATH; effective config: explicit `basalt_config_file` > ручной `--config` в extra args > `<basalt_config_dir>/basalt_config.json`; при effective config `--model`/`--alias` в extra args отклоняются; при непустом `basalt_api_key` ключ передаётся через `--api-key-file <config>/basalt-manager/run/api-key.<pid>`, значение поля никогда не в argv; `basalt_env_path` склеивается с PATH (разделитель ОС); если health-check уже отвечает, запуск отклоняется | REQ-basalt-001, REQ-basalt-003, REQ-basalt-007 |
| S-02 | Остановить Basalt | Остановить сервер; manual stop не перезапускается | App.tsx:706-721, handler 391-402; lib.rs:300 (`stop_basalt`) | нет (PID из state) | L (busyBasaltStop), ERR (тост) | Для внешнего процесса кнопка disabled с подсказкой (App.tsx:737-741) | REQ-basalt-007 |
| S-03 | Статус Basalt (health check) | Видеть, отвечает ли сервер, и кто его запустил | App.tsx:354-365 (poll 3с); lib.rs:377-382 (`get_basalt_status`) | `basalt_url` из config | N (статус всегда есть), poll каждые 3с | Различает 4 состояния: online (spawned+health), offline (spawned, не отвечает), external (health без spawned), stopped; uptime для external недоступен; URL health-check берётся с диска, а Start из переданных настроек: при несохранённом `basalt_url` "не отвечает"/"остановлен" (F3) | REQ-basalt-007 |
| S-04 | Авто-перезапуск Basalt при падении | Сервер сам поднимается после краша | lib.rs:209-294 (background task); события App.tsx:271-279 | exe/args/dir, захваченные при старте | N (фоновый), ERR (событие `basalt-restart-failed`) | Exponential backoff 1с..60с, до 10 попыток; manual stop не рестартует; restart_count сбрасывается | REQ-basalt-001, REQ-basalt-003 |
| S-05 | Показ выбранной модели | Видеть, какая модель активна, и как её передать | App.tsx, footer | `selected_model` из config | E (нет выбранной модели: блок скрыт) | `--model` автоматически НЕ передаётся; при effective config `--model` в extra args отклоняется, подсказка Server: "Модели задаются в конфиге Basalt: <path>" | REQ-basalt-002 |
| S-06 | Итоговая строка статуса (footer) | Одна строка со сводкой Basalt/Туннель/Модель | App.tsx | производные статусы | N | Сводка, не интерактивна | нет spec |
| S-07 | Панель логов процессов | Видеть stdout/stderr Basalt и ssh из UI | App.tsx (region "Лог процессов"); lib.rs `get_logs`/`clear_logs` | polling 1с | L, E ("Логов пока нет"), ERR | Ring buffer 2000 строк `{seq, source, stream, text}`; redaction секретов (литерал >=6, raw и percent-encoded, `--api-key*` -> `[REDACTED]`); clear не сбрасывает seq; `aria-live=off` | REQ-basalt-020 |

---

## Группа: Вкладка Models

| id | RU имя | Ценность для юзера | Точка входа | Входные данные | Состояния | Известные лимиты | Ссылка на spec |
|----|--------|--------------------|-------------|----------------|-----------|------------------|----------------|
| M-01 | Список скачанных моделей | Видеть локальные `.basalt` файлы и их размер | App.tsx; lib.rs (`list_local_models`) | `models_dir` (default `~/Downloads/basalt-models`) | ERR (modelsDirError role=alert); E (empty state с путём, notice: старые .gguf игнорируются); L отсутствует (A04) | Рекурсивный скан `.basalt`, case-insensitive; перед сканом `recover_old_downloads` (`.old.<nanos>` восстановление); `selected_model` не очищается при смене расширения; при сбое загрузки остаются данные прошлой папки (A05) | REQ-basalt-004, REQ-basalt-011 |
| M-02 | Выбрать модель | Отметить модель активной для запуска | App.tsx:841-854, handler 465-476; lib.rs:1000 (`select_model`), 1009 (`get_selected_model`) | `model_id` (имя) | L (busySelectModel), ERR (тост) | Выбор только пишет `selected_model` в config; модель сама не передаётся в запуск (см. S-05) | REQ-basalt-002 |
| M-03 | Браузер моделей | Искать модель по каталогу, не по ID | App.tsx; lib.rs `browse_models(limit, modelsDir)` | HF API тег `basalt` (`filter=basalt`), `pipeline_tag` не обязателен, лимит 100, `modelsDir` | L (skeleton), ERR (inline + retry, `parse_hf_models_response`: non-2xx/parse -> Err), E | Группировка по family (`family_key` снимает quant-суффикс с якорем конца); поля `downloaded`/`exact_match`/`local_file`, badge и тултип; `local_scan_error` деградирует без падения | REQ-basalt-012, REQ-basalt-013, REQ-basalt-014 |
| M-04 | Поиск моделей | Найти модель по строке запроса | App.tsx; lib.rs `search_models(query, limit?)` | строка запроса | L (busySearch), E (нет результатов), ERR (тост) | Фильтр `basalt`; лимит 20; ответ через `parse_hf_models_response` (non-2xx/invalid JSON -> Err); пустой запрос не шлётся | REQ-basalt-018 |
| M-05 | Скачать модель | Получить `.basalt` файл в локальную папку | App.tsx; lib.rs `list_model_files` + `download_model` | `model_id`, `rfilename` (picker из `list_model_files`), `modelsDir`, `overwrite` | L (busyDownloadId), ERR (тост), E ("В репозитории нет .basalt файлов") | Picker: radiogroup, roving tabindex, стрелки/Home/End, stale guard `{modelId, requestSeq}`, Download disabled без выбора; Escape в любом состоянии закрывает и возвращает фокус на Download; allowlist-валидация `model_id`/`rfilename` до сети, точное совпадение с sibling до старта; отмена и resume не реализованы, `.part` удаляется при ошибке потока; атомарная финализация `<dest>.old.<nanos>` + `recover_old_downloads`; коллизия basename -> confirm и `overwrite:true` | REQ-basalt-016 |
| M-06 | Прогресс скачивания | Видеть проценты и размер | App.tsx; lib.rs (`download-progress`) | событие `download-progress` | L (progressbar), E (total=0, размер неизвестен) | total может быть 0 (size-less siblings получают 0, отсортированы в конец); финальное событие percent=100 с file_name (REQ-016) | нет spec |
| M-07 | Информация о модели | Детали одного репозитория | lib.rs `get_model_info` | `model_id` | ERR (в команде) | НЕ вызвана из фронтенда; бэкенд-возможность без UI | нет spec |

---

## Группа: Settings: Basalt

| id | RU имя | Ценность для юзера | Точка входа | Входные данные | Состояния | Известные лимиты | Ссылка на spec |
|----|--------|--------------------|-------------|----------------|-----------|------------------|----------------|
| ST-01 | Путь к исполняемому файлу | Указать кастомный бинарь Basalt | App.tsx:997-1003 | строка | N (disabled до загрузки) | Пустое = `basalt-server` из PATH | REQ-basalt-001 |
| ST-02 | Папка с конфигом (working directory) | Указать рабочую папку запуска | App.tsx:1014-1036 (picker через `@tauri-apps/plugin-dialog`) | строка пути | N (disabled до загрузки) | Пустое = working directory не выставляется; тултип больше не обещает, что рядом ищутся модели | REQ-basalt-001 |
| ST-03 | URL health check | Указать, где проверять живость сервера | App.tsx:1047-1052 | строка URL | N (disabled до загрузки) | Бэкенд-валидация SSRF: только localhost/private ranges, http/https, без userinfo | REQ-basalt-007 |
| ST-04 | Дополнительные аргументы запуска | Передать флаги llama.cpp | App.tsx:1063-1069 | строка | N (disabled до загрузки) | Кавычки поддерживаются, незакрытая кавычка -> fallback `split_whitespace` с предупреждением; пустое = дефолты сервера | REQ-basalt-003 |
| ST-05 | Загрузка настроек | Прочитать текущий config | App.tsx:236-258; lib.rs:1090 (`get_settings`) | config.json | L (settingsLoaded=false), ERR (inline + retry) | config.json по пути `dirs::config_dir()/basalt-manager/config.json`; битый JSON читается как `{}` | REQ-basalt-005 |
| ST-06 | Сохранение настроек | Записать config без потери | App.tsx:506-549; lib.rs:1095 (`save_settings`) | merge полей | L (busySave), ERR (тост), dirty-индикатор (App.tsx:492-497, 1170-1172) | Merge, не replace; форма шлёт весь config и не должна отправлять `selected_model` (F-03: Save откатывает свежий `selected_model`); пустые строки пишутся как есть; битый файл бэкапится в `config.json.bak` + событие `config-corrupted` | REQ-basalt-005 |
| ST-07 | Предпросмотр команды запуска | Видеть точную команду до нажатия Start | App.tsx (effect + render); lib.rs `preview_basalt_launch`/`launch_config` | exe/dir/args из формы | L (pending), ERR (`role=alert`), warning `used_fallback`; debounce 250 мс, sequence guard | Поля `LaunchPreview`: `redacted` (маска `--api-key*` в display/args), `effective_config`, `ignored_manual_flags`; ошибка `--model`/`--alias` при effective config -> `role=alert`, Start disabled; api-key не логируется | REQ-basalt-008 |
| ST-08 | Обзор исполняемого файла | Выбрать exe диалогом | App.tsx:1316-1333 (кнопка у `basalt_path`) | picker | N | Фильтр `exe` по `navigator.userAgent` (Windows) | REQ-basalt-009 |
| ST-09 | Папка моделей | Задать папку моделей | App.tsx:1369-1402; lib.rs:1103-1120 (`resolve_models_dir`) | строка + picker + тултип | N (default `download_dir()/basalt-models`) | Смена значения перезагружает Models на каждый символ (A03) | REQ-basalt-011 |
| ST-10 | Панель конфига Basalt | Читать и править `basalt_config.json` из UI | App.tsx; lib.rs `read_basalt_config`/`write_basalt_config` | effective config (explicit `basalt_config_file` > manual `--config` > default файл); сессионный выбор override только панели | L (загрузка), E (empty state), ERR | Полная схема из вендоренной `src/data/basalt_config.schema.json`: 370 путей/208 имён (пустой конфиг; N моделей -> 206+164*N); enum Listbox typed, anyOf/multi-type правила, array textarea JSON, const `version=2` readonly; RU_HINTS 30; 7 no-description строк; `//`-комментарии -> warning (строгий JSON); CLI-only параметры предупреждаются; `isSecretKey` по точному имени; секреты маска; dirty; Save + `.bak`/mtime/read-only/symlink/`.old`/permissions 0600 Unix | REQ-basalt-010, REQ-basalt-015 |
| ST-11 | Свой парсер аргументов | Аргументы с кавычками и пробелами | lib.rs `parse_extra_args` | extra_args строка | N | Кавычки, backslash, `#`, одинарная кавычка обычна, `""` -> пустой токен; незакрытая кавычка -> fallback `split_whitespace` с предупреждением; при explicit config и непустом `basalt_api_key` ручные `--config*`/`--api-key*` токены вырезаются (`ignored_manual_flags`) | REQ-basalt-003 |
| ST-12 | Явный файл конфига Basalt | Указать `basalt_config.json` полем, вне extra args | App.tsx (Input + json picker) | `basalt_config_file` | N (disabled до загрузки) | Побеждает ручной `--config` и default; при непустом поле ручной `--config*` в extra args игнорируется | REQ-basalt-008 |
| ST-13 | API-ключ | Ключ Basalt без утечки в process list | App.tsx (password + показать/скрыть, `aria-pressed`) | `basalt_api_key` | N | Непустое значение всегда даёт `--api-key-file <config>/basalt-manager/run/api-key.<pid>`; значение никогда не в argv; ручной `--api-key*` игнорируется с предупреждением; файл 0600, cleanup Stop/spawn error/exhaustion/quit, stale >24ч по dead pid | REQ-basalt-019 |
| ST-14 | PATH-префикс запуска | Добавить пути к окружению Basalt | App.tsx (Input + folder picker) | `basalt_env_path` | N | Склейка с системным PATH (configured части первыми), разделитель ОС (`;` Windows, `:` иначе); пустое = не выставляется | REQ-basalt-019 |

---

## Группа: Settings: Reverse SSH туннель

| id | RU имя | Ценность для юзера | Точка входа | Входные данные | Состояния | Известные лимиты | Ссылка на spec |
|----|--------|--------------------|-------------|----------------|-----------|------------------|----------------|
| T-01 | Список хостов из ~/.ssh/config | Не вводить хост руками | App.tsx:1091-1102; lib.rs:1179 (`list_ssh_hosts`) | файл `~/.ssh/config` | L, E (нет хостов), ERR (retry) | Триггер только открытие Settings; успех кэшируется на сессию, ошибка не кэшируется; wildcard-хосты пропускаются; второй алиас Host и `Include`/`Match` не разбираются (TUN-08) | REQ-tunnel-001 |
| T-02 | Автозаполнение из выбранного хоста | Выбор хоста заполняет host и port | App.tsx:551-561 | выбор из списка | N | `ssh_host = user@host` (или host/имя); `ssh_port = port` из конфига если >0; ручное редактирование после не блокируется | REQ-tunnel-002 |
| T-03 | SSH хост (user@host) | Указать целевую машину для туннеля | App.tsx:1106-1113 | строка | N (disabled до загрузки) | Пустое = кнопка запуска туннеля disabled (App.tsx:776, 789-793) | REQ-tunnel-001 |
| T-04 | SSH порт | Указать порт ssh | App.tsx:1115-1121 | число | ERR (только тост при Save; inline-ошибки у поля нет, TUN-06) | Фронт: 1..65535; `parseInt` молча режет дробную часть (`22.5` -> `22`); бэкенд `validate_port` 0 и >65535 отклоняются | REQ-tunnel-002 |
| T-05 | Remote spec (-R) | Описать проброс портов | App.tsx:1132-1138 | строка | ERR (при сохранении) | Формат `remote_ip:remote_port:local_ip:local_port` (4 части); порты 1,3 должны быть ненулевыми u16 | REQ-tunnel-002 |
| T-06 | Keepalive (секунды) | Управлять ServerAliveInterval | App.tsx:1149-1157, 499-504 | число | ERR (поле) | Диапазон 0..3600; 0 = отключён и не подменяется дефолтом 30 | REQ-tunnel-003 |
| T-07 | Запустить туннель | Поднять reverse SSH | App.tsx (`runTunnelStart`); lib.rs (`start_tunnel`) | `tunnel.*` из формы настроек (тот же объект, что сохраняется) | L (busyTunnelStart), ERR (тост) | ssh args 1:1: `-N -T -p <port> -o BatchMode=yes -o ServerAliveInterval=<keepalive> -o ServerAliveCountMax=3 -o ExitOnForwardFailure=yes -o StrictHostKeyChecking=accept-new -R <spec> <host>`; stdin null, stdout/stderr piped; ssh_host с `-` отклоняется; UI блокирует кнопку только по пустому host (TUN-07) | REQ-tunnel-004 |
| T-08 | Остановить туннель | Завершить ssh процесс | App.tsx (`runTunnelStop`); lib.rs (`stop_tunnel`) | нет | L (busyTunnelStop), ERR (тост) | Убивает child; supervisor выходит по `active=false` | REQ-tunnel-005 |
| T-09 | Статус туннеля | Видеть, активен ли туннель | App.tsx (poll 3с); lib.rs (`get_tunnel_status`) | state | N (poll) | `parseTunnelStatus`: `running:<s>` -> active, `restarting` -> supervisor в паузе (отдельно от stopped), `stopped`; внешний туннель не виден (подсказка в UI) | REQ-tunnel-005 |
| T-10 | Supervisor перезапуск туннеля | Туннель сам восстанавливается после обрыва | lib.rs (supervisor); события App.tsx | `TunnelLaunch` захвачен один раз на старте supervisor (используется supervisor на каждом рестарте); `restart_delay_secs` 1..3600 (default 10), `restart_max_attempts` 0..1000 (default 0) | N (фоновый), ERR (событие `tunnel-restart-failed` payload `{attempts, delay_secs}`), `tunnel-restarting` payload `{delay_secs}` | Фиксированная пауза `restart_delay_secs` (Stop прерывает); счётчик коротких сессий: сессия >=60с сбрасывает в 0, короткая/spawn error +1; лимит `max>0 && failures >= max` -> failed; `max=0` = без лимита; keepalive/delay/max берутся из захваченного launch | REQ-tunnel-005 |
| T-11 | Пауза перезапуска туннеля | Настроить `restart_delay_secs` | App.tsx (inline ошибки) | число 1..3600 | ERR (поле, inline) | 0 -> "минимум 1 с"; hand-edited нечисловой/null/дробный/вне диапазона -> Err при Save и при запуске | REQ-tunnel-005, REQ-tunnel-006 |
| T-12 | Лимит попыток перезапуска | Ограничить `restart_max_attempts` | App.tsx (inline ошибки) | число 0..1000 | ERR (поле, inline) | 0 = без лимита; вне диапазона -> Err русский | REQ-tunnel-005, REQ-tunnel-006 |

---

## Группа: Тема и i18n

| id | RU имя | Ценность для юзера | Точка входа | Входные данные | Состояния | Известные лимиты | Ссылка на spec |
|----|--------|--------------------|-------------|----------------|-----------|------------------|----------------|
| TH-01 | Переключение темы | Светлая/тёмная тема, запоминается | App.tsx:165-178, 626-638 | localStorage `theme` | N | Первый запуск следует `prefers-color-scheme`; выбор хранится в localStorage, не в config.json | REQ-basalt-006 |
| I18N | Локализация интерфейса | (не реализовано) | весь App.tsx | нет | N | Интерфейс только на русском, строки захардкожены; i18n-системы нет | нет spec |

---

## Группа: Системные (не по вкладкам)

| id | RU имя | Ценность для юзера | Точка входа | Входные данные | Состояния | Известные лимиты | Ссылка на spec |
|----|--------|--------------------|-------------|----------------|-----------|------------------|----------------|
| A-01 | Проверить обновления | Скачать и установить новую версию | App.tsx:478-489, 613-625; lib.rs:597 (`check_update`) | updater plugin | L (checkingUpdate), ERR (тост) | Endpoint GitHub releases `latest.json`, pubkey в tauri.conf.json; скачивает и ставит сразу; не перезапускает приложение, хотя сообщение обещает перезапуск (SYS-01) | нет spec |
| TR-01 | System tray | Управлять приложением из трея | lib.rs:39-74 | нет | N | Меню: Показать/Выход; иконки running/stopped/restarting | нет spec |
| TR-02 | Скрытие в трей при закрытии | Не убивать фоновые процессы случайно | lib.rs:77-85 | нет | N | CloseRequested предотвращается, окно hide; quit в трее убивает детей | нет spec |
| SYS-01 | Тост уведомлений событий | Видеть события без потери макета | App.tsx:180-186, 642-654 | строка сообщения | E (нет тоста), auto-hide 5с | Один тост за раз; закрытие вручную; config-corrupted тост говорит "восстановлен из бэкапа", фактически копия `.bak` + запись нового config (SYS-02) | нет spec |
| SYS-02 | Редкация секретов в логах | Не утекать API-ключ/пароли/токены в логи | lib.rs `redact_log_line`; secrets в `AppState` | строки stdout+stderr | N | regex по bearer/password/token/IP + литерал секрета (>=6) в raw и percent-encoded формах + значения `--api-key*` -> `[REDACTED]`; секреты = `basalt_api_key` + ручной `--api-key` из extra args; обновляются в save_settings/spawn/restart, очищаются Stop; ring buffer 2000 | нет spec |

---

## Flows

Многошаговые пользовательские сценарии. Шаги с точками входа (file:line).

### Flow 1: Первый запуск

1. Приложение стартует, тема берётся из `prefers-color-scheme` (App.tsx:166-171, main.tsx).
2. Поллинг статусов Basalt и туннеля каждые 3с (App.tsx:298-299).
3. Загружаются локальные модели (App.tsx:301), выбранная модель (App.tsx:302), настройки (App.tsx:303).
4. Пользователь видит вкладку Server: Basalt остановлен, туннель не запущен (App.tsx:678-814).
5. Действия недоступны, пока Settings не загружены (App.tsx:1175, 1185-1187).

### Flow 2: Настроить и запустить Basalt

1. Открыть Settings (App.tsx:657-673, tab settings).
2. Указать `basalt_path` (ST-01), `basalt_config_dir` (ST-02), `basalt_url` (ST-03), `basalt_extra_args` (ST-04).
3. «Сохранить настройки» (App.tsx:506-549) больше не обязательно для Start: старт идёт из несохранённой формы; Save нужен только чтобы закрепить.
4. Открыть вкладку Server (App.tsx:666).
5. Нажать «Запустить» (App.tsx:1009-1023 -> `start_basalt` с объектом настроек из формы, lib.rs:155).
6. Бэкенд проверяет, не отвечает ли health-check уже (lib.rs:158-167), спавнит процесс, вешает фоновый монитор.
7. Статус становится «Онлайн» через poll (App.tsx:354-365); лимит: poll-статус перечитывает URL с диска, при несохранённом `basalt_url` даёт устаревший ответ (F3).

### Flow 3: Скачать модель

1. Открыть вкладку Models (App.tsx:666).
2. Browse: группа раскрывается по клику (App.tsx:1218-1279); или поиск по запросу (App.tsx:862-881).
3. Нажать «Скачать» у модели (App.tsx:709-744 -> `download_model`, lib.rs): место записи = `models_dir` (ST-09), повтор при "Файл уже есть" через confirm.
4. Прогресс через событие `download-progress` (App.tsx:883-910).
5. По завершении refresh локального списка и каталога; файл в `models_dir` (default `~/Downloads/basalt-models/`). Выбор файла через picker `list_model_files` (radiogroup); без resume.

### Flow 4: Выбрать модель и подготовить запуск

1. Вкладка Models, секция «Скачанные модели» (App.tsx:819-860).
2. Нажать «Выбрать» у модели (App.tsx:841-854 -> `select_model`, lib.rs:1000).
3. Модель помечается «Выбрана», сохраняется в config.
4. Перейти на вкладку Server: имя модели видно с подсказкой (App.tsx:982-990).
5. Вручную добавить `--model <имя>` в `basalt_extra_args` (ST-04; кавычки поддерживаются, ST-11), сохранить, запустить.

### Flow 5: Остановить Basalt

1. Вкладка Server, сервер в состоянии online/offline (App.tsx:706).
2. Нажать «Остановить» (App.tsx:706-721 -> `stop_basalt`, lib.rs:300).
3. Бэкенд выставляет `manually_stopped=true`, убивает child.
4. Авто-перезапуск не срабатывает (lib.rs:226-234).
5. Статус через poll становится «Остановлен». Известный дефект: монитор забирает child из state, поэтому Stop/quit не убивают процесс, статус врёт, guard двойного старта пуст (SYS-03).

### Flow 6: Настроить и запустить туннель

1. Вкладка Settings (App.tsx:974).
2. Список хостов из `~/.ssh/config` грузится при открытии (App.tsx:366-370 -> `list_ssh_hosts`, lib.rs:1179).
3. Выбрать хост: host и port заполняются (App.tsx:551-561) или ввести вручную (T-03, T-04, T-05, T-06).
4. Сохранить (App.tsx:506-549).
5. Вкладка Server, карточка «Туннель» (App.tsx:744-799).
6. Нажать «Запустить» (`runTunnelStart` -> `start_tunnel`): запускается с переданным объектом настроек формы; `ssh_host` с `-` отклоняется бэкендом до spawn (T-07).
7. Статус туннеля через poll: `running:<s>` -> «Активен», `restarting` -> «Перезапускается», `stopped` -> «Не запущен» (T-09).

### Flow 7 (фоновый): Авто-перезапуск Basalt при падении

1. Basalt запущен приложением (Flow 2).
2. Процесс завершается не ручным стопом (lib.rs:224-235).
3. Эмитится `basalt-crashed` (lib.rs:229), пользователь видит тост (App.tsx:271-273).
4. Exponential backoff 1с..60с, до 10 попыток рестарта с теми же exe/args/dir (lib.rs:252-286).
5. Успех: `basalt-restarted` (App.tsx:274-276); исчерпание: `basalt-restart-failed` (App.tsx:277-279).

### Flow 8 (фоновый): Supervisor перезапуск туннеля

1. Туннель запущен приложением (Flow 6).
2. ssh процесс падает (lib.rs:464-491).
3. Пауза `restart_delay_secs` (default 10), эмитится `tunnel-restarting` c payload `{delay_secs}`.
4. Рестарт с тем же `TunnelLaunch`, захваченным один раз на старте supervisor (keepalive/delay/max не перечитываются из config).
5. Лимит: `restart_max_attempts` (0 = без лимита) по последовательным коротким сессиям (<60с; здоровая сессия сбрасывает счётчик); исчерпание: `tunnel-restart-failed` с payload `{attempts, delay_secs}`.

### Flow 9: Настроить запуск через preview

1. Открыть Settings, править exe/config_dir/extra_args (ST-01, ST-02, ST-11).
2. Preview пересчитывается: debounce 250 мс, sequence guard, App.tsx:497-517.
3. Пока preview pending, Start disabled; незакрытая кавычка даёт warning `used_fallback` (App.tsx:1448-1452), запуск не блокируется.
4. Нажать Start на Server: запускается ровно с показанным argv (тот же объект настроек, не с диска).

### Flow 10: Править basalt_config.json

1. Settings, панель конфига (ST-10): указать папку или выбрать файл.
2. Файл читается из `<dir>/basalt_config.json`; неизвестные ключи raw, секреты маска, числа/boolean типизированы.
3. Правка значений; dirty-индикатор.
4. Save: запись в файл, `.bak` с timestamp, защита mtime/read-only/symlink/permissions (App.tsx:618-626, lib.rs:1588-1614).
5. Второй Save без правок проходит с новым stamp; быстрый двойной клик может дать ложную ошибку (известный лимит F-07).