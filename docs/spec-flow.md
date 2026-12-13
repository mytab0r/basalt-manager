# Spec-Driven Development через GitHub Projects

Этот проект использует **GitHub Projects** (не файлы в репо) для управления задачами и спецификаций.

## Структура

### GitHub Projects Board

Каждая фича/изменение = **Issue** на Projects board с колонками:
- **Backlog** — идеи, не приоритизированы
- **Spec** — viết spec (proposal.md в issue description)
- **In Progress** — разработка
- **Review** — code review
- **Done** — смержено в main

### Issue Template для фич

```markdown
## Proposal

**What**: Чёткое описание что делаем
**Why**: Зачем это нужно (проблема/ценность)
**Success criteria**: Как поймём что готово

## Design

**Technical approach**: Как реализующем
**Components affected**: Backend/Frontend/CI
**Dependencies**: Что должно быть готово сначала

## Tasks

- [ ] Task 1
- [ ] Task 2

## Out of scope

Что НЕ входит в эту фичу (явно).

## Status

STATUS: PROPOSED | IN_PROGRESS | DONE | BLOCKED
```

### Workflow

1. **Создать Issue** с template выше → label `spec`
2. **Добавить на Projects board** → колонка Backlog
3. **Обсудить** в comments (owner + agents)
4. **Одобрить** → label `approved`, переместить в Spec
5. **Реализация** → создать PR, linked к Issue, label `in-progress`
6. **Review** → PR review, все comments решены
7. **Merge** → Issue закрывается автоматически, Projects card → Done

## Spec-Export Skill

Скилл `spec-export` собирает все закрытые Issues с label `spec` в человекочитаемую документацию:
- Запускается вручную: `/spec-export`
- Генерирует `docs/specs/YYYY-MM-DD-<feature>.md`
- Wiki синхронизируется автоматически (GitHub Wiki → docs/specs/)

## Documentation Maintenance

Правила:
1. **README.md** — всегда актуален (что делает проект, как запустить)
2. **STATUS.md** — текущее состояние (что готово, что TODO, блокеры)
3. **docs/** — detailed specs (через spec-export)
4. **Wiki** — синхронизируется с docs/ автоматически

### Skill для подержания дока в актуальном состоянии

Использовать **librarian** agent:
- Триггер: после merge критичного PR
- Действие: проверить README/STATUS/docs, обновить если устарели
- Output: PR с doc updates

## Agents для мультиагентной разработки

Роли (см. `~/.claude/agents/`):
- **orchestrator** — координирует, не кодирует
- **analyst** — исследует, пишет proposals
- **developer** — реализует
- **tester** — проверяет
- **critic** — ревьюит, ищет проблемы
- **librarian** — ведёт документацию

Каждая роль = отдельная сессия. Orchestrator спавнит их параллельно.

## Скрипты для сетапа

См. `scripts/setup-dev-env.sh`:
- Устанавливает skills/plugins
- Настраивает git hooks
- Инициализирует Projects board (через gh CLI)