# Basalt Manager

Desktop приложение для управления Basalt сервером с системным треем, автоматическим перезапуском и выбором моделей.

## Возможности

- **Basalt Server Management**: запуск/остановка, авто-перезапуск при падении
- **9Router Tunnel**: управление туннелем для доступа к локальной qwen4
- **Model Management**: поиск моделей через HuggingFace, скачивание, выбор активной
- **System Tray**: цветные иконки статуса (зелёный/красный/жёлтый)
- **Hide to Tray**: сворачивание в трей при закрытии окна

## Технологии

- **Backend**: Rust + Tauri v2 (tray-icon feature)
- **Frontend**: React 18 + TypeScript + Vite 6
- **UI**: Tailwind CSS v4 + design tokens (DTCG формат)
- **Process Management**: tokio::process
- **HTTP Client**: reqwest (HuggingFace API)

## Структура проекта

```
basalt-manager/
├── src/                    # React frontend
│   ├── App.tsx            # Главный UI (карточки статусов + модели)
│   ├── main.tsx           # Entry point
│   ├── index.css          # Tailwind + tokens
│   ├── tokens.css         # Design tokens (generated from tokens/*.json)
│   ├── components/ui/     # UI primitives (Button, Card, Badge, Separator)
│   └── lib/utils.ts       # cn() helper
├── src-tauri/             # Rust backend
│   ├── src/
│   │   ├── lib.rs        # Tauri commands (process + model management)
│   │   └── main.rs       # Entry point
│   ├── Cargo.toml        # Rust dependencies
│   ├── tauri.conf.json   # Tauri config (window, tray)
│   ├── capabilities/     # Permissions
│   └── icons/            # App icons + tray icons (3 цвета)
├── tokens/               # Design tokens source (DTCG JSON)
│   ├── colors.json
│   ├── typography.json
│   ├── spacing.json
│   └── ...
├── scripts/              # Build/lint scripts (from ux-ui-agent-skills)
│   ├── build_tokens.mjs
│   ├── lint_hardcodes.py
│   ├── check_no_emoji.py
│   └── setup-dev-env.sh  # Dev environment setup
├── .github/
│   ├── workflows/        # CI/CD (check, lint, release)
│   ├── dependabot.yml    # Dependency updates
│   └── ISSUE_TEMPLATE/   # Issue templates
├── docs/
│   └── spec-flow.md      # Spec-driven development workflow
└── package.json
```

## Команды

### Backend (Rust)

#### Process Management
- `start_basalt()` — запустить Basalt сервер
- `stop_basalt()` — остановить Basalt сервер
- `get_basalt_status()` — получить статус + uptime

#### Tunnel Management
- `start_tunnel()` — запустить 9Router туннель
- `stop_tunnel()` — остановить туннель
- `get_tunnel_status()` — получить статус туннеля

#### Model Management
- `search_models(query)` — поиск моделей через HuggingFace API
- `get_model_info(model_id)` — информация о модели
- `download_model(model_id)` — скачать модель с прогрессом
- `list_local_models()` — список скачанных моделей
- `select_model(model_id)` — выбрать активную модель
- `get_selected_model()` — текущая выбранная модель

### Frontend Events

- `basalt-crashed` — сервер упал (не manual stop)
- `basalt-restarted` — авто-перезапуск successful
- `basalt-restart-failed` — авто-перезапуск не удался
- `download-progress` — прогресс скачивания модели

## Development

### Prerequisites

- Node.js 22+
- Rust (stable)
- npm

### Setup

```bash
# Clone repo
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
# Generate CSS variables from tokens/*.json
node scripts/build_tokens.mjs --in=tokens --out=src/tokens.css
```

### Lint

```bash
# Check for hardcoded values (should use tokens)
python scripts/lint_hardcodes.py src/

# Check for emoji (should use lucide icons)
python scripts/check_no_emoji.py src/

# Validate tokens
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
- **release.yml**: build Tauri app для всех платформ (на tag v*)

### Dependabot

Еженедельные PR для обновления зависимостей (npm, cargo, github-actions).

## Документация

- **README.md** — этот файл (что делает проект, как запустить)
- **STATUS.md** — текущее состояние (готово/TODO/блокеры)
- **docs/spec-flow.md** — spec-driven workflow
- **docs/specs/** — exported specs (через `/spec-export`)
- **Wiki** — синхронизируется с docs/ автоматически

### Documentation Maintenance

Использовать **librarian** agent для поддержания дока в актуальном состоянии:
- Триггер: после merge критичного PR
- Действие: проверить README/STATUS/docs, обновить если устарели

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