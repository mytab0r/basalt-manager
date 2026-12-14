# Final recheck gate #1 (pre-code), tester: ux-fixes-round3

Date: 2026-12-14
Scope: `proposal.md`, `design.md`, `tasks.md`, `specs/basalt/spec.md`,
`reviews/recheck-tester-2026-12-14.md`, `reviews/recheck-critic-2026-12-14.md`,
канон `openspec/specs/basalt/spec.md`. Код не менялся, ничего не запускалось
(pre-code gate). Все file:line сверены по рабочему дереву.

## Verdict

GATE #1: PASS
Три прошлых major (R3-01, R3-02, R3-03) и 7 из 8 minor закрыты текстом; R3-05
закрыт частично (тайбрейк есть, тест групп - нет). Все 15 пунктов финальной
правки присутствуют. Новых major/blocker нет; 7 minor (ниже) не блокируют apply.

GATE #2: not applicable (no implementation).

archive-ready: yes (минорные правки внести при apply).

## Checklist

| Критерий Gate #1 | Результат | Evidence |
|---|---|---|
| proposal: problem / scope / acceptance | PASS | proposal.md:15-101, 103-141, 143-212 |
| design: chosen + rejected | PASS | design.md:75-306 |
| tasks по потокам (backend/frontend/docs/QA) | PASS | tasks.md:23, 124, 188, 203 |
| delta specs проверяемы | PASS | по acceptance-примеру на каждый REQ: spec.md:239-432 |
| канон не конфликтует с дельтой | PASS | spec.md:3-8, 230-235; канон :1-6, 138-141 |
| REQ-нумерация | PASS | MODIFIED 002/003/004; ADDED 008..016 без пропусков и дублей |
| ConfigStamp в TS и во фронт-задаче | PASS | tasks.md:16, 181-182; design.md:53, 68 |
| сортировка spec/design/tasks совпадает | PASS | spec.md:164-174; design.md:204-214; tasks.md:88-92 |

## Закрытие старых findings

| ID | Sev | Статус | Доказательство |
|---|---|---|---|
| R3-01 | major | FIXED | exact-пример теперь возможен: local `Qwen3-30B-A3B-GGUF.gguf` vs repo `Qwen/Qwen3-30B-A3B-GGUF` -> "Скачано" (spec.md:360-363); определение REQ-012:138-153 согласовано с design.md:179-198 |
| R3-02 | major | FIXED | REQ-013:171-172 "скачанные между собой - downloads desc, затем имя asc"; acceptance :403-408 то же |
| R3-03 | major | FIXED | `.old.<unix_secs>` уникальное имя, восстановление при чтении, best-effort delete (design.md:242, 268-274; spec.md:188-192, 210-215; B-16:101-110; B-18:113-120; тесты design.md:345-348). Остаток гранулярности - N-02 |
| R3-04 | minor | FIXED | REQ-014:176-184 "Err резолвера ИЛИ Err скана (любая ошибка) -> local_scan_error"; B-13:84-87; acceptance :396-401 |
| R3-05 | minor | PARTIAL | тайбрейк `id`/stem добавлен (REQ-013:168-170; design.md:210-211; B-14:88-92), но `model_group_sort_orders` нет - N-05 |
| R3-06 | minor | FIXED (documented limit) | FAT 2 c + same-size: proposal.md:223-225; design.md:249-252; REQ-015(а):195-198 |
| R3-07 | minor | FIXED (decision kept) | UA-фильтр: design.md:101-108; REQ-009:78-84; F-4:141-144 |
| R3-08 | minor | FIXED | "готовых тестов рестарта в mod tests нет" (proposal.md:148-150) |
| R3-09 | minor | FIXED | models dir -> lib.rs:837-842,838-840 (proposal.md:235); shlex 3730-3733 (proposal.md:255) |
| R3-10 | minor | FIXED | точный список 13 ключей: proposal.md:205-209; design.md:118-123; spec.md:93-98; F-10:173-176 |
| R3-11 | minor | FIXED | F-12 отсутствует, задачи F-1..F-11, QA-2 один раз; D-1..D-3 без AC допустимо |

Critic-12: #1 R3-01, #2 R3-05/REQ-012, #3 REQ-016, #4 ConfigStamp, #5 read-only/permissions, #6 refresh Models,
#7 recursive scan, #8 Start disabled при pending, #9 canonicalize, #10 .old lifecycle, #11 acceptance `#`/одинарная кавычка,
#12 FAT limit - все отражены в тексте (evidence выше и 15-пунктовая таблица).

## 15 пунктов финальной правки

| # | Пункт | Статус | Evidence |
|---|---|---|---|
| 1 | family по умолчанию, exact как частный случай | PASS | spec.md:146-152; design.md:180-190; B-11/B-12; F-8 |
| 2 | нормализация обеих сторон + merge до группировки | PASS | spec.md:140-153; design.md:182-193; B-11:70-77, B-12:78-83 |
| 3 | повторный Download + очистка `.part` | PASS | REQ-016:219-228; B-8:54-62; B-15:99-100; F-7:156-160 |
| 4 | write -> ConfigStamp -> второй Save | PASS | design.md:68, 274-276; B-16:101-110; F-10:181-182; acceptance :310-312 |
| 5 | read-only и permissions | PASS | REQ-015(в,д):200-209; design.md:256-266; B-18:115-117 |
| 6 | refresh Models tab | PASS | REQ-011:131-133; design.md:169-172; F-6:150-155 |
| 7 | рекурсивный скан depth 4 | PASS | REQ-011:124-127; design.md:160-164; B-7:48-53; acceptance :347-351 |
| 8 | Start disabled при pending preview | PASS | REQ-008:73-75; design.md:284; F-2:130-133; acceptance :264-268 |
| 9 | canonicalize | PASS | REQ-015:187-190; design.md:241-247; acceptance :314-317; тест :343-344 |
| 10 | восстановление `.old` | PASS | spec.md:188-192, 210-215; design.md:242-243; acceptance :323-327; тест :345-348 |
| 11 | acceptance `#` / одинарная кавычка | PASS | spec.md:421-425; design.md:317-318; B-2:31-33 |
| 12 | FAT-лимит | PASS | proposal.md:223-225; design.md:249-252; REQ-015(а):195-198 |
| 13 | local_scan_error на любой Err | PASS | REQ-014:176-184; design.md:286; B-13:84-87; F-9:166-169 |
| 14 | реестр ключей точным списком | PASS | spec.md:93-98; design.md:118-123; F-10:173-176; proposal.md:205-209 |
| 15 | ссылки/дубли убраны | PASS | F-12 удалён; Cargo.lock и lib.rs refs исправлены (proposal.md:235, 255) |

## Новые findings

| ID | Sev | Claim | Evidence | Fix |
|---|---|---|---|---|
| N-01 | minor | Приоритет exact над family не задан. design перечисляет family первым ("Порядок: family match -> ...; exact -> ..."), а acceptance требует "Скачано" в случае, когда family тоже совпадает (local `Qwen3-30B-A3B-GGUF.gguf` vs repo `...-GGUF`: после среза `-GGUF`/lowercase обе стороны равны и по family, и по exact). Реализация "family checked first" даст неверный badge. | design.md:188-190 vs spec.md:145-152, 360-363; B-12:78-83 | Явно записать: exact проверяется первым и перекрывает family; добавить фразу в REQ-012 и B-12. |
| N-02 | minor | `.old.<unix_secs>` уникален только в пределах секунды. Два Save в одну секунду или оставшийся после неудачного best-effort delete `<canonical>.old.<same_secs>` делают первый Windows-rename `rename(canonical, .old.<secs>)` неуспешным -> Save падает; "самый новый `.old`" при восстановлении неоднозначен при равных mtime. | design.md:242, 268-274; spec.md:210-215; acceptance :323-327 | Суффикс с наносекундами/счётчиком (`.old.<secs>.<n>`) либо удалять/переименовывать существующий `.old.<secs>` перед rename; восстановление по mtime с байтовым tiebreak. |
| N-03 | minor | Helper `models_dir` затеняется одноимённым параметром во всех командах (`get_models_dir(models_dir: Option<String>)`, `download_model(..., models_dir: Option<String>, ...)`, `list_local_models(models_dir: ...)`, `browse_models(..., models_dir: ...)`): параметр в value-namespace затеняет fn, документированные вызовы `models_dir(configured)` внутри них не скомпилируются. | design.md:63-66, 148-159; tasks.md:48-49; spec.md:121-124 | Переименовать helper (`resolve_models_dir`) или параметр (`models_dir_cfg`). |
| N-04 | minor | Тайбрейк локального списка - только stem байтами. При рекурсивном скане одинаковые stem из разных подпапок (`a/x.gguf`, `b/x.gguf`) дают полное равенство ключа, stable sort остаётся на порядке `read_dir` -> порядок между вызовами недетерминирован. | tasks.md:50-53 (рекурсия), :88-92 (tiebreak); design.md:160-164, 210-211; REQ-013:164-174 | Тайбрейк по полному относительному пути (`name`) байтами для локального списка; добавить пример. |
| N-05 | minor | R3-05 закрыт частично: тест порядка групп (`model_group_sort_orders`) так и не добавлен ни в design verification, ни в B-15. Риск низкий (family уникален). | recheck-tester:61; design.md:311-351; tasks.md:93-100 | Добавить тест или явно записать "группы не могут совпасть по family". |
| N-06 | minor | Порядок в `read_basalt_config`: `canonicalize(path)` указан до ветки "path отсутствует"; canonicalize на отсутствующем пути возвращает Err, поэтому восстановление `.old` недостижимо при дословной реализации. | design.md:241-243 vs spec.md:188-192; acceptance :323-327 | Сначала проверить отсутствие и восстановить `.old`, затем canonicalize. |
| N-07 | minor | Механизм проверки "файл уже есть" не запинен. F-7 требует показать подтверждение "перед Download", но фронт не знает имя целевого файла (его выбирает бэкенд как самый большой sibling); B-8/REQ-016 задают поток через Err при `overwrite=false`. Две формулировки допускают разные реализации. | tasks.md:54-59, 156-160; spec.md:219-228 | Записать поток: первый вызов `overwrite=false` -> Err "Файл уже есть: <path>" -> confirm -> `overwrite=true`; F-7 переписать под это. |

## Проверка запрошенных сквозных мест

- Два acceptance про одинаковый сценарий: несовпадений нет. Пара "Download на записи 'Скачано'" (:377-379) и "целевой файл уже существует" (:381-385) совместима: exact-badge не гарантирует, что имя целевого sibling-файла уже лежит в папке (имя sibling выбирает бэкенд), а второй пример описывает именно совпадение целевого имени.
- REQ-нумерация: 008, 009, 010, 011, 012, 013, 014, 015, 016 - сплошная, без дублей; канон заканчивается на 007.
- Сортировка: spec.md:164-174 = design.md:204-214 = tasks.md:88-92 = proposal.md:186-189 (downloaded desc -> downloads desc -> lowercase name asc -> id/stem байтами).
- exact/family: определения в spec.md:138-162 и design.md:179-198 совпадают по нормализации (последний сегмент, lowercase, срез `.gguf`/`-GGUF`/shard, без среза quant); расходится только явность приоритета - N-01.
- ConfigStamp: Rust-структура design.md:53, TS-интерфейс tasks.md:16, замена после Save F-10:181-182, тест design.md:334-336.

## Assumptions / limits

- Ничего не запускалось (pre-code). Windows-ветка в CI не исполняется: `.old`-поведение проверено только по тексту (N-02).
- Публичный конфиг Basalt и живой бинарь не проверялись (Open Questions 1/2).
