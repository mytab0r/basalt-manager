# Gate #1 (recheck2, analyze): round6-robust-ui

Дата: 2026-12-15. Третий проход. Код не менялся. Проверены proposal.md,
design.md, tasks.md, specs/{basalt,settings,ssh-tunnel,ui}/spec.md,
reference/scripts.md, reviews/recheck-gate1-critic.md,
reviews/recheck-gate1-tester.md и текущий код.

VERDICT: FAIL (rework: 2 новых major, прошлые critical/major закрыты)

## Закрытие прошлых находок

| Прошлая | Статус | Доказательство |
|---|---|---|
| 1 feedback->icon | closed | design.md:277-280, specs/ui/spec.md:21-25: @theme --color-error/warning/success/info = feedback-*-text, dark overrides заданы; расчёт сошёлся: dark 9.25/11.0/11.63/9.47, light 7.6/7.84/6.81/8.01 |
| 2 имена токенов | closed (новый дефект в M1) | design.md:258-289: один namespace --shadow-*, spacing.semantic ключи и значения, --color-strong, --radius-card |
| 3 select_model/store | closed | design.md:29-56, REQ-basalt-023: store под Mutex, get_basalt_status из store, selected_model сохраняется, backup/emit битого config |
| 4 clear/.old | closed | design.md:78-82, REQ-basalt-023: config -> delete, сбой delete = Err + has_api_key=true, restore .old при пустом active |
| 5 strip кавычки/конфликт | closed | design.md:90-101: byte-span без пересборки, кавычки/несколько значений/конфликты -> Err, ответ save_settings с очищенными args |
| 6 lifecycle миграции | closed | design.md:105-125, REQ-basalt-023: migration_error в store, get_settings Ok, retry, работа start/preview при ошибке |
| 7 валидация типов/payload | closed | design.md:83-86, REQ-settings-002: типы до записей, payload preview/start с apiKeyInput, опечатки basil убраны |
| 8 Stop в окне | closed | design.md:194-200: optimistic tunnelStarting сразу при клике, Stop активен, Ok-отмена без тоста |
| 9 тост/health | closed | design.md:208-222, REQ-ui-004: одно событие/тост без xN, health без backend-лога/console.error, один тост на переход |
| 10 verify-план | closed | design.md:318-333, tasks.md:116-139, CI: команда validate_contrast без каталога, новые check_*.mjs, tsc/cargo/build |
| 12 T0 архив | closed | proposal.md:37-39, tasks.md:3-11: вся дельта round4 (8 MODIFIED + 5 ADDED + acceptance) + git mv в archive |
| 13 мелочи контрактов | closed | design.md:24-27 (State там, где уже есть/добавляется), имена полей выровнены, маппинг ошибок без текста (design.md:244-246) |

Проверено запуском: `python3 scripts/validate_contrast.py` идет (OK на текущих),
`python3 scripts/validate_tokens.py tokens/` OK. Цвета новой палитры посчитаны:
light feedback 6.5..8.01 на page и 6.84..8.01 на своих bg, border.strong 4.39
page / 4.8 card; dark tertiary 5.89/5.59, border.strong 4.15/3.93, on-action 14.24.

## Находка 1: инструкция dark-теней опирается на неверную посылку и оставит светлые тени
- Gate: analyze
- Риск: major
- Доказательство: design.md:269-273 «emit в :root[data-theme=dark] те же
  --shadow-sm: none (расширить dark emit, сейчас отбрасывает не-цвета,
  build_tokens.mjs:220-225)». Фактически scripts/build_tokens.mjs:220-225 уже
  эмитит тени в dark: `emitLeafOrGroup(at(['shadow','shadows.elevation']),
  'shadow-', 'dark', darkMap)` (cssValue поддерживает shadow-объекты, ничего не
  отбрасывает; tokens.css dark уже содержит --shadow-sm..2xl со светлыми
  значениями). «Расширение» (новая строка после строки 223) добавит вторую
  `--shadow-sm: none` в lines.dark, а `[...new Set(lines.dark)]` (строка 235)
  оставит первое вхождение, то есть светлую тень. Условие "box-shadow none в
  dark" (tasks.md:132) провалится только на CDP-шаге.
- Альтернатива: «оставить оба emit» - rejected because dedup молча берет первый.
- Точное исправление: в design.md:272-273 и tasks.md:95-96 заменить
  формулировку на «заменить существующий dark emit elevation (строки 223) на
  источник shadows.dark.elevation (или эмитить его до строки 223)»; поправить
  неверное «сейчас отбрасывает не-цвета». Учесть, что shadows.dark.elevation
  должен жить в tokens/shadows.json ключе `dark.elevation` и не попадать в
  GROUPS light.

## Находка 2: badge использует feedback-классы, которые Tailwind v4 не генерирует
- Gate: analyze
- Риск: major
- Доказательство: src/components/ui/badge.tsx:11,13,15 применяет
  `bg-feedback-success-bg`, `text-feedback-success-text`,
  `border-feedback-success-border` (и warning/error аналогично), но в
  @theme inline (src/index.css:1-23) ключей `--color-feedback-*` нет: в
  tokens.css они лежат в :root, а не в @theme. Компиляция Tailwind v4
  (@tailwindcss/node, собранный build со строками классов) дала
  bg-feedback-success-bg=false, text-feedback-success-text=false,
  border-feedback-success-border=false; text-error=true. Значит badge сейчас
  без bg/text/border цвета, и REQ-ui-003 (specs/ui/spec.md:21-24 «badge/icon
  используют свои токены») и приёмка по реальному UI не достижимы: design
  трогает только --color-error/warning/success/info (design.md:277-281) и не
  добавляет feedback-* в тему. T13 проверяет только text-error/warning.
- Альтернатива: «перекрасить badge на text-error» - rejected because badge
  должен нести свой bg/border (status-поверхность), это решение
  подтверждено текущим badge.tsx.
- Точное исправление: добавить в @theme inline маппинг feedback-ключей:
  `--color-feedback-success-bg: var(--color-feedback-success-bg)` и т.д. для
  bg/text/border четырех статусов (12 строк), либо переключить badge на
  arbitrary `bg-[var(--color-feedback-success-bg)]`; в T13 добавить рендер
  badge в light/dark и проверку реальных computed bg/text/border.

## Мелочи (не блокеры)

- m1. border-strong определен дважды: @theme `--color-strong`
  (design.md:280-281) уже генерирует `border-strong`, `text-strong`,
  `bg-strong` (проверено компиляцией Tailwind: border-strong=true без
  @utility), а design.md:285-289 добавляет ещё `@utility border-strong`.
  Оставить один механизм.
- m2. strip_manual_api_key (design.md:96-98): удаление первого/последнего
  токена при сохранении «остального байт-в-байт» оставит ведущий/хвостовой
  пробел (`--api-key sk --threads 8` -> ` --threads 8`). Зафиксировать trim
  или правило удаления соседнего разделителя; также не задан исход для
  висящего `--api-key` в конце строки и пустого `--api-key=`.
- m3. Тост tunnel-restarting: showEvent с тем же key делает count++ и `(xN)`
  (design.md:211-214), но новая серия после здоровой сессии снова эмитит
  событие (REQ-tunnel-008) - либо key для него не передаётся, либо x2 будет
  вопреки «не накручивается». Зафиксировать.
- m4. `--space-page-inline-padding-lg` (24px, design.md:262,265) ни одним
  @utility не используется (px-page берет только inline-padding); либо
  добавить px-page-lg, либо не менять/не вводить этот токен.
- m5. UI сравнивает Ok-строку "Туннель остановлен" с успехом/отменой
  (design.md:198-200, REQ-tunnel-007): контракт по тексту хрупок, но текст
  зафиксирован; достаточно одного теста проверки строки.

## Итого: FAIL

Все прошлые critical/major закрыты, переусложнения не добавилось (Logger,
SettingsStore, effective_config и общий tmp-writer имеют по одному владельцу).
Два новых major: неверная инструкция по dark-теням (перекрытие emit) и
негенерируемые feedback-классы badge. Правка текста design.md/tasks.md;
после неё approve.
