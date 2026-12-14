# Final Gate #1 (pre-code), tester: round4-basalt-parity

Date: 2026-12-14
Scope: замороженные `proposal.md`, `design.md`, `tasks.md`,
`specs/basalt/spec.md`, `specs/ssh-tunnel/spec.md`; сверка с
`reviews/recheck2-gate1-tester.md` (NEW-S-1..9), перекрёстные проверки
Scope/acceptance/spec/tasks и быстрая выборка старых фактов.
Код change не реализован; `cargo test`/`npm run build` не запускались.

## Вердикт

GATE #1: PASS
NEW-S-1..9 закрыты (9 из 9). Новых контрактных конфликтов нет. Остались
2 редакционных замечания в замороженном `design.md` (NIT-1, NIT-2), на
контракт и задачи не влияют.
GATE #2: not applicable (код не менялся).
archive-ready: yes (к процедуре apply; archive самой change после реализации).

## Закрытие NEW-S-1..9

| ID | Статус | Evidence |
|---|---|---|
| NEW-S-1 | закрыт | proposal.md:64-78 Scope переписан: manual `--config`, structural serve, legacy manual `--api-key` при пустом поле, percent-encoded redaction; proposal.md:259-262 References: 208 имён, 370 путей, 15 enum-путей/9 имён, 11 anyOf-путей/8 имён, 259 multi-type, 2 array, 7 no-description. Согласовано с proposal.md:147-191 и design.md:90-168 |
| NEW-S-2 | закрыт | design.md:357-358: shared `Arc<RwLock<Vec<String>>>` в `AppState`, drain читает его, clone снимка не используется. Открытых "?" с решениями нет (grep по design/proposal/spec/tasks чист) |
| NEW-S-3 | закрыт | design.md:232 добавлена строка "existing array в anyOf" для 9 путей с правилом textarea JSON по правилам array; specs/basalt/spec.md:80-82, tasks.md:181-183, proposal.md:101-104 (Out of scope) согласованы |
| NEW-S-4 | закрыт | design.md:177-181, 288, 337-340; tasks.md:70-76; specs/basalt/spec.md:155-159: `recover_old_downloads(models_dir)` явно sweep по каталогу (рекурсивно, глубина 4), вызывается перед сканом (`scan_models_in`/`list_local_models`) и download; acceptance specs/basalt/spec.md:329-334 |
| NEW-S-5 | закрыт | design.md:274 (сигнатура), 328-331, 427-428; tasks.md:43-47, 246; specs/basalt/spec.md:176-179, 293-296: `parse_model_files_response(status, body)` + фикстуры 200/404/500/invalid JSON |
| NEW-S-6 | закрыт | design.md:195-204, 438-440; tasks.md:188-194, 225, 241-242; proposal.md:205-207: pure `setAtPath` в `src/lib/config.ts`, unit-тест `scripts/check_config_helpers.mjs` (отсутствующий `models` -> `[{}]`, `models: []` -> entry, вложенные пути) |
| NEW-S-7 | закрыт | Единое правило 0600 always на Unix: design.md:154-159, specs/basalt/spec.md:223-227, tasks.md:111-115, proposal.md:166-168, 245. Противоречий "при непустом ключе" не осталось (grep чист) |
| NEW-S-8 | закрыт | Порядок разделён: specs/basalt/spec.md:138-147, design.md:127-130, tasks.md:61-64, proposal.md:140-142, acceptance specs/basalt/spec.md:311-316: `validate_model_id` и `validate_rfilename_syntax` до сети; точный sibling через `validate_rfilename` после списка siblings, до старта скачивания |
| NEW-S-9 | закрыт | tasks.md:128-131 B-11: удалить `TUNNEL_MAX_ATTEMPTS` (константа и supervisor), обновить тест `tunnel_attempts_count_consecutive_short_sessions` без константы под reset 0; design.md:377. Подтверждено в коде: `src-tauri/src/lib.rs:136,2779-2782` константа и использование существуют, задача их покрывает |

## Новые находки

| ID | Риск | Finding | Evidence |
|---|---|---|---|
| NIT-1 | editorial | В design дублировано слово: "Перед\n Перед сканом и скачиванием" | design.md:177-178 |
| NIT-2 | editorial | В Verification strategy осталась устаревшая строка "`setAtPath` pure TS logic maybe build/UI test", хотя выше в том же файле и в задачах тест уже обязательный `scripts/check_config_helpers.mjs` | design.md:429-430 против design.md:438-440, tasks.md:188-194, T-3 |

Контрактных конфликтов Scope vs QA-5/6/9/10/11, прав 0600/0700, порядка
валидации, sweep recovery, parse_model_files_response, setAtPath, anyOf array,
TUNNEL_MAX_ATTEMPTS не найдено. Файлы заморожены, NIT-1/NIT-2 не требуют
правки до apply.

## Быстрая выборка старых фактов

- sha256 `/tmp/basalt_docs_check/basalt_config.schema.json` совпал:
  `918f75c04c4b34e5d9c2306328db52c19a825fdaa6170cdd76a618ae6641863f`.
- `tsconfig.json:10` `resolveJsonModule: true`; `src-tauri/Cargo.toml:27`
  `urlencoding = "2.1"`.
- `src-tauri/src/lib.rs:136` `TUNNEL_MAX_ATTEMPTS`, `:2774-2786` тест
  `tunnel_attempts_count_consecutive_short_sessions` (сейчас reset -> 1,
  B-11/T-1 требуют обновить на 0).
- Канон MODIFIED/ADDED диапазоны и номера 017..021 / 004..006 не менялись
  с recheck2; конфликтов нет.

## Limits

- Реализация не начата: живого прогона acceptance, `cargo test`,
  `npm run build`, UI и Windows-прогона нет.
- Проверка статических документов; схема и docs взяты из локального снимка
  `/tmp/basalt_docs_check/`.

Итог: PASS · NEW-S-1..9 закрыты 9 из 9 · новых контрактных 0, редакционных 2 (NIT-1, NIT-2) · archive-ready: yes
