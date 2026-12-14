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
| S-01 | Запустить Basalt | Поднять сервер из UI одной кнопкой | App.tsx:640-652 (handler), 1009-1023 (кнопка); lib.rs:155 (`start_basalt`) | объект настроек из формы (не с диска, lib.rs:153-155): `basalt_path`, `basalt_config_dir`, `basalt_extra_args` | L (busyBasaltStart; Start disabled, пока preview pending), ERR (тост) | Путь пустой = `basalt-server` из PATH; extra-args свой парсер с кавычками/`#`/`\` (lib.rs:1218-1251, REQ-003); если health-check уже отвечает, запуск отклоняется | REQ-basalt-001, REQ-basalt-003, REQ-basalt-007 |
| S-02 | Остановить Basalt | Остановить сервер; manual stop не перезапускается | App.tsx:706-721, handler 391-402; lib.rs:300 (`stop_basalt`) | нет (PID из state) | L (busyBasaltStop), ERR (тост) | Для внешнего процесса кнопка disabled с подсказкой (App.tsx:737-741) | REQ-basalt-007 |
| S-03 | Статус Basalt (health check) | Видеть, отвечает ли сервер, и кто его запустил | App.tsx:354-365 (poll 3с); lib.rs:377-382 (`get_basalt_status`) | `basalt_url` из config | N (статус всегда есть), poll каждые 3с | Различает 4 состояния: online (spawned+health), offline (spawned, не отвечает), external (health без spawned), stopped; uptime для external недоступен; URL health-check берётся с диска, а Start из переданных настроек: при несохранённом `basalt_url` "не отвечает"/"остановлен" (F3) | REQ-basalt-007 |
| S-04 | Авто-перезапуск Basalt при падении | Сервер сам поднимается после краша | lib.rs:209-294 (background task); события App.tsx:271-279 | exe/args/dir, захваченные при старте | N (фоновый), ERR (событие `basalt-restart-failed`) | Exponential backoff 1с..60с, до 10 попыток; manual stop не рестартует; restart_count сбрасывается | REQ-basalt-001, REQ-basalt-003 |
| S-05 | Показ выбранной модели | Видеть, какая модель активна, и как её передать | App.tsx:982-990, footer 1101-1106 | `selected_model` из config | E (нет выбранной модели: блок скрыт) | `--model` автоматически НЕ передаётся; подсказка предлагает добавить в extra-args вручную; имя флага не подтверждено (`--help` не снят) | REQ-basalt-002 |
| S-06 | Итоговая строка статуса (footer) | Одна строка со сводкой Basalt/Туннель/Модель | App.tsx:1096-1107 | производные статусы | N | Сводка, не интерактивна | нет spec |

---

## Группа: Вкладка Models

| id | RU имя | Ценность для юзера | Точка входа | Входные данные | Состояния | Известные лимиты | Ссылка на spec |
|----|--------|--------------------|-------------|----------------|-----------|------------------|----------------|
| M-01 | Список скачанных моделей | Видеть локальные `.gguf` и их размер | App.tsx:1124-1133; lib.rs (`list_local_models`) | `models_dir` (default `~/Downloads/basalt-models`) | ERR (modelsDirError role=alert); E (empty state с путём); L отсутствует (A04) | Рекурсивный скан, case-insensitive, `name` = относительный путь; при сбое загрузки остаются данные прошлой папки (A05) | REQ-basalt-004, REQ-basalt-011 |
| M-02 | Выбрать модель | Отметить модель активной для запуска | App.tsx:841-854, handler 465-476; lib.rs:1000 (`select_model`), 1009 (`get_selected_model`) | `model_id` (имя) | L (busySelectModel), ERR (тост) | Выбор только пишет `selected_model` в config; модель сама не передаётся в запуск (см. S-05) | REQ-basalt-002 |
| M-03 | Браузер моделей | Искать модель по каталогу, не по ID | App.tsx:405-419, 1218-1279; lib.rs:812 (`browse_models(limit, modelsDir) -> CatalogResponse`) | HF API `pipeline_tag=text-generation`, лимит 100, `modelsDir` | L (skeleton), ERR (inline + retry), E (нет групп: не сделано, A08) | Только GGUF-репозитории; группировка по family; поля `downloaded`/`exact_match`/`local_file`/`ModelGroup.downloaded`, badge и тултип; `local_scan_error` деградирует без падения | REQ-basalt-012, REQ-basalt-013, REQ-basalt-014 |
| M-04 | Поиск моделей | Найти модель по строке запроса | App.tsx:430-444, 862-881; lib.rs:758 (`search_models`) | строка запроса | L (busySearch), E (нет результатов), ERR (тост) | Фильтр GGUF; лимит 20; поиск по HF API; пустой запрос не шлётся | нет spec |
| M-05 | Скачать модель | Получить `.gguf` в локальную папку | App.tsx:709-744; lib.rs (`download_model`) | `model_id`, `modelsDir`, `overwrite` | L (busyDownloadId), ERR (тост) | Пишет в `.part`, переименовывает по успеху; "Файл уже есть" -> confirm и повтор с `overwrite:true`; refresh локального списка и каталога; выбор largest `.gguf` фактически даёт fallback-имя (A01); выбора quant нет | REQ-basalt-016 |
| M-06 | Прогресс скачивания | Видеть проценты и размер | App.tsx:883-910; lib.rs:922, 948 (`download-progress`) | событие `download-progress` | L (progressbar), E (total=0, размер неизвестен) | total может быть 0 (нет content-length); финальное событие percent=100 с file_name (REQ-016) | нет spec |
| M-07 | Информация о модели | Детали одного репозитория | lib.rs:813 (`get_model_info`) | `model_id` | ERR (в команде) | НЕ вызвана из фронтенда; бэкенд-возможность без UI | нет spec |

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
| ST-07 | Предпросмотр команды запуска | Видеть точную команду до нажатия Start | App.tsx:497-517 (effect), 1439-1462 (render); lib.rs `preview_basalt_launch`/`launch_config` | exe/dir/args из формы | L (pending "вычисляется"), ERR (`role=alert`), warning `used_fallback`; debounce 250 мс, sequence guard | Живёт только в Settings; Start disabled, пока preview pending | REQ-basalt-008 |
| ST-08 | Обзор исполняемого файла | Выбрать exe диалогом | App.tsx:1316-1333 (кнопка у `basalt_path`) | picker | N | Фильтр `exe` по `navigator.userAgent` (Windows) | REQ-basalt-009 |
| ST-09 | Папка моделей | Задать папку моделей | App.tsx:1369-1402; lib.rs:1103-1120 (`resolve_models_dir`) | строка + picker + тултип | N (default `download_dir()/basalt-models`) | Смена значения перезагружает Models на каждый символ (A03) | REQ-basalt-011 |
| ST-10 | Панель конфига Basalt | Читать и править `basalt_config.json` из UI | App.tsx:1465-1600; lib.rs:1588-1614 | папка/файл, JSON | L (загрузка), E (empty state "Укажите папку или выберите файл"), ERR | Реестр RU для известных ключей; неизвестные raw; секреты маска; числа/boolean; dirty; Save + `.bak`/mtime/read-only/symlink/`.old`/permissions | REQ-basalt-010, REQ-basalt-015 |
| ST-11 | Свой парсер аргументов | Аргументы с кавычками и пробелами | lib.rs:1218-1257 | extra_args строка | N | Кавычки, backslash, `#`, одинарная кавычка обычна, `""` -> пустой токен; незакрытая кавычка -> fallback `split_whitespace` с предупреждением | REQ-basalt-003 |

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
| T-07 | Запустить туннель | Поднять reverse SSH | App.tsx:404-415; lib.rs:395 (`start_tunnel`) | `tunnel.*` из config на диске | L (busyTunnelStart), ERR (тост) | ssh с `-N -T -R`, BatchMode, ExitOnForwardFailure, StrictHostKeyChecking=accept-new; требует непустые ssh_host И remote_spec, UI блокирует только по host (TUN-07); кнопка смотрит на форму, start читает диск (TUN-05) | нет spec |
| T-08 | Остановить туннель | Завершить ssh процесс | App.tsx:417-427; lib.rs:541 (`stop_tunnel`) | нет | L (busyTunnelStop), ERR (тост) | Убивает child; supervisor выходит по `started_at=None` | нет spec |
| T-09 | Статус туннеля | Видеть, активен ли туннель | App.tsx:223-234 (poll 3с), 744-799; lib.rs:560 (`get_tunnel_status`) | state | N (poll) | Известный дефект: "видно, активен ли" не работает: parseStatus мапит `running:` в online, потребители ждут `running` (TUN-01); внешний туннель не виден (подсказка App.tsx:794-798) | нет spec |
| T-10 | Supervisor перезапуск туннеля | Туннель сам восстанавливается после обрыва | lib.rs:461-535; события App.tsx:287-292 | config, перечитанный на рестарте | N (фоновый), ERR (событие `tunnel-restart-failed`) | Известные дефекты: после первого успешного relaunch супервизор завершается, "до 10 попыток" и failed-событие недостижимы (TUN-02); мёртвый child не reap-ится (TUN-03); Start в backoff создаёт дубль ssh/супервизора (TUN-04); keepalive берётся заново из config | REQ-tunnel-003 |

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
| SYS-02 | Редкация секретов в stderr | Не утекать пароли/токены/IP в логи | lib.rs:113-123, 125-142 | строки stderr | N | regex по bearer/password/token/IP; ring buffer cap 200 строк | нет spec |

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
5. По завершении refresh локального списка и каталога; файл в `models_dir` (default `~/Downloads/basalt-models/`). Известный лимит: выбор файла упирается в A01 (fallback-имя, 404).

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
6. Нажать «Запустить» (App.tsx:773-787 -> `start_tunnel`, lib.rs:395). Лимит: start читает config с диска, а enablement кнопки смотрит на форму (TUN-05).
7. Статус туннеля «Активен» через poll не показывается: parseStatus даёт online, потребители ждут running (известный дефект TUN-01).

### Flow 7 (фоновый): Авто-перезапуск Basalt при падении

1. Basalt запущен приложением (Flow 2).
2. Процесс завершается не ручным стопом (lib.rs:224-235).
3. Эмитится `basalt-crashed` (lib.rs:229), пользователь видит тост (App.tsx:271-273).
4. Exponential backoff 1с..60с, до 10 попыток рестарта с теми же exe/args/dir (lib.rs:252-286).
5. Успех: `basalt-restarted` (App.tsx:274-276); исчерпание: `basalt-restart-failed` (App.tsx:277-279).

### Flow 8 (фоновый): Supervisor перезапуск туннеля

1. Туннель запущен приложением (Flow 6).
2. ssh процесс падает (lib.rs:464-491).
3. Пауза 10с, эмитится `tunnel-restarting` (App.tsx:290-292).
4. Рестарт с перечитанным config и тем же keepalive (lib.rs:500-517).
5. До 10 попыток; исчерпание: `tunnel-restart-failed` (App.tsx:287-289). Известный дефект: после первого успешного relaunch супервизор завершается, шаги 4-5 недостижимы дальше первого рестарта (TUN-02).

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