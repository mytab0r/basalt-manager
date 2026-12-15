# Feature Map: Basalt Manager

Инвентарь видимых пользователю возможностей. Источники: `src/App.tsx` (UI),
`src/lib/*` (helper'ы), `src-tauri/src/lib.rs` (бэкенд-команды, события,
SettingsStore), `openspec/specs/**`, `openspec/changes/round6-robust-ui/specs/*/spec.md`,
`README.md`. Номера строк не фиксируются, ссылки на файлы и функции.

Версия приложения: 0.2.8 (round6-robust-ui). README может упоминать старую версию.

Обозначения состояний: L=loading, E=empty, ERR=error, N=нет специального состояния.

---

## Группа: Вкладка Server (Basalt Server)

| id | RU имя | Ценность для юзера | Точка входа | Входные данные | Состояния | Известные лимиты | Ссылка на spec |
|----|--------|--------------------|-------------|----------------|-----------|------------------|----------------|
| S-01 | Запустить Basalt | Поднять сервер из UI одной кнопкой | `App.tsx` (start handler/кнопка); `lib.rs` `start_basalt` | объект настроек формы + эффективный ключ из SettingsStore (payload с `apiKeyInput`, если введён) | L (busyBasaltStart, Start disabled), ERR (тост с текстом) | Путь пустой = `basalt-server` из PATH; effective config: `basalt_config_file` > ручной `--config` в extra args > default в config_dir; `--model`/`--alias` при effective config отклоняются; ключ через `--api-key-file <config>/basalt-manager/run/api-key.<pid>` (0600), не в argv; `basalt_env_path` склеивается с PATH; если health-check уже отвечает, запуск отклоняется; дочерний процесс на Windows без окна консоли (`CREATE_NO_WINDOW`) | REQ-basalt-001, 003, 007, 024, 025 |
| S-02 | Остановить Basalt | Остановить сервер; manual stop не перезапускается | `App.tsx` (stop handler); `lib.rs` `stop_basalt` | PID из BasaltState | L (busyBasaltStop), ERR (тост) | Для внешнего процесса кнопка disabled с подсказкой; ключ per-PID удаляется | REQ-basalt-007 |
| S-03 | Статус Basalt (подробный) | Видеть состояние, PID, uptime, модель, last_error | `App.tsx` (адаптивный poll 1с в переходных / 3с иначе); `lib.rs` `get_server_info`, compatibility `get_basalt_status` | `basalt_url` из SettingsStore/формы, health check, selected_model | L (проверка), N (state всегда), ERR (last_error) | JSON `get_server_info`: `state` running/external/offline/stopped, `spawned`, `external`, `health_ok`, `pid`, `uptime_secs`, `url`, `selected_model`, `logs_available`, `last_error`; running=spawned+health, offline=spawned без health, external=health без spawned, stopped иначе; для external logs_available=false | REQ-basalt-007, 026 |
| S-04 | Авто-перезапуск Basalt при падении | Сервер сам поднимается после краша | `lib.rs` monitor task; события в `App.tsx` | exe/args/dir из старта | N (фоновый), ERR (`basalt-restart-failed`), `basalt-crashed`/`basalt-restarted` | Exponential backoff 1..60с, до 10 попыток; manual stop не рестартует; события пишутся в app-лог; Windows без окна консоли | REQ-basalt-001, 003, 025 |
| S-05 | Выбранная модель | Видеть активную модель | `App.tsx` Server-карточка и статус-строка | `selected_model` из SettingsStore | E (скрыто/нет модели) | `--model` автоматически не передаётся; select_model хранится в SettingsStore и сохраняется при save_settings | REQ-basalt-002, 023 |
| S-06 | Итоговая строка статуса (footer/status bar) | Постоянная сводка Basalt/Туннель/Модель/доступ к логам | `App.tsx` (вне scrollable main, на всех вкладках) | get_server_info + get_tunnel_state | N | Показывает Basalt (онлайн/внешний/не отвечает/остановлен, PID/uptime, ошибка last_error), туннель (подключение/запущен/перезапуск через Nс попытка X/ошибка/остановлен), модель; кнопка «Логи» | REQ-ui-004, 005 |
| S-07 | Ящик логов процессов | Видеть live stdout/stderr Basalt, ssh и app-события с любой вкладки | `App.tsx` drawer по кнопке «Логи»; `lib.rs` `get_logs`/`clear_logs` | всегда активный poll 1с (не зависит от вкладки), cursor by seq | L, E («Логов пока нет» / внешний Basalt: stdout/stderr недоступен), ERR (logsError + Повторить) | Ring 2000 уникальных `{id, seq, source, stream, text, count}`; source: basalt/ssh/app; отображение `[Basalt/SSH/Приложение]`, copy в том же виде; повтор подряд идущих одинаковых строк после redaction -> count и `(повтор x N)`; merge по id, key=id, trim по seq; redaction секретов до сравнения; clear не сбрасывает seq; dialog с focus trap/Escape/focus return, автоскролл только у низа, `aria-live=off` | REQ-basalt-020, REQ-ui-001 |
| S-08 | Windows без окна консоли | Дочерние процессы не открывают системное окно | `lib.rs` helper `hide_console_window`/`creation_flags` | `CREATE_NO_WINDOW` 0x08000000 | N | Применяется ко всем spawn: Basalt start/restart, ssh start/restart; Unix no-op; stdout/stderr piped | REQ-basalt-025, REQ-tunnel-010 |

---

## Группа: Вкладка Models

| id | RU имя | Ценность для юзера | Точка входа | Входные данные | Состояния | Известные лимиты | Ссылка на spec |
|----|--------|--------------------|-------------|----------------|-----------|------------------|----------------|
| M-01 | Список скачанных моделей | Видеть локальные `.basalt` файлы и размер | `App.tsx`; `lib.rs` `list_local_models` | `models_dir` из SettingsStore | ERR (modelsDirError); E (empty state с путём, `.gguf` игнорируются); L | Рекурсивный скан до 4, case-insensitive; `recover_old_downloads`; badge «Скачано» | REQ-basalt-004, 011 |
| M-02 | Выбрать модель | Отметить модель активной | `App.tsx`; `lib.rs` `select_model`/`get_selected_model` (через SettingsStore под тем же Mutex) | `model_id` | L (busySelectModel), ERR (тост) | Пишет `selected_model` в store/config без потери при save_settings; при migration_error select возвращает Err до исправления настроек | REQ-basalt-002, 023 |
| M-03 | Браузер моделей | Искать модель по каталогу | `App.tsx`; `lib.rs` `browse_models(limit, modelsDir)` | HF API тег `basalt`, лимит 100 | L (skeleton), ERR (inline + retry), E (пустой каталог) | Группировка family; `downloaded`/`exact_match`/`local_file`; `local_scan_error` деградирует | REQ-basalt-012, 013, 014 |
| M-04 | Поиск моделей | Найти модель по строке | `App.tsx`; `lib.rs` `search_models` | строка запроса | L (busySearch), E (нет результатов), ERR (тост) | Фильтр `basalt`, лимит 20, non-2xx/parse -> Err, пустой запрос не шлётся | REQ-basalt-018 |
| M-05 | Скачать модель | Получить `.basalt` файл | `App.tsx`; `lib.rs` `list_model_files` + `download_model` | `model_id`, `rfilename`, `modelsDir`, `overwrite` | L (busyDownloadId), ERR (тост), E (нет .basalt файлов) | Picker radiogroup, roving/стрелки/Home/End, Escape возвращает фокус; allowlist до сети; без отмены/resume; атомарная финализация `.old.<nanos>` + recovery; коллизия basename -> confirm | REQ-basalt-016 |
| M-06 | Прогресс скачивания | Видеть проценты/размер | `App.tsx`; `lib.rs` `download-progress` | событие | L (progressbar), E (total=0) | Финальное событие percent=100 с file_name | нет spec |
| M-07 | Информация о модели | Детали репозитория | `lib.rs` `get_model_info` | `model_id` | ERR (в команде) | Без UI | нет spec |

---

## Группа: Settings (5 под-вкладок)

Внутри вкладки Settings: под-вкладки Запуск, Туннель, Конфиг Basalt, Модели,
Дополнительно (`src/lib/settingsGroups.ts`). Один sticky Save; dirty по группе
и общий; ошибка на под-вкладке, при Save переход к первой ошибке и фокус;
уникальные id/aria, roving tabindex, стрелки/Home/End, flex-wrap на 280px;
draft сохраняется при переключении. Поля-группы: start / tunnel / config /
models / advanced.

| id | RU имя | Ценность для юзера | Точка входа | Входные данные | Состояния | Известные лимиты | Ссылка на spec |
|----|--------|--------------------|-------------|----------------|-----------|------------------|----------------|
| ST-01 | Путь к исполняемому файлу (Запуск) | Кастомный бинарь Basalt | `App.tsx` Input + picker | строка | N | Пустое = `basalt-server` из PATH; Windows picker по exe | REQ-basalt-001, 009 |
| ST-02 | Папка с конфигом (Запуск) | Рабочая папка запуска | `App.tsx` Input + folder picker | строка | N | Пустое = cwd не выставляется | REQ-basalt-001 |
| ST-03 | URL health check (Дополнительно) | Где проверять живость сервера | `App.tsx` | URL | N | Валидация SSRF: только localhost/private, http/https, без userinfo; читается из store в get_server_info | REQ-basalt-007, 026 |
| ST-04 | Доп. аргументы запуска (Запуск) | Флаги Basalt | `App.tsx` | строка | N | Кавычки поддерживаются; незакрытая -> fallback + warning; ручной `--api-key` мигрирует в secret-файл (очищенные args возвращаются после Save); при конфликте Err | REQ-basalt-003, 023 |
| ST-05 | Загрузка настроек | Прочитать config | `App.tsx`; `lib.rs` `get_settings` | SettingsStore (config+secret) | L (settingsLoaded=false), ERR (inline + retry), banner migration_error | config.json по `dirs::config_dir()/basalt-manager/config.json`; возвращает config без ключа + has_api_key + migration_error; битый JSON -> backup + событие | REQ-basalt-005, 023 |
| ST-06 | Сохранение настроек | Записать config без потери | `App.tsx`; `lib.rs` `save_settings` | JSON settings (служебные ключи внутри) | L (busySave), ERR (тост + sticky Save-бар с подписью группы), dirty по группам | Валидация типов/диапазонов до записи; `basalt_api_key` string/absent, `basalt_api_key_clear` bool/absent; конфликт -> Err; strip служебных до merge; возвращает `{has_api_key, basalt_extra_args}`; backup `.bak` + `config-corrupted`; merge сохраняет selected_model; миграция manual key в merged candidate | REQ-basalt-005, 022, 023 |
| ST-07 | Предпросмотр команды (Запуск) | Точная команда до Start | `App.tsx`; `lib.rs` `preview_basalt_launch` (+ чистое ядро) | effective config из store + формы + apiKeyInput | L, ERR (`role=alert`), warning `used_fallback` | Debounce, sequence guard; `redacted`, `effective_config`, `ignored_manual_flags`; сохранённый ключ даёт `--api-key-file` без передачи ключа в payload; `--model`/`--alias` при effective config -> ошибка | REQ-basalt-008, 024 |
| ST-08 | API-ключ (Запуск) | Ключ без утечки, редактирование | `App.tsx` write-only input + Очистить; `lib.rs` секрет-файл | apiKeyInput, флаг clear | N, ERR (тип/конфликт) | `get_settings` не отдаёт ключ, только `has_api_key`; placeholder «Ключ сохранён»; пустой ввод не затирает; clear: config без ключа -> удалить файл, при ошибке delete Err и has_api_key=true; replace атомарный (.old, rollback); путь `secrets/api_key` 0600 Unix, профиль Windows; миграция из config.json и manual extra args (byte-span удаление, неоднозначность -> Err); migration_error-баннер с Повторить | REQ-basalt-023, 024, REQ-settings-002, 003 |
| ST-09 | Панель конфига Basalt (Конфиг Basalt) | Читать/править `basalt_config.json` | `App.tsx`; `lib.rs` `read_basalt_config`/`write_basalt_config` | effective config | L, E, ERR, dirty | Схема 370 путей/208 имён; enum Listbox, anyOf/multi, array textarea, const version; RU_HINTS; CLI-only warning; секреты маска; строгий JSON; атомарная запись + backup | REQ-basalt-010, 015 |
| ST-10 | Папка моделей (Модели) | Задать папку моделей | `App.tsx` + picker | `models_dir` | N | Default `download_dir/basalt-models`; reload Models по сохранённому значению | REQ-basalt-011 |
| ST-11 | Свой парсер аргументов | Кавычки/пробелы | `lib.rs` `parse_extra_args`, `parse_extra_spans` | extra_args | N | Кавычки, `""` пустой токен, без backslash-escape; незакрытая -> fallback; span-парсер для миграции ключа | REQ-basalt-003, 023 |
| ST-12 | Явный файл конфига (Запуск) | Указать `basalt_config.json` | `App.tsx` Input + json picker | `basalt_config_file` | N | Побеждает manual `--config` и default | REQ-basalt-008 |
| ST-13 | PATH-префикс (Запуск) | Пути окружения Basalt | `App.tsx` Input + folder picker | `basalt_env_path` | N | Склейка с PATH, разделитель ОС; пустое не выставляется | REQ-basalt-019 |
| ST-14 | Баннер migration_error (Запуск) | Исправить неоднозначные настройки | `App.tsx` | `migration_error` из get_settings | ERR (текст + Повторить), скрыт при null | Файлы не меняются до успешной миграции; Save над merged candidate чистит ошибку; launch/preview работают с manual key и маскируют его | REQ-basalt-023, REQ-settings-002, 003 |

---

## Группа: Settings: Reverse SSH туннель (под-вкладка Туннель)

| id | RU имя | Ценность для юзера | Точка входа | Входные данные | Состояния | Известные лимиты | Ссылка на spec |
|----|--------|--------------------|-------------|----------------|-----------|------------------|----------------|
| T-01 | Список хостов из ~/.ssh/config | Не вводить хост руками | `App.tsx`; `lib.rs` `list_ssh_hosts` | `~/.ssh/config` | L, E, ERR (retry) | Триггер открытие Settings; успех кэшируется, ошибка нет; wildcard/Include/Match не разбираются | REQ-tunnel-001 |
| T-02 | Автозаполнение из хоста | Заполнить host/port | `App.tsx` | выбор | N | `user@host`, port из конфига если >0; ручная правка не блокируется | REQ-tunnel-002 |
| T-03 | SSH хост | Целевая машина | `App.tsx` | строка | N | Пустое => Start disabled; host с `-` отклоняется | REQ-tunnel-001 |
| T-04 | SSH порт | Порт ssh | `App.tsx` | число | ERR (inline) | Клиент 1..65535; бэкенд строго: null/строка/дробное/отрицательное/вне -> Err русский, отсутствие -> 22 | REQ-tunnel-002, REQ-basalt-022 |
| T-05 | Remote spec (-R) | Проброс портов | `App.tsx` | строка | ERR | Формат 4 частей, порты ненулевые u16 | REQ-tunnel-002 |
| T-06 | Keepalive | ServerAliveInterval | `App.tsx` | число | ERR (поле) | 0..3600, 0 = отключён, строгая валидация на save/start | REQ-tunnel-003, REQ-basalt-022 |
| T-07 | Запустить туннель | Reverse SSH | `App.tsx` `runTunnelStart`; `lib.rs` `start_tunnel` | `tunnel.*` из формы | L (optimistic tunnelStarting сразу: «Подключение...», Start busy, Stop доступен), ERR (тост) | ssh args 1:1 скрипту; stdin null, stdout/stderr piped; окно пробы TUNNEL_START_PROBE 2с: ранний выход -> Err с redacted stderr через join drain; spawn error cleanup; Stop в окне -> Ok-отмена без error-тоста; Windows без окна консоли | REQ-tunnel-004, 007, 010, REQ-basalt-022, 025 |
| T-08 | Остановить туннель | Завершить ssh | `App.tsx` `runTunnelStop`; `lib.rs` `stop_tunnel` | нет | L, ERR (тост) | Инкремент session_id, child забирается/убивается, starting=false; supervisor выходит | REQ-tunnel-005, 007 |
| T-09 | Статус туннеля (подробный) | Видеть состояние, PID, попытку, таймер, ошибку | `App.tsx` (адаптивный poll); `lib.rs` `get_tunnel_state`, compatibility `get_tunnel_status` | TunnelState | N (state всегда), ERR (last_error) | JSON: state starting/running/restarting/failed/stopped, pid, uptime_secs, attempts, delay_secs, next_retry_in_secs, last_error; read-only в starting (без try_wait); attempts = число коротких сессий серии, 0 только после здоровой >=60с; UI «Подключение.../Запущен/Перезапуск через Nс (попытка X)/Ошибка/Остановлен» | REQ-tunnel-005, 007, 009, REQ-ui-005 |
| T-10 | Supervisor перезапуск туннеля | Автовосстановление | `lib.rs` supervisor; события/логи | TunnelLaunch с старта; delay 1..3600 default 10; max 0..1000 default 0 | N, ERR (`tunnel-restart-failed`), `tunnel-restarting` одно на серию `{delay_secs, attempts}` | Фиксированная пауза, Stop прерывает; failures/max логика по коротким сессиям; in_streak; app-логи (source app, stream stderr): "Туннель: соединение потеряно" (count), "Туннель: попытки исчерпаны (N)", "Туннель восстановлен (PID N)", "Туннель: ошибка запуска ssh: <err>", "Туннель запущен (PID N)"; last_error/next_retry_at; spawned_at с момента spawn | REQ-tunnel-005, 008, 009 |
| T-11 | Пауза перезапуска | `restart_delay_secs` | `App.tsx` | число 1..3600 | ERR (inline) | 0 -> «минимум 1 с»; строгая валидация save/start | REQ-tunnel-005, 006, REQ-basalt-022 |
| T-12 | Лимит попыток | `restart_max_attempts` | `App.tsx` | число 0..1000 | ERR (inline) | 0 = без лимита; failed до Start/Stop | REQ-tunnel-005, 006, REQ-basalt-022 |

---

## Группа: Тема и i18n

| id | RU имя | Ценность для юзера | Точка входа | Входные данные | Состояния | Известные лимиты | Ссылка на spec |
|----|--------|--------------------|-------------|----------------|-----------|------------------|----------------|
| TH-01 | Светлая/тёмная тема | Компактная тема 9Router-стиля, запоминается | `App.tsx`; `tokens/*.json`, `src/tokens.css`, `src/index.css` | localStorage `theme` / prefers-color-scheme | N | Токены плотности: control md 32/sm 28, spacing semantic, radius; dark shadows none в том же namespace; feedback-цвета через text-токены, dark overrides; light tertiary advisory; переключение в шапке | REQ-basalt-006, REQ-ui-003 |
| I18N | Локализация | Не реализовано | `App.tsx` | нет | N | Только русский, строки в коде | нет spec |

---

## Группа: Системные (не по вкладкам)

| id | RU имя | Ценность для юзера | Точка входа | Входные данные | Состояния | Известные лимиты | Ссылка на spec |
|----|--------|--------------------|-------------|----------------|-----------|------------------|----------------|
| A-01 | Проверить обновления | Установить новую версию | `App.tsx`; `lib.rs` `check_update` | updater | L, ERR (тост) | Скачивает/ставит сразу; не перезапускает приложение | нет spec |
| TR-01 | System tray | Управление из трея | `lib.rs` | нет | N | Показать/Выход; иконки running/stopped/restarting/failed | нет spec |
| TR-02 | Скрытие в трей | Не убивать процессы | `lib.rs` | нет | N | Close -> hide; quit убивает детей | нет spec |
| SYS-01 | Тосты событий | События без потери макета | `App.tsx` `showEvent` | msg + key | E, auto-hide 5с | Дедуп по key с `(xN)`, таймер продлевается; tunnel-restarting одно на серию без x20; health online->offline один тост key health-offline, повтор не спамит, online сбрасывает; health не пишет в backend-лог и console.error | REQ-ui-004 |
| SYS-02 | Редкация секретов | Не утекать API-ключ/пароли/IP | `lib.rs` `redact_log_line`, `secrets_from_effective` | строки stdout/stderr/app | N | regex + литерал секрета (>=6) raw/percent + `--api-key*`; секреты из secret-файла + manual extra args; обновляются при init/save/clear/start/restart; ring 2000 уникальных с count | REQ-basalt-020, 023 |

---

## Flows

### Flow 1: Первый запуск
1. App стартует, theme из prefers-color-scheme/localStorage.
2. SettingsStore init: config + secret + миграция; битый config -> backup/событие; migration_error не блокирует старт.
3. Poll get_server_info/get_tunnel_state (1с в переходных, 3с иначе), logs poll 1с всегда, загрузка моделей/settings.
4. Server-карточка и статус-строка показывают состояния, модель, PID/uptime; кнопка «Логи» доступна.

### Flow 2: Настроить и запустить Basalt
1. Settings -> под-вкладка Запуск (ST-01..ST-08, ST-12, ST-13); Дополнительно (ST-03).
2. Preview из effective config (введённый ключ до Save, сохранённый ключ из файла); миграция manual key при Save, очищенные extra args возвращаются в поле.
3. Start на Server: payload с apiKeyInput (если есть), backend добавляет ключ из store, пишет per-PID файл, spawn с CREATE_NO_WINDOW.
4. UI показывает полный статус: running/external/offline/stopped, PID/uptime, URL, модель, last_error; poll 1с пока переходное.

### Flow 3: Скачать модель
1. Models -> browse/search -> «Скачать» (picker при нескольких файлах).
2. Прогресс download-progress, финализация `.old`, refresh локальных/каталога.

### Flow 4: Выбрать модель
1. Models -> «Выбрать» -> select_model через SettingsStore.
2. Модель в Server-карточке и статус-строке; save_settings не откатывает selected_model.

### Flow 5: Остановить Basalt
1. Server -> «Остановить» -> stop_basalt; manual stop; auto-restart не срабатывает; статус stopped, last_error очищен.

### Flow 6: Настроить и запустить туннель
1. Settings -> под-вкладка Туннель: hosts, host/port/remote/keepalive/delay/max.
2. Save; Server-карточка туннеля.
3. Start: optimistic tunnelStarting, «Подключение...», Stop доступен; backend окно 2с; ранний отказ -> Err с текстом ssh; Stop в окне -> Ok-отмена без error-тоста.
4. Состояние из get_tunnel_state: running (PID/uptime), restarting (через Nс, попытка X), failed (last_error), stopped; Windows без окна консоли.

### Flow 7 (фоновый): Авто-перезапуск Basalt
1. Crash -> basalt-crashed в app-лог + тост.
2. Backoff 1..60с до 10 попыток, те же exe/args/dir, CREATE_NO_WINDOW.
3. Успех: basalt-restarted; исчерпание: basalt-restart-failed; last_error в get_server_info.

### Flow 8 (фоновый): Supervisor перезапуск туннеля
1. ssh падает -> app-лог (source app, stream stderr) «Туннель: соединение потеряно» (count при повторах).
2. tunnel-restarting эмитится один раз на серию; UI постоянно показывает restarting с try/таймером/попыткой из get_tunnel_state (poll 1с).
3. Успех: state running, attempts сохраняет число коротких сессий; app-лог (stderr) «Туннель восстановлен (PID N)», last_error очищен.
4. Здоровая сессия >=60с сбрасывает failures/attempts/in_streak.
5. Ошибка spawn: app-лог (stderr) «Туннель: ошибка запуска ssh: <err>», attempts+1, last_error; исчерпание max: app-лог (stderr) «Туннель: попытки исчерпаны (N)», state failed, tunnel-restart-failed. При старте туннеля app-лог (stderr) «Туннель запущен (PID N)».

### Flow 9: Логи live с любой вкладки
1. Кнопка «Логи» в статус-строке открывает drawer-dialog с focus trap, Escape возвращает фокус.
2. Poll 1с всегда; merge по id, sort/trim по seq; каждая строка `[Basalt/SSH/Приложение/stream]`, повторы `(повтор x N)`; copy видимых строк в том же виде.
3. Внешний Basalt: empty поясняет недоступность stdout/stderr; приложение-обёртка показывает app-строки туннеля.

### Flow 10: Правка basalt_config.json
1. Settings -> под-вкладка Конфиг Basalt: выбрать файл/папку.
2. Схема 370 путей, маска секретов, типы, dirty; Save атомарно с `.bak`.

### Flow 11: Миграция ключа и migration_error
1. При load/save поле basalt_api_key и ручной --api-key в extra args переносятся в secrets/api_key (byte-span удаление; конфликт/кавычки -> Err без записи).
2. При ошибке get_settings возвращает Ok с migration_error; баннер в Запуске с Повторить; пользователь правит extra args, Save мигрирует и чистит ошибку.
3. Preview/start работают и при migration_error, маскируя manual key.
