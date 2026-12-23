# Tasks: tunnel-manager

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
