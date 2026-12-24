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
- [ ] Unified list/card: primary id 0 `Настроенный туннель`, saved id > 0 `Сохранённый туннель`; внешний ssh с тем же `remote_spec` сливается в managed запись как `external_pid`/`external_uptime_secs`, без отдельной дублирующей карточки; одна кнопка `Взять под управление`.
- [ ] Adopt: завершить проверенный внешний ssh PID и запустить скрытый managed процесс без консольного окна; переиспользовать совпадающую primary/saved запись или сохранить новую saved запись со стабильным уникальным id; без дублей.
- [ ] Stop/remove: `stop_managed_tunnel` сохраняет saved запись и id в config; `remove_managed_tunnel` удаляет только stopped/failed запись, running отклоняет.
- [ ] Per-tunnel autostart toggle; при запуске приложения восстанавливать только включённые туннели скрыто, без консольных окон; все managed spawns скрытые.
- [ ] Startup flags `basalt_autostart` (config) и `autostart_with_windows` (HKCU Run, пишет `set_app_autostart`); `set_basalt_autostart` меняет только флаг в config.
- [ ] Контракт команд: `start_managed_tunnel`, `stop_managed_tunnel`, `remove_managed_tunnel`, `adopt_tunnel`, `set_tunnel_autostart`, `set_basalt_autostart`, `set_app_autostart`; UI переведён на них.
- [x] Тесты и гейты для новой части: Rust unit на persistence/autostart/adopt/stop/remove, frontend parse/UI, `cargo test --lib`, `npm run build`, `check_status_parse.mjs`, `check_no_emoji.py`; отмечать `[x]` только после реального зелёного прогона. Локально: `cargo test --lib --locked` 166 passed, `cargo check --locked`, `npm run build`, `check_status_parse.mjs`, `check_settings_groups.mjs`, `check_no_emoji.py`.

## Live migration: Windows G1zm0 (pending)

- [ ] Отключить legacy scheduled task `t3-pc-tunnel`.
- [ ] Отключить legacy startup shortcut `basalt-tunnel-vps`.
- [ ] Настроить saved записи 8090 и 3774 с per-tunnel autostart.
- [ ] Включить app autostart (HKCU Run + `autostart_with_windows`) и server autostart (`basalt_autostart` в config).
- [ ] После реального запуска приложения и перезапуска Windows проверить: туннели 8090 и 3774 подняты скрыто, консольных окон нет, дублей ssh и карточек нет, legacy task/shortcut не запускают туннели.
- [ ] Зафиксировать evidence живой миграции (PIDs, командные строки, состояние задачи/ярлыка и HKCU Run, список UI) и только после этого отмечать задачи `[x]`.
