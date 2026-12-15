# Basalt Manager

Desktop приложение (Tauri v2) для управления Basalt сервером: запуск/остановка, health-check, авто-перезапуск при падении, universal reverse SSH туннель, браузер моделей HuggingFace и auto-updater. Версия: 0.2.8.

## Возможности

- **Basalt Server**: запуск/остановка (`basalt_path`, `basalt_config_dir` из config), авто-перезапуск с exponential backoff, отличие manual stop от crash
- **Health check**: статус Basalt определяется HTTP GET на `basalt_url` (по умолчанию `http://127.0.0.1:8080/health`), а не тем, кто запустил процесс. Работает и для сервера, запущенного извне
- **Reverse SSH tunnel**: universal (`ssh -N -T -R <remote_spec>`), настраивается через UI, не привязан к конкретному remote-сервису (9Router и т.п. — лишь примеры remote spec)
- **Model Management**: поиск и grouped-браузер `.basalt`-моделей через HuggingFace API (тег `basalt`, `filter=basalt`), скачивание явного файла с прогрессом, выбор локальной модели. Старые `.gguf` игнорируются, UI показывает об этом примечание
- **Auto-updater**: `tauri-plugin-updater`, проверяет `latest.json` в GitHub releases, установка по кнопке
- **Settings UI**: 5 под-вкладок (Запуск / Туннель / Конфиг Basalt / Модели / Дополнительно); API-ключ write-only хранится в `<config_dir>/basalt-manager/secrets/api_key` (не в `config.json`), миграция из старого конфига и ручного `--api-key` в extra args
- **Логи процессов**: ящик логов с любой вкладки, live-poll 1с, ring buffer 2000 уникальных строк stdout+stderr Basalt/SSH/приложения, redaction секретов, повторяющиеся строки сворачиваются в `(повтор x N)`
- **Детальные статусы**: Basalt (онлайн/внешний/не отвечает/остановлен, PID, uptime, URL, модель) и туннель (подключение/запущен/перезапуск через N с с попыткой X/ошибка/last_error/остановлен); poll 1с в переходных состояниях, 3с иначе
- **Windows**: дочерние процессы (Basalt, ssh, служебные) запускаются без консольного окна (`CREATE_NO_WINDOW`)
- **System Tray**: иконки статуса (running/stopped/restarting), hide-to-tray
- **UI**: табы Сервер / Модели / Настройки, компактная тема

## Конфигурация

Файл: `<config_dir>/basalt-manager/config.json` (`dirs::config_dir()`).

| Поле | Тип | По умолчанию | Назначение |
|---|---|---|---|
| `basalt_path` | string | `basalt-server` | Путь/имя исполняемого файла Basalt |
| `basalt_config_dir` | string | (none) | Рабочая директория процесса Basalt |
| `basalt_config_file` | string | (none) | Явный путь к `basalt_config.json`; побеждает ручной `--config` в extra args и default `<basalt_config_dir>/basalt_config.json` |
| `basalt_api_key` | string | (none) | Не хранится в `config.json`: write-only поле UI, значение в `<config_dir>/basalt-manager/secrets/api_key` (0600/0700). При непустом значении Basalt запускается с `--api-key-file <config_dir>/basalt-manager/run/api-key.<pid>` (ключ не виден в process list); ручные `--api-key*` аргументы в extra args отклоняются/мигрируются |
| `basalt_env_path` | string | (none) | PATH-префикс для запуска: разделённые части склеиваются с системным PATH (разделитель ОС: `;` Windows, `:` иначе) |
| `basalt_url` | string | `http://127.0.0.1:8080/health` | URL health check |
| `selected_model` | string | (none) | Выбранная локальная модель |
| `tunnel.ssh_host` | string | (required) | `user@host` для reverse SSH |
| `tunnel.ssh_port` | number | 22 | SSH порт |
| `tunnel.remote_spec` | string | (required) | `-R` spec: `remote_ip:remote_port:local_ip:local_port`, напр. `172.19.0.1:8090:127.0.0.1:8080` |
| `tunnel.keepalive_secs` | number | 30 | `ServerAliveInterval` |
| `tunnel.restart_delay_secs` | number | 10 | Фиксированная пауза перед перезапуском туннеля, 1..3600 |
| `tunnel.restart_max_attempts` | number | 0 | Лимит последовательных коротких сессий (<60с) до `tunnel-restart-failed`; 0 = без лимита, 0..1000 |

Валидация `remote_spec` и `ssh_port` выполняется при сохранении (`save_settings`) и при запуске туннеля.

## Health check

`get_basalt_status` делает HTTP GET на `basalt_url` (timeout 3с):

- успешный ответ (2xx) → `online:<uptime>s`
- процесс запущен приложением, но не отвечает → `offline:0s`
- процесс не запущен приложением → `stopped`

Так статус корректен, даже если Basalt запущен пользователем из своего скрипта.

## Auto-updater

`check_update` использует `tauri-plugin-updater`: endpoint — `https://github.com/mytab0r/basalt-manager/releases/latest/download/latest.json`, подпись проверяется pubkey из `tauri.conf.json`. Если есть обновление — скачивает и устанавливает, затем перезапускает приложение. `createUpdaterArtifacts: true` в `tauri.conf.json`, так что release workflow генерирует updater-артефакты.

## Tauri команды (26)

Для UI также доступны `get_server_info` (JSON-состояние Basalt) и `get_tunnel_state` (JSON-состояние туннеля); строковые `get_basalt_status`/`get_tunnel_status` сохранены для совместимости.

### Process Management
- `start_basalt(config)` — запустить Basalt из переданного объекта настроек (тот же, что у `preview_basalt_launch`); использует `basalt_path`, `basalt_config_dir`, `basalt_extra_args`; авто-перезапуск при падении с exponential backoff (1с → 60с, до 10 попыток)
- `preview_basalt_launch(config)`: `LaunchPreview { exe, dir, args, display, used_fallback, redacted, effective_config, ignored_manual_flags }` из того же `launch_config`; `display` рендерит бэкенд, маскируя значения `--api-key*`; при effective config `--model`/`--alias` в extra args отклоняются (ошибка в preview, Start disabled)
- `stop_basalt()` — остановить (manual stop, без авто-перезапуска)
- `get_basalt_status()` — health check → `online:<uptime>s` / `offline:0s` / `stopped`

### Tunnel Management
- `start_tunnel()` — запустить universal reverse SSH туннель из config (`tunnel.*`)
- `stop_tunnel()` — остановить туннель
- `get_tunnel_status()` — `running:<uptime>s` / `restarting` (supervisor жив, ssh между попытками) / `stopped`

### Model Management
- `browse_models(limit?, models_dir?)`: популярные `.basalt`-модели HuggingFace (тег `basalt`), сгруппированные по family; записи сверяются с локальными файлами (`downloaded`, `exact_match`, `local_file`); ошибка скана не валит каталог (`local_scan_error`)
- `search_models(query, limit?)`: поиск `.basalt`-моделей (фильтр `basalt`)
- `get_model_info(model_id)` — информация о модели
- `list_model_files(model_id)`: `.basalt` файлы репозитория (siblings); `model_id` валидируется allowlist-regex до сети
- `download_model(model_id, rfilename, models_dir?, overwrite)`: скачать явный файл (выбор через `list_model_files`): `model_id` и `rfilename` валидируются до сети, точное совпадение с sibling проверяется до старта скачивания; пишет в `.part` (без resume; отмена активного скачивания не реализована, `.part` удаляется при ошибке потока), финализация атомарная: существующий dest откладывается в `<dest>.old.<nanos>`, при сбое восстанавливается (`recover_old_downloads`); локальное имя = basename, коллизия без `overwrite` возвращает `Файл уже есть: <path>`; прогресс через event
- `list_local_models(models_dir?)`: локальные `.basalt` файлы рекурсивно (глубина 4, case-insensitive) из настроенной папки или `~/Downloads/basalt-models/`; перед сканом выполняется `recover_old_downloads` (восстановление из `.old.<nanos>`)
- `get_models_dir(models_dir?)` — фактический путь и `exists`
- `select_model(model_id)` — выбрать активную модель
- `get_selected_model()` — текущая выбранная модель

### Basalt config file
- `read_basalt_config(path)` — `{ path, value, stamp }`; восстанавливает `<path>.old.*` после сбоя Windows-записи
- `write_basalt_config(path, value, stamp)`: атомарная запись (`tmp` + `sync_all` + `rename`), `.bak` per path, guard по mtime/size, проверка типов; возвращает новый `stamp`; копирует права исходного `basalt_config.json` (принудительных 0600 нет). Права 0600/0700 относятся к файлам самого менеджера: `save_config_in` (`config.json` и его tmp на Unix 0600, каталоги config/run 0700 best-effort) и `write_api_key_file` (`api-key.<pid>` 0600)

### Settings
- `get_settings()` — весь config.json
- `save_settings(settings)` — merge (не replace) в config, с валидацией tunnel-полей
- `list_ssh_hosts()` — хосты из `~/.ssh/config` (name/host/port/user)

### Logs
- `get_logs(since_seq?)`: строки `LogLine { seq, source, stream, text }` из ring buffer 2000 (stdout+stderr Basalt и ssh), с redaction секретов
- `clear_logs()`: очистить буфер без сброса seq

### Update
- `check_update()` — проверить и установить обновление

## Frontend Events

- `basalt-crashed` — процесс упал (не manual stop), идёт авто-перезапуск
- `basalt-restarted` — авто-перезапуск удался
- `basalt-restart-failed` — исчерпаны попытки авто-перезапуска
- `tunnel-restarting`: туннель упал, перезапуск через `restart_delay_secs` (payload `{ delay_secs }`)
- `tunnel-restart-failed`: туннель не восстановился (исчерпан `restart_max_attempts`; 0 = без лимита); payload `{ attempts, delay_secs }`
- `download-progress` — `{model_id, downloaded, total, percent, file_name}`; `file_name` = basename файла, финальное событие приходит с `percent: 100`

## Структура проекта

```
basalt-manager/
├── src/                    # React frontend
│   ├── App.tsx            # UI: табы Сервер/Модели/Настройки
│   ├── main.tsx           # Entry point
│   ├── index.css          # Tailwind + tokens
│   ├── tokens.css         # Design tokens (generated from tokens/*.json)
│   ├── components/ui/     # UI primitives (Button, Badge)
│   └── lib/utils.ts       # cn() helper
├── src-tauri/             # Rust backend
│   ├── src/
│   │   ├── lib.rs        # Tauri commands (process, tunnel, models, settings, updater)
│   │   └── main.rs       # Entry point
│   ├── Cargo.toml
│   ├── tauri.conf.json   # Window, tray, updater endpoint
│   ├── capabilities/     # Permissions
│   └── icons/            # App icons + tray icons (3 цвета)
├── tokens/               # Design tokens source (DTCG JSON)
├── scripts/              # Build/lint scripts (from ux-ui-agent-skills)
├── .github/
│   ├── workflows/        # CI/CD (check, lint, release)
│   ├── dependabot.yml
│   └── ISSUE_TEMPLATE/
├── docs/
│   └── spec-flow.md      # Spec-driven development workflow
├── README.md             # этот файл
├── STATUS.md             # текущее состояние (готово/TODO/известные проблемы)
└── package.json
```

## Панель конфига Basalt

Форма строится по вендоренной схеме `src/data/basalt_config.schema.json` (208 уникальных имён, 370 путей для пустого конфига; проверка: `node scripts/check_basalt_schema.mjs`). Ограничения: файл должен быть строгим JSON, `//`-комментарии не поддерживаются (UI предупреждает); CLI-only параметры в файле не работают (UI показывает предупреждение).

## CI limitations

CI (`ci.yml`) запускается только на ubuntu; Windows job отсутствует. Windows-специфичные ветки (замена `config.json` через two-phase rename, rename/ACL) не исполняются в CI; части под `cfg(windows)` не компилируются в ubuntu-джобе. На Linux тестируются только чистые helpers с явными параметрами (`merge_env_path` с `;`/`:`, `ssh_args`, `api_key_file_name`). Живой Windows-прогон не выполнялся.

## Development

### Prerequisites

- Node.js 22+
- Rust (stable)
- npm

### Setup

```bash
git clone https://github.com/mytab0r/basalt-manager
cd basalt-manager

# Run setup script (installs deps, git hooks, skills)
./scripts/setup-dev-env.sh

# Or manually:
npm ci
cd src-tauri && cargo check && cd ..
```

### Dev mode

```bash
npm run tauri dev
```

### Build

```bash
npm run tauri build
```

### Tests

```bash
cd src-tauri && cargo test   # validate_remote_spec, family_key, parse_ssh_config
```

## Design System

Проект использует **design tokens** (DTCG формат) из `tokens/*.json`:

- **Colors**: 3-tier система (primitive → semantic → component)
- **Typography**: Major Third scale (1.25 ratio)
- **Spacing**: 4px base unit
- **Shadows**: 5-level elevation
- **Borders**: radius scale
- **Breakpoints**: mobile-first
- **Motion**: duration + easing

### Token Build

```bash
node scripts/build_tokens.mjs --in=tokens --out=src/tokens.css
```

### Lint

```bash
python scripts/lint_hardcodes.py src/
python scripts/check_no_emoji.py src/
python scripts/validate_tokens.py tokens/
```

## Spec-Driven Development

Проект использует **GitHub Projects** для управления задачами (не файлы в репо).

Подробности: [docs/spec-flow.md](docs/spec-flow.md)

### Workflow

1. Создать Issue с template (proposal, design, tasks)
2. Добавить на Projects board → Backlog
3. Обсудить → одобрить → Spec
4. Реализация → PR
5. Review → Merge → Done

## CI/CD

### Workflows

- **ci.yml**: type check, build, lint, test (на push/PR)
- **release.yml**: build Tauri app для всех платформ (на tag v*), генерирует updater-артефакты + `latest.json`

### Dependabot

Еженедельные PR для обновления зависимостей (npm, cargo, github-actions).

## Troubleshooting

### Build fails on Windows

Установить Visual Studio Build Tools:
```powershell
winget install --id Microsoft.VisualStudio.2022.BuildTools -h "--add Microsoft.VisualStudio.Workload.VCTools --includeRecommended" --accept-package-agreements --accept-source-agreements
```

### Build fails on Linux

Установить зависимости:
```bash
sudo apt-get install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev
```

### Token lint fails

Добавить `ds-allow-hardcode` комментарий для justify:
```css
/* ds-allow-hardcode:start */
:root { font-family: Inter, system-ui, sans-serif; }
/* ds-allow-hardcode:end */
```

## License

MIT

## Author

mytab0r