# Basalt Manager: статус

Версия: 0.2.6. Tauri v2 desktop приложение: управление Basalt сервером (launch, health-check, авто-перезапуск), universal reverse SSH туннель, браузер моделей HuggingFace, auto-updater.

## Реализовано

### Backend (Rust, src-tauri/src/lib.rs)

- 24 Tauri команд: start_basalt(config), preview_basalt_launch, stop_basalt, get_basalt_status, start_tunnel, stop_tunnel, get_tunnel_status, browse_models, search_models, get_model_info, download_model, list_local_models, get_models_dir, select_model, get_selected_model, check_update, get_settings, save_settings, list_ssh_hosts, read_basalt_config, write_basalt_config
- Basalt launch из config: `basalt_path`, `basalt_config_dir`, `basalt_url`, `basalt_extra_args` (Settings UI, вкладка «Настройки»); preview и запуск считаются одним `launch_config` из одного объекта настроек; свой парсер кавычек (без shlex)
- Health check: `get_basalt_status` делает HTTP GET на `basalt_url`, возвращает `online:<uptime>s` / `offline:0s` / `stopped`; работает для Basalt, запущенного извне
- Auto-restart при падении: exponential backoff (1с → 60с, до 10 попыток), флаг `manually_stopped` отличает crash от ручной остановки
- Events: `basalt-crashed`, `basalt-restarted`, `basalt-restart-failed`
- Universal reverse SSH tunnel: `ssh -N -T -R <remote_spec>` из config (`tunnel.ssh_host`, `tunnel.ssh_port`, `tunnel.remote_spec`, `tunnel.keepalive_secs`); валидация remote_spec и порта при сохранении и запуске; supervisor перезапуска при обрыве (10 попыток, events `tunnel-restarting`, `tunnel-restart-failed`). Не привязан к 9Router — любой remote spec
- SSH tunnel profiles: выбор хоста из `~/.ssh/config` через `list_ssh_hosts` (name/host/port/user), подстановка user@host и порта
- Auto-updater: `check_update` + `tauri-plugin-updater`, endpoint `latest.json` в GitHub releases, pubkey в `tauri.conf.json`, `createUpdaterArtifacts: true`
- Модели: `models_dir` (пусто = `~/Downloads/basalt-models/`) через один resolver; `browse_models` (grouping по family через `base_model:` тег + слияние с локальными файлами: `downloaded`/`exact_match`/`local_file`), `search_models` (GGUF-фильтр), `download_model` (largest GGUF из siblings, `.part` → rename, подтверждение перезаписи, event `download-progress`), `list_local_models` (рекурсивно, глубина 4, case-insensitive), `get_models_dir`
- Конфиг Basalt: `read_basalt_config`/`write_basalt_config` — атомарная запись (tmp + sync + rename, Windows two-phase `.old`), `.bak` per path, guard по mtime/size, проверка типов листьев
- Settings: `get_settings`/`save_settings` (merge, не replace), файл `<config_dir>/basalt-manager/config.json`, валидация tunnel-полей при сохранении
- Системный трей: иконки running/stopped/restarting, hide-to-tray
- Юнит-тесты в lib.rs: `validate_remote_spec`, `validate_port`, `family_key`/`normalize_model_key`, скан моделей, парсер extra-args, preview/launch, сортировка, read/write конфига, `parse_ssh_config`

### Frontend (React + TypeScript)

- Табы Server / Models / Settings; polling статусов каждые 3с
- Settings UI: `basalt_path`, `basalt_config_dir` (с file picker), `basalt_url`, параметры туннеля, хосты из `~/.ssh/config`
- Групповой браузер моделей (accordion по family), поиск, прогресс скачивания, локальные модели
- `npm run build` собирается без ошибок

## TODO

- [ ] System notifications при падении Basalt/туннеля (трей есть, OS-уведомлений нет)
- [ ] OpenDesign: пакет `open-design-ui@0.0.1` (предрелиз от 2026-12-11): Button/IconButton/Slider + токены, peer `@base-ui/react ^1.7.0`. API минимален и не зрелый; текущие shadcn-style компоненты покрывают UI
- [ ] Живой тест автообновления на Windows: endpoint `latest.json` и установка не проверялись на реальной машине


## Сборка

`cargo check` работает. Блокера сборки Rust (отсутствовавший MSVC тулчейн на Windows-машине) больше нет.

```bash
npm ci && npm run build
cd src-tauri && cargo check && cargo test
npm run tauri dev   # dev mode
npm run tauri build # production build
```


## Релиз 0.2.6 (round4-basalt-parity)
- Модели: формат `.basalt` (не `.gguf`) во всех путях; HF каталог/поиск `filter=basalt`; выбор конкретного `.basalt` файла-кванта с размерами (`list_model_files`), скачивание без resume с атомарной финализацией `.old.<nanos>` и recovery sweep.
- Запуск: `basalt_config_file` (effective config: поле > ручной `--config` > `<basalt_config_dir>/basalt_config.json`), `basalt_api_key` через `--api-key-file <config>/basalt-manager/run/api-key.<pid>` (0600/0700 Unix, cleanup), `basalt_env_path` (PATH-префикс), подкоманда `serve`, один `launch_config` для preview/spawn/restart, отказ `--model`/`--alias` при effective config.
- Туннель: argv 1:1 со скриптом (`ssh_args`), `restart_delay_secs` 1..3600, `restart_max_attempts` 0 = без лимита, счётчик коротких сессий, session_id против гонки Stop+Start.
- Логи: панель на вкладке Server, stdout+stderr Basalt и ssh, ring buffer 2000, `get_logs(sinceSeq)`/`clear_logs`, redaction секретов (включая URL-encoded).
- Конфиг Basalt: вендоренная схема `src/data/basalt_config.schema.json` (sha256), 208 имён / 370 путей, отсутствующие ключи, добавление, enum/const/anyOf/multi-type/array контролы, RU_HINTS 30, append в `models[]`.
- Проверено: cargo test 102 passed, npm run build, check_basalt_schema/config_helpers/status_parse, lint/no-emoji/no-select/hardcodes; Gate#1 PASS, Gate#2 critic PASS (recheck). Не проверено: живой Windows/Tauri прогон, process stub T-5/T-6/T-7, UI-прогон QA-3/QA-15.
