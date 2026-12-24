# Tunnel manager: discovery, adoption and control

## Why
Пользователь может держать несколько reverse SSH туннелей отдельными
процессами (скрипты, ручной ssh). Раньше приложение знало только один
собственный туннель: запуск второго падал с непонятной ошибкой ssh о занятом
порту, а внешние процессы не были видны и не останавливались из UI. Теперь
менеджер также сохраняет дополнительные туннели между перезапусками и
восстанавливает выбранные автоматически, скрыто, без дублей и консольных окон.

## What changes

- Скан reverse SSH процессов без новых зависимостей: Linux `/proc/<pid>/cmdline`
  (с фильтром UID), прочие Unix `ps -axo pid=,command=`, Windows
  `Get-CimInstance Win32_Process` для `ssh.exe`. Разбор argv ищет исполняемый
  `ssh`/`ssh.exe`, `-R` remote spec и host; понимает `-p`, `-o Port=`,
  `-o ServerAliveInterval=`, `-R spec`, `--`. Процессы с разными `-R` не
  принимаются как один управляемый туннель.
- Единый список и карточки: managed primary id 0 показывается с меткой
  `Настроенный туннель`, saved extra id > 0 с меткой `Сохранённый туннель`.
  `list_tunnels` возвращает primary, saved extras, внешние процессы и
  `scan_error`. Внешний ssh с `remote_spec`, совпадающим с managed записью, не
  показывается отдельной карточкой: он сливается в неё полями `external_pid` и
  `external_uptime_secs`; кнопка одна, `Взять под управление`.
- `start_tunnel` перед spawn проверяет скан: если внешний или управляемый
  процесс уже слушает тот же `remote_ip:remote_port`, возвращает понятную
  русскую ошибку с PID вместо невнятного падения ssh.
- `adopt_tunnel(pid)` заново сканирует процесс и проверяет pid на живость.
  Принятие завершает проверенный внешний ssh PID и запускает управляемый ssh
  скрытым (без консольного окна). Совпадающая primary или saved запись
  переиспользуется без дубля; иначе создаётся saved extra со стабильным
  уникальным (пока запись существует) id и сохраняется в config. Параметры берутся из argv/записи
  (host, port, remote, keepalive). Повторный adopt и конфликт managed PID
  отклоняются.
- Saved extras хранятся в config в массиве `tunnels`: поля `id`, `ssh_host`,
  `ssh_port`, `remote_spec`, `keepalive_secs`, `restart_delay_secs`,
  `restart_max_attempts`, `autostart`. Остановка сохраняет saved запись и её id;
  удалять можно только stopped/failed запись.
- `stop_managed_tunnel(id)` сначала инвалидирует сессию supervisor, чтобы тот
  не перезапустил процесс во время остановки, затем убивает child или
  проверенный заново внешний PID (`kill -TERM`/`-KILL` на Unix,
  `taskkill /PID /T /F` на Windows). PID, не являющийся reverse SSH туннелем,
  не убивается.
- Per-tunnel autostart: флаг у каждой managed записи, в UI отдельный переключатель.
  При запуске приложения туннели с включённым autostart восстанавливаются
  скрытыми процессами; выключенные не запускаются. Startup flags: `basalt_autostart` (флаг в config) и `autostart_with_windows`
  (синхронизируется с записью HKCU Run при `set_app_autostart`). Все управляемые
  spawns скрытые, без консольного окна.
- Контракт команд: `start_managed_tunnel`, `stop_managed_tunnel`,
  `remove_managed_tunnel`, `adopt_tunnel`, `set_tunnel_autostart`,
  `set_basalt_autostart`, `set_app_autostart`.
- UI: обновлённые метки записей, поля `external_pid`/`external_uptime_secs` и
  одна кнопка `Взять под управление`, кнопки запуска/остановки/удаления и
  переключатель autostart; нижний статус-бар показывает число активных туннелей.
- Живая миграция на Windows G1zm0 (задачи в `tasks.md`): отключить legacy
  scheduled task `t3-pc-tunnel` и startup shortcut `basalt-tunnel-vps`,
  настроить saved записи 8090 и 3774 с autostart, включить app/server autostart,
  проверить скрытые процессы и отсутствие дублей после реального запуска и
  перезапуска.

## Out of scope

- Один ssh-процесс с несколькими разными `-R` (не представляется одной
  записью и намеренно не сканируется).
- Управление внешними процессами, запущенными от другого UID.
- Автоматический импорт внешних процессов в saved config без `adopt_tunnel`.

## Acceptance

- Исходная реализация (v0.2.11/v0.2.12) подтверждена: `cargo test --lib`
  (158 passed), `node scripts/check_status_parse.mjs`, `npm run build`,
  `python3 scripts/check_no_emoji.py src/`.
- Новая часть (persistence, autostart, единый список, скрытый adopt, контракт
  команд, живая миграция) не считается выполненной до проверки кода и живого
  прогона; задачи в `tasks.md` остаются `[ ]` до подтверждения.
