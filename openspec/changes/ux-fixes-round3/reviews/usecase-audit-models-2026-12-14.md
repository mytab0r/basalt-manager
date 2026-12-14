# Use-case audit: Models, tester: ux-fixes-round3

Date: 2026-12-14
Branch: feat/ux-fixes-round3 (worktree). Код не менялся.
Surface: вкладка Models целиком (`models_dir`, локальный список, каталог HF, download flow,
refresh, состояния). Источники: `src/App.tsx`, `src-tauri/src/lib.rs`, delta
`specs/basalt/spec.md`, `openspec/feature-map.md` (Models + Flows), `git diff main...HEAD`.

## Как проверялось

- `cargo test --lib` (src-tauri): 57 passed, 0 failed. Отдельно прогнаны `scan`, `catalog`,
  `model_sort`, `download`, `normalize`, `family_key`, `models` фильтры: зелёные.
- `npx tsc --noEmit`: exit 0.
- Живой HF API (`curl https://huggingface.co/api/models/Qwen/Qwen3-30B-A3B-GGUF` и с
  `?blobs=true`) для проверки формы `siblings` и fallback-URL (см. A01).
- Симуляция `family_key` на regex из `lib.rs:710` для проверки нормализации (см. A02).
- UI-пути прочитаны по file:line; живого Tauri-прогона нет (нет устройства/сборки UI в этой
  сессии). Для фронта это code-evidence, не runtime-прогон.

Юзкейсов проверено: 49 (локальный список 14, models_dir 10, каталог 12, download 10,
выбор модели 3). Авто-регрессии фронта нет: `package.json` не содержит test-скрипт, тестов
`src/**/*.test.*` нет. Бэкенд-юнит-тесты есть.

## Находки

| # | Severity | Surface | Use case | Expected | Actual (file:line) | Fix |
|---|----------|---------|----------|----------|--------------------|-----|
| A01 | blocker | Download | скачать модель из каталога: реальный файл выбран и загружен | `download_model` берёт самый большой GGUF-sibling и качает его (REQ-basalt-016, design п.5) | `siblings` у `/api/models/{id}` без `?blobs=true` не содержат `size` (измерено: `any('size') == False`), поэтому `gguf_file` всегда `None`; fallback-имя `{owner}_{repo}.gguf` (lib.rs:1020-1024), GET на него даёт HTTP 404 (измерено 404 для `Qwen_Qwen3-30B-A3B-GGUF.gguf`). Скачивание не работает ни для одного репозитория; проверка "Файл уже есть" тоже идёт по неверному имени | к `files_url` добавить `?blobs=true` (lib.rs:990-993), затем тест на фикстуру реальной формы `siblings` |
| A02 | major | Badge/каталог | family совпадение и группировка | `family_key(Qwen/Qwen3-30B-A3B)` = `qwen3-30b-a3b`; квант-суффиксы (Q4_K_M, GGUF) срезаются, размер модели различает семейства (design.md "Interfaces", delta REQ-012) | квант-цикл срезает и размер: для `qwen3-30b-a3b` regex `[0-9]+B(?:-A[0-9]+B)?$` матчит `30b-a3b`, итог `qwen3` (lib.rs:710-721; симуляция дала `qwen3` для Qwen3-8B, Qwen3-14B, Qwen3-30B-A3B). Тест это закрепил: `family_key_uses_base_model_tag` ожидает `qwen3` (lib.rs:1830-1834). Итог: Qwen3-8B локально помечает Qwen3-30B-A3B как "Есть в семействе", разные размеры сливаются в одну группу `qwen3` | нормализовать base_model tag только org+lowercase+shard (без среза размера); для локального stem срезать квант, но сохранять размер; обновить тест на `qwen3-30b-a3b` и добавить кейс "разные размеры не одно семейство" |
| A03 | major | models_dir | смена папки моделей | перезагрузка списка и капшена один раз по смене значения (debounce) или после успешного Save (design п.4, REQ-011) | поле пишет `settings.models_dir` на каждый символ (App.tsx:1382), эффект с зависимостью от `settings.models_dir` (App.tsx:485-494) зовёт `loadLocalModels` + сброс каталога на каждое нажатие: N invoke `get_models_dir`+`list_local_models`, капшен мигает частичным путём, применяется несохранённое значение | debounce 250-300 мс либо триггер только на Save (сравнение со снапшотом) |
| A04 | minor | Локальный список | loading / error | пока список грузится, не показывать "Скачанных моделей нет"; при ошибке не показывать empty state и текст ошибки одновременно | `localModels.length === 0` рендерит empty state независимо от `modelsDirError` (App.tsx:1124-1133): при ошибке видны и "Не удалось загрузить...", и "Скачанных моделей нет"; при первом рендере до ответа invoke empty state мигает (loading-флага нет) | ввести `localLoading`, показывать empty state только при успехе и пустом списке, error взаимоисключающе |
| A05 | minor | Локальный список | ошибка загрузки после смены папки | список и капшен соответствуют текущей папке | `loadLocalModels` обновляет `localModels`/`modelsDirInfo` только на успехе (App.tsx:391-403); при ошибке остаются значения прошлой папки: капшен может быть от новой, а список от старой | на старте загрузки чистить/помечать список (или хранить dir рядом с данными и не рендерить устаревшее) |
| A06 | minor | Каталог badge | локальный файл `.GGUF` | tooltip/badge указывают реальный файл | `local_file = format!("{}.gguf", file)` (lib.rs:781) при реальном `Model.GGUF` даёт `Model.gguf`, такого файла на диске нет (Linux case-sensitive) | хранить относительный путь с исходным расширением |
| A07 | enhancement | Каталог | группа со скачанной моделью | до раскрытия видно, что в группе есть скачанное | `ModelGroup.downloaded` считается и участвует в сортировке (lib.rs:788,806), но в заголовке группы не рендерится (App.tsx:1252-1268); единственный признак - порядок | бейдж/счётчик на заголовке группы |
| A08 | minor | Каталог | пустой каталог (0 GGUF-групп) | empty state "ничего не найдено" | при `browseLoaded && browseGroups.length===0` рендерится пустой блок (App.tsx:1250-1280), экран выглядит сломанным | добавить empty state для каталога |
| A09 | minor | Download | две загрузки одновременно | прогресс/статус однозначны | кнопка Download disabled только для своей строки (`isBusy`, App.tsx:1751); другой ряд кликабелен, а прогресс/статус один (App.tsx:714-743): вторая загрузка перетирает прогресс первой | блокировать остальные Download на время загрузки или вести прогресс по modelId |
| A10 | minor | Выбор модели | сбой `get_selected_model` | видимая ошибка | `invoke("get_selected_model").catch(console.error)` (App.tsx:454), при сбое "Выбрана" молча не появляется. Прошлый дефект "ошибки только в console" для списка исправлен (`modelsDirError`, App.tsx:401/1124), но здесь остался | показать status/toast, как у списка |
| A11 | minor | Ошибки моделей | сбой `models_dir` | одна понятная причина | при недоступном `download_dir()`/скане показываются два текста: `modelsDirError` (App.tsx:1124) и `localScanError` "Локальные файлы не проверены: ..." (App.tsx:1218) с одной и той же причиной | не дублировать: объединить источники или скрывать второй при первом |
| A12 | minor | Скан | файл на 4-м уровне вложенности | спека "глубина до 4" (REQ-011, design п.4) | `walk_models` при `depth_left` включает файлы максимум в 3 вложенных каталогах: `1/2/3/visible.gguf` найден, `1/2/3/4/too-deep.gguf` нет (lib.rs:1139-1141, тест lib.rs:2133-2135). Если считать уровни каталогов от корня, это "до 3", а не "до 4"; design-verification намекает, что невидима только глубина 5 | либо явно записать "файлы до 3 вложенных папок", либо разойтись на один уровень и обновить тест |

## Расхождений нет (PASS, с наблюдаемым результатом)

- Парсер extra-args и подсказки: `parse_extra_args_*` зелёные, tooltip говорит про кавычки (App.tsx:1422), строка "без кавычек" удалена. `cargo test` PASS.
- Скан: case-insensitive `.GGUF` (`scan_is_case_insensitive` PASS), симлинк-папки пропущены и цикл не зацикливает (`scan_recurses_depth_capped...` PASS), не-GGUF и папки с `.gguf` в имени пропущены (`scan_skips_dirs_and_non_gguf` PASS).
- Деградация каталога: `browse_models` возвращает `CatalogResponse{groups, local_scan_error}` без падения; тесты на scan error и permission error PASS; UI рисует каталог и пометку `role="status"` (App.tsx:1218-1220).
- Сортировка: один компаратор, `model_sort_key_orders` PASS; скачанные первыми, downloads desc, имя asc, tiebreak байтами; локальный список сортируется на бэкенде (lib.rs:1168).
- Badge exact/family: `catalog_marks_exact_and_family`, `catalog_group_downloaded` PASS; Download не скрывается и не disabled из-за `downloaded`, только `isBusy` (App.tsx:1751).
- Повторный download: бэкенд возвращает "Файл уже есть" при `!overwrite`, фронт спрашивает `window.confirm` и повторяет с `overwrite:true`, отказ не меняет файл (App.tsx:720-729, lib.rs:955-960); `download_repeat_requires_confirmation` PASS. Ограничение: на реальном flow не срабатывает из-за A01.
- `.part` и финализация: `.part` удаляется при ошибке стрима и финализации (lib.rs:1081-1086, 963-976), `download_finalize_error_removes_part` PASS; Windows удаляет цель только после подтверждения (`#[cfg(windows)]`).
- Прогресс: `total=0` даёт индикатор "размер неизвестен" без ложных процентов (App.tsx:1193-1208); финальное событие percent=100 несёт `file_name`.
- Refresh: `settingsLoaded` и успешный Save перезагружают локальный список и капшен без рестарта (App.tsx:485-494, 825-829).
- `models_dir` пустой = `download_dir()/basalt-models`, заданный = как есть, обе команды через один `resolve_models_dir` (lib.rs:1111-1118); `models_dir_configured_and_default`, `get_models_dir_reports_path` PASS.
- Выбор модели: `select_model` обновляет "Выбрана", busy-состояние на кнопке (App.tsx:746-757, 1147-1161).

## App.tsx:265 (старый факт "ошибки только в console")

Для списка моделей исправлено: `loadLocalModels` пишет `modelsDirError` и он виден `role="alert"`
(App.tsx:401, 1124-1126); каталог показывает `browseError` с retry (App.tsx:1232-1239).
Остаток: `get_selected_model` (A10).

## Map delta (относительно openspec/feature-map.md)

- M-01 "Список скачанных моделей": папка теперь `models_dir` (default ~/Downloads/basalt-models),
  не только корень: рекурсивный скан, case-insensitive, `name` = относительный путь; состояния
  E(path)/ERR(modelsDirError role=alert), L отсутствует (A04); spec REQ-basalt-004/011.
- M-03 "Браузер моделей": вход `browse_models(limit, modelsDir) -> CatalogResponse`; поля
  `downloaded`, `exact_match`, `local_file`, `ModelGroup.downloaded`; `local_scan_error`;
  badge и тултип; spec REQ-basalt-012/013/014; точки App.tsx:405-419, 1218-1279; lib.rs:812.
- M-05 "Скачать модель": параметры `modelsDir`, `overwrite`; подтверждение "Файл уже есть";
  `.part` cleanup; refresh локального списка и каталога; spec REQ-basalt-016; App.tsx:709-744.
  Известный лимит не "largest sibling" (A01: фактически fallback), а "выбора quant нет".
- M-06 "Прогресс": без изменений, добавить ссылку на REQ-016 для финального события.
- Settings, новая строка ST-07 "Папка моделей": `models_dir` + folder picker + тултип
  (App.tsx:1369-1402); смена значения перезагружает Models (A03); spec REQ-basalt-011.
- ST-04 "Дополнительные аргументы": лимит "split_whitespace: без кавычек, значения с пробелами
  не поддерживаются" устарел; фактически собственный парсер с кавычками и fallback на
  `split_whitespace` только при незакрытой кавычке; spec REQ-basalt-003.
- Flows: Flow 3 "Скачать модель" обновить (место записи = `models_dir`, подтверждение повтора,
  refresh каталога; сейчас упирается в A01). Добавить Flow "Сменить папку моделей" (Settings ->
  Save -> Models refresh).
- Версия в шапке карты остаётся 0.2.4 (bump 0.2.5 вне apply).
