# Final Gate #1, tester: round6-robust-ui

Дата: 2026-12-15
Скоуп: только исправления после recheck2 (B1-B3, M1-M6): proposal.md, design.md, tasks.md, specs/{basalt,settings,ssh-tunnel,ui}/spec.md. Код не менялся, Gate #2 не применим.

## Вердикт

GATE #1: PASS

## Проверки

- B1 CLOSED: `node scripts/build_tokens.mjs --out src/tokens.css` + `git diff --exit-code src/tokens.css` в tasks.md:131-132, proposal.md:97, specs/ui/spec.md:34. Скрипт пишет файл только с `--out` (scripts/build_tokens.mjs:235-242).
- B2 CLOSED: clear пишет config -> удаляет все stale `.old` -> active (design.md:78-85, specs/basalt/spec.md:44-50, tasks.md:38-41); ошибка любого удаления -> Err/has_api_key=true; успешный clear не оставляет `.old`; recovery восстанавливает `.old` только при отсутствии active (design.md:74-77, specs:48-50). Регрессия clear при stale `.old` + рестарт зафиксирована (specs/basalt/spec.md:49-50, design.md:84-85).
- B3 CLOSED: один механизм: `--color-strong` в @theme inline даёт `border-strong`; отдельный `@utility border-strong` запрещён (design.md:289-291, specs/ui/spec.md:29-30, tasks.md:104-105).
- M1 CLOSED: tasks.md:101 `surface/text/border.strong`.
- M2 CLOSED: tasks.md:98 "имена --size-control-md/sm подтверждены".
- M3 CLOSED: design.md:25-27 `preview_basalt_launch` получает State.
- M4 CLOSED: design.md:277-282 источник `shadows.dark.elevation`, замена в существующем emit без второго emit/изменения цветового фильтра.
- M5 CLOSED: tasks.md:61-62 обновить ожидание текста в тесте lib.rs:3912.
- M6 CLOSED: design.md:105-108 поле config vs существующий secret-файл: разные -> Err, одинаковые -> дедуп+strip; specs/basalt/spec.md:59.

## Не блокеры (закрыть до apply, формулировки)

- design.md:78 "Clear: НЕ `.old`" читается противоречиво с "затем удалить все stale `.old`" (строки 79-80); имеется в виду "не ротировать в `.old`". Переформулировать в "Clear: новый `.old` не создаёт".
- design.md:79-80/specs:44-46: явно сказать "при ошибке удаления stale `.old` active не удаляется" (сейчас следует из порядка, но не написано).

## Limits

- Статическая сверка документов; запуск не требуется (change не реализован, документы не код). Прогон validate_contrast/build_tokens на новых значениях относится к Gate #2.
