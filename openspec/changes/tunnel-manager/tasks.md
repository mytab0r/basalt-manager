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
- [ ] Живой прогон на Windows с реальными внешними ssh.exe (нет Windows-хоста в этой сессии).
