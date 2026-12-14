# Final Gate #1 recheck (analyze): round4-basalt-parity

Вердикт: FAIL

Проверено с нуля: замороженные `proposal.md` (21:45:09),
`design.md` (21:45:39), `tasks.md` (21:46:19),
`specs/basalt/spec.md` (21:46:44), `specs/ssh-tunnel/spec.md` (21:34:56),
`reference/README.md`, канонические спеки, `reviews/final-gate1-tester.md`,
`reviews/recheck2-gate1-critic.md`, `reviews/recheck2-gate1-tester.md`,
код `src-tauri/src/lib.rs`, схема `/tmp/basalt_docs_check/basalt_config.schema.json`
(sha256 `918f75c04c4b34e5d9c2306328db52c19a825fdaa6170cdd76a618ae6641863f`).
Код change не реализован; `cargo test` не запускался.

## Статус находок gate1-critic.md (1..20)

| # | Риск | Статус | Где закрыто / что осталось |
|---|---|---|---|
| 1 | critical | resolved | design.md:69-79, specs/ssh-tunnel/spec.md:35-52: reset 0, короткая/spawn error +1, max=3 -> failed на третьей |
| 2 | critical | resolved | design.md:40-47, proposal.md:192-200: 208/370, 1/43/162/164, 206+164*N |
| 3 | critical | resolved | design.md:90-113, specs/basalt/spec.md:181-219: effective config, Server hint, отказ --model/--alias |
| 4 | critical | resolved | design.md:132-144, specs/basalt/spec.md:196-203, tasks.md:80-90: strip токенов после parse_extra_args |
| 5 | critical | resolved | design.md:120-131, specs/basalt/spec.md:139-147: allowlist, C:x.basalt, percent-encoding |
| 6 | major | resolved | design.md:223-237, specs/basalt/spec.md:72-91: enum/const/anyOf/multi-type/array/null |
| 7 | major | resolved | design.md:160-170, specs/basalt/spec.md:238-245: percent-encoded redaction, shared RwLock |
| 8 | major | resolved | design.md:145-159, specs/basalt/spec.md:221-227: per-PID, stale dead pid, tmp 0600, 0700 |
| 9 | major | resolved | design.md:205-211, specs/basalt/spec.md:204-208: merge_env_path без join_paths; Windows честно |
| 10 | major | resolved | design.md:172-181, specs/basalt/spec.md:151-159: finalize_download_with и recover_old_downloads |
| 11 | major | resolved | specs/ssh-tunnel/spec.md:16-17, design.md:369: stdin null, stdout/stderr piped |
| 12 | major | resolved | design.md:189, specs/basalt/spec.md:115: Q8_0 снимается; остаток NVFP4-DQ8 в NEW-S-4 |
| 13 | major | resolved | design.md:195-204, specs/basalt/spec.md:408-412, tasks.md:156-163: append models/proчие массивы |
| 14 | major | resolved | design.md:182-186, specs/basalt/spec.md:132-137, tasks.md:208-214: picker, radiogroup, requestSeq |
| 15 | major | resolved | reference/README.md:1-45: exact argv, ключ <REDACTED>, .ps1 отсутствуют |
| 16 | minor | resolved | design.md:212-213, specs/basalt/spec.md:93-95: isSecretKey exact |
| 17 | minor | resolved | design.md:213-214, specs/basalt/spec.md:92-93: version != 2 warning + confirmation |
| 18 | minor | resolved | design.md:214-215, specs/basalt/spec.md:94-98: CLI-only raw |
| 19 | minor | resolved | design.md:78-80, specs/ssh-tunnel/spec.md:27-29: delay 1..3600, 0 - ошибка |
| 20 | minor | resolved | design.md:5, specs/basalt/spec.md:29-31: old .gguf notice, selected_model не очищается |

## Статус находок recheck2-gate1-critic.md (15..27)

| # | Риск | Статус | Где закрыто / что осталось |
|---|---|---|---|
| 15 | major | resolved | design.md:100-109, specs/basalt/spec.md:209-215, tasks.md:85-89: legacy serve сохранён |
| 16 | major | resolved | design.md:132-144, specs/basalt/spec.md:196-203, tasks.md:80-90: хвостовые флаги, `-`, `--model=` |
| 17 | major | resolved | design.md:120-131, specs/basalt/spec.md:139-147, tasks.md:41-60: allowlist, encode_model_id |
| 18 | major | resolved | design.md:160-170, specs/basalt/spec.md:238-245, tasks.md:142-152: raw и percent-encoded |
| 19 | major | resolved | design.md:145-159, specs/basalt/spec.md:221-227, tasks.md:104-116: stale >24ч + чужой неживой pid |
| 20 | major | resolved | design.md:205-211, specs/basalt/spec.md:204-208, tasks.md:98-103: memo, sep, Option<OsString> |
| 21 | major | resolved | design.md:172-181, specs/basalt/spec.md:151-159, tasks.md:66-76: seam finalize + sweep |
| 22 | major | resolved | design.md:195-204, specs/basalt/spec.md:408-412, tasks.md:156-163: форма appended элементов |
| 23 | major | resolved | design.md:370-372, specs/ssh-tunnel/spec.md:48-52, tasks.md:134-140 |
| 24 | minor | resolved | design.md:220-221,272-274, specs/basalt/spec.md:175-179, tasks.md:33-47 |
| 25 | minor | open (остаток) | Цитаты канона и siblings исправлены (specs/basalt/spec.md:3-7, design.md:48-55), но REQ-basalt-002 не в MODIFIED, см. NEW-S-2 |
| 26 | major | open | QA-1/F-12 `grep` противоречит обязательному UI-тексту про `.gguf`, см. NEW-S-1 |
| 27 | minor | resolved | design.md:445-447, tasks.md:222-229: harness, команды, скриншоты, клавиатура, состояния |

Статусы recheck1 (1..13): все закрыты соответствующими пунктами 13..23 и 15..21
выше; остаточных открытых, кроме перечисленных, нет.

## Статус находок final-gate1-tester.md

| ID | Статус | Комментарий |
|---|---|---|
| NEW-S-1..9 | resolved | Проверено по текущему тексту: proposal.md:64-78,259-262, design.md:177-181,195-204,205-211,232,274,357-358, specs/basalt/spec.md:80-82,138-147,155-159,223-227, tasks.md:43-47,61-64,70-76,104-116,128-131,188-194 |
| NIT-1 | open (editorial) | design.md:177-178 дубль "Перед Перед" |
| NIT-2 | open (minor) | design.md:430 "maybe build/UI test" против design.md:438-440 и tasks.md:188-194 |
| NIT-3 (новый) | открыт | Tester не увидел NEW-S-1 (grep), NEW-S-2 (REQ-002), NEW-S-3 (RU_HINTS), NEW-S-4 (NVFP4-DQ8) |

## Новые находки

## Находка NEW-S-1: QA-1 и F-12 требуют пустой grep, пока обязательный UI-текст содержит `.gguf`
- Gate: analyze
- Риск: major
- Доказательство: proposal.md:122-124 и tasks.md:222-224: "`grep -rni \"gguf\" src/ src-tauri/src/lib.rs` пуст, кроме теста, что `.gguf` игнорируется". При этом specs/basalt/spec.md:29-31, 105, 167-169, design.md:341 и proposal.md:125-126 требуют строку "старые .gguf игнорируются, Basalt использует .basalt" в empty state вкладки Models (файл `src/App.tsx`). Команда гарантированно найдёт эту строку; исключение для UI-строки не записано. Tester считает PASS, но проверка буквально невыполнима.
- Альтернатива: "grep выполнять только по константам формата" - accepted, но тогда надо так и записать в QA-1/F-12 и указать точные разрешённые строки; "игнорировать красный grep" - rejected: гейт обесценен.
- Исправление: в QA-1 (proposal.md:122-126) и F-12 (tasks.md:222-224) разрешить ровно строку уведомления про старые `.gguf` (та же, что в spec:168) или проверять отсутствие `.gguf` как формата модели, синхронизировать F-9/F-12.
- Статус: open

## Находка NEW-S-2: REQ-basalt-002 не входит в MODIFIED, хотя подсказка Server меняется
- Gate: analyze
- Риск: minor
- Доказательство: specs/basalt/spec.md:5-7 перечисляет MODIFIED 003,004,008,010,011,012,016, ADDED 017..021; REQ-basalt-002 не упомянут. Канонический REQ-basalt-002 (openspec/specs/basalt/spec.md:16-23) требует на вкладке Server подсказку добавить `--model <путь>` вручную. Дельта REQ-basalt-003 (specs/basalt/spec.md:19-21) и REQ-019(е) (:218-219) при effective config заменяют её на "Модели задаются в конфиге Basalt: <path>". В слитом каноне два безусловных текста для одного места.
- Альтернатива: "оговорка в REQ-003 достаточна" - rejected: REQ-002 остаётся безусловным, а header delta не заявляет его изменение.
- Исправление: добавить REQ-basalt-002 в MODIFIED (условная подсказка при effective config) или явной строкой в "Replaced acceptance examples" указать, что REQ-003/019 переопределяют REQ-002.
- Статус: open

## Находка NEW-S-3: Список 30 ключей RU_HINTS отсутствует в design, хотя spec/tasks ссылаются на него
- Gate: analyze
- Риск: minor
- Доказательство: specs/basalt/spec.md:66-68 говорит "RU для 30 частых (список design)"; tasks.md:175 "RU_HINTS 30 (список design)". В замороженном design.md списка нет ни в одном месте (только счётчики: design.md:26-28, 81-84, 388-390, 400, 443). `scripts/check_basalt_schema.mjs` (tasks.md:218-221) не может проверить состав, только число.
- Альтернатива: "реализатор сам выберет 30 ключей" - rejected: спека утверждает точный список, и recheck2 tester ссылался на design.md:416-425, где теперь verification strategy без ключей.
- Исправление: восстановить точный список 30 ключей с русскими подписями в design.md или tasks.md (F-2/F-11) и сослаться на него из spec.
- Статус: open

## Находка NEW-S-4: Регексп family не снимает `NVFP4-DQ8` как один quant-суффикс
- Gate: analyze
- Риск: minor
- Доказательство: design.md:189, specs/basalt/spec.md:115, tasks.md:29: `NVFP4(?:-DQ\d+_K)?`. В том же design.md:50-51 измеренный sibling `Qwen3.8-FN-NVFP4-DQ8.basalt`. Проверка регекспа: `Qwen3.8-FN-NVFP4-DQ6_K -> NVFP4-DQ6_K`, `Qwen3.8-FN-NVFP4-DQ8 -> DQ8` (снимается только хвост, остаётся `qwen3.8-fn-nvfp4`). Симметричный файл с `_K` даёт `qwen3.8-fn`, без `_K` - другой family key; ложного exact нет, но family badge для реального файла из списка нестабилен.
- Альтернатива: "не входит в acceptance-примеры" - rejected: это реальное имя sibling из замера, и правило quant-суффикса заявлено общим.
- Исправление: `NVFP4(?:-DQ\d+(?:_K)?)?` во всех трёх местах и тест `Qwen3.8-FN-NVFP4-DQ8 -> qwen3.8-fn`.
- Статус: open

## Итого: rework

Вердикт: FAIL. Остаток: critical 0, major 1 (NEW-S-1, он же старый 26),
minor 4 (NEW-S-2 = старый 25, NEW-S-3, NEW-S-4, NIT-2). Закрыто всё
остальное: Q8_0, legacy serve, strip, allowlist/percent-encoding, redaction
и shared RwLock, per-PID/stale/0600/0700, merge_env_path, finalize и sweep,
check_types append, parse_tunnel_launch Err, multi-type/anyOf/array, числа
208/370 и 15/11/259/2/7, синхрон tasks. Блокирует PASS только
NEW-S-1: QA-1/F-12 grep буквально невыполним при обязательном UI-тексте.

Путь отчёта: `/mnt/data/projects/basalt-manager/openspec/changes/round4-basalt-parity/reviews/final-gate1-critic.md`
