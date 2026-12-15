# Gate #1 (recheck), tester: round6-robust-ui

Дата: 2026-12-15
Скоуп: обновлённые proposal.md, design.md, tasks.md, specs/{basalt,settings,ssh-tunnel,ui}/spec.md, reference/scripts.md, reviews/gate1-tester.md, gate1-critic.md; сверка с текущим кодом (lib.rs, App.tsx, src/lib/*, src/components/ui/*, tokens/*, scripts/*, package.json, CI).
Код change не реализован; Gate #2 не применим.

## Вердикт

GATE #1: FAIL
Причина: остаются противоречия в контракте clear/удаления секрета, в механизме тёмных теней/@theme, в источнике UI-статуса `starting` (окно 2 с против опроса 3 с), в health-логике; приёмочная команда контраста не запускается и не измеряет заявленные пары.

## Закрытие прошлых блокеров

- B1 (ключ в preview/start): CLOSED. effective_config + State в preview_basalt_launch, start_basalt/restart/redaction; REQ-basalt-024; T3; тесты preview/start с файлом без поля в config.
- B2 (тёмная палитра): PARTIAL. Числа исправлены и расчётом проходят: border.strong #78716c 4.15 page / 3.93 card / 3.73 raised / 4.39 light; tertiary #8b8b94 5.89; feedback dark 9.25/11.0/11.63/9.47. Но доказательство через validate_contrast.py неверно (см. R1).
- B3 (токены/@theme): PARTIAL. Есть GROUPS spacing.semantic, dark shadows, @theme/@utility, список компонентов; но имена переменных тени не сходятся (R3) и альтернативы не выбраны.
- B4 (исполнимые команды): PARTIAL. T13 в основном реальные команды; validate_contrast.py tokens/ падает (R1), нет прогона новых node-тестов helpers (R7).
- B5 (ящик логов, polling, source app): CLOSED. design §1-2, REQ-basalt-020/REQ-ui-001, T1/T9; merge по id, seq-курсор, trim по seq, key=id, состояния/copy/фокус.
- B6 (гонка старта туннеля): PARTIAL. get_tunnel_status read-only в starting, spawn-fail cleanup, Stop-отмена, DrainHandles stderr join, seam start_tunnel_with, тесты. Осталась гонка UI `starting` (R4).
- B7 (секрет/миграция): PARTIAL. Mutex/store/атомарная замена/rollback/миграция manual --api-key/тесты описаны; но clear-удаление конфликтует с acceptance/спекой (R2), место запуска миграции и хранение ошибки не заданы (R8), опечатки basil_api_key_clear (R6).
- B8 (база дельт): CLOSED с пред-условием. T0 архивирует round4 в канон до apply; specs ссылаются на канон ПОСЛЕ T0, logs больше не отдельная capability. T0 в дереве ещё не выполнен (канон заканчивается на REQ-basalt-016 / REQ-tunnel-003), это задача до apply.

## Замечания N1-N10

N1 closed (инвариант + регрессионный тест). N2 closed (dirty по группам/полям, key/clear/has_api_key). N3 closed (статус-строка, flex-wrap вкладок). N4 closed (валидация save_settings). N5 closed (State/Logger в командах и load/save_config). N6 closed (seam старта, обновление теста статуса). N7 closed (fixture, тест, ссылка). N10 closed (сигнатуры secrets_from_config/set_secrets_from_config и тесты).
N8 OPEN: противоречивая health-логика (R5). N9 closed (showEvent key/count/таймер).

## Оставшиеся блокеры

- R1. validate_contrast.py: неверная команда и ложное покрытие acceptance. proposal.md:86-87, design.md:366-367, tasks.md:97, specs/ui/spec.md:29-32 требуют `python3 scripts/validate_contrast.py tokens/` и по его выводу dark feedback-текст >=4.5 и text.tertiary >=4.5. Прогон `python3 scripts/validate_contrast.py tokens/` -> IsADirectoryError (IsADirectoryError: '/mnt/data/projects/basalt-manager/tokens'). Скрипт принимает file или default colors.json (scripts/validate_contrast.py:130-134). В PAIRS (22-29) нет `semantic.feedback.*-text`; tertiary только в ADVISORY (34-38), то есть не влияет на exit и не доказывает 4.5. Expected: запуск `python3 scripts/validate_contrast.py` (или tokens/colors.json) и либо расширение PAIRS парами feedback-текст на dark bg, либо отдельная проверка и честная формулировка acceptance.

- R2. Контракт clear при сбое удаления `.old` противоречив. proposal.md:82-83 и specs/basalt/spec.md:47-48: при ошибке удаления/переименования секрета Err и has_api_key=true. design.md:118-121: rename->.old при ошибке Err (ok), но если config записан и удаление `.old` упало, has_api_key=false и без Err. Фактическое поведение (false) противоречит acceptance/spec (true). Нужно выбрать одно и синхронизировать proposal/design/spec/тесты; если различать rename и delete `.old`, переписать REQ-basalt-023.

- R3. Тёмные тени не долетают до классов. build_tokens.mjs эмитит светлые тени как `--shadow-sm/md/lg/...` (src/tokens.css:149-154, GROUPS scripts/build_tokens.mjs:124), а design.md:318-320 требует в dark `--shadow-elevation-*: none`, и design.md:325-328/341-346 вводит классы `shadow-elevation-*` через `var(--shadow-elevation-*)`. Имена light и dark разные; utility `@theme inline` с var на `--shadow-sm` не увидит dark-override `--shadow-elevation-*` (и наоборот). Плюс не выбран источник dark (`shadows.dark` или `theming.darkShadows`, design.md:313-314) и не выбран способ utility/arbitrary (design.md:326-328). Expected: один namespace переменных, например light и dark оба `--shadow-elevation-*` (или оба `--shadow-*`), @theme ссылается на эти же имена; зафиксировать одно имя в design/T12 и проверить computed box-shadow none.

- R4. UI не получает статус `starting` в окне 2 с. design.md:204-209 и specs/ssh-tunnel/spec.md:25-27 требуют "Подключение..." и доступный Stop в окне TUNNEL_START_PROBE=2000ms. Но статус на фронте опрашивается раз в 3000ms (App.tsx:491), а runTunnelStart вызывает refreshStatuses только после завершения invoke start_tunnel (App.tsx:841), кнопки переключаются по tunnelActive из статуса (App.tsx:1134-1137, 1616-1647). В худшем случае за 2 с poll не сработает, кнопка Start остаётся busy без Stop. design/T11 не задают локальный optimistic `starting`/немедленный refresh. Expected: явно задать, что UI сразу после клика ставит локальный starting (или обновляет статус без задержки) и по нему показывает "Подключение..." и Stop, сбрасывает после завершения/отмены.

## Оставшиеся замечания (не блокеры, закрыть до apply)

- R5 (N8). Health-логика в design.md:300-304 противоречива и не закрыта: "писать одну строку app-лога (через команду? ...)" и тут же "В лог-буфер health-строки не пишутся". Не выбран путь записи app-строки с фронта, не сказано, что именно происходит при переходе online->offline. specs/ui/spec.md:39-40 говорит только "не на каждый опрос, только переход состояния". Зафиксировать одно: бейдж/toast на переходе, буфер логов не пишется (или новая команда логирования), и убрать "через команду?".

- R6. Опечатки служебного поля: design.md:100 и 157 (`basil_api_key_clear`) вместо `basalt_api_key_clear` (design.md:5-6, 285; specs/basalt/spec.md:50-51). Реализация по букве design вырежет не то поле; выровнять имена.

- R7. T13 не запускает новые frontend-тесты. T8/T9 (tasks.md:59-67) требуют "Тест чистых helpers" (logs.ts merge/format, settingsGroups.ts dirty/errors), design.md:399-402 говорит "node --test при наличии test runner, иначе tsc/сборка"; в T13 (tasks.md:88-104) и CI такого прогона нет. package.json test runner отсутствует, текущий паттерн это scripts/check_*.mjs в CI. Добавить check-скрипт(ы) и команду в T13/CI. Заодно в T13 нет перегенерации `node scripts/build_tokens.mjs` / проверки src/tokens.css против tokens/. Мелочь: CI запускает `node --experimental-strip-types scripts/check_config_helpers.mjs`, T13 без флага (Node 22.23 проходит, на CI-версии хрупко).

- R8. Место и ошибка миграции не заданы. design.md:132 "Миграция (load/save, под тем же Mutex)" и 150-151 "get_settings возвращает Err". Но load_config вызывается также из get_basalt_status/select_model/get_selected_model (lib.rs:678, 1781, 1790) и не возвращает Result. Не сказано, где ставится SettingsStore (init/setup), кто и когда вызывает миграцию, как хранится ошибка до get_settings, и что делают status/select_model при ошибке миграции. Зафиксировать: миграция в get_settings/save_settings/SettingsStore init, ошибка хранится в store, load_config для чтения остаётся не-мигрирующим или тоже возвращает ошибку.

- R9. Мелочи design §2-3: badge на кнопке "Логи" с "?" (design.md:65 "с badge числа строк/ошибок? (только число строк, кратко)"); "(проверить имя)" для sizing (design.md:315-317); spacing.semantic ключи section-gap (существующий) vs section.gap (новый) дадут дубль `--space-section-gap` (tokens/spacing.json), не сказано переименование; save_settings с ручным `--api-key` в extra args (design.md:111-112) не задаёт конфликт с переданным basalt_api_key/clear; quote_segment экранирует `"` как `\"` (lib.rs:2345-2354), но parse_extra_args не понимает backslash escapes (lib.rs:2022-2054), roundtrip токена с кавычкой сломан.

## Limits

- Проверка статическая; change не реализован. Запускались только существующие команды/скрипты для проверки T13 и расчёт контраста по hex.
- validate_contrast.py для будущих значений не запускался (токены не изменены); числа палитры проверены формулой WCAG.
- T0 не выполнен в дереве (канон ещё без round4); принято как задача до apply.
