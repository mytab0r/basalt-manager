# Tunnel manager: discovery, adoption and control

## Why

Пользователь может держать несколько reverse SSH туннелей отдельными
процессами (скрипты, ручной ssh). Раньше приложение знало только один
собственный туннель: запуск второго падал с непонятной ошибкой ssh о занятом
порту, а внешние процессы не были видны и не останавливались из UI.

## What changes

- Скан reverse SSH процессов без новых зависимостей: Linux `/proc/<pid>/cmdline`
  (с фильтром UID), прочие Unix `ps -axo pid=,command=`, Windows
  `Get-CimInstance Win32_Process` для `ssh.exe`. Разбор argv ищет исполняемый
  `ssh`/`ssh.exe`, `-R` remote spec и host; понимает `-p`, `-o Port=`,
  `-o ServerAliveInterval=`, `-R spec`, `--`. Процессы с разными `-R` не
  принимаются как один управляемый туннель.
- `list_tunnels` возвращает основной managed-туннель (id 0), принятые
  (`id > 0`, `adopted: true`) и найденные внешние процессы (`id: null`,
  `managed: false`, `state: "running"`, pid/uptime/host/port/remote/keepalive).
  Ошибка сканера отдаётся в `scan_error`, а не скрывается.
- `start_tunnel` перед spawn проверяет скан: если внешний или управляемый
  процесс уже слушает тот же `remote_ip:remote_port`, возвращает понятную
  русскую ошибку с PID вместо невнятного падения ssh.
- `adopt_tunnel(pid)` заново сканирует процесс, проверяет pid на живость,
  создаёт отдельную `TunnelState` с `adopted_pid` и запускает существующий
  supervisor с параметрами из argv. Принятый туннель получает свой id в
  `TunnelRegistry`, переживает падение (supervisor перезапускает ssh) и не
  смешивается с основным.
- `stop_managed_tunnel(id)` сначала инвалидирует сессию supervisor, чтобы тот
  не перезапустил процесс во время остановки, затем убивает child или
  проверенный заново внешний PID (`kill -TERM`/`-KILL` на Unix,
  `taskkill /PID /T /F` на Windows). PID, не являющийся reverse SSH туннелем,
  не убивается.
- UI: карточка «Туннели» показывает все записи со статусами, remote/host/pid,
  retry/error, кнопками «Остановить», «Убрать», «Взять под управление» и
  обновлением. Остановленный/упавший primary можно запустить; при отсутствии
  хоста показывается подсказка. Нижний статус-бар показывает число активных
  туннелей.

## Out of scope

- Один ssh-процесс с несколькими разными `-R` (не представляется одной
  записью и намеренно не сканируется).
- Управление внешними процессами, запущенными от другого UID.
- Сохранение списка принятых туннелей между перезапусками приложения.

## Acceptance

- `cargo test --lib` (158 passed) включает тесты разбора argv, конфликтов,
  adopted-состояния, очистки adopted PID и реестра.
- `node scripts/check_status_parse.mjs` проверяет `parseTunnelList`.
- `npm run build` и `python3 scripts/check_no_emoji.py src/` проходят.
