# AGENTS.md: автономный контракт basalt-manager

Проект: Tauri v2 (Rust `src-tauri/src/lib.rs` + React `src/App.tsx`), версия 0.2.1.
Репо: https://github.com/mytab0r/basalt-manager
Git identity: `mytab0r <mytab0r@users.noreply.github.com>`, `credential.helper=store` (personal token через store, не service token).
Версии живут в 3 местах и должны совпадать: `package.json` (`version`), `src-tauri/Cargo.toml` (`version`), `src-tauri/tauri.conf.json` (`version`).
CI: `.github/workflows/ci.yml` (tsc + cargo check + lint_hardcodes/check_no_emoji/validate_tokens).
Release: `.github/workflows/release.yml` (tag `v*` -> build all platforms + updater artifacts `latest.json`).
UI: табы Server/Models/Settings.
Роли: analyst (propose), developer (apply), tester (gate PASS/FAIL), critic (risks), orchestrator (сводит), librarian (archive+docs).

## 1. Автономность

Владелец накидывает фичи/замечания. Агент не спрашивает по ходу.
Reversible/local решения принимает сам и фиксирует в change.
Вопрос владельцу только при:
- destructive: удаление данных/истории
- irreversible: force-push; удаление веток после merge (ок, если main зелёный)
- outward-visible ломающие: публикация вне GitHub
- security: секреты, доступы

## 2. Паравозик (каждая фича/баг)

1. Intake.
2. `openspec/changes/<id>/` (proposal+design+tasks+delta specs, analyst).
3. Gate#1: tester+critic, вердикты файлами в `changes/<id>/reviews/`.
4. Apply: developer, свой worktree `.claude/worktrees/<id>`, ветка `feat/<id>` или `fix/<id>`.
5. Локальные гейты (см. раздел 5).
6. Gate#2: critic adversarial; для user-visible изменения — прогон `.claude/skills/feature-map-audit` (карта фичей → юзкейсы → рой тестеров), находки в `reviews/usecase-audit-*.md`, blocker закрыть до merge, остальное в `openspec/backlog.md`.
7. PR в main (trailer `Change: <id>`, без Co-Authored-By).
8. CI зелёный.
9. Merge в main (обычный merge, не squash; ветку удалить).
10. Librarian archive: delta в `openspec/specs/`, `STATUS.md` актуализировать.
11. Если изменение user-visible или багфикс в релизном наборе: bump версии patch в 3 местах (package.json, Cargo.toml, tauri.conf.json: все три).
12. Tag `vX.Y.Z` -> `release.yml` публикует `latest.json`.

## 3. Релиз

Триггерится tag'ом `v*`. Никогда не форсить тег.
Перед tag: main зелёный, версии совпадают в 3 местах, CHANGELOG/STATUS обновлён.

## 4. Красные линии (никогда не нарушать даже автономно)

- Never auto-merge при красном CI.
- Never коммитить секреты/`updater-key.pem` (только `.pub` в репо).
- Never force-push в main.
- Never удалять данные пользователя (модели в `~/Downloads/basalt-models`, конфиг в `config_dir`).
- Never пропускать гейты "для скорости".

## 5. Локальные гейты

```bash
cargo test --manifest-path src-tauri/Cargo.toml
npx tsc --noEmit
npm run build
python3 scripts/lint_hardcodes.py src/
python3 scripts/check_no_emoji.py src/
python3 scripts/validate_tokens.py tokens/
python3 scripts/validate_contrast.py tokens/colors.json
python3 scripts/validate_theme_refs.py
```

Cargo test запускать из `src-tauri` (manifest-path выше эквивалентен).

## 6. Известные долги

- Native `<select>` в `App.tsx:580`: известное нарушение, линт `lint_native_select.py`.
- Unused `prev_dash` в `lib.rs:539`.
- Живой тест автообновления не сделан (нужна Windows).
