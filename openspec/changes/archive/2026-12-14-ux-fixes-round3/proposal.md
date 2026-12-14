# Proposal: ux-fixes-round3

## Summary
Шесть замечаний владельца и один дополнительный дефект (кавычки в extra-args).
Change пересобран после gate#1 (tester: 4 blocker / 7 major / 9 minor; critic:
1 blocker / 4 major / 3 minor). Приняты решения R1..R10: настраиваемая папка
моделей с видимым путём, badge-only без отключения Download, дельта поверх
существующего канонического spec, единый источник launch-конфига для preview и
Start, безопасная запись конфига Basalt, собственный минимальный парсер args
(без shlex). Новых UI-библиотек нет. `tauri-plugin-opener` в зависимостях
отсутствует (grep по `src-tauri/Cargo.toml`, `package.json`,
`src-tauri/capabilities/default.json` пуст), поэтому кнопка "Открыть папку" не
добавляется: путь показывается текстом.

## Problem / Motivation

### 1. Нет предпросмотра argv запуска
`start_basalt` берёт config с диска: `let config = load_config()`
(src-tauri/src/lib.rs:146; `load_config` читает файл, lib.rs:1037-1047), затем
`resolve_basalt_launch` (lib.rs:1022-1026) и `build_basalt_args` (lib.rs:1029-1035).
Спавн: `Command::new(&exe)` + args + опциональный `current_dir` (lib.rs:179-184).
Авто-рестарт повторяет те же exe/dir/args (lib.rs:204-206, 260-265). `--config`
не передаётся. Пользователь не видит, что именно запустится. Если preview
считать из живых полей формы, а Start - с диска, они расходятся, пока правки не
сохранены. Симптом подтверждён кодом: `start_basalt` вызывается из фронта без
аргументов (src/App.tsx:381), а поля формы живут в state до Save.

### 2. Путь к exe без обзора
Поле пути - обычный `Input` (src/App.tsx:999). У папки конфига уже есть пикер
через `@tauri-apps/plugin-dialog`, `open({ directory: true })` (src/App.tsx:1030),
capability `dialog:default` выдана (src-tauri/capabilities/default.json:9).
`plugin-os` в зависимостях нет; условный фильтр `.exe` решается через
`navigator.userAgent` в webview, без новой зависимости.

### 3. Конфиг Basalt не виден и не редактируется
Basalt - публичный проект `jesdga95/basalt` (форк Strata), конфиг - JSON
`basalt_config.json`, схема в `docs/configuration/index.md` и
`basalt_config.schema.json` (https://github.com/jesdga95/basalt). Менеджер этот
файл не читает и не передаёт `--config` (lib.rs:169, 183-184). Нужна панель
чтения/правки листовых скаляров. Запись опасна: наивный `std::fs::write`
усекает файл до записи, `.bak` может не скопироваться, а `serde_json` без
`preserve_order` меняет порядок ключей. Поэтому запись обязана быть атомарной,
с бэкапом per-path и проверкой mtime.

### 4. Скачанные модели не видны во вкладке Models
Обе команды уже используют одну формулу `dirs::download_dir()?.join("basalt-models")`
(lib.rs:838-840, 971-973), но:
- скан требует расширение строго `gguf` (lib.rs:987), а download принимает
  `.GGUF` без учёта регистра (lib.rs:867), поэтому скачанный приложением
  `Model.GGUF` в списке не появляется;
- фактически просканированный путь никуда не возвращается, empty state не
  говорит, куда класть файл (src/App.tsx:826);
- тултип папки конфига обещает, что бинарь ищет рядом "файлы конфига и
  моделей" (src/App.tsx:1008), но папка моделей от конфига не зависит.
Симптом "не видно" кодом не воспроизводится, потому что зависит от реального
пути `download_dir()` на машине владельца. Фикс делает его невозможным
(настраиваемая папка) и диагностируемым (путь виден в UI) без владельца.

### 5. Ручная модель с HF не помечается как скачанная
`browse_models` отдаёт записи HF (`ModelInfo { id, name, downloads, likes,
pipeline_tag, description }`, lib.rs:621-629; `browse_models` lib.rs:689-754).
`ModelRow` всегда рисует Download и не сверяется с локальными файлами
(src/App.tsx:1195-1227). `list_local_models` возвращает stem (lib.rs:990).
Сопоставления нет. Ручная загрузка с HF часто сохраняет shard-суффикс
`-00001-of-00002`; текущий `family_key` (lib.rs:649-685) его не срезает.

### 6. Списки моделей не отсортированы
Каталог сортируется по downloads (lib.rs:746, 751), локальный список - порядок
`read_dir` без сортировки (lib.rs:979-994). Нужен один детерминированный
компаратор на оба списка и группы.

### 7 (доп.). Кавычки в extra-args ломаются
`build_basalt_args` режет по `split_whitespace` (lib.rs:1033), поэтому
`--api-key "sk-..."` даёт токены с кавычками. Подсказка в UI прямо говорит
"Без кавычек; значения с пробелами не поддерживаются" (src/App.tsx:1057, 1070).
`shlex` в Cargo.toml отсутствует (src-tauri/Cargo.toml:15-29) и НЕ добавляется:
POSIX-семантика на Windows-путях неверна (съедает `\`, `#` начинает комментарий).
Нужен свой минимальный парсер.

## Decisions after gate#1 (приняты как данность)
- R1: настройка `models_dir` (пусто = `dirs::download_dir()/basalt-models`),
  поле "Папка моделей" с folder picker и тултипом; обе команды резолвят папку
  через `models_dir(configured: Option<&str>)`; Models tab показывает реальный
  путь; скан case-insensitive; opener-кнопки нет, потому что плагина нет.
- R2: badge только помечает; Download никогда не скрывается и не отключается
  (кроме in-flight). `family_key` срезает `-\d{5}-of-\d{5}`.
- R3: канонический `openspec/specs/basalt/spec.md` существует (REQ-001..007,
  history:140-141). Дельта делает MODIFIED для REQ-002, REQ-003, REQ-004 и
  заменяет канонические acceptance-примеры :104-106 и :124-126.
- R4: preview и Start считают из одного `AppSettings`-объекта и одного helper
  `launch_config`; `LaunchPreview.display` рендерит бэкенд; sequence guard на
  фронте.
- R5: атомарная запись tmp+rename, `.bak` per-path (HashSet<PathBuf> в
  AppState), отказ при сбое копирования, mtime-проверка, маскирование секретов,
  числа пишутся числами.
- R6: без shlex; свой парсер: пробелы вне двойных кавычек, `""` даёт пустой
  токен, backslash и `#` не специальны, незакрытая кавычка -> прежний
  `split_whitespace`, preview показывает фактически полученные токены.
- R7..R9: явные UI-состояния; деградация каталога при ошибке `models_dir`;
  задачи на `ModelGroup.downloaded`, TS-типы, локальные гейты, QA без владельца.
- R10: delta спека покрывает R1..R6 acceptance-примерами.
- R11 (после recheck): repo-level badge по умолчанию family ("Есть в семействе");
  exact ("Скачано") только при равенстве нормализованного локального stem
  последнему сегменту repo id минус `.gguf`/`-GGUF`. Слияние выполняется до
  группировки, обе стороны нормализуются (последний сегмент, lowercase).
- R12 (после recheck): повторный Download - подтверждение "Файл уже есть,
  скачать заново?"; `download_model` принимает `overwrite`; `.part` чистится
  при ошибке финализации. Выбор quant не добавляется: всегда самый большой
  sibling (lib.rs:861-882) - задокументированное ограничение MVP.

## Scope
### In
- Backend: `models_dir` helper и параметр у `download_model` /
  `list_local_models` / `browse_models`; case-insensitive скан; `get_models_dir`;
  `launch_config` + `preview_basalt_launch` с `display`; `start_basalt(config)`;
  свой парсер extra-args; read/write конфига Basalt с атомарной записью, бэкапом
  per-path, mtime-guard и проверкой типов; нормализация имён + слияние каталога;
  один компаратор; `ModelGroup.downloaded`; флаг деградации каталога.
- Frontend: preview-строка с loading/error/sequence guard; file picker exe;
  панель конфига (loading/saving/dirty/empty/error, маскирование секретов,
  числа как числа); поле "Папка моделей"; путь и empty state в Models; badge
  "Скачано"/"Есть в семействе" с фокусируемым тултипом; обновлённые подсказки.
- Unit-тесты в `src-tauri/src/lib.rs` на tmp-папках и чистом парсере.

### Out
- Туннель не трогаем.
- Автопередача `--model` из `selected_model` (флаг не подтверждён, REQ-002).
- `--config` в argv не добавляется: поведение запуска не меняем, пока `--help`
  живого бинаря не подтвердит флаг.
- Живой basalt-server и живой бинарь владельца: вне scope.
- Открытие папки в файловом менеджере: плагина opener нет.
- Слияние флагов в результаты `search_models`: явно не делается (те же строки
  рендерятся `ModelRow`, но badge только в каталоге `browse_models`).
- Новые UI-зависимости и `shlex`.

## Impacted domains
- `openspec/specs/basalt/spec.md` (канон): MODIFIED REQ-basalt-002, -003, -004;
  ADDED REQ-basalt-008..016; заменяются acceptance :104-106 и :124-126.
- Код: `src-tauri/src/lib.rs`, `src/App.tsx`, `src-tauri/Cargo.toml` (без новых
  зависимостей), `src-tauri/capabilities/default.json` (без изменений).
- Документация: `README.md:64`, `STATUS.md`, версия 0.2.5 в трёх файлах.

## Acceptance criteria
- [ ] Preview считает бэкенд из того же объекта `AppSettings`, что получает
      Start; `display` - полная строка с cwd, фронт рендерит verbatim.
      Проверка: unit-тест `preview_matches_launch` + ручной прогон с
      несохранёнными правками.
- [ ] Start с несохранёнными правками запускает ровно argv/cwd из preview;
      авто-рестарт повторяет их. Проверка: unit-тест `launch_config` + ручной
      прогон (готовых тестов рестарта в `mod tests` нет, lib.rs:1255).
- [ ] Состояния preview: loading при первом расчёте, ошибка invoke,
      sequence guard против устаревших ответов, предупреждение о незакрытой
      кавычке. Проверка: ручной прогон + unit-тест `used_fallback`.
- [ ] У поля exe есть file picker; ручной ввод сохранён; фильтр `.exe` только
      на Windows через `navigator.userAgent`; новых зависимостей нет.
      Проверка: ручной прогон.
- [ ] Панель конфига читает `<config_dir>/basalt_config.json` или вручную
      выбранный файл, показывает RU подписи/тултипы реестра и raw неизвестные
      листья, маскирует api-key/token/secret/password с кнопкой показа, пишет
      числа как JSON numbers и имеет состояния loading/saving/dirty/empty/error.
      Проверка: unit-тесты read/write/type-check + ручной прогон.
- [ ] Save атомарный (tmp в той же папке + rename), отказ при сбое `.bak`,
      `.bak` per canonical path (вторая папка получает свой бэкап;
      существующий `.bak` не затирается), отказ при изменении mtime/size после
      чтения, отказ на read-only файл, запись в canonical target (симлинк цел),
      права исходника сохранены, `write_basalt_config` возвращает новый stamp,
      поэтому два Save подряд проходят. Проверка: unit-тесты + read-only
      target.
- [ ] Обе команды моделей резолвят папку через один `models_dir(configured)`;
      настройка `models_dir` сохраняется; пусто = `dirs::download_dir()/basalt-models`.
      Проверка: unit-тест `scan_models_in`.
- [ ] Скан сравнивает расширение case-insensitive, поэтому файл, скачанный как
      `.GGUF`, виден. Проверка: unit-тест `scan_is_case_insensitive`.
- [ ] Вкладка Models показывает фактический путь в caption и в empty state
      ("Положите .gguf сюда"). Проверка: ручной прогон + unit-тест
      `get_models_dir`.
- [ ] Каталог помечает совпадения: по умолчанию family ("Есть в семействе"),
      exact ("Скачано") только при равенстве stem последнему сегменту repo id
      минус `.gguf`/`-GGUF`; обе стороны нормализуются (последний сегмент,
      lowercase), shard `-\d{5}-of-\d{5}` срезается; слияние до группировки;
      Download не скрывается/не отключается; группа несёт `downloaded`.
      Проверка: unit-тесты `catalog_marks_*` + ручной прогон.
- [ ] Каталог рендерится и при ошибке `models_dir`: возвращается
      `local_scan_error`, в UI видимая пометка. Проверка: unit-тест + ручной
      прогон.
- [ ] Оба списка и группы используют один компаратор: downloaded first, затем
      downloads desc (у скачанных не обнуляются), затем lowercase name asc,
      финальный tiebreak `id`/stem байтами. Проверка: unit-тест
      `model_sort_key_orders`.
- [ ] `--model C:\Models\q.gguf` сохраняет backslash; `--api-key "sk-a b"` даёт
      два токена; `""` даёт один пустой токен; незакрытая кавычка откатывается
      на `split_whitespace`; `#` не комментарий. Проверка: unit-тесты.
- [ ] Подсказки extra-args больше не содержат "без кавычек"; тултип и абзац
      говорят, что кавычки поддерживаются. Проверка: grep по `src/App.tsx`.
- [ ] Повторный Download существующего файла спрашивает "Файл уже есть,
      скачать заново?"; отказ ничего не меняет, подтверждение перезаписывает;
      ошибка финализации удаляет `.part`; выбора quant нет (всегда самый
      большой sibling, lib.rs:861-882). Проверка: unit-тесты.
- [ ] Скан рекурсивный: глубина до 4, симлинк-папки пропускаются, цикл
      невозможен. Проверка: unit-тест `scan_recurses_depth_capped_and_skips_symlink_dirs`.
- [ ] Пока последний preview pending, Start disabled (запуск с устаревшим
      display невозможен). Проверка: ручной прогон.
- [ ] Смена `models_dir` и успешный Save перезагружают список и caption Models
      без перезапуска. Проверка: ручной прогон.
- [ ] Панель конфига использует точный список ключей реестра (version,
      server.host, server.port, server.web-port, server.max-loaded-models,
      server.health-loading, models[].model, models[].alias, models[].gpu,
      models[].gpu-mode, models[].max-running, engine.max-context, engine.kv);
      остальные - raw. Проверка: ручной прогон.
- [ ] Локальные гейты зелёные: `cargo test`, `npx tsc --noEmit`,
      `npm run build`, `lint_hardcodes.py`, `check_no_emoji.py`,
      `validate_tokens.py`, `validate_contrast.py`, `validate_theme_refs.py`.

## Risks / unknowns
- Схема конфига подтверждена по публичному репозиторию, не по бинарю владельца;
  имя файла может отличаться - поэтому есть ручной выбор файла (session-only).
- Совпадение по семейству помечает несколько quant; точного списка sibling-файлов
  в HF list API нет. Ограничение видимо в тултипе, Download не блокируется.
- `std::fs::rename` на Windows не перезаписывает существующий файл; используется
  двухфазный rename через `.old` (данные не теряются, но это не атомарная
  подмена одного вызова). На POSIX - атомарный rename. Windows-ветка в CI не
  исполняется.
- `mtime` имеет грубое разрешение на некоторых ФС (FAT: шаг 2 c); в stamp
  добавлен размер, но перезапись тем же размером внутри тика не детектится.
  Hash не добавляем: задокументированный предел.
- Preview - информационная строка. Экранирование двойной кавычки в ней не
  гарантирует исполнение в конкретном shell; launch не использует shell.

## References
- src-tauri/src/lib.rs:145-147,169,179-184 (start: config, args, cwd)
- src-tauri/src/lib.rs:204-206,260-265 (restart: те же exe/dir/args)
- src-tauri/src/lib.rs:1022-1026 (resolve_basalt_launch)
- src-tauri/src/lib.rs:1028-1035 (build_basalt_args, split_whitespace at 1033)
- src-tauri/src/lib.rs:1037-1047 (load_config с диска)
- src-tauri/src/lib.rs:837-842,838-840 (download_model, models dir), :861-882 (largest sibling)
- src-tauri/src/lib.rs:866-868 (download: case-insensitive .gguf)
- src-tauri/src/lib.rs:970-975,979-994 (list_local_models, strict gguf at 987)
- src-tauri/src/lib.rs:621-639 (ModelInfo, ModelGroup), :963-967 (LocalModelInfo)
- src-tauri/src/lib.rs:649-685 (family_key, quant regex at 674)
- src-tauri/src/lib.rs:689-754 (browse_models, sort at 746,751)
- src-tauri/src/lib.rs:1016-1020 (config_path приложения)
- src-tauri/src/lib.rs:1049-1066 (save_config приложения, .bak только для битого JSON)
- src-tauri/src/lib.rs:107-111 (AppState)
- src/App.tsx:60-67 (AppSettings; поля basalt_* 61-64)
- src/App.tsx:381 (start_basalt без аргументов)
- src/App.tsx:260-265 (loadLocalModels), :446-465 (handleDownload)
- src/App.tsx:819-857 (локальный список; empty state :826)
- src/App.tsx:997-1003 (exe input), :1008 (тултип папки конфига)
- src/App.tsx:1017,1030 (config dir + dialog)
- src/App.tsx:1057,1070 ("без кавычек" hint)
- src/App.tsx:1195-1227 (ModelRow)
- src/components/ui/input.tsx:11,26-33 (label/hint/error)
- src/components/ui/tooltip.tsx:120-135 (focus/blur), src/components/ui/badge.tsx:26-29 (span)
- src-tauri/Cargo.toml:15-29 (deps; shlex нет)
- src-tauri/Cargo.lock:3730-3733 (shlex 2.0.1 транзитивно; не используем)
- src-tauri/capabilities/default.json:9 (dialog:default)
- openspec/specs/basalt/spec.md:15-24,25-36,38-44,104-106,124-126,138-141
- Public Basalt config docs: https://github.com/jesdga95/basalt/blob/main/docs/configuration/index.md

## Open Questions
1. Точное имя/расположение конфига для сборки владельца не подтверждено.
   Решение: default `<basalt_config_dir>/basalt_config.json` + ручной выбор файла
   (session-only). Живой бинарь вне scope.
2. Передавать ли `--config`? Не меняем: публичный `basalt serve --config ...`
   не подтверждён для сборки владельца; REQ-basalt-002 запрещает выдумывать.
3. Папка моделей: решено - настраиваемая `models_dir`, пусто = прежний default.
   Следование за `basalt_config_dir` не вводится.
4. Почему файл не появился у владельца: вероятная причина - регистр `.GGUF`
   (lib.rs:987 vs :867) или иной `download_dir()`. Теперь путь виден в UI, а
   скан case-insensitive; владелец не нужен для диагностики.
5. Точность сопоставления: family по умолчанию, exact только при равенстве нормализованных ключей; ограничение в тултипе.
