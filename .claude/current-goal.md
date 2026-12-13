Goal: UX-аудит по замечаниям владельца + фикс всего списка одним change, довести до релиза v0.2.3 по паравозику (AGENTS.md).
Done when: openspec change ui-ux-overhaul (proposal/design/tasks/delta), gate#1+gate#2 PASS файлами в reviews/, все пункты владельца закрыты в коде, cargo test + tsc + build + lint зелёные, PR смержен, tag v0.2.3.
Constraints: не спрашивать владельца по ходу; native <select> заменить на Listbox pattern; дизайн — branded aesthetic через tokens, dark/light по validate_contrast; Basalt флаги — только подтверждённые.
Out of scope: новые бэкенд-команды сверх проброса флагов; живой тест автообновления.

## Result
- Кнопки Start/Stop: w-full hero в карточках, basalt lead крупнее, per-button busy
- SSH hosts: Listbox lazy-load при открытии Settings, кнопка Search удалена, нативный select убран
- Тема: @theme inline фикс (primary невидим в light — корень "белый убогий"), data-theme по prefers-color-scheme + toggle, linear токены, контраст PASS
- Настройки: sticky save, dirty-индикатор, settingsLoaded guard, keepalive поле, config .bak + config-corrupted тост
- Модели: скачанные первой секцией всегда + empty state + размер файла
- Basalt конфиг: поле "Дополнительные аргументы запуска" с Tooltip (без кавычек), проброс в spawn+restart; structured флаги — known-gap follow-up после --help живого бинаря
- Security (auto-review): validate_basalt_url allowlist localhost/private, stderr redaction
- Тесты: 16 passed. PR #5 merger, tag v0.2.3, release run 49178153866 in_progress

STATUS: DONE