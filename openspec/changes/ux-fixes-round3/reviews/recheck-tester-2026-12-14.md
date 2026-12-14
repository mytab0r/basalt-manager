# Gate #1 recheck (pre-code), tester: ux-fixes-round3

Date: 2026-12-14
Scope: proposal.md, design.md, tasks.md, specs/basalt/spec.md, reviews/gate1-tester-2026-12-14.md,
openspec/specs/basalt/spec.md. Код не менялся. Все file:line проверены по рабочему дереву.

## Verdict

GATE #1: FAIL
Все 17 старых findings закрыты текстом документов (G1-01..G1-17). Пересборка внесла
3 новых major: два acceptance-примера дельты противоречат собственным REQ-012/REQ-013,
и Windows-ветка записи конфига не описывает поведение при сбое посередине и при
существующем `.old`. Плюс 8 minor.

GATE #2: not applicable (no implementation).

archive-ready: no.

## Checklist

| Критерий Gate #1 | Результат | Evidence |
|---|---|---|
| proposal: problem / scope / acceptance | PASS | proposal.md:15-101, 103-126, 135-183 |
| design: chosen + rejected | PASS | design.md:75-224 |
| tasks по потокам (backend/frontend/docs/QA) | PASS | tasks.md:23, 99, 154, 169 |
| delta specs проверяемы | FAIL | R3-01, R3-02 |
| канон не конфликтует с дельтой | PASS with caveat | delta spec.md:3-8, 176-181 |
| data-safety записи конфига | FAIL (узко) | R3-03 |
| file:line | PASS with drift | R3-09 |

## Закрытие старых findings

| ID | Sev | Статус | Доказательство |
|---|---|---|---|
| G1-01 | blocker | FIXED | delta spec.md:3-8; tasks.md:159-163 (merge поверх существующего канона) |
| G1-02 | blocker | FIXED | delta spec.md:12-20 (снято "без кавычек"), :22-39 (REQ-003 переписана), :176-181 (явная замена канон :104-106, :124-126) |
| G1-03 | blocker | FIXED | design.md:226-251; delta REQ-015:157-174; tasks B-16:82-88, B-18:91-95 (read-only) |
| G1-04 | blocker | FIXED | design.md:239-244 (HashSet<PathBuf>); REQ-015(в):164-167; пример delta:226-229 |
| G1-05 | major | FIXED | design.md:101-108; REQ-009:74-80; tasks F-4:116-119 (UA, без plugin-os) |
| G1-06 | major | FIXED | design.md:204-224 (свой парсер); REQ-003(г):30-31; примеры delta:294-296 |
| G1-07 | major | FIXED | design.md:256-262 (таблица состояний); F-3:113-115, F-10:140-148; REQ-008:72 |
| G1-08 | major | FIXED | REQ-014:149-155; design.md:14; B-13:72-74 (остаток R3-04) |
| G1-09 | major | FIXED | design.md:78-83, :92-99; REQ-008:62-65; F-3 рендерит verbatim |
| G1-10 | major | FIXED | proposal.md:45-57, :237-239; R1:81-84; AC 8-9:161-165 |
| G1-11 | minor | FIXED (moot) | shlex не используется: proposal:76-78; design:219-220; B-19:96-97 |
| G1-12 | minor | FIXED | design.md:125-127; REQ-010:94-97; F-10:145-146 |
| G1-13 | minor | FIXED | tasks.md:3-6 (interfaces) + "Зависит от" у F-1/F-2/F-3/F-5/F-6/F-8/F-10 |
| G1-14 | minor | FIXED | design.md:95-97; REQ-008:63-65 |
| G1-15 | minor | FIXED | нет задачи "добавить зависимость"; B-1 impl :25-30, B-2 тесты :31-33 |
| G1-16 | minor | FIXED | "paпки" в change отсутствует (grep) |
| G1-17 | minor | FIXED | proposal.md:179-180 (AC про подсказки) |

## Новые findings

| ID | Sev | Claim | Evidence | Fix |
|---|---|---|---|---|
| R3-01 | major | Acceptance-пример "Скачано" (exact) невозможен по определению REQ-012: local `Qwen3-30B-A3B-Q4_K_M.gguf` vs repo `Qwen/Qwen3-30B-A3B-GGUF` не равны по exact_key, совпадают только по family_key. Пример требует badge "Скачано", а REQ-012 для family требует "Есть в семействе". Следующий пример (:271-275) для родственного случая это подтверждает. | delta spec.md:265-269 vs :125-139, :271-275 | Для "Скачано" взять exact-пару (local `Qwen3-30B-A3B-GGUF.gguf`), либо ждать "Есть в семействе". |
| R3-02 | major | Пример сортировки говорит "скачанные между собой по имени asc", а компаратор REQ-013 сортирует downloaded-записи сначала по downloads desc. Для каталога downloads у скачанных не обнуляются. | delta spec.md:286-289 vs :140-147; design.md:197-202 | Заменить на "downloaded desc -> downloads desc -> имя asc" либо явно "при равных downloads". |
| R3-03 | major | Windows two-phase rename не определяет: (1) уже существующий `<path>.old` (после прошлого сбоя) блокирует rename(path,.old) и Save невозможен; (2) сбой между двумя rename оставляет цель отсутствующей, данные только в `.old`, read даёт "Файл не найден", восстановления нет; (3) сбой восстановления `.old`; (4) сбой удаления `.old` после успешной записи (не должен валить Save). Acceptance покрывает только read-only и сбой .bak. | design.md:246-250; delta REQ-015(г):168-172; tasks B-16:87-88, B-18:91-95 | Задать жизненный цикл `.old`: уникальное имя или удаление старого перед rename; восстановление при read/старте, если цель отсутствует; удаление `.old` best-effort; тест `config_windows_old_collision` (через инъекцию rename). |
| R3-04 | minor | Деградация каталога описана только для Err резолвера `models_dir()`. Ошибка самого скана (нет прав на существующую папку) в REQ-014 не покрыта; `scan_models_in` возвращает Result, и поведение `browse_models` при его Err не задано. | delta REQ-014:149-155; design.md:14; tasks B-7:48-52, B-13:72-74 | "Любая ошибка скана -> local_scan_error, каталог рендерится", либо сделать ошибку чтения папки не фатальной. |
| R3-05 | minor | Детерминизм компаратора: последний ключ - lowercase name. Совпадение (локальные `A.gguf`/`a.gguf` на case-sensitive ФС; одинаковые имена разных repo в каталоге) оставляет stable sort на порядке `read_dir`/HF API -> порядок между вызовами может меняться. Порядок групп сам детерминирован (family уникален), но тест порядка групп отсутствует. | delta REQ-013:140-147; design.md:197-202; B-15:78-81 | Финальный tiebreak по `id` (каталог) / исходному stem байт-в-байт (локально); добавить `model_group_sort_orders`. |
| R3-06 | minor | mtime-гранулярность: на FAT (2 c) изменение файла того же размера внутри тика не детектится -> молчаливая перезапись (false negative). Направление false refusal (mtime изменился без изменения содержимого) безопасно: отказ, перечитать. Размер как вторая компонента помогает, но не для same-size. | proposal.md:193-194; design.md:233-238; REQ-015(а):160-161 | Опционально: content hash в stamp или сравнение байт при re-read; иначе оставить как документированный предел (уже отмечен). |
| R3-07 | minor | `navigator.userAgent.includes("Windows")` в WebView2: UA содержит "Windows NT 10.0"; CSP не влияет на чтение JS-свойства; UA reduction сохраняет platform-токен. Работоспособно. Альтернатива без UA-сниффинга: одна команда `std::env::consts::OS` (без зависимости). | design.md:101-108; delta REQ-009:74-80; tasks F-4:116-119 | Оставить UA; при сомнении заменить на одну Rust-команду (без plugin-os). |
| R3-08 | minor | Заявка "существующие тесты рестарта" ложна: в `mod tests` (lib.rs:1255) нет тестов restart/manually_stopped; есть только resolve/build/args/family/settings/redact. | proposal.md:140-142 | Убрать "существующие тесты рестарта" из AC 2 (оставить ручной прогон) или добавить тест capture exe/dir/args. |
| R3-09 | minor | Остаточные file:line drift: `lib.rs:884-885` подписан как "models dir", но это file_path/part_path (models_dir = 838-840); Cargo.lock shlex = 3730-3733, в proposal 3729-3733. | proposal.md:204, :224 | Исправить на `838-840`; `3730-3733`. |
| R3-10 | minor | Реестр ключей конфига нигде не зафиксирован, а acceptance утверждает RU-подписи для `version`, `server.port`, `models[0].model`; design приводит другой пример (`models[0].alias`). Проверяемость требует списка. | delta spec.md:214-219; design.md:117; tasks F-10:140-148 | Перечислить подтверждённые ключи реестра (минимум те, что в acceptance) или смягчить пример до "ключи из реестра". |
| R3-11 | minor | Дубли/пробелы трассировки: D-1..D-3 не имеют AC (прежнее, допустимо для docs/archive); F-12 полностью дублирует QA-2. | tasks.md:154-167, :152, :173 | Оставить QA-2, F-12 убрать (или наоборот). |

## Проверка рискованных мест пересборки

- UA-фильтр picker: работает (WebView2 UA "Windows NT 10.0"); CSP не при чём; новая зависимость не нужна. Остаточный риск R3-07 minor.
- Windows rename-.old: последовательность сама по себе сохраняет байты, но состояния сбоя не заданы -> R3-03 major.
- mtime+size guard: false refusal безопасен, false negative на FAT (same size, <2 c) возможен -> R3-06 minor, уже подписан в Risks.
- `used_fallback`: не спрятан: REQ-003(е):33-35, design UI states:259, F-3:113-115, acceptance delta:301-303; поле в TS snake_case совпадает с Rust (без rename_all).
- model_sort_key и группы: группы детерминированы (family уникален, сумма downloads u64); недетерминизм возможен только на ничьей по lowercase-имени внутри списка -> R3-05 minor.

## Трассировка acceptance <-> tasks

- proposal AC 1..15 покрыты B-1..B-19, F-1..F-11, QA-1/2/5; задач без AC, влияющих на продукт, нет.
- D-1..D-3 без AC (docs/archive), QA-4 покрыт AC 9/11. Новых дублей acceptance между proposal и delta нет: наборы дополняют друг друга.
- Единственный конфликт acceptance - R3-01, R3-02 (внутри дельты).

## Assumptions / limits

- Не запускалось: ничего (pre-code). Windows-ветка в CI не исполняется; её корректность проверяется только по тексту spec.
- Публичный конфиг Basalt и живой бинарь не проверялись (вне scope, Open Questions 1/2).
