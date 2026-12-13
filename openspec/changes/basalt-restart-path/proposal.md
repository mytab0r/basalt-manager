# Proposal: basalt-restart-path

## Summary
Багфикс: авто-перезапуск Basalt использовал хардкод `basalt-server` и игнорировал
настроенные `basalt_path` / `basalt_config_dir`. Фикс применяет к рестарту тот же
exe и working directory, что и первичный запуск. 1 файл, около 10 строк. Фикс уже
лежит в working tree, не закоммичен.

## Problem / Motivation
- Симптом: пользователь задал кастомный `basalt_path` (бинарник не в PATH). Первичный
  запуск работает. После падения процесса авто-рестарт 10 раз пробует
  `Command::new("basalt-server")` (HEAD: src-tauri/src/lib.rs:203), spawn падает,
  после исчерпания попыток UI получает событие `basalt-restart-failed`
  (src-tauri/src/lib.rs:234, обработчик в src/App.tsx:133).
- Текущее поведение: `start_basalt` читает config правильно (src-tauri/src/lib.rs:111-121:
  `basalt_path` с fallback `basalt-server`, `basalt_config_dir` опционален, spawn в
  src-tauri/src/lib.rs:130-134). Цикл рестарта config не читал вообще.
- Желаемый результат: рестарт запускает тот же exe из той же working directory,
  что первичный запуск. Дефолтный путь без кастомного config не меняется.

## Scope
### In
- src-tauri/src/lib.rs: клонировать exe и config_dir в monitor closure
  (строки 151-152), использовать в цикле рестарта (строки 205-210).
- OpenSpec change как след уже применённого фикса.

### Out
- Tunnel restart в scope этого change расширился после gate#1 (MAJOR-1):
  tunnel-restart перечитывал host/remote/port, но терял keepalive_secs и
  ServerAliveInterval/CountMax, валидацию не вызывал. Теперь parity с
  первичным запуском (lib.rs:392-410): keepalive читается, remote_spec/port
  валидируются перед spawn, при ошибке валидации supervisor эмитит
  `tunnel-restart-failed` и завершается.
- Валидация `basalt_path` на диске при сохранении настроек: отдельная задача, не здесь.
- UI, события `basalt-restarted` / `basalt-restart-failed`: контракт не меняется.
- Существующие `openspec/specs/` в репозитории отсутствуют: при архиве создать
  `openspec/specs/basalt/spec.md` из дельты (см. tasks).

## Impacted domains
- `specs/basalt/spec.md` (дельта, см. specs/basalt/spec.md в этом change)

## Acceptance criteria
- [ ] Кастомный `basalt_path` задан, процесс Basalt упал: рестарт спавнит именно
      этот путь, а не `basalt-server` из PATH. Проверка: код ревью diff +
      ручной прогон с кастомным путём (не проверено автоматически).
- [ ] `basalt_config_dir` задан: рестарт стартует с этой working directory
      (`current_dir`). Проверка: код ревью, строки 208-210.
- [ ] Ручной стоп (`manually_stopped`) по-прежнему не рестартит. Проверка:
      существующая логика не изменена, только источник exe/dir.
- [ ] `cargo test` зелёный (9 passed: +2 unit-теста на resolve_basalt_launch),
      `tsc` + build зелёные. Проверка: вывод команд при коммите фикса.
- [ ] Tunnel restart: keepalive_secs применим при перезапуске, битый
      remote_spec/port не спавнится в ssh (parity с первичным запуском).

## Risks / unknowns
- Config между стартом и падением изменился на диске: рестарт использует значения
  на момент старта, а не новые. Осознанный trade-off, см. design.md.
- Автоматического теста на кастомный путь нет: регрессия возможна при рефакторинге
  monitor loop. Митигация: требование в specs/basalt/spec.md.

## References
- src-tauri/src/lib.rs:111-121 (чтение config в start_basalt)
- src-tauri/src/lib.rs:130-134 (первичный spawn)
- src-tauri/src/lib.rs:151-152, 205-210 (фикс, working tree, не закоммичен)
- git diff src-tauri/src/lib.rs (HEAD: хардкод `basalt-server` в цикле рестарта)
- src-tauri/src/lib.rs:395,402 (tunnel restart, вне scope)
- src/App.tsx:130-133 (подписка на basalt-restarted / basalt-restart-failed)
