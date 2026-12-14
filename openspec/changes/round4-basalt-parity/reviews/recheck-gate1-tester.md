# Recheck Gate #1 (pre-code), tester: round4-basalt-parity

Date: 2026-12-14
Scope: повторная проверка закрытия находок `reviews/gate1-tester.md` в
`proposal.md`, `design.md`, `tasks.md`, `specs/basalt/spec.md`,
`specs/ssh-tunnel/spec.md`; сверка с каноном `openspec/specs/basalt/spec.md`
(REQ-basalt-001..016, round3 архивирован), архивом
`openspec/changes/archive/2026-12-14-ux-fixes-round3/`, кодом
`src-tauri/src/lib.rs`, `src/App.tsx`, вендоренной схемой
`/tmp/basalt_docs_check/basalt_config.schema.json` (sha256 совпал:
`918f75c04c4b34e5d9c2306328db52c19a825fdaa6170cdd76a618ae6641863f`),
доками Basalt и HF API (свежий запрос 2026-12-14).

## Verdict

GATE #1: FAIL
Закрыто 13 из 25 находок; не закрыто 12 (B-3, M-7, M-8, M-9, N-1, N-2, N-4,
N-8, N-9, N-10, N-11, N-12). Новые находки: 4 major, 5 minor.

Главные причины FAIL:
1. `tasks.md` не синхронизирован с обновлёнными `design.md`/spec: содержит
   старые контракты (путь ключа без pid, 0..3600, cfg(windows), старый
   `LaunchPreview`, F-12, ручные проверки) и не содержит задач на часть
   исправлений, обещанных design/spec (NEW-M-1).
2. B-3 не закрыт: резолвер описан, но покрытие типов/контролов неполное и
   счётчики enum/anyOf смешивают уникальные имена и пути 370-строчной модели
   (NEW-N-1).
3. Новые семантические дефекты: сброс счётчика туннеля в 1 и порог
   `attempts >= max` (NEW-M-2), безусловное удаление ведущего `serve` в
   legacy-режиме (NEW-M-3), регекс `Q8_0` (NEW-M-4).

GATE #2: not applicable (код не менялся).

archive-ready: no.

## Закрытие находок gate1-tester

| ID | Статус | Evidence |
|---|---|---|
| B-1 | закрыт | Спека: сессия >=60с сбрасывает, короткая/spawn error = +1, spawn не сбрасывает, `>=60` и `tunnel_next_attempt` сохранены (specs/ssh-tunnel/spec.md:34-44, 75-83); design:61-70, 346-360; существующий тест сохранён (lib.rs:2774-2786). Остаточно: supervisor-тест есть только в design.md:521-522, не в tasks (NEW-M-1); семантика reset=1 конфликтует с порогом (NEW-M-2). |
| B-2 | закрыт | round3 архивирован (`openspec/changes/archive/2026-12-14-ux-fixes-round3/`, `openspec/changes/ux-fixes-round3` отсутствует); канон содержит REQ-basalt-001..016 (openspec/specs/basalt/spec.md:1-4, 9-258); delta:3-8 и proposal:13-22 фиксируют базу и MODIFIED 003,004,008,010,011,012,016; ADDED 017..021 свободны. D-3 не фиксирует порядок архива (NEW-N-4). |
| B-3 | нет | Числа 208/370, блоки 1/43/162/164, 7 допустимых строк без description, резолвер `$ref/$defs/allOf/enum/anyOf/const/$ref в items` (design:71-78, 404-431; spec:57-69, 190-201) совпали с замером. Но маппинг контролов неполный и счётчики 9/8 двусмысленны (NEW-N-1); tasks F-10/T-3 всё ещё говорят про 208 keys (tasks:141-144, 155-156). |
| M-1 | закрыт | Один алгоритм argv `[serve]? + [--config]? + [--api-key-file]? + extra_without_leading_serve` и приоритет поля над ручными флагами заданы (design:277-292; spec:155-171; proposal QA-5:129-135); 8 вариантов dedupe перечислены (design:87-89). Остаточно: legacy без config/ключа теряет `serve` (NEW-M-3). |
| M-2 | закрыт | Решение по append в существующий массив, строгие существующие индексы, отказ смены типа (design:132-135, 448-453; spec:323-326; proposal QA-11:170-178); тест в design verification (design:526-528). В tasks нет задачи на `check_types`/тест (NEW-M-1). |
| M-3 | закрыт | Effective config и панель по умолчанию = `basalt_config_file`, иначе существующий `<dir>/basalt_config.json`; сессионный выбор только панель (spec:52-55, 259-263; design:328-332; proposal QA-11:170-172). Задачи фронта это не перечисляют (NEW-M-1). |
| M-4 | закрыт | При effective config `--model`/`--alias` отклоняются русской ошибкой до spawn, preview показывает `role=alert` и Start disabled, подсказка Server заменена (spec:161-164, 265-269; design:289-292, 324-327; proposal QA-5:133-135). Задачи на отказ/подсказку нет (NEW-M-1). |
| M-5 | закрыт | config.json с непустым ключом 0600, каталог config 0700 на Unix, Windows ACL не меняется и риск документирован (design:304-306, 472-473; spec:298-300; proposal:139-141, 205-206). В spec REQ-019 каталог 0700 не в теле требования (NEW-N-3); задачи на save_config отсутствуют (NEW-M-1). |
| M-6 | закрыт | `validate_model_id` = ровно `owner/name`, без ведущего `-`, `..`, `?`, `#`, control chars; проверка до URL (design:100-102, 181; spec:109-115; proposal QA-4:128). В tasks нет пункта/теста `validate_model_id` (NEW-M-1). |
| M-7 | нет | design задаёт чистые хелперы и разделитель (design:184-203, 116-120, 502-531), но tasks B-7/B-8 противоречат: путь без pid, `build_env_path(configured: Option<&str>)`, `cfg(windows)`-тест (tasks:54-66); supervisor-тест не в tasks. Тип возврата `build_env_path` противоречит design (NEW-N-2). |
| M-8 | нет | Примеры acceptance и расширенный regex есть (spec:90-98, 343-344; design:127-131; proposal QA-12:179-183), но regex `Q\d+(_K)?` не покрывает `Q8_0` (NEW-M-4), а tasks B-2 всё ещё содержит усечённый список суффиксов (tasks:29-31). |
| M-9 | нет | design/spec задают `<config>/basalt-manager/run/api-key.<pid>`, cleanup Stop/spawn error/supervisor exhaustion/tray quit, stale >24ч (design:103-108, 301-303; spec:146-152, 165-168, 293-300). Но tasks B-7 по-прежнему `run/api-key` без pid, cleanup только Stop/tray/setup, нет spawn error/exhaustion и stale 24ч (tasks:54-61). |
| M-10 | закрыт | Решены все открытые вопросы: stdout только в буфер, stderr echo сохранён, `role="region" aria-label="Лог процессов" aria-live="off"`, порядок схемы с "не задано", полный список 30 RU_HINTS (design:385-396, 390-392, 415-433; список проверен по схеме: все 30 ключей существуют). tasks F-8 не содержит region/label (NEW-M-1). |
| N-1 | нет | design:57 исправлен на tsconfig:10, но tasks F-1 всё ещё `tsconfig.json:17` (tasks:100), а delta цитирует `.gguf`-примеры канона как `:104-110` (spec delta:205-207), тогда как после архива это REQ-009, а примеры находятся на 408-419; диапазоны `:25-38` и `:43-58` также сдвинуты (003 заканчивается на 41). |
| N-2 | нет | tasks F-2 всё ещё ссылается на несуществующую "F-12" (tasks:106). |
| N-3 | закрыт | Событие `tunnel-restarting` несёт фактическую задержку, toast не хардкодит 10с (spec ssh-tunnel:51-53, 94-96; design:363-364; proposal QA-7:150-151). Задачи на toast в F-6 нет (NEW-M-1). |
| N-4 | нет | spec/design требуют 1..3600 и отказ 0 "минимум 1 с" (spec ssh-tunnel:26-28, 89-92; design:66-67, 361-362), но tasks B-11 всё ещё 0..3600 (tasks:78-81). |
| N-5 | закрыт | `//`-комментарии вынесены в out of scope (proposal:98-99), панель предупреждает, что strict JSON их не сохраняет (spec:76-77; design:464-467). |
| N-6 | закрыт | Литерал маскируется только при длине >=6, короткий не заменяется, флаги `--api-key*` маскируются (design:376-381; spec:178-182, 309-314). tasks B-12 не фиксирует порог >=6 (в NEW-M-1). |
| N-7 | закрыт | Формулировка уточнена: значение ключа никогда не в argv/display/ошибках, путь `--api-key-file` может быть виден (spec:41-43; proposal QA-6:136-141). |
| N-8 | нет | spec/design требуют валидацию delay/max и в `parse_tunnel_launch`, hand-edited config не подменяется молча (spec ssh-tunnel:41-42, 89-92; design:143-144, 350-351). tasks B-10/B-11 не содержат этой проверки, B-11 с неверным диапазоном (tasks:72-81). |
| N-9 | нет | Решение (size-less 0 в конце, Err на network/non-2xx/parse) записано (spec:103-105, 138-140; design:252-254), но тест-фикстуры на ошибки нет: verification оставляет открытый вопрос "mocked URL? ... no network in cargo tests" (design:530-531). |
| N-10 | нет | design/spec требуют обновление `current_secret` и в `save_settings` с тестом (design:112-113, 383-384; spec:182-183, 313-314), но tasks B-14 перечисляет только spawn/restart и Stop/quit, без `save_settings` (tasks:92-94). |
| N-11 | нет | Семантика `role="radiogroup"`, roving tabindex, arrows/Home/End/Enter/Escape, возврат фокуса на Download есть в design (design:145-146, 260-265), но в tasks F-7/F-11 не добавлена (tasks:126-131, 145-146). |
| N-12 | нет | tasks F-3 "ручной сценарий + npm run build" и F-11 "ручная проверка UI-гейта" без harness/команд/маппинга QA (tasks:107-113, 145-146); design verification:538-539 даёт общую строку, но не ссылку на UI checklist и не конкретные команды/маппинг QA-10/QA-11. |

## Новые находки

### Major

| ID | Finding | Evidence | Fix |
|---|---|---|---|
| NEW-M-1 | `tasks.md` рассинхронизирован с `design.md` и delta specs и не исполним как план. Противоречия: B-7 путь ключа без pid и неполный cleanup (tasks:54-61 vs design:103-108); B-8 старая сигнатура `build_env_path` и `cfg(windows)` тест (tasks:62-66 vs design:116-120); B-11 диапазон delay 0..3600 (tasks:78-81 vs spec tunnel:26-28); B-5 "basename только" разрешает только basename и не содержит `validate_model_id` (tasks:41-47 vs spec:109-115); B-2 усечённый regex (tasks:29-31 vs spec:90-98); B-6 не перечисляет 8 dedupe-вариантов, а `LaunchPreview` в tasks:16-17 не имеет `effective_config`/`ignored_manual_flags` из design:205-215. Нет задач на: `check_types` append и тест `models: []` (M-2), save_config 0600/0700 (M-5), effective config в панели (M-3), отказ `--model`/`--alias` и подсказку Server (M-4), `validate_model_id` (M-6), `parse_tunnel_launch` валидацию (N-8), toast delay (N-3), radiogroup (N-11), `current_secret` в save_settings (N-10), supervisor-тест (B-1/M-7). F-2 ссылается на F-12 (tasks:106), F-10/T-3 требуют `208 keys` вместо 208 names/370 rows (tasks:141-144, 155-156 vs design:535-537), F-1 `tsconfig.json:17` (tasks:100 vs tsconfig.json:10). | tasks.md:16-17, 29-31, 41-66, 72-94, 98-156 | Переписать tasks под финальные design/spec: добавить пропущенные backend/frontend задачи и тесты, синхронизировать сигнатуры, диапазоны, счётчики, интерфейсы и ссылки. |
| NEW-M-2 | Счётчик туннеля считает здоровую сессию за 1, а условие `attempts >= max` считает её в лимит "последовательных коротких сессий". При `max=1` после здоровой сессии (>=60с) сразу `attempts=1 >= 1` -> `tunnel-restart-failed`, перезапуска нет; при `max=3` после здоровой сессии хватает 2 коротких, а не 3. Это противоречит определению "предел последовательных коротких сессий" и acceptance. | specs/ssh-tunnel/spec.md:34-44, 80-83; design.md:61-70, 346-360; lib.rs:142-149, 2774-2786 | Либо сбрасывать здоровую сессию в 0 (`tunnel_next_attempt` возвращать 0 при session>=60), либо считать лимит по коротким сессиям отдельно (например, условие проверять до инкремента/считать failures), обновить существующий тест и acceptance для серии после здоровой сессии. |
| NEW-M-3 | Алгоритм argv безусловно удаляет ведущий `serve` из extra args, а добавляет `serve` только при effective config или `want_key`. В legacy-режиме (оба пусты, extra args = `serve --foo`) `serve` теряется: spec говорит "не дублируется", design удаляет всегда. | design.md:279-288; specs/basalt/spec.md:155-159; proposal QA-5:129-133 | Стрипать ведущий `serve` только если он будет добавлен структурно, или сохранять пользовательский `serve` при `effective_config.is_none() && !want_key`; добавить тест `legacy serve preserved`. |
| NEW-M-4 | Regex `Q\d+(_K)?` не снимает реальный суффикс `Q8_0` (и `Q4_0`, `Q5_1`): если регекс якорится на конец (как в текущем `family_key`, lib.rs:851-867), `Q8_0` не матчится и остаётся в family key; без якоря регекс может срезать раньше конца. Acceptance QA-12 и тест `family_key_real_basalt_names` требуют снятия `Q8_0` и family badge для `Qwen4-35B-A3B-Basalt` + `Qwen4-35B-A3B-Q8_0.basalt`. | specs/basalt/spec.md:90-98, 339-344; design.md:127-131, 504-505; proposal QA-12:179-183; lib.rs:851-867 | Заменить на `Q\d+(?:_[0-9A-Z]+)*` или явно `Q\d+(_\d+|_K)?` с якорем; тест на `Q8_0`, `Q4_0`, `Q6_K`, `Qwen3.8-FN-UD-IQ1_M`, `NVFP4-DQ8`. |
| NEW-N-1 | Счётчики `9 enum без type` и `8 anyOf` - это уникальные имена ключей, а не строки 370-путевой модели: в 370 путях 15 enum-путей (6 дублей в `models[]`: conversation-cache-eviction, drafter, dmtp-weights, script-filter, cvec-mode, pool-affinity) и 11 anyOf-путей (3 дубля в `engine`: kv-pool, gpu, gpu-share). Скрипт, который обходит пути, получит 15/11. Маппинг контролов перечисляет только 9/8 имён и не описывает 259 multi-type полей (245 `["string","number"]`, 10 `["boolean","string","number"]`, 2 `["string","integer"]`, 2 `["string","integer","null"]`) и 2 поля `type:"array"` (`engine.control-vector-layer-range`, `models[].control-vector-layer-range`); control `union-text` объявлен, но правило преобразования значения не задано. | specs/basalt/spec.md:65-69, 197-201; design.md:405-407, 435-447; замер схемы | Зафиксировать, что скрипт считает: 15 enum-путей/9 имён и 11 anyOf-путей/8 имён, либо привести к одному; добавить в design явную таблицу контролов для всех multi-type и array полей (строка/число -> text с парсингом, boolean-литерал, readonly array или запрет правки) и дубли в `models[]`. |
| NEW-N-2 | Тип возврата `build_env_path` противоречит: design interface `Result<OsString, String>` (design:186), verification "empty -> None" (design:515-516), tasks `Option<OsString>` (tasks:62). Реализатор не знает контракт. | design.md:186, 515-516; tasks.md:62-66 | Пиннуть один тип (вероятно `Result<Option<OsString>, String>` или `Option<OsString>` + отдельная ошибка) во всех трёх местах. |
| NEW-N-3 | Формула "N моделей = 206 + 164*N" при N=0 даёт 206, а пустой конфиг описан как 370 (шаблон `models[0]`). Нужно N>=1 или `max(N,1)`. Также spec REQ-019(ж) упоминает только config.json 0600, а "каталог 0700" появляется лишь в acceptance без уточнения, config это или run (design:304-306 уточняет config dir). | specs/basalt/spec.md:57-59, 167-168, 298-300; design.md:72-73, 411-412 | Записать "370 при пустом/отсутствующем models, 206 + 164*N при N>=1"; в REQ-019(ж) явно "каталог config 0700 (Unix)". |
| NEW-N-4 | Proposal обещает "D-3 фиксирует это в tasks" про порядок архива round3, но tasks D-3 не упоминает архив и порядок apply. | proposal.md:21-22; tasks.md:177-178 | Добавить запись о уже выполненном архиве round3 и порядке apply в D-3 (или убрать обещание из proposal). |
| NEW-N-5 | Минорная неточность фактов HF в baseline design: список siblings сокращён как `-IQ1_S`, `-IQ2_XS`, `-IQ3_XXS`, `-IQ4_XS`, тогда как реальные имена `Qwen3.8-FN-UD-IQ1_S`, `Qwen3.8-FN-UD-IQ2_XS`, `Qwen3.8-FN-UD-IQ3_XXS`, `Qwen3.8-FN-UD-IQ4_XS` (все с `-UD-`). Шаблон `...-UD-IQ1_M` с последующими `-IQ1_S` читается как отсутствие `UD`. | design.md:44-48 (сверено с HF API 2026-12-14) | Записать полные имена или `...-UD-IQ1_S` и т.д. |

## Values checked against schema 2026-12-14

- sha256 `918f75c04c4b34e5d9c2306328db52c19a825fdaa6170cdd76a618ae6641863f`: совпал.
- 208 уникальных имён, 370 путей: `version` 1, `server` 43, `engine` 162, `models[]` 164; `206 + 164*N` верно для N>=1.
- 7 строк без description: `version`, `engine.diag-gpu-ref`, `engine.diag-gpu-trace`, `engine.diag-sleep-refuse`, `models[].diag-gpu-ref`, `models[].diag-gpu-trace`, `models[].diag-sleep-refuse`: совпал.
- enum без type: 15 путей / 9 уникальных имён; anyOf: 11 путей / 8 уникальных имён; multi-type 259 путей; array 2 пути; `server.api-key`/`server.config` отсутствуют в схеме (CLI-only).
- RU_HINTS: все 30 ключей существуют в схеме.
- HF `jesdga/Qwen3.8-Flash-Next-Basalt`: `pipeline_tag=None`, tag `basalt`, 11 `.basalt` файлов 70..192 GB; `jesdga/Qwen4-35B-A3B-Basalt`: `pipeline_tag=None`, tag `basalt`, файлы `MXFP8` и `NVFP4`.
- Канон: `openspec/specs/basalt/spec.md` содержит REQ-basalt-001..016 (round3 слит), `openspec/specs/ssh-tunnel/spec.md` REQ-tunnel-001..003; свободные номера 017..021 и 004..006 подтверждены.
- Код: `lib.rs:135-149` (`TUNNEL_HEALTHY_SESSION`, `tunnel_next_attempt`), `:621,625` (supervisor), `:1441-1459` (`launch_config`), `:1615-1651` (`check_types`), `:1794-1811` (`validate_keepalive`), `:1518-1539` (`save_config`), `:1715-1742` (`parse_extra_args`/`read_basalt_config`), `App.tsx:432-433` (toast 10с), `:538-541` (config path), `:1004-1007` (model hint), `tsconfig.json:10` (`resolveJsonModule`): соответствуют.

## Limits

- Код change не реализован, `cargo test`/`npm run build` не запускались: это recheck Gate #1.
- Внешние `.ps1` не проверялись (их нет в репо); сверка только по `reference/README.md`, докам Basalt и HF API.
- Схема и HF-данные - снимок 2026-12-14; при обновлении схемы числа выше надо перемерить.

Итог: 13 закрыто / 12 не закрыто · новых 4 major, 5 minor · archive-ready: no
