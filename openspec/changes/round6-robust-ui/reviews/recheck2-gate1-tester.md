# Gate #1 (recheck2), tester: round6-robust-ui

Дата: 2026-12-15
Скоуп: proposal.md, design.md, tasks.md, specs/{basalt,settings,ssh-tunnel,ui}/spec.md, reference/scripts.md; прошлые отчёты reviews/{gate1,recheck-gate1}-{tester,critic}.md; сверка с текущим кодом (lib.rs, App.tsx, src/index.css, src/components/ui/*, src/tokens.css, tokens/*, scripts/*, package.json, .github/workflows/ci.yml, openspec/changes/round4-basalt-parity).
Код change не менялся, Gate #2 не применим.

## Вердикт

GATE #1: FAIL
Причина: 3 остаточных блокера: команда T14 не перегенерирует src/tokens.css; clear оставляет stale `.old`, который recovery воскрешает на старте; border-strong задан двумя конкурирующими механизмами. R1-R6, R8 и major/critical critic 1,2,4,5,6,8,9,10,11,12,14,15,16 закрыты; R7, R9, critic 3,7,13 закрыты частично.

## R1-R9 (recheck-gate1-tester)

- R1 CLOSED: команда везде `python3 scripts/validate_contrast.py` без `tokens/` (proposal.md:94, design.md:319, tasks.md:129, specs/ui/spec.md:33); PAIRS расширены feedback-text на bg и page, border.strong на page/card, primary/secondary/link на page/card; DARK_PAIRS tertiary page/card; light tertiary ADVISORY (design.md:319-325, tasks.md:112-114). Скрипт исполним (см. прогоны).
- R2 CLOSED по clear/replace: proposal.md:84-87, design.md:67-86, specs/basalt/spec.md:39-48, tasks.md:35-44 задают один контракт (ошибка delete -> Err и has_api_key=true; ошибка config -> секрет не тронут; ошибка удаления `.old` после нового ключа = warning). Остаток по `.old` вынесен в B2.
- R3 CLOSED по именам: единый `--shadow-sm..2xl`, источник `shadows.dark.elevation`, явный запрет `--shadow-elevation-*` (design.md:269-273, tasks.md:95-96, specs/ui/spec.md:26-27). Мелочь по описанию emit: M4.
- R4 CLOSED: optimistic `tunnelStarting` до await invoke, Stop доступен и вызывает stop_tunnel, отмена Ok("Туннель остановлен") без тоста (design.md:195-201, specs/ssh-tunnel/spec.md:27-30, specs/ui/spec.md:37-42, tasks.md:89-91).
- R5 CLOSED: health не пишет console.error и не пишет в backend-лог; один тост на переход online->offline через prevHealthRef, бейдж, сброс online без тоста (design.md:216-222, specs/ui/spec.md:39-42). Противоречивое "через команду?" удалено.
- R6 CLOSED: grep `basil_` пуст; везде `basalt_api_key`/`basalt_api_key_clear`.
- R7 PARTIAL: новые node check-скрипты `scripts/check_logs_merge.mjs` и `scripts/check_settings_groups.mjs` названы, добавлены в T14 и CI (design.md:331-333, tasks.md:120-122,131); но команда перегенерации токенов не пишет src/tokens.css (B1).
- R8 CLOSED: SettingsStore init в run(), миграция на load/get_settings/save_form, migration_error в store, get_settings всегда Ok, retry через get_settings, start/preview/redaction при migration_error (design.md:31-56,105-125, specs/basalt/spec.md:51-59).
- R9 PARTIAL: badge "?" и "(проверить имя)" убраны, дедуп section.gap описан (design.md:266-268), конфликты save и byte-span strip заданы (design.md:90-104); остались M1, M2.

## Critic major/critical (gate1-critic + recheck)

Закрыты: 1 (feedback `--color-*` -> feedback-*-text, иконки отдельно, dark overrides: design.md:278-301, specs/ui/spec.md:21-25), 2 (палитра проходит расчётом, см. прогоны), 4 (drawer/states/copy: design.md:227-236), 5 (merge id/seq/key: design.md:234-236, tasks.md:84-87), 6 (parse_u64_field и диапазоны: design.md:150-160), 8 (byte-span без пересборки, конфликты: design.md:90-104), 9 (optimistic UI: design.md:195-201), 10 (in_streak, одно событие: design.md:186-194, specs/ssh-tunnel/spec.md:33-38), 11 (dirty групп/key/errors: design.md:238-254, specs/settings/spec.md:11-22), 12 (subtab a11y/flex-wrap: design.md:250-254, tasks.md:88-90), 14 (T0 полный: tasks.md:4-11), 15 (State/Logger: design.md:18-27, M3), 16 (health: design.md:216-222).

Частично:
- 3 PARTIAL: имена токенов и namespace сведены, но border-strong задан и через `--color-strong` в @theme, и через `@utility border-strong` (B3).
- 7 PARTIAL: атомарная замена, rollback, recovery и clear-контракты описаны, но clear не закрывает stale `.old` перед recovery (B2).
- 13 PARTIAL: validate_contrast исправлен, node-скрипты и preview seam (`preview_basalt_effective`) заданы (design.md:135-139, tasks.md:51-57); команда build_tokens в T14 не исполняет заявленную проверку (B1).

## Оставшиеся блокеры

- B1. T14 не перегенерирует src/tokens.css. tasks.md:127-128: `node scripts/build_tokens.mjs`, затем `git diff --exit-code src/tokens.css`; proposal.md:97 и specs/ui/spec.md:34 то же. Фактически scripts/build_tokens.mjs:235-242 пишет файл только при `--out`; без него печатает CSS в stdout. Прогон: вывод в stdout, `git diff --stat src/tokens.css` пуст. Проверка `git diff --exit-code` всегда проходит и не сверяет токены с артефактом. Ожидается `node scripts/build_tokens.mjs --out src/tokens.css` (можно `--check`) перед diff в tasks.md:127-128, proposal.md:97, specs/ui/spec.md:34.

- B2. Clear + stale `.old` воскрешает удалённый ключ. design.md:78 "Clear: НЕ `.old`", design.md:74-77 recovery "если active отсутствует/пуст и есть валидный `.old` -> восстановить". Сценарий: новый ключ сохранился, удаление `.old` упало (design.md:71-72, warning, active новый, `.old` старый), затем Clear удалил active и не тронул `.old`; на следующем старте recovery восстановит старый ключ и has_api_key станет true вопреки успешному clear (specs/basalt/spec.md:44-46, design.md:81). Нужно: clear при успехе удаляет/инвалидирует и `.old` (с явным контрактом ошибки), либо recovery различает намеренный clear; добавить тест clear после сбоя удаления `.old` + рестарт. Синхронизировать design.md:74-86, specs/basalt/spec.md:39-46, tasks.md:35-41.

- B3. border-strong задан двумя механизмами. design.md:280-281 добавляет `--color-strong: var(--color-border-strong)` в `@theme inline`, а design.md:285,289 добавляет `@utility ... border-strong { border-color: var(--color-border-strong); }`. В Tailwind v4 `--color-strong` сам генерирует `border-strong`; получаются два определения одного класса (и оба перечислены в specs/ui/spec.md:24,29, tasks.md:103,105). Это остаток невыбранной альтернативы из находки 2. Ожидается один механизм: либо только `--color-strong` в @theme (тогда убрать border-strong из @utility), либо только @utility (тогда убрать `--color-strong` и не опираться на color namespace). Выбор зафиксировать в design/spec/tasks одним текстом.

## Мелочи (не блокеры, закрыть до apply)

- M1. tasks.md:100: "colors.json dark (surface/test/border.strong" - опечатка `test` вместо `text`.
- M2. tasks.md:97: остаточное "проверить --size-control-md/sm"; значения md 32/sm 28 уже зафиксированы (design.md:275-276), формулировку заменить на утверждение.
- M3. design.md:25-26 относит `preview_basalt_launch` к командам, которые "уже имеют State"; текущая сигнатура lib.rs:2375 без State. design.md:135-139 и tasks.md:52 корректно говорят "получает State"; поправить перечень в §1.
- M4. design.md:272-273 пишет "расширить dark emit, сейчас отбрасывает не-цвета, build_tokens.mjs:220-225"; фактически цветовой emit фильтрует по `/^(#|rgb|hsl)/` (build_tokens.mjs:82), а dark-тени уже эмитятся отдельным вызовом (build_tokens.mjs:223-224). Нужно добавить emit `shadows.dark.elevation` в dark; формулировку уточнить, чтобы не менять цветовой фильтр.
- M5. design.md:155-156 задаёт новый generic текст вне диапазона, а существующий тест `parse_tunnel_launch_ranges_and_defaults` ждёт "минимум 1 с" (lib.rs:3912). T6/§13 не фиксируют обновление ожидания; либо сохранить спецсообщение для restart_delay_secs=0, либо явно обновить тест.
- M6. Edge без контракта: в migrate_candidate при load значение поля config и уже существующий (восстановленный) secret-файл с другим ключом - не сказано Err или перезапись. Зафиксировать в design §4 или принять перезапись с `.old` явно (тест).

## Прогоны (свидетельство)

- `python3 scripts/validate_contrast.py` -> exit 0, "OK: all required contrast pairs pass WCAG 2.2 minimums." Текущий скрипт без новых feedback/DARK_PAIRS; команда без аргумента исполнима, `tokens/` не передаётся.
- `node scripts/build_tokens.mjs | head -3` -> печатает CSS в stdout; `git diff --stat src/tokens.css` пуст (файл не изменён).
- `node --experimental-strip-types scripts/check_status_parse.mjs` -> "status parse OK"; `node --experimental-strip-types scripts/check_config_helpers.mjs` -> "config helpers OK"; `node scripts/check_basalt_schema.mjs` -> "OK 208 names / 370 rows" (Node v22.23.5).
- `python3 scripts/lint_hardcodes.py src/` -> OK (16/16 файлов); `python3 scripts/check_no_emoji.py src/` -> OK (17 файлов); `python3 scripts/validate_tokens.py tokens/` -> 14/14 файлов, 456 токенов, OK.
- Round4 дельта сверена: 8 MODIFIED (002,003,004,008,010,011,012,016) + 5 ADDED (017..021) + Replaced acceptance в basalt; 3 ADDED (004..006) в ssh-tunnel; соответствует T0.
- Расчёт будущей dark-палитры по WCAG: feedback text на bg 9.25/11.0/11.63/9.47, на page 10.48/13.8/14.17/11.03; tertiary 5.89 page/5.59 card; border.strong 4.15 page/3.93 card; light tertiary 2.19 advisory. (Формула, не вывод validate_contrast для новых пар.)

## Limits

- Change не реализован; проверка статическая по документам и текущему коду; cargo test, CDP и Windows-поведение не запускались.
- T0 в дереве ещё не выполнен (канон до REQ-basalt-016 / REQ-tunnel-003); это задача до apply, не блокер Gate #1.
- Новые node-скрипты, feedback-пары validate_contrast и dark-токены появятся только в реализации; их прогон относится к Gate #2.
