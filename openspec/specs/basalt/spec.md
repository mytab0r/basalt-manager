# Spec: basalt

Область: управление процессом Basalt (запуск, авто-перезапуск, аргументы,
модели, настройки). Архивировано из changes: basalt-restart-path, ui-ux-overhaul,
ux-fixes-round3 (2026-12-14), round4-basalt-parity (2026-12-15).

## Requirements

- REQ-basalt-001: Авто-перезапуск Basalt использует тот же `basalt_path` и тот же
  `basalt_config_dir` из config, что и первичный запуск (`start_basalt`).
  Значения берутся из config в момент первичного запуска, а не перечитываются
  из файла в момент рестарта. Если `basalt_path` не задан, используется дефолт
  `basalt-server`, как и при первичном запуске. Если `basalt_config_dir`
  не задан, working directory не выставляется.

- REQ-basalt-002: подсказка на вкладке Server про
  выбранную модель условная. При effective config (REQ-basalt-019) вместо
  совета добавить `--model <путь>` в extra args она говорит "Модели
  задаются в конфиге Basalt: <path>". Без effective config остаётся прежний
  текст. `--model`/`--alias` (включая формы `=`) при effective config
  отклоняются до spawn с русской ошибкой; preview показывает её в
  `role=alert`, Start disabled. Автоматическая передача `--model` не
  вводится.

- REQ-basalt-003: парсер extra args не меняется
  (пункты (а)..(ж) канона сохраняются), но структурированные поля запуска
  разрешены на основе публичной документации
  `docs/configuration/index.md:14,41,78-79`, а не живого `--help`. К
  `basalt_extra_args` добавляются `basalt_config_file`, `basalt_api_key`,
  `basalt_env_path` (REQ-basalt-019); их флаги собираются до extra args, а
  дубли из extra args вырезаются по правилам REQ-basalt-019. Прежнее
  ограничение "структурированные поля флагов до подтверждения --help не
  добавляются" снято. Подсказка про кавычки сохраняется; при effective config
  вместо совета про ручной `--model` показывается "Модели задаются в конфиге
  Basalt".

- REQ-basalt-004: `list_local_models(models_dir)`
  возвращает для каждого файла `.basalt` имя и размер. Форма:
  `LocalModelInfo { name: String, size_bytes: u64 }`; фронт-тип совпадает.
  Расширение через один хелпер case-insensitive; `.gguf` игнорируется.
  `name` - относительный путь без `.basalt` (разделитель `/`). Скан
  рекурсивный, глубина 4, симлинк-папки и не-`.basalt` пропускаются.
  Отсутствующая папка - пустой список. Empty state: "Скачанных моделей нет.
  Положите .basalt сюда: <path>. Старые .gguf игнорируются, Basalt
  использует .basalt." `selected_model` не очищается молча.

- REQ-basalt-005: Настройки не теряются молча:
  (а) dirty-индикатор в Settings показывает несохранённые изменения; сохранение
  остаётся явным, но кнопка Save в sticky bar всегда видна;
  (б) Save заблокирован до завершения загрузки настроек (settingsLoaded);
  guard гонки только этот, на фронте. (в) бэкенд save_settings guard пустой
  строки НЕ применяет: при загруженных настройках пустая строка любого поля
  пишется как есть и равна дефолту при резолве на чтении; явная очистка
  dirty-поля обязана сохранять пустую строку. `basalt_extra_args` исключением
  не является, пустая строка легальна везде при loaded=true;
  (г) если config.json не парсится как JSON: лог ошибки (eprintln), перед
  перезаписью копия в config.json.bak, пользователю событие/ошибка в UI.
  Молчаливая потеря настроек не допускается.

- REQ-basalt-006: Тема приложения следует системной при первом запуске
  (prefers-color-scheme -> data-theme) и переключается ручным toggle в шапке;
  выбор запоминается. Обе темы проходят validate_contrast.

- REQ-basalt-007: Статус Basalt различает процесс, запущенный приложением,
  и внешний процесс, отвечающий на health check (external). Формат запиннен:
  spawned `online:{secs}s`, external строго `online-ext:{secs}s`, для
  external secs=0 (started_at нет), пример строки verbatim `online-ext:0s`.
  Парсер фронта проверяет префикс `online-ext:` раньше `online:` (та же
  задача B-4.1/F-2.3). UI uptime для external не показывает (uptime
  недоступен). Для внешнего Stop недоступна с объяснением; Start при живом
  внешнем завершается ошибкой, второй процесс не спавнится.

- REQ-basalt-008: preview пересчитывается при
  изменении `basalt_path`, `basalt_config_dir`, `basalt_config_file`,
  `basalt_api_key`, `basalt_env_path`, `basalt_extra_args`. Источник истины -
  `launch_config`. `LaunchPreview { exe, dir, args, display, used_fallback,
  redacted, effective_config, ignored_manual_flags }`. `display` показывает
  префикс PATH из `basalt_env_path` (`$env:PATH="<dirs>;$env:PATH"; ...` на
  Windows, `PATH="<dirs>:$PATH" ...` на Unix; при пустом поле префикса нет),
  затем `cd "<dir>" && "<exe>" [serve] [--config <effective>] [--api-key-file <run-path>] <extra...>`;
  значения `--api-key <v>`/`--api-key=<v>` в extra args, display и args
  заменены на `[REDACTED]`, `redacted=true`. Значение `basalt_api_key` не
  попадает в args/display/ошибки; путь `--api-key-file` может быть виден.
  `ignored_manual_flags` перечисляет вырезанные ручные флаги; UI пишет
  "Ручной ключ в аргументах игнорируется, используется поле" и/или "Ручной
  --config игнорируется, используется effective config". При effective config
  и extra args с `--model`/`--model=...`/`--alias`/`--alias=...` preview
  показывает ошибку `role=alert`, Start disabled. Пустой dir - "cwd
  наследуется"; относительный exe - подпись про Windows. Пока preview
  pending, Start disabled. Ошибка invoke видна.

- REQ-basalt-009 (обзор исполняемого файла): у поля `basalt_path` есть кнопка
  обзора, открывающая file picker через уже подключённый
  `@tauri-apps/plugin-dialog` (`open({ multiple:false })`). На Windows фильтр
  `exe` включается по `navigator.userAgent` (без `plugin-os`); на Unix/macOS
  фильтр не навязывается. Ручной ввод пути сохраняется. Выбранный путь
  записывается в `basalt_path` и участвует в предпросмотре (REQ-basalt-008).
  Capability `dialog:default` уже выдана. Новых зависимостей нет.

- REQ-basalt-010: панель конфига по умолчанию
  открывает effective config (REQ-basalt-019): explicit
  `basalt_config_file`, иначе ручной `--config` из extra args, иначе
  существующий `<basalt_config_dir>/basalt_config.json`; сессионный выбор
  файла - override только панели и не меняет запуск. Панель показывает все
  ключи вендоренной схемы по блокам `version`/`server`/`engine`/`models[]`:
  208 уникальных имён и 370 путей для пустого конфига (version 1, server 43,
  engine 162, models[] 164 на индекс; при отсутствующем/пустом `models`
  шаблон `models[0]` даёт 370; N >= 1 существующих моделей = 206 + 164*N).
  По 370 путям: 15 enum-путей (9 имён), 11 anyOf-путей (8 имён), 259
  multi-type путей (245 `string|number`, 10 `boolean|string|number`, 2
  `string|integer`, 2 `string|integer|null`), 2 array пути
  (`engine.control-vector-layer-range`,
  `models[0].control-vector-layer-range`), 1 const (`version`), 7 строк без
  description. Отсутствующие ключи видны как "не задано" с возможностью
  задать значение; неизвестные raw-ключи сохраняются. У каждого ключа
  подпись и описание: RU для 30 частых (список design), иначе description
  схемы; 7 строк без description получают ровно "Описание отсутствует в
  схеме." для списка: `version`, `engine.diag-gpu-ref`,
  `engine.diag-gpu-trace`, `engine.diag-sleep-refuse`,
  `models[].diag-gpu-ref`, `models[].diag-gpu-trace`,
  `models[].diag-sleep-refuse`.
  Контрольная таблица:
  (а) `boolean` -> checkbox; `number`/`integer` -> number Input; `string` ->
  text Input; `null` (existing) -> readonly;
  (б) `enum` (без type, в т.ч. mixed values) -> Listbox с typed values; тип
  выбранного значения сохраняется (число остается числом); существующий тип
  не меняется; `const` (`version=2`) -> readonly, отсутствует -> "Задать 2";
  (в) `anyOf` -> text Input: existing number + конечное число -> number;
  existing boolean (`kv-pool`) `true`/`false` -> boolean, иначе ошибка поля;
  existing array в anyOf (9 путей: `server.image-url-host`, `image-dir`,
  `script`, `allowed-host`, `cors-origin`, `engine.gpu`, `gpu-share`,
  `models[].gpu`, `gpu-share`) -> textarea JSON-массива по правилам (д);
  absent/string -> string, кроме absent `kv-pool` `true` -> boolean true;
  (г) multi-type -> text Input: existing string -> строка; existing number ->
  конечное число (integer там, где integer), иначе inline error; existing
  boolean -> `true`/`false` -> boolean, иначе inline error; existing null ->
  readonly; absent -> строка;
  (д) `array` -> textarea JSON-массива; невалидный JSON/не массив/неверные
  типы элементов -> inline error, Save заблокирован; существующие массивы
  редактируются как JSON-массив;
  (е) нечисловое/несоответствие типу -> inline error, Save заблокирован.
  `version != 2` -> предупреждение о несовпадении с вендоренной схемой и
  подтверждение Save. `isSecretKey` по точному имени (`api-key`, `api_key`,
  `apikey`, `token`, `secret`, `password`, `passwd`); `tokenizer`,
  `tokens-file`, `fit-max-tokens` не маскируются. CLI-only `server.api-key`/
  `server.config` не в absent-списке; при наличии raw помечены "только CLI,
  в файле не работает" и предупреждение, что Basalt отвергнет неизвестный
  ключ. Сохраняются dirty, ошибки, Save, `.bak`/stamp/type-guard/readonly/
  symlink/permissions/.old (REQ-basalt-015). Панель предупреждает, что strict
  JSON не сохраняет `//`-комментарии.

- REQ-basalt-011: `models_dir` (пусто = default
  `download_dir()/basalt-models`), один resolver, `scan_models_in` с
  `.basalt`, `get_models_dir`. Caption и empty state используют `.basalt` и
  сообщение про старые `.gguf`. Смена `models_dir` применяется к Models
  после успешного Save (или загрузки настроек); до Save несохранённое
  значение не влияет; после Save caption, локальный список и каталог
  обновляются без перезапуска, badges пересчитываются. Тултип папки конфига
  не обещает поиск моделей. Кнопки "Открыть папку" нет.

- REQ-basalt-012: `browse_models` сверяет каталог
  с локальными `.basalt`. `normalize_model_key` (exact) снимает `.basalt`/
  `-basalt` и shard `-\d{5}-of-\d{5}$`, НЕ снимает quant. `family_key`
  дополнительно снимает quant-суффикс с якорем конца:
  `(?i)(?:UD-(?:IQ|Q)\d+(?:_[A-Z0-9]+)*|NVFP4(?:-DQ\d+(?:_K)?)?|DQ\d+(?:_K)?|Q\d+(?:_[A-Z0-9]+)*|MXFP8|FP8|FP4|BF16|F16|F32)$`.
  Exact - равенство нормализованных ключей локального stem и repo id; family
  - равенство `family_key`; exact перекрывает family. Badge справочный:
  Download не скрывается/не отключается. Acceptance:
  repo `Qwen4-35B-A3B-Basalt` + `Qwen4-35B-A3B-Q8_0.basalt` ->
  `family_key` = `qwen4-35b-a3b`, family badge; repo
  `jesdga/Qwen3.8-Flash-Next-Basalt` + `Qwen3.8-FN-Q8_0.basalt` ->
  `qwen3.8-fn`, документированный no badge (`FN` != `Flash-Next`);
  `Qwen3.8-FN-UD-IQ1_M.basalt` -> `qwen3.8-fn`; также снимаются `Q4_0`,
  `Q6_K`, `UD-Q4_K_XL`, `NVFP4`, `NVFP4-DQ6_K`, `DQ8`; `Qwen3.8-FN-NVFP4-DQ8` -> `qwen3.8-fn`. Ложных exact нет.
  `ModelGroup.downloaded`, `ModelInfo.downloaded`/`local_file` сохраняются
  (`local_file` = имя с `.basalt`).

- REQ-basalt-013 (детерминированная сортировка): оба списка моделей и группы
  каталога сортируются ОДНИМ компаратором
  `model_sort_key(downloaded, downloads, name, id)`:
  1) downloaded=true раньше; 2) больше downloads раньше (у скачанных записей
  downloads не обнуляются); 3) имя asc без учёта регистра; 4) финальный
  tiebreak - `id` (каталог) / исходный stem байтами (локальный список). Для
  локального списка downloaded=true, downloads=0, поэтому порядок - имя asc,
  ничьи разрешает stem байтами. Скачанные записи между собой идут по downloads
  desc, затем по имени asc. Группы сортируются тем же ключом по агрегату
  (downloaded, сумма downloads, family). Порядок бэкенда - единственный;
  фронт не пересортировывает.

- REQ-basalt-014 (деградация каталога при ошибке папки моделей): если
  `models_dir(configured)` вернул Err ИЛИ сам скан `scan_models_in` вернул Err
  (любая ошибка, включая отсутствие прав на существующую папку),
  `browse_models` НЕ падает: возвращает
  `CatalogResponse { groups, local_scan_error: Some(msg) }` без слияния.
  Вкладка Models показывает видимую пометку "Локальные файлы не проверены:
  <msg>" (`role=status`) и рендерит каталог; badge отсутствуют. Если папка
  просто отсутствует (валидный путь), это не ошибка: локальный список пуст,
  `local_scan_error=None`.

- REQ-basalt-015 (безопасная запись конфига Basalt):
  `read_basalt_config(path)` возвращает `{ path, value, stamp: { mtime_ms,
  size } }`. Цель записи - `canonicalize(path)`: симлинк не заменяется обычным
  файлом, `.bak` и `.tmp` создаются в папке цели. Если `path` отсутствует, но
  рядом лежит `<path>.old[.<unix_secs>]` (остаток Windows two-phase), при
  чтении самый новый `.old` восстанавливается в `path` (`rename`) и чтение
  продолжается. `write_basalt_config(path, value, stamp)` возвращает новый
  `ConfigStamp` (фронт обновляет им состояние):
  (а) перед записью повторно читает файл; если `(mtime_ms, size)` отличается от
  `stamp` -> отказ "Конфиг изменился на диске, перечитайте его", записи нет.
  Известный предел: FAT хранит mtime с шагом 2 c, поэтому перезапись тем же
  размером внутри тика guard не ловит; content hash не добавляется;
  (б) проверяет, что тип каждого листового значения (string/number/bool/null)
  совпадает с исходным; число, пришедшее строкой, отклоняется;
  (в) `metadata.permissions().readonly()` цели -> отказ "Файл только для
  чтения: <path>", записи нет. Проверяется файл, а не папка: read-only папка
  проявляется ошибкой создания `.tmp`;
  (г) `.bak` создаётся per canonical path: `HashSet<PathBuf>` в `AppState`, а
  не один флаг на сессию; первая запись для каждого пути создаёт
  `<canonical>.bak`, существующий `.bak` НЕ перезаписывается (создаётся
  `<canonical>.<unix_secs>.bak`); сбой копирования -> отказ записи;
  (д) запись атомарная: pretty-JSON в `<canonical>.tmp` в той же папке,
  `sync_all`; permissions исходного файла копируются на `.tmp` до rename
  (файл 0600 остаётся 0600);
  (е) POSIX: `rename(tmp, canonical)` заменяет цель. На Windows `rename` не
  перезаписывает существующий файл: `rename(canonical, <canonical>.old.<secs>)`
  (уникальное имя - старый `.old` не блокирует Save) -> `rename(tmp, canonical)`
  -> удалить `.old` best-effort (ошибка удаления не валит Save). При ошибке
  второго шага `.old` возвращается на место; при сбое восстановления файл
  остаётся в `.old` и восстанавливается при следующем чтении;
  (ж) ошибки содержат путь, но не содержимое файла; исходный файл при любой
  ошибке остаётся валидным.

- REQ-basalt-016: скачивание не выбирает файл
  автоматически. `list_model_files(model_id)` возвращает все `.basalt`
  siblings (`ModelFile { rfilename, size_bytes }`); size-less entries имеют
  `size_bytes=0` и сортируются в конце (дальше `rfilename` asc). Ошибки сети/
  non-2xx/parse -> Err. UI после Download показывает выбор файла с размерами;
  Download disabled до выбора; пустой список - "В репозитории нет .basalt
  файлов". Ответ списка применяется только если выбранный репозиторий не
  сменился (sequence ref). Панель выбора: `role="radiogroup"
  aria-label="Файл модели"`, roving tabindex, стрелки/Home/End, Enter
  выбирает; кнопка "Закрыть" видна во всех состояниях (loading/error/пустой
  список/файлы); Escape закрывает picker в любом состоянии и возвращает фокус
  на Download строки.
  Порядок валидации:
  - до сети: `validate_model_id`: `^[A-Za-z0-9][A-Za-z0-9._-]{0,95}/[A-Za-z0-9][A-Za-z0-9._-]{0,95}$`,
    без подстроки `..`; URL из сегментов percent-encoded после валидации;
    `validate_rfilename_syntax`: относительный POSIX путь, сегменты
    `[A-Za-z0-9._()+ -]+`, без `.`/`..`/пустых сегментов, без `\`, не
    начинается с `/`, без буквы диска, без control chars, длина <= 512,
    `.basalt` ci;
  - после получения списка siblings, до старта скачивания:
    `validate_rfilename(rfilename, siblings)` - точное совпадение с sibling
    (включая подпапки).
  Локальное имя = basename без путей. Если `<models_dir>/<basename>`
  существует и `overwrite=false` -> Err с путём существующего файла; при
  коллизии двух sibling с одинаковым basename второй также отклоняется без
  overwrite. Скачивание без resume и без отмены активного скачивания: повтор
  после обрыва начинает заново; `.part` удаляется при ошибке потока (при
  закрытии/убийстве процесса `.part` может остаться). Финализация: если dest существует,
  rename dest -> `<dest>.old.<nanos>` (сбой -> dest не тронут, Err); rename
  `.part` -> dest (сбой -> восстановить `.old` в dest, Err с путём old);
  успех -> удалить old best-effort. Перед сканом и скачиванием
  `recover_old_downloads(models_dir)` обходит каталог (рекурсивно, глубина
  4): для каждого `<base>.old.<digits>` если dest отсутствует -> восстанавливает
  самый новый old в dest (остальные old того же dest удаляет), если dest
  существует -> удаляет old best-effort. Прогресс `file_name` = basename.

- REQ-basalt-017: единое расширение `.basalt` (case-insensitive). Backend
  использует `MODEL_EXT`, `is_model_ext`, `strip_model_ext` во всех местах:
  скан, family/badge, список файлов, скачивание, `local_file`. Frontend
  использует один `modelStem`. Продуктовый UI, README и feature-map не
  называют `.gguf` форматом Basalt. Тексты: "Положите .basalt сюда";
  "старые .gguf игнорируются, Basalt использует .basalt"; тултип папки
  моделей ".basalt". `selected_model` не очищается молча.

- REQ-basalt-018: каталог и поиск Basalt в HuggingFace. `browse_models`
  запрашивает `models?filter=basalt&sort=downloads&direction=-1&limit=...`,
  `search_models` - `search=<q>&filter=basalt...`; записи без тега `basalt`
  отбрасываются; `pipeline_tag` не требуется. Ответы разбираются чистым
  `parse_hf_models_response(status, body)`: non-2xx/invalid JSON -> Err (не
  пустой каталог). `list_model_files` использует `?blobs=true`,
  `parse_model_files_response(status, body)` (non-2xx/invalid JSON -> Err,
  затем `basalt_files_from_siblings`: только `.basalt`, size-less 0 в конце),
  ошибки -> Err. `model_id` валидируется до URL (REQ-basalt-016).

- REQ-basalt-019: запуск Basalt вместо `start-basalt.ps1`:
  (а) effective config: `basalt_config_file` (explicit) если непуст; иначе
  ручной `--config <value>`/`--config=<value>` из extra args (manual; default
  НЕ подставляется; manual побеждает default, но не explicit); иначе
  `<basalt_config_dir>/basalt_config.json` если существует (fs check); иначе
  None;
  (б) `basalt_api_key` непуст: всегда `--api-key-file
  <config_dir>/basalt-manager/run/api-key.<pid>`, каталог config 0700 (Unix),
  каталог run 0700 (Unix), файл пишется атомарно через tmp с 0600 (Unix) +
  sync + rename + set_permissions 0600; ручные `--api-key`, `--api-key=`,
  `--api-key-file`, `--api-key-file=` и их значения вырезаются из tokens,
  UI/preview предупреждают "ручной ключ в аргументах игнорируется,
  используется поле"; при пустом поле ручной `--api-key` остаётся, его
  значение добавляется в secrets для redaction; значение поля никогда не в
  argv;
  (в) strip ручных флагов по токенам ПОСЛЕ `parse_extra_args` (кавычки
  сняты; значение с пробелами в кавычках = один токен): при explicit config
  `--config` + следующий токен (только если есть и не начинается с `-`) или
  `--config=...`; при want_key то же для `--api-key`, `--api-key=`,
  `--api-key-file`, `--api-key-file=`; trailing флаг без значения вырезается
  и отмечается в `ignored_manual_flags`; следующий токен с `-` не съедается;
  manual config при отсутствии explicit не вырезается, его значение идет в
  effective_config_file;
  (г) `basalt_env_path` (разделитель ОС) через
  `merge_env_path(existing, configured, sep)`: configured trim/пусто -> None;
  иначе split по sep (trim, drop empty) + existing через
  `std::env::split_paths`, ручная склейка через sep (без join_paths);
  применяется к start и restart, `cmd.env("PATH", ...)` только при Some;
  (д) argv: структурный `serve` добавляется при effective_config (любой
  источник) или want_key; ведущий `serve` из extra tokens стрипается ТОЛЬКО
  если `serve` добавлен структурно; в legacy (нет effective config и нет
  want_key) пользовательский `serve` остается на месте. Итог:
  `[serve]? + [--config explicit|default]? + [--api-key-file path]? +
  extra_tokens_after_strip`; при manual config структурный `--config` не
  добавляется; ведущий `serve` не дублируется; парсер extra args не меняется;
  (е) cwd = `basalt_config_dir`; при effective config extra args с `--model`,
  `--model=...`, `--alias`, `--alias=...` отклоняются до spawn русской
  ошибкой; preview показывает ошибку и Start disabled; подсказка Server:
  "Модели задаются в конфиге Basalt: <path>";
  (ж) preview, start и авто-рестарт используют один argv/cwd/PATH/файл
  ключа; cleanup файла: Stop, spawn error, supervisor exhaustion, tray quit;
  setup удаляет stale `run/api-key.<pid>` только если mtime > 24ч, pid !=
  текущего и pid не жив (живой второй экземпляр не трогается); `save_config`
  на Unix пишет tmp 0600 + sync + rename + set_permissions 0600 (ошибка
  chmod = ошибка записи), config.json и tmp 0600 ВСЕГДА (независимо от
  ключа), каталоги config и run 0700 (Unix, best-effort set_permissions и на
  существующий).
  Тесты dedupe: `--config`, `--config=`, `--api-key`, `--api-key=`,
  `--api-key-file`, `--api-key-file=`, ведущий `serve`, хвостовой
  `--config`; `legacy_serve_preserved`; значения с пробелом в кавычках.

- REQ-basalt-020: логи процессов. Ring buffer 2000 строк
  `LogLine { seq, source: "basalt"|"ssh", stream: "stdout"|"stderr", text }`;
  seq монотонен, clear не сбрасывает; старые вытесняются. Собираются
  stdout+stderr обоих процессов (Stdio::piped); stderr дополнительно
  eprintln, stdout только буфер. `get_logs(since_seq)` -> строки `seq > since`
  (все при None) по возрастанию; `clear_logs` чистит buffer.
  Redaction: существующий regex + литерал секрета (только длина >=6) + его
  percent-encoded формы (`urlencoding::encode(secret)` и вариант с `+`
  вместо `%20`, тоже >=6) + маскирование `--api-key <v>`, `--api-key=<v>`,
  `--api-key-file <path>`, `--api-key-file=<path>` -> `[REDACTED]`. Секреты
  хранятся в разделяемом `Arc<RwLock<Vec<String>>>` в `AppState`, drain
  читает актуальное состояние; список = непустой `basalt_api_key` + значение
  ручного `--api-key` из extra args (если есть оба - оба тоже маскируются);
  обновляется перед spawn/restart, в `save_settings`, очищается при Stop.
  Секрет не в eprintln/buffer/preview/ошибках. UI Server: панель "Логи",
  `role="region" aria-label="Лог процессов" aria-live="off"`, моноширинный,
  ограниченная высота, строки `[source/stream] text`, polling 1с, автоскролл
  вниз только если пользователь внизу, кнопки "Копировать"/"Очистить" с
  `aria-label`, empty "Логов пока нет", порядок = seq.

- REQ-basalt-021: полное покрытие схемы. В репозиторий вендорится
  `src/data/basalt_config.schema.json` (sha256
  `918f75c04c4b34e5d9c2306328db52c19a825fdaa6170cdd76a618ae6641863f`).
  Резолвер обрабатывает `$ref`/`$defs`, `allOf`, `enum` без `type`, `anyOf`,
  `const`, `$ref` в `items`. `schemaFields()` для пустого/отсутствующего
  `models` дает 370 путей (шаблон `models[0]`) и 208 уникальных имён с
  раскладкой `version` 1, `server` 43, `engine` 162, `models[]` 164; для
  N >= 1 существующих моделей 206 + 164*N. По 370 путям скрипт проверяет:
  15 enum-путей / 9 имён, 11 anyOf-путей / 8 имён, 259 multi-type путей
  (245 `string|number`, 10 `boolean|string|number`, 2 `string|integer`, 2
  `string|integer|null`), 2 array пути (`engine.control-vector-layer-range`,
  `models[0].control-vector-layer-range`), 1 const, 7 разрешённых строк без
  description, 30 RU_HINTS. Панель рендерит все, кнопка "Показать все (370)";
  контролы по таблице REQ-basalt-010.
  `scripts/check_basalt_schema.mjs` проверяет 208 имён, 370 строк,
  раскладку 1/43/162/164, 15/9, 11/8, 259/(245,10,2,2), 2, список 7,
  30 RU_HINTS; печатает `OK 208 names / 370 rows`.

## Acceptance examples

- Given задан кастомный `basalt_path=/opt/basalt/bin/server` и `basalt_config_dir=/opt/basalt/cfg`,
  первичный запуск успешен, затем процесс Basalt завершается с ошибкой (не ручной стоп).
  When запускается авто-перезапуск.
  Then спавнится `/opt/basalt/bin/server` с working directory `/opt/basalt/cfg`,
  а не `basalt-server` из PATH.

- Given `basalt_path` не задан.
  When первичный запуск и последующий авто-перезапуск происходят.
  Then оба запускают `basalt-server` из PATH (поведение без изменений).

- Given пользователь остановил Basalt вручную (`manually_stopped`).
  When процесс завершается.
  Then авто-перезапуск не происходит независимо от значений пути.

- Given пользователь открыл Settings и в поле дополнительных аргументов ввёл
  `--ctx-size 8192 --threads 8`.
  When нажимает Start.
  Then fake-exe stub (скрипт пишет argv в файл) получает оба флага; после
  краша авто-рестарт получает те же аргументы. При пустом поле аргументов
  нет. Живой basalt-server для проверки не требуется.

- Given selected_model задан.
  When открывается вкладка Server.
  Then видна выбранная модель и подсказка про ручной `--model` в extra-args;
  автоматически `--model` в args отсутствует до gate#1.

- Given процесс Basalt упал после запуска с extra-args (не ручной стоп).
  When запускается авто-рестарт.
  Then рестарт получает те же extra-args.

- Given скачана модель размером N байт.
  When открывается вкладка Models.
  Then секция наверху, рядом с именем показан размер KB/MB/GB.

- Given config.json испорчен (не JSON), пользователь сохраняет настройки.
  Then config.json.bak содержит прежние байты, ошибка видна в UI (event/тост),
  новый config.json валиден.

- Given пользователь нажал Save сразу после открытия Settings до загрузки.
  Then кнопка заблокирована (settingsLoaded=false), в save_settings гонка
  не уходит.

- Given после загрузки пользователь очистил поле basalt_path (dirty) и нажал Save.
  Then в config.json записана пустая строка по этому ключу; при следующем
  чтении resolve_basalt_launch подставляет дефолтный путь.

- Given basalt-server запущен извне и отвечает на health.
  When открывается вкладка Server.
  Then строка статуса verbatim `online-ext:0s`, карточка помечена external,
  uptime не показан, кнопки Stop нет/она disabled с подсказкой; Start
  завершается понятной ошибкой без второго процесса.

- Given ОС в тёмной теме и нет сохранённого выбора.
  When приложение стартует.
  Then применена тёмная тема; toggle в шапке переключает и запоминает выбор.

- Given `basalt_path="/opt/basalt"`, `basalt_config_dir="/cfg"`,
  `basalt_extra_args="--api-key \"sk-a b\""`, правки НЕ сохранены.
  When пользователь меняет любое из трёх полей.
  Then preview показывает `cd "/cfg" && "/opt/basalt" --api-key "sk-a b"`,
  подпись "путь конфига не передаётся как --config"; Start запускает ровно
  `["--api-key", "sk-a b"]` с cwd `/cfg`.

- Given `basalt_path` пуст.
  When открывается preview.
  Then exe - `basalt-server` (fallback), совпадает с фактическим запуском.

- Given `basalt_config_dir` пуст.
  When открывается preview.
  Then строка без `cd`, подпись "cwd наследуется".

- Given exe относительный (`./basalt`) и `basalt_config_dir` задан.
  When открывается preview.
  Then видна подпись, что на Windows относительный exe резолвится от cwd
  приложения, а не от папки конфига.

- Given пользователь быстро меняет поле, и ответ старого invoke приходит
  позже нового.
  When новый ответ уже применён.
  Then старый ответ игнорируется (sequence guard), строка не откатывается.

- Given пользователь печатает в `basalt_extra_args`, debounce ещё не истёк, и
  последний preview pending.
  When пользователь нажимает Start.
  Then Start disabled (подпись "Предпросмотр обновляется..."), запуск с
  устаревшим display невозможен; после прихода ответа Start снова активен.

- Given пользователь нажимает кнопку обзора у exe.
  When выбирает файл в file picker.
  Then `basalt_path` заполняется выбранным путём, ручной ввод доступен.

- Given `basalt_config_dir="/cfg"` и `/cfg/basalt_config.json` валиден с
  `version`, `server.port`, `models[0].model`, `engine.kv`, `custom.key`.
  When открывается панель.
  Then видны RU подписи для ключей реестра (`version`, `server.port`,
  `models[0].model`, `engine.kv`), `custom.key` как raw; правка `server.port`
  на 9090 и Save пишут число 9090 (не "9090"),
  `/cfg/basalt_config.json.bak` содержит исходные байты.

- Given в файле `server.api-key="sk-abcdef123456"`.
  When открывается панель.
  Then значение показано как `sk-...3456` с кнопкой "Показать"; после нажатия
  видно полностью; содержимое не попало в лог.

- Given панель уже писала `/cfg/basalt_config.json` в этой сессии, затем
  пользователь выбрал `/other/basalt_config.json`.
  When сохраняет второй файл.
  Then у второго файла свой `.bak`; первый `.bak` не изменён.

- Given `<path>.bak` уже существует до первой записи в сессии.
  When пользователь сохраняет.
  Then старый `.bak` не перезаписан; создан `<path>.<unix_secs>.bak`.

- Given файл изменил basalt-server после чтения (mtime/size другие).
  When пользователь нажимает Save.
  Then запись отклонена с "Конфиг изменился на диске, перечитайте его";
  файл на диске не изменён.

- Given поле, исходно числовое, отправлено строкой (баг фронта).
  When вызывается `write_basalt_config`.
  Then запись отклонена проверкой типов; файл не изменён.

- Given целевой файл read-only (атрибут файла; read-only папка даёт ошибку
  создания `.tmp`) или копирование `.bak` падает.
  When пользователь нажимает Save.
  Then запись не выполнена, ошибка видна, исходный файл валиден.

- Given конфиг прочитан (stamp S0) и пользователь дважды жмёт Save без правок.
  When второй Save отправляет stamp, возвращённый первым.
  Then оба Save проходят; отказа "Конфиг изменился на диске" нет.

- Given путь конфига - симлинк на `/real/cfg.json`.
  When пользователь сохраняет.
  Then запись и `.bak` идут в `/real/`, симлинк цел; при ошибке canonicalize
  видна понятная ошибка, записи нет.

- Given целевой файл имел права 0600.
  When Save проходит.
  Then итоговый файл остаётся 0600 (permissions скопированы на `.tmp`).

- Given на Windows остался `<path>.old.1700000000`, а `<path>` отсутствует
  (сбой между двумя rename).
  When `read_basalt_config` читает путь.
  Then `.old` восстановлен в `<path>`, чтение продолжается; новый Save не
  блокируется существующим `.old` (уникальное имя).

- Given `models_dir` не задан.
  When `get_models_dir(None)` / `download_model` / `list_local_models`.
  Then путь - `dirs::download_dir()/basalt-models`.

- Given папка моделей содержит `M.basalt`, `X.BASALT`, `old.gguf`.
  When `list_local_models` / вкладка Models.
  Then возвращены `M`, `X`; `old.gguf` не показан; empty state говорит
  "старые .gguf игнорируются, Basalt использует .basalt"; `selected_model`
  не изменён.

- Given открывается каталог HF.
  When `browse_models`/`search_models`.
  Then URL содержит `filter=basalt`; ответ без тега `basalt` отфильтрован;
  fixture 404/non-2xx/invalid JSON -> Err, не пустой список.

- Given `parse_hf_models_response(404, ...)` / invalid JSON и
  `parse_model_files_response(404/500, ...)` / invalid JSON.
  When вызываются.
  Then Err с понятным текстом; 200 valid fixtures возвращают данные.

- Given многофайловый репозиторий `jesdga/Qwen3.8-Flash-Next-Basalt`.
  When пользователь нажимает Download.
  Then показан список 11 `.basalt` файлов с размерами; size-less записи с
  `size_bytes=0` в конце; Download disabled до выбора; быстрый клик по
  другой строке игнорирует старый ответ (requestSeq); скачивание не началось;
  панель `role="radiogroup"`, стрелки/Home/End/Enter/Escape, фокус
  возвращается на Download.

- Given выбран `Qwen3.8-FN-Q8_0.basalt`.
  When "Скачать выбранный".
  Then локальный файл `<models_dir>/Qwen3.8-FN-Q8_0.basalt`, в списке имя
  `Qwen3.8-FN-Q8_0`, badge пересчитан после success.

- Given `rfilename` = `/x.basalt`, `C:/x.basalt`, `C:x.basalt`,
  `\\x.basalt`, `sub\\x.basalt`, `../x.basalt`, `a/./b.basalt`,
  `a//b.basalt`, control chars, длина >512, пустой или `x.gguf`.
  When `download_model`.
  Then Err до сети, файл не создан. `sub/x.basalt` принимается только если
  точно есть в siblings; локальное имя `x.basalt`.

- Given `model_id` = `../x`, `a?b/c`, `a#b/c`, `a/b/c`, `/a`, `a/`, `a//b`,
  `a\\b`, `%2e%2e/x`, `-a/b`.
  When `list_model_files`/`download_model`.
  Then Err до URL. `ok/repo`, `org/model.v1_test` проходят.

- Given два sibling `sub/x.basalt` и `other/x.basalt`, первый уже скачан.
  When скачивается второй без overwrite.
  Then Err с путём существующего `<models_dir>/x.basalt`; файл не изменён.
  С `overwrite=true`: dest -> `.old.<nanos>`, part -> dest, old удаляется;
  ошибка второго rename восстанавливает old; ошибка первого не трогает dest.

- Given между двумя rename остался `<dest>.old.<nanos>` без dest.
  When следующий download/скан.
  Then `recover_old_downloads(models_dir)` восстанавливает самый новый old в
  dest; если dest уже существует, old удаляется; вложенные каталоги
  обрабатываются; несколько old одного dest -> восстанавливается newest,
  остальные удаляются.

- Given `basalt_config_dir=D:\Claude\basalt`, там есть
  `basalt_config.json`, `basalt_config_file` пуст, ручного `--config` нет.
  When Start.
  Then effective = default файл; argv `serve --config
  D:\Claude\basalt\basalt_config.json`; preview совпадает.

- Given `basalt_config_file` пуст, `basalt_config_dir` с `basalt_config.json`,
  в extra args `serve --config other.json --port 1`.
  When Start.
  Then manual config побеждает default: default НЕ подставляется, argv
  `serve --config other.json --port 1`; ведущий serve не теряется/не
  дублируется.

- Given `basalt_config_file=explicit.json`, extra `--config "other file.json"`.
  When Start.
  Then manual `--config` и значение с пробелом вырезаны, `ignored_manual_flags`
  содержит флаг; argv использует explicit.json.

- Given legacy: `basalt_config_file` пуст, ключа нет, `<dir>/basalt_config.json`
  отсутствует, extra `serve --port 8080`.
  When Start.
  Then argv `serve --port 8080` (serve сохранён).

- Given effective config задан, extra `--model=foo` или `--alias foo`.
  When preview/Start.
  Then preview error `role=alert`, Start disabled; start возвращает русскую
  ошибку; процесс не спавнится.

- Given `basalt_api_key=<secret>`, extra `--api-key "old key" --api-key-file
  old.txt --port 8080`.
  When preview/Start.
  Then ручные флаги и значения (включая пробел в кавычках) вырезаны,
  `ignored_manual_flags` их содержит, предупреждение UI; argv содержит
  `serve --config ... --api-key-file <run>/api-key.<pid> --port 8080`;
  `<secret>` не в argv/display/логах.

- Given `basalt_api_key` пуст, extra `--api-key "sk-secret123"`.
  When preview/Start.
  Then ручной флаг остаётся в argv; display/args маскируют `[REDACTED]`;
  значение в secrets; строка 1 без ключа; строка 2 с percent-encoded ключом
  маскируется; короткий секрет <6 не ломает лог.

- Given `basalt_env_path=C:\basalt\.venv\Lib\site-packages\nvidia\cu13\bin\x86_64` и прочие поля.
  When Start и авто-рестарт.
  Then PATH начинается с каталога и `;` (Windows)/`:` (Unix) + inherited;
  при пустом поле PATH не меняется; preview показывает PATH-префикс;
  несуществующий каталог из `basalt_env_path` (кроме `%VAR%`) до spawn
  даёт русскую ошибку с примером пути; выбор папки кнопкой и запись-предок
  в `basalt_env_path` резолвятся в найденный `nvidia\cu13\bin\x86_64`
  (basalt, .venv, site-packages, nvidia, cu13, bin, x86_64), приоритет
  каталогу с обеими DLL `cublas64_13.dll` и `cublasLt64_13.dll`; UI пишет «Найдено: ...» или предупреждение;
  pure `merge_env_path` проверена с `;`
  и `:` на Linux.

- Given на Windows `basalt_env_path` указывает на существующий каталог без
  `cublas64_13.dll` или `cublasLt64_13.dll`.
  When Start.
  Then ошибка до spawn с именами недостающих DLL и примером правильного пути, процесс не запускается.

- Given в логах/настройках/комментарии есть API-ключ.
  When пользователь нажал «Багрепорт» -> «Отправить багрепорт».
  Then секрет заменён на `[REDACTED]`; при доступном `gh`/GitHub-токене
  создаётся issue в `mytab0r/basalt-manager` с логами, настройками и
  статусами, иначе сохраняется JSON в `<config>/basalt-manager/bugreports/`,
  полный markdown копируется в буфер и открывается prefilled `issues/new`
  (URL <= 7000 байт).

- Given ошибка Start Basalt/туннеля или события `basalt-crashed`,
  `basalt-restart-failed`, `tunnel-restart-failed`.
  When срабатывает триггер.
  Then в фоне собирается и отправляется отчёт тем же `create_issue_remote`
  (gh, иначе REST API с токеном из env/`gh auth token`/`git credential fill`),
  без браузера и диалогов; при неудаче тихо сохраняется локальный JSON;
  gate не даёт параллельных отчётов и повторяет не чаще 1 раза в час на ключ
  триггера и 120с глобально.

- Given Stop, spawn error, supervisor exhaustion или tray quit.
  When процесс завершается.
  Then `run/api-key.<pid>` очищается; setup удаляет только stale >24ч с
  неживым чужим pid; живой второй экземпляр не тронут.

- Given на Unix config.json (с ключом и без ключа).
  When save_config.
  Then tmp пишется с 0600, sync+rename, config.json ВСЕГДА 0600, каталоги
  config и run 0700, run/api-key.<pid> 0600; ошибка chmod = ошибка записи.

- Given логи обоих процессов пишут в stdout и stderr.
  When открыта вкладка Server.
  Then панель "Логи" (`role="region" aria-label="Лог процессов"
  aria-live="off"`) показывает строки с метками, seq возрастает, ring 2000
  вытесняет старые, clear не сбрасывает seq; копирование/очистка/автоскролл
  работают; `save_settings` меняет secrets на лету.

- Given пустой конфиг Basalt.
  When открывается панель.
  Then `schemaFields()` = 370 путей: 1/43/162/164; 15 enum-путей (Listbox),
  11 anyOf-путей (text), 259 multi-type (text, правила типа), 2 array
  (textarea JSON), version readonly; 7 строк показывают "Описание
  отсутствует в схеме."; кнопка "Показать все (370)"; RU_HINTS 30.

- Given `models: []` и задается `models[0].model="m.basalt"`.
  When Save.
  Then массив с одним entry; append строки в `models` -> Err; смена типа
  существующего `models[0].model` -> Err; append в другой массив с неверным
  типом -> Err.

- Given `version: 3`.
  When панель и Save.
  Then предупреждение о несовпадении со схемой 2 и требуемое подтверждение;
  без подтверждения записи нет.

- Given конфиг содержит raw `server.api-key`.
  Then не в absent-списке, "только CLI, в файле не работает", предупреждение
  о неизвестном ключе; значение маскируется.

- Given repo `Qwen4-35B-A3B-Basalt` + `Qwen4-35B-A3B-Q8_0.basalt`.
  Then family badge (`qwen4-35b-a3b`). Given
  `jesdga/Qwen3.8-Flash-Next-Basalt` + `Qwen3.8-FN-Q8_0.basalt` ->
  `qwen3.8-fn`, no badge документирован; `Qwen3.8-FN-UD-IQ1_M.basalt` ->
  `qwen3.8-fn`.

- Given скачивание прервалось на 100 GB.
  When повтор.
  Then с нуля (resume и отмена не реализованы), при ошибке потока `.part` удалён; старый dest не потерян.


- Given `basalt_extra_args="--api-key \"sk-...\" --threads 8"`.
  Then argv `["--api-key", "sk-...", "--threads", "8"]`.

- Given `basalt_extra_args="--model C:\Models\q.gguf"`.
  Then argv `["--model", "C:\Models\q.gguf"]`; backslash сохранён.

- Given `basalt_extra_args="--x \"#not-a-comment\""`.
  Then argv `["--x", "#not-a-comment"]`; `#` не начинает комментарий.

- Given `basalt_extra_args="--x 'literal'"`.
  Then argv `["--x", "'literal'"]`; одинарная кавычка обычна и сохраняется.

- Given `basalt_extra_args="--x \"\""`.
  Then argv `["--x", ""]`.

- Given `basalt_extra_args="--model \"C:\My Models\q.gguf"` (нет закрывающей).
  Then применяется `split_whitespace`, `used_fallback=true`, UI показывает
  предупреждение, запуск не блокирован.

## History

- 2026-12-14: слито из changes/basalt-restart-path (REQ-basalt-001) и
  changes/ui-ux-overhaul (REQ-basalt-002..007).
- 2026-12-14: слито из changes/ux-fixes-round3 (MODIFIED REQ-basalt-002..004,
  ADDED REQ-basalt-008..016; заменены acceptance-примеры про пустой empty
  state без пути и про split_whitespace).
- 2026-12-15: слито из changes/round4-basalt-parity (MODIFIED REQ-basalt-002, 003,
  004, 008, 010, 011, 012, 016; ADDED REQ-basalt-017..021; заменены
  acceptance-примеры про .gguf, quant-sibling и запрет структурированных полей).