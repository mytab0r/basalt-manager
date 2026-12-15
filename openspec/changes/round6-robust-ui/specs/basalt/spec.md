# Spec delta: basalt / round6-robust-ui

База: канон openspec/specs/basalt/spec.md ПОСЛЕ T0 (round4 архивирован,
REQ-basalt-001..021). MODIFIED: REQ-basalt-005, REQ-basalt-020.
ADDED: REQ-basalt-022..026.

## MODIFIED requirements

- REQ-basalt-005: пункты (а)-(г) сохраняются (включая backup .bak и событие
  config-corrupted при битом config.json на load и save). Для ключа: пустой
  `basalt_api_key` без `basalt_api_key_clear` = не менять; явная очистка
  только `basalt_api_key_clear: true` внутри JSON settings; ключ не
  пишется в config.json; get_settings отдаёт has_api_key и migration_error;
  ручной `--api-key` из extra args извлекается в файл секрета.

- REQ-basalt-020: LogLine `{id, seq, source, stream, text, count}`;
  redaction до сравнения; подряд идущие одинаковые по (source, stream,
  redacted text): count+1, seq переприсваивается, запись хвост; лимит 2000
  уникальных, переполнение pop_front по старейшему seq, повтор capacity не
  занимает; since(seq) = seq > переданного; clear не сбрасывает seq;
  source `app` через Logger для диагностики (478, 489, 545, 551, 559, 889,
  2398, 2415, 2792) в буфер и echo. SettingsStore/Logger единый владелец.

## ADDED requirements

- REQ-basalt-022: `parse_tunnel_launch` и save_settings проверяют ssh_port
  (default 22, 1..=65535, сообщение "порт SSH"), keepalive_secs (30,
  0..=3600), restart_delay_secs (10, 1..=3600), restart_max_attempts (0,
  0..=1000). Дефолт только при отсутствии ключа; присутствующий null/строка/
  дробное/отрицательное/вне диапазона -> Err русский с диапазоном; до spawn
  и до записи.

- REQ-basalt-023: SettingsStore под единым Mutex владеет config.json,
  secrets/api_key, has_api_key, migration_error; select_model,
  get_selected_model, get_settings, save_settings, get_basalt_status,
  start/preview работают через store, не читая и не записывая диск в обход;
  selected_model сохраняется при save_settings; битый config даёт backup и
  событие. Файл секрета `secrets/api_key` (0700/0600 Unix; Windows профиль).
  Новый ключ: tmp+sync+perms -> active -> `.old.<nanos>` -> tmp active ->
  config; сбой config -> удалить новый active и вернуть `.old` (первый ключ:
  удалить active); успех -> удалить `.old`; ошибка удаления `.old` не ошибка
  (warning app-лог), active новый; старт: если active отсутствует/пуст и
  есть валидный `.old` восстановить, stale `.old` чистить только при
  непустом active. Clear: записать config без ключа, затем удалить все
  stale `.old` и active; ошибка config -> секрет и store не тронуты;
  ошибка удаления -> Err, has_api_key=true, файл (active или stale `.old`)
  на месте, secrets не очищаются, повторный Save повторяет очистку; успех
  (все файлы удалены) -> false. Восстановление `.old` на старте только при
  отсутствии active; успешный clear не оставляет `.old` (регрессия:
  clear при stale `.old` + рестарт не возвращает ключ).
  Валидация типов payload (basalt_api_key string/absent,
  basalt_api_key_clear bool/absent) до записей; конфликт new key + clear ->
  Err; служебные поля strip до merge. get_settings возвращает config без
  ключа + has_api_key + migration_error; save_settings возвращает
  {has_api_key, basalt_extra_args}. Миграция поля config и manual
  `--api-key`/`--api-key=` в extra args: удаление только byte-span токенов
  из исходной строки (парсер с позициями); кавычки вокруг значения,
  пробелы/кавычки в value, незакрытая кавычка, несколько разных значений,
  конфликт с полем/новым ключом/clear -> Err русский без записи;
  одинаковые -> дедуп+strip. Ошибка миграции на load хранится в
  migration_error (get_settings Ok, UI грузится, баннер, retry); save_form
  мигрирует merged candidate, при успехе чистит migration_error. Запуск/
  preview/redaction работают при migration_error.

- REQ-basalt-024: effective_config(store, incoming) = store.config + поля
  формы + ключ (непустой incoming.basalt_api_key, иначе store.api_key),
  только в памяти; shared merge/clean с save_form. Применяется в
  preview_basalt_launch (State; чистое ядро preview_basalt_effective для
  тестов), start_basalt, restart_secret_values, redaction
  (secrets_from_effective). Preview/start payload включает введённый ключ
  (`basalt_api_key: apiKeyInput` при непустом), сохранённый не передаётся;
  clear в preview не влияет. При сохранённом ключе и config без поля preview
  показывает --api-key-file, start пишет per-PID 0600 и маскирует.

- REQ-basalt-025 (Windows no-console-window): все дочерние процессы
  (spawn/restart Basalt, spawn_ssh и рестарты туннеля) на Windows запускаются
  с CREATE_NO_WINDOW 0x08000000 через CommandExt::creation_flags; на Unix
  helper no-op. Никакой дочерний процесс не открывает системное окно
  консоли; stdout/stderr остаются piped. Тест cfg(windows): helper
  применяется во всех точках spawn; живая проверка окна в T14.

- REQ-basalt-026 (get_server_info): команда возвращает JSON {state:
  running|external|offline|stopped, spawned, external, health_ok, pid,
  uptime_secs, url, selected_model, logs_available, last_error}. running =
  spawned && health_ok, offline = spawned && !health_ok, external = !spawned
  && health_ok, stopped иначе. pid/uptime из BasaltState, url из
  status_url/store, selected_model из store.config, logs_available =
  spawned, last_error из последнего crash/restart/health. События сервера
  (краш/рестарт/ошибка) идут в Logger.app (source app). get_basalt_status
  остаётся совместимой строковой командой.

## Acceptance examples
- Given 100 одинаковых ssh-строк. Then одна запись count=100; другая строка
  разделяет серию.
- Given select_model("m1"), затем save_settings. Then selected_model = m1 в
  config.json и store.
- Given clear при сбое delete: Then Err, has_api_key=true, файл на месте;
  при сбое config: секрет на месте, config прежний.
- Given key в config + manual --api-key с другим значением при load. Then
  migration_error, файлы не изменены; после исправления extra args Save
  мигрирует.
- Given Basalt запущен приложением и health false. When get_server_info.
  Then state offline, spawned true, logs_available true, pid/uptime/url/
  selected_model заполнены. Given внешний процесс: state external, spawned
  false, logs_available false.
- Given Windows и Start Basalt. Then окно консоли не открывается.
