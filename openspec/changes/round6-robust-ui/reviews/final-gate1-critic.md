# Final Gate #1, critic: round6-robust-ui

Дата: 2026-12-15. Четвёртый проход (подтверждающий). Код не менялся.
Скоуп: исправления после recheck2. Прочитаны reviews/recheck2-gate1-critic.md,
reviews/final-gate1-tester.md, design.md, tasks.md, proposal.md,
specs/{basalt,ui}/spec.md, badge.tsx, index.css, scripts/build_tokens.mjs,
tokens/shadows.json.

VERDICT: PASS

## Закрытие 2 major (recheck2)

- Находка 1 (dark-тени) CLOSED: design.md:278-284 — добавить
  `shadows.dark.elevation` (копия sm..2xl, $value "none") и ЗАМЕНИТЬ источник
  существующего dark-эмита (build_tokens.mjs:223 `emitLeafOrGroup(at(['shadow',
  'shadows.elevation']), 'shadow-', 'dark', darkMap)`) на shadows.dark.elevation,
  НЕ добавлять второй emit (dedup `[...new Set(lines.dark)]` взял бы первое
  вхождение). Инструкция теперь совпадает с реальным кодом скрипта; формулировка
  «сейчас отбрасывает не-цвета» убрана. tasks.md:96-97 — то же.
- Находка 2 (badge) CLOSED: design.md:293-298 — 12 алиасов `--color-fb-{success,
  warning,error,info}-{bg,text,border}` в @theme inline (= var(--color-feedback-*)),
  badge.tsx переводится на `bg-fb-*`/`text-fb-*`/`border-fb-*`. Паттерн доказан
  текущим index.css (@theme inline var-алиасы работают). tasks.md:103-108 (алиасы),
  110-115 (badge.tsx). specs/ui REQ-ui-003 остаётся на уровне требования («badge
  используют свои токены»), механизм в design — допустимо.

## Закрытие 3 блокеров (tester)

- B1 CLOSED: `build_tokens.mjs --out src/tokens.css` + `git diff --exit-code`
  в tasks.md:131-132, proposal.md acceptance, specs/ui REQ-ui-003.
- B2 CLOSED: clear порядок зафиксирован: config без ключа (сбой -> секрет/store
  не тронуты) -> stale `.old` (ошибка -> Err, active НЕ удалён) -> active;
  ошибка любого delete -> Err/has_api_key=true, повторный Save повторяет
  очистку; успех -> api_key=None. design.md:78-87, specs/basalt REQ-basalt-023,
  tasks.md:38-41. Формулировка «не создаёт .old» переформулирована из «НЕ .old».
- B3 CLOSED: один механизм border-strong: `--color-strong` в @theme inline
  (даёт color-утилиту), отдельный @utility запрещён. design.md:291-293,
  specs/ui:29-30, tasks.md:104-105.

## Мелочи recheck2

- m1 (двойной border-strong) CLOSED — см. B3.
- m2 (strip trim/висящий) CLOSED: design.md:99-104 — разделитель удаляемых
  токенов удаляется, хвостовой пробел срезается, висящий `--api-key`/
  `--api-key=` -> Err.
- m3 (тост tunnel-restarting xN): частично — design.md:222-223 фиксирует
  результат (count=1, не накручивается), но механизм (не передавать key vs
  явный no-count в showEvent) не выбран. Не блокер: результат проверяем
  acceptance («одно событие/тост без xN»), выбор на реализации.
- m4 (--space-page-inline-padding-lg без утилиты) CLOSED: px-page-lg задан
  (design.md:301,304).
- m5 (сравнение Ok-строки) — не блокер, тест зафиксирован в T7 (stop-during-window).

## Мелочи tester (не блокеры)

- design.md:78 «не создаёт .old» и design.md:79 «active НЕ удаляется» — закрыты.

## Новые находки

- minor, не блокер: T14 CDP-проверка (tasks.md:136-139) перечисляет
  text-error/warning/success/info, но не классы badge `bg-fb-*/text-fb-*/border-fb-*`
  (computed bg/text/border в light/dark). При apply добавить одну строку в
  список CDP — иначе REQ-ui-003 для badge проверяется только build'ом, не рендером.

## Итого: PASS

2 major и 3 блокера recheck2/tester закрыты в документах, противоречий с
реальным кодом скриптов больше нет, новых блокеров нет. Один minor (CDP-строка
badge) и один механизм showEvent — решаются на apply/реализации, Gate #2
проверит.
