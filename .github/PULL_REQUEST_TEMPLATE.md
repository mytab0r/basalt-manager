# Pull Request Checklist

Перед мержем PR должен пройти все пункты:

## Code Quality
- [ ] Код компилируется без ошибок (`cargo check`, `npm run build`)
- [ ] TypeScript типы проверены (`npx tsc --noEmit`)
- [ ] Линтеры прошли (`lint_hardcodes.py`, `check_no_emoji.py`)
- [ ] Тесты зелёные (если есть)

## Design System Compliance
- [ ] Используются только design tokens (нет hardcoded цветов/отступов)
- [ ] Все компоненты из primitives списка (§1 в ui-craft)
- [ ] Один шрифт, одна палитра, одна spacing-шкала
- [ ] Адаптивность: 375px / 768px / 1280px без overflow
- [ ] Доступность: клавиатура, focus-ring, reduced-motion

## Documentation
- [ ] README.md обновлён (если нужно)
- [ ] STATUS.md отражает текущее состояние
- [ ] Комментарии в коде понятны
- [ ] Breaking changes задокументированы

## Git Hygiene
- [ ] Commit messages遵循 conventional commits
- [ ] Ветка актуальна (rebased на main)
- [ ] Нет merge conflicts
- [ ] Имя ветки понятное (feature/..., fix/..., chore/...)

## Testing
- [ ] Ручное тестирование на Windows/Linux
- [ ] UI проверен визуально (скриншоты приложены для UI-changes)
- [ ] Edge cases обработаны (пустые состояния, ошибки)

## Review
- [ ] PR Reviewer назначен
- [ ] Все comments решены
- [ ] Approval получен (1+ reviewer для critical changes, 0+ для trivial)

---

**Automerge**: PR с label `automerge` и зелёными checks мержится автоматически после 1 approval.

**Breaking Changes**: Требуют явного `BREAKING CHANGE:` в commit message и uplift версии в `package.json` / `Cargo.toml`.