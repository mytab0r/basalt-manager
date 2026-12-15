# Recheck 2 Gate #1 (pre-code), tester: round4-basalt-parity

Date: 2026-12-14
Scope: `proposal.md`, `design.md`, `tasks.md`, `specs/basalt/spec.md`,
`specs/ssh-tunnel/spec.md` (финальные версии: proposal 21:36:20, design
21:36:58, basalt spec 21:34:36, ssh-tunnel spec 21:34:56, tasks 21:36:38);
сверка с каноном `openspec/specs/basalt/spec.md` (REQ-basalt-001..016),
`openspec/specs/ssh-tunnel/spec.md` (REQ-tunnel-001..003), архивом round3,
кодом `src-tauri/src/lib.rs`, `src/App.tsx`, `tsconfig.json`,
`src-tauri/Cargo.toml`, `.github/workflows/ci.yml`, схемой
`/tmp/basalt_docs_check/basalt_config.schema.json` (sha256 совпал:
`918f75c04c4b34e5d9c2306328db52c19a825fdaa6170cdd76a618ae6641863f`),
доками `/tmp/basalt_docs_check/index.md`. `cargo test`/`npm build` не
запускались: код change не реализован.

## Вердикт

GATE #1: FAIL
Закрыто 34 из 34 ранее открытых ID и находок критика. Новых: 1 major
(NEW-S-1), 8 minor (NEW-S-2..9).
Причина FAIL: `proposal.md` Scope и References не синхронизированы с принятым
в QA-5/QA-6/QA-9/QA-10 и design/spec/tasks контрактом: Scope всё ещё
описывает effective config без ручного `--config`, безусловный
`extra_without_leading_serve` и "секрет только через файл".

GATE #2: not applicable (код не менялся).
archive-ready: no.

## Чек-лист Gate #1

| Критерий | Результат | Evidence |
|---|---|---|
| proposal имеет problem / scope / acceptance | PASS с дефектом | proposal.md:24-52, 54-100, 110-217; Scope противоречит QA-5/6/9/10 (NEW-S-1) |
| design имеет chosen и rejected подходы | PASS | design.md:68-230, 377-385 (решения и ADR-1..6) |
| tasks делятся по потокам | PASS | tasks.md:21-151 backend, 153-211 frontend, 213-250 tests, 252-267 docs |
| delta specs проверяемы | PASS | specs/basalt/spec.md:270-417, specs/ssh-tunnel/spec.md:63-111; все REQ имеют acceptance |
| нет конфликтов MODIFIED/ADDED с каноном | PASS | канон basalt 001..016, ssh-tunnel 001..003; MODIFIED 003,004,008,010,011,012,016; ADDED basalt 017..021, tunnel 004..006; диапазоны канона :25-41, :43-58, :86-105, :114-144, :145-165, :166-193, :249-258 сверены |
| security и data safety | PASS с остатками | allowlist (design.md:120-129), per-PID stale с проверкой PID (design.md:143-156), atomic права (design.md:152-155), redaction percent-encoded (design.md:157-168); остатки NEW-S-3, NEW-S-7 |
| testability: у каждой задачи проверка, unit-тесты off-line | PASS с остатками | tasks.md B-1..B-16, F-1..F-12, T-1..T-10; остатки NEW-S-5, NEW-S-6 |

## Закрытие открытых ID

| ID | Статус | Evidence |
|---|---|---|
| B-3 | закрыт | design.md:26-29, 81-89, 217-230; specs/basalt/spec.md:59-88, 242-258; tasks.md:158-164, 201-204, 222-224. Замер схемы: 208 имён, 370 путей, блоки 1/43/162/164, 15 enum-путей/9 имён, 11 anyOf-путей/8 имён, 259 multi-type (245/10/2/2), 2 array, 1 const, 7 no-description, 30 RU_HINTS |
| M-7 | закрыт | design.md:199-205, 265-279, 306-309, 392-415; specs/basalt/spec.md:187-199, 228-235; tasks.md:33-66, 88-105, 129-151, 225-239: чистые helpers с base/path, merge_env_path с sep, parse_hf_models_response, finalize_download_with, supervisor fake ssh |
| M-8 | закрыт | design.md:181-188, 389-391; specs/basalt/spec.md:108-123, 409-413; tasks.md:28-32, 245-248; regex с `Q\d+(?:_[A-Z0-9]+)*` снимает Q8_0, Q4_0, Q6_K, UD-Q4_K_XL, NVFP4-DQ6_K, DQ8 |
| M-9 | закрыт | design.md:143-156, 297-303; specs/basalt/spec.md:178-186, 211-217, 370-378; tasks.md:94-105, 231-232: per-PID, cleanup Stop/spawn error/exhaustion/tray quit, stale только mtime >24ч и неживой чужой pid |
| N-1 | закрыт | design.md:59-65; specs/basalt/spec.md:3-7, 262-264; tasks.md:155-157 (`tsconfig.json:10` проверен); канонические `:25-41` и `.gguf`-примеры `:412-430`, `:432-489` сверены |
| N-2 | закрыт | tasks.md:163: "Скрипт F-11 проверяет"; F-12 теперь реальная задача UI (tasks.md:205-211) |
| N-4 | закрыт | design.md:79-80; specs/ssh-tunnel/spec.md:27-29, 54-56; tasks.md:111-112, 122-126, 187-188; proposal.md:160-161 |
| N-8 | закрыт | design.md:212, 354-356; specs/ssh-tunnel/spec.md:48-52, 101-109; tasks.md:122-128, 235-236 |
| N-9 | закрыт, остаток NEW-S-5 | design.md:318-321, 392-393; specs/basalt/spec.md:127-129, 163-170, 283-285; tasks.md:33-40, 225-227 |
| N-10 | закрыт | design.md:161-166, 345-346; specs/basalt/spec.md:231-235; tasks.md:136-140, 237-239 |
| N-11 | закрыт | design.md:176-180; specs/basalt/spec.md:132-134; tasks.md:192-197, 245-246; proposal.md:120-124 |
| N-12 | закрыт | design.md:423-425; tasks.md:174, 205-211: UI-checklist из CLAUDE.md, build, скриншоты 375/768/1280, клавиатура, маппинг QA-10/QA-11 |
| NEW-M-1 | закрыт | tasks.md:23-267 переписан под design/spec: интерфейсы совпадают с design.md:234-305; B-2 regex = design.md:183; B-7 = design.md:90-142; B-8 merge_env_path = design.md:199-205; B-9 = design.md:143-156; B-13/B-14 = design.md:157-168; B-16 = design.md:189-198; F-2/F-3/F-11/T-3 = design.md:81-89, 217-230, 419-422; F-12 = design.md:423-425 |
| NEW-M-2 | закрыт | design.md:69-79, 346-360; specs/ssh-tunnel/spec.md:35-44, 80-95; tasks.md:113-121; proposal.md:162-165: сессия >=60с -> 0, короткая/spawn error -> +1 |
| NEW-M-3 | закрыт | design.md:100-109, 335-337, 399; specs/basalt/spec.md:200-206, 340-343; tasks.md:75-76, 229; proposal.md:136-139: ведущий serve стрипается только если serve добавлен структурно |
| NEW-M-4 | закрыт | design.md:181-188, 389-391; specs/basalt/spec.md:109-123; tasks.md:28-32; proposal.md:198-203: якорится на конец, Q8_0 снимается и даёт family `qwen4-35b-a3b` |
| NEW-N-1 | закрыт | design.md:41-47, 81-88, 217-230; specs/basalt/spec.md:59-88, 249-258; tasks.md:161-162, 201-204: 15/9, 11/8, 259/(245,10,2,2), 2 array, контрольная таблица для enum/anyOf/multi-type/array/null |
| NEW-N-2 | закрыт | design.md:199-205, 268-269, 403; specs/basalt/spec.md:195-199; tasks.md:88-93; proposal.md:209-211: `merge_env_path(...) -> Option<OsString>`, build_env_path нигде не осталось |
| NEW-N-3 | закрыт | design.md:84-85; specs/basalt/spec.md:57-58, 197-198, 246-249; tasks.md:159-161; каталог config 0700 задан в specs/basalt/spec.md:178-180, 214-217 |
| NEW-N-4 | закрыт | proposal.md:21-22; tasks.md:259-264: D-3 описывает уже выполненный архив round3 и порядок apply |
| NEW-N-5 | закрыт | design.md:48-55: 11 siblings с полными именами, включая `Qwen3.8-FN-UD-IQ1_S.basalt` и остальные `-UD-IQ`/`-UD-Q` |
| critic 1 | закрыт | tasks.md обновлён целиком, расхождения B-2, B-7, B-8, B-9, B-11, B-13, B-14, B-16, F-2, F-3, F-11, T-3, T-4..T-9 сняты; остатки NEW-S-1, NEW-S-9 |
| critic 2 | закрыт | design.md:100-109; specs/basalt/spec.md:200-206, 340-343; tasks.md:75-76, 229; acceptance legacy serve |
| critic 3 | закрыт | design.md:217-230 (enum, anyOf, multi-type, array, null); specs/basalt/spec.md:72-88; tasks.md:168-171, 240-242; остаток по existing array в anyOf: NEW-S-3 |
| critic 4 | закрыт | design.md:181-188; specs/basalt/spec.md:109-123; tasks.md:28-32; тест `Qwen4-35B-A3B-Q8_0` -> `qwen4-35b-a3b` |
| critic 5 | закрыт | design.md:69-79, 346-360; specs/ssh-tunnel/spec.md:35-44, 80-95; tasks.md:113-121: reset 0, max=3 требует три коротких после здоровой |
| critic 6 | закрыт | design.md:130-142; specs/basalt/spec.md:187-194; tasks.md:70-75; tests quoted values, trailing flag, next-token-starts-dash |
| critic 7 | закрыт | design.md:120-129; specs/basalt/spec.md:135-141; tasks.md:41-55; proposal.md:125-132; encode_model_id добавлен в design.md:266 и tasks.md:34 |
| critic 8 | закрыт | design.md:157-168, 341-343; specs/basalt/spec.md:228-235; tasks.md:129-140, 237-239; `urlencoding = "2.1"` уже в src-tauri/Cargo.toml:27 |
| critic 9 | закрыт | design.md:143-156; specs/basalt/spec.md:178-186, 211-217, 370-378; tasks.md:94-105, 231-232: mtime >24ч И чужой неживой pid, tmp 0600 + sync + rename, ошибка chmod = ошибка записи |
| critic 10 | закрыт | design.md:199-205, 307-311; specs/basalt/spec.md:195-199; tasks.md:88-93; proposal.md:209-211: ручная склейка через sep, без join_paths |
| critic 11 | закрыт | design.md:169-176, 407-410; specs/basalt/spec.md:145-151, 312-320; tasks.md:59-66, 245-248: инъекция rename, сбои 1-го/2-го, recover_old_download |
| critic 12 | закрыт | design.md:189-198; specs/basalt/spec.md:394-398; tasks.md:144-151, 175-177, 240-244: appended models = object с непустой строкой model, прочие массивы по типу элементов |
| critic 13 | закрыт | design.md:212, 354-356; specs/ssh-tunnel/spec.md:48-52, 101-109; tasks.md:122-128, 235-236; proposal.md:164-165 |

## Новые и остаточные находки

| ID | Риск | Finding | Evidence | Fix |
|---|---|---|---|---|
| NEW-S-1 | major | Proposal Scope и References противоречат принятому контракту. Scope: effective config описан только как `basalt_config_file` иначе существующий `<dir>/basalt_config.json` (нет ручного `--config` из extra args), argv через `extra_without_leading_serve` (безусловное удаление ведущего serve), "секрет только через файл" (нет legacy ручного `--api-key` при пустом поле), логи без percent-encoded redaction. References: "9 enum без type, 8 anyOf" без 15/11 путей. QA-5/6/9/10, design, spec и tasks говорят обратное. | proposal.md:64-70, 75-78, 79-83 против proposal.md:133-145, 146-155, 171-176, 177-185; proposal.md:242-243 против design.md:27-28, 42-45 и specs/basalt/spec.md:59-63 | Переписать Scope под design.md:90-168 и QA-5/6/9/10; в References указать 208 имён, 370 путей, 15 enum-путей/9 имён, 11 anyOf-путей/8 имён, 259 multi-type, 2 array, 7 no-description |
| NEW-S-2 | minor | В frozen design остался открытый вопрос со знаком вопроса: "spawn/restart pass `secrets.clone()`? AppState `secrets` shared and drain reads RwLock". Решение 8 уже говорит shared-состояние, не снимок; tasks B-14 это подтверждают. | design.md:342-343 против design.md:161-168; tasks.md:136-140 | Убрать "?" и зафиксировать: drain читает `Arc<RwLock<Vec<String>>>` из AppState, clone снимка не используется |
| NEW-S-3 | minor | Контрольная таблица anyOf не задаёт поведение для существующего array-значения. Array-ветку допускают 9 из 11 anyOf-путей (`server.image-url-host`, `image-dir`, `script`, `allowed-host`, `cors-origin`, `engine.gpu`, `engine.gpu-share`, `models[].gpu`, `models[].gpu-share`), при этом контрол для anyOf = text Input, а Out of scope говорит "существующие массивы индексируются". | design.md:225; specs/basalt/spec.md:78-80, 85-87; proposal.md:92-93; схема: anyOf array branch | Добавить строку в таблицу: existing array в anyOf -> textarea JSON по правилам array либо readonly/ошибка; зафиксировать в spec REQ-basalt-010 |
| NEW-S-4 | minor | `recover_old_download(dest)` вызывается "перед скачиванием/сканом", но у скана нет аргумента dest; не задано, как скан находит пары `<dest>.old.<digits>`. | design.md:174-176, 279, 324; tasks.md:63-65; specs/basalt/spec.md:149-151, 318-320 | Зафиксировать отдельный sweep по каталогу (обойти `<models_dir>/*.old.<digits>`, для каждого восстановить dest при отсутствии) или ограничить recovery только download |
| NEW-S-5 | minor | Остаток N-9: сетевые ошибки browse/search покрыты фикстурами `parse_hf_models_response`, а для `list_model_files` (non-2xx/network/invalid JSON ответа репозитория) нет чистой функции-фикстуры или теста; B-4 требует только "ошибки -> Err". | design.md:318-321, 392-393; tasks.md:41-47, 225-227; specs/basalt/spec.md:127-129, 166-170 | Добавить `parse_model_files_response(status, body)` и фикстуры 200/404/500/invalid либо тест ошибки `list_model_files` через инъекцию |
| NEW-S-6 | minor | `setAtPath` для отсутствующего `models` (`[{}]`) проверяется только UI-сценарием; автотеста нет, хотя это pure TS-логика. | design.md:410-411; tasks.md:175-177; specs/basalt/spec.md:394-398 | Добавить pure TS/JS unit-тест `setAtPath` (отсутствующий models -> `[{}]`, `models: []` -> `[{...}]`) или вынести в node-скрипт |
| NEW-S-7 | minor | Условие прав `config.json` расходится: design пишет tmp 0600 и затем set_permissions 0600 всегда, spec/tasks/proposal говорят 0600 "при непустом ключе". | design.md:152-155; specs/basalt/spec.md:214-217; tasks.md:101-104; proposal.md:228 | Зафиксировать одно правило: 0600 всегда на Unix (tmp и итог) или только при непустом ключе; синхронизировать spec/design/tasks/proposal |
| NEW-S-8 | minor | Spec REQ-basalt-016 говорит "Валидация до сети" и включает в неё точное совпадение `rfilename` с sibling, что невозможно до запроса списка siblings; B-6 повторяет "валидация до сети". | specs/basalt/spec.md:135-141; tasks.md:56-58 | Уточнить порядок: `validate_model_id` и синтаксис `rfilename` до сети; проверка точного sibling после получения списка siblings, до старта скачивания |
| NEW-S-9 | minor | Design требует удалить `TUNNEL_MAX_ATTEMPTS`, но tasks B-11 этого не перечисляет; константа и её использование в supervisor/тесте сейчас есть в коде. | design.md:361; src-tauri/src/lib.rs:136, 625, 2779, 2782; tasks.md:111-121 | Добавить в B-11 удаление константы и замену теста `tunnel_attempts_count_consecutive_short_sessions` без `TUNNEL_MAX_ATTEMPTS` |

## Проверенные факты

- sha256 схемы: `918f75c04c4b34e5d9c2306328db52c19a825fdaa6170cdd76a618ae6641863f`, совпал.
- Замер схемы: 208 уникальных имён; 370 путей; блоки 1/43/162/164; 15 enum-путей/9 имён; 11 anyOf-путей/8 имён; 259 multi-type путей (245 `string|number`, 10 `boolean|string|number`, 2 `string|integer`, 2 `string|integer|null`); 2 array пути (оба `control-vector-layer-range`, items `string|number`); 1 const (`version`); 7 путей без description ровно из списка design/spec.
- RU_HINTS: все 30 ключей из design.md:416-425 существуют в схеме на путях `version`, `server.*`, `engine.*`, `models[].*`.
- Канон: `openspec/specs/basalt/spec.md` REQ-basalt-001..016, `openspec/specs/ssh-tunnel/spec.md` REQ-tunnel-001..003; диапазоны канона в delta и номера 017..021, 004..006 свободны.
- Код и конфиг: `tsconfig.json:10` resolveJsonModule true, alias `@/*` настроен; `src-tauri/Cargo.toml:27` urlencoding 2.1; `ci.yml` только ubuntu, Windows job нет (в check job установлен только target, `cargo check --locked` без `--target`); `lib.rs:135-149` tunnel helpers, `:2774-2786` существующий тест, `:2779-2782` использует `TUNNEL_MAX_ATTEMPTS`.
- Docs: `docs/configuration/index.md:14, 40-41, 78-79` соответствуют цитатам (serve --config, api-key CLI-only, api-key-file прячет ключ из process list, --model/--alias не с --config).
- HF имена siblings в design.md:48-55 соответствуют прошлому замеру 2026-12-14 (свежий запрос HF в этом recheck не выполнялся).

## Limits

- Код change не реализован; `cargo test`, `npm run build`, UI и живой Windows-прогон не выполнялись.
- Внешние `.ps1` в репо отсутствуют; сверка только по `reference/README.md` и docs.
- HF API в этом recheck не опрашивался повторно; схема и docs взяты из локального снимка `/tmp/basalt_docs_check/` с совпавшим sha256.

Итог: закрыто 34 из 34 · новых 1 major, 8 minor · archive-ready: no
