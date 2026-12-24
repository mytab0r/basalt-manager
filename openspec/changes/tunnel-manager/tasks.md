# Tasks: tunnel-manager

## Реализовано и подтверждено (до persistence/autostart)

- [x] Скан процессов и разбор argv ssh (Linux/macOS/Windows) без новых зависимостей.
- [x] `list_tunnels`: primary + adopted + external + `scan_error`.
- [x] Проверка конфликта remote listen key в `start_tunnel` с понятной ошибкой и PID.
- [x] `TunnelRegistry`, `adopted_pid`/`adopted_origin`, supervisor для принятых процессов.
- [x] `adopt_tunnel`, `stop_managed_tunnel`; проверка PID перед остановкой; очистка списка в tray-quit.
- [x] UI: список туннелей, операции adopt/stop/remove, обновление, агрегат в футере.
- [x] `parseTunnelList` в `src/lib/status.ts` и тесты в `scripts/check_status_parse.mjs`.
- [x] Rust unit-тесты: разбор argv, конфликты, adopted state, очистка PID, registry.
- [x] `cargo test --lib`, `npm run build`, `check_status_parse.mjs`, `check_no_emoji.py`.
- [x] Живой прогон на Windows 11 (v0.2.11, G1zm0, реальные внешние ssh.exe): обнаружены 2 рабочих + 1 подопытный внешний туннель; «Взять под управление» (PID 175360) дал тост «Туннель взят под управление», карточку «Взятый под управление»/«Активен»; «Остановить» дал тост «Туннель остановлен», процесс 175360 завершён, список и футер обновились с 3 из 4 до 2 из 3. Конфликт primary 8090 с внешним PID 120064 блокирует запуск; в v0.2.12 текст ошибки показывается целиком (humanError раньше прятал сообщения длиннее 80 символов).

## Persistence, unified list, hidden adopt and autostart (pending)

- [x] Config: массив `tunnels` для saved extras с полями `id`, `ssh_host`, `ssh_port`, `remote_spec`, `keepalive_secs`, `restart_delay_secs`, `restart_max_attempts`, `autostart`; стабильные id (уникальные, пока запись существует), валидация и сохранение между перезапусками.
- [x] Unified list/card: primary id 0 `Настроенный туннель`, saved id > 0 `Сохранённый туннель`; внешний ssh с тем же `remote_spec` сливается в managed запись как `external_pid`/`external_uptime_secs`, без отдельной дублирующей карточки; одна кнопка `Взять под управление`.
- [x] Adopt: завершить проверенный внешний ssh PID и запустить скрытый managed процесс без консольного окна; переиспользовать совпадающую primary/saved запись или сохранить новую saved запись со стабильным уникальным id; без дублей.
- [x] Stop/remove: `stop_managed_tunnel` сохраняет saved запись и id в config; `remove_managed_tunnel` удаляет только stopped/failed запись, running отклоняет.
- [x] Per-tunnel autostart toggle; при запуске приложения восстанавливать только включённые туннели скрыто, без консольных окон; все managed spawns скрытые.
- [x] Startup flags `basalt_autostart` (config) и `autostart_with_windows` (HKCU Run, пишет `set_app_autostart`); `set_basalt_autostart` меняет только флаг в config.
- [x] Контракт команд: `start_managed_tunnel`, `stop_managed_tunnel`, `remove_managed_tunnel`, `adopt_tunnel`, `set_tunnel_autostart`, `set_basalt_autostart`, `set_app_autostart`; UI переведён на них.
- [x] Тесты и гейты для новой части: Rust unit на persistence/autostart/adopt/stop/remove, frontend parse/UI, `cargo test --lib`, `npm run build`, `check_status_parse.mjs`, `check_no_emoji.py`; отмечать `[x]` только после реального зелёного прогона. Локально: `cargo test --lib --locked` 166 passed, `cargo check --locked`, `npm run build`, `check_status_parse.mjs`, `check_settings_groups.mjs`, `check_no_emoji.py`.

## Live migration: Windows G1zm0 (pending)

- [x] Отключить legacy scheduled task `t3-pc-tunnel`.
- [x] Отключить legacy startup shortcut `basalt-tunnel-vps`.
- [x] Настроить saved записи 8090 и 3774 с per-tunnel autostart.
- [x] Включить app autostart (HKCU Run + `autostart_with_windows`) и server autostart (`basalt_autostart` в config).
- [x] После реального запуска приложения проверить: туннели 8090 и 3774 подняты скрыто, консольных окон нет, дублей ssh и карточек нет, legacy task/shortcut не запускают туннели. Перезагрузка Windows не выполнялась: проверены HKCU Run и чистый нормальный запуск без debug/CDP.
- [x] Зафиксировать evidence живой миграции (PIDs, командные строки, состояние задачи/ярлыка и HKCU Run, список UI) и только после этого отмечать задачи `[x]`.

## Evidence live v0.3.0 (2026-12-24, G1zm0)

- Release: commit `f174632`, tag `v0.3.0`, GitHub run `51492702932` все 4 job success, установлен asset `basalt-manager_0.3.0_x64-setup.exe`.
- UI и adoption (v0.3.0): две карточки туннелей, внешний ssh с тем же `remote_spec` слит в managed карточку без дубля, действие на внешней карточке `Взять под управление`; живой adopt временного туннеля id 2 (`38099`) завершил внешний PID 117880, сохранил запись и запустил скрытый PID 141800, тост `Взят под управление (PID 141800)`; stop+remove удалил запись.
- Нормальный запуск (без debug): `basalt-manager.exe` PID 288532, hwnd 852314, title `Basalt Manager`; дочерние `ssh.exe` PID 268060 и PID 293112, `basalt.exe` PID 120352, модель `basalt.exe` PID 269592, у всех hwnd 0; в visible_windows только GUI `basalt-manager`, консольных окон ssh/basalt нет.
- CDP 9222: 0 слушателей. Задач с именем `Basalt*` нет. Legacy task `t3-pc-tunnel`: отсутствует. Startup: только `AORUS ENGINE.lnk`, `desktop.ini` (ярлыка `basalt-tunnel-vps` нет).
- HKCU Run `BasaltManager` = `"C:\Users\magic\AppData\Local\basalt-manager\basalt-manager.exe"`.
- Config hash `307549E99A656108AFAFCCD80C302219A63E697C8FF48966DC1ED5F61F88B2D1`: `basalt_autostart:true`, `autostart_with_windows:true`, primary `tunnel.autostart:true` (`172.19.0.1:8090:127.0.0.1:8080`), saved `tunnels` id 1 `autostart:true` (`172.19.0.1:3774:127.0.0.1:3773`).
- Endpoints: Windows `127.0.0.1:3773` 200, `127.0.0.1:8080` 200; VPS `172.19.0.1:8090` 200, `172.19.0.1:3774` 200, `127.0.0.1:3773` (socat) 200; публичный `https://t3-pc.pxbt.app/` 200; T3 environment link возвращён на публичный URL и `reachable`.
- Временные диагностические файлы Windows Temp и `/tmp` удалены; тестовые scheduled tasks удалены. Перезагрузка Windows не выполнялась: проверен чистый нормальный запуск приложения и HKCU Run.
