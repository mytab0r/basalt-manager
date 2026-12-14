# Spec: basalt

Область: управление процессом Basalt (запуск, авто-перезапуск, аргументы,
модели, настройки). Архивировано из changes: basalt-restart-path, ui-ux-overhaul,
ux-fixes-round3 (2026-12-14).

## Requirements

- REQ-basalt-001: Авто-перезапуск Basalt использует тот же `basalt_path` и тот же
  `basalt_config_dir` из config, что и первичный запуск (`start_basalt`).
  Значения берутся из config в момент первичного запуска, а не перечитываются
  из файла в момент рестарта. Если `basalt_path` не задан, используется дефолт
  `basalt-server`, как и при первичном запуске. Если `basalt_config_dir`
  не задан, working directory не выставляется.

- REQ-basalt-002: Флаг `--model` автоматически НЕ передаётся (имя флага не
  подтверждено живым `--help`, см. канон). На вкладке Server показывается
  выбранная модель (`selected_model` из config) и подсказка добавить
  `--model <путь>` вручную в поле дополнительных аргументов, если сборка его
  принимает. Предложение канона о том, что подсказка содержит ограничение
  «без кавычек; значения с пробелами не поддерживаются», УДАЛЕНО: токенизация
  extra-args описана в REQ-basalt-003, кавычки поддерживаются. Если gate#1
  подтвердит флаг, авто-передача добавляется follow-up change в оба спавна.

- REQ-basalt-003: Поле "Дополнительные аргументы запуска"
  (`basalt_extra_args`) передаётся процессу при первичном запуске и авто-рестарте.
  Токенизация - собственный парсер (не `shlex`, не `split_whitespace`):
  (а) ввод делится по ASCII-пробелам вне двойных кавычек;
  (б) двойные кавычки группируют значение с пробелами и в argv не попадают;
  (в) `""` даёт один пустой токен; соседние кавычки и текст склеиваются в один
  токен (`a"b c"` -> `ab c`);
  (г) backslash и `#` НЕ специальны: `--model C:\Models\q.gguf` сохраняет
  обратные слэши, `#` не начинает комментарий; одинарная кавычка обычна;
  (д) несколько пробелов не дают пустых токенов; пустая строка = аргументов нет;
  (е) незакрытая двойная кавычка -> прежний `split_whitespace` (запуск не
  блокируется), `LaunchPreview.used_fallback=true`, UI показывает предупреждение
  "Кавычки не закрыты: параметры разобраны без учёта кавычек";
  (ж) живой предпросмотр (REQ-basalt-008) показывает фактические токены.
  Подсказка в UI сообщает, что кавычки поддерживаются, и даёт пример
  `--api-key "sk-..."`. Семантика остальных токенов зависит от сборки Basalt и
  не выдумывается.

- REQ-basalt-004: Команда
  `list_local_models(models_dir: Option<String>)` возвращает для каждого файла
  `.gguf` имя и размер в байтах. Форма запиннена:
  `LocalModelInfo { name: String, size_bytes: u64 }`; фронт-тип
  `{name: string, size_bytes: number}` совпадает дословно. `name` - stem для
  файла верхнего уровня и путь относительно корня без `.gguf` (разделитель
  `/`) для вложенного; слияние каталога сравнивает `Path::file_stem`, а не
  `name`. Папка резолвится helper-ом `models_dir(configured)`
  (REQ-basalt-011). Расширение сравнивается case-insensitive
  (`gguf`/`GGUF`/`Gguf`), поэтому файл, скачанный приложением как `.GGUF`,
  виден. Скан рекурсивный, глубина до 4, симлинк-папки и не-GGUF файлы
  пропускаются (REQ-basalt-011). Отсутствующая папка -> пустой список (не
  ошибка). Если `dirs::download_dir()` недоступен и `models_dir` не задан ->
  ошибка, а не молчаливый пустой список. Секция "Скачанные модели" во вкладке
  Models видна всегда первой; при пустом списке показывается empty state с
  фактическим путём (REQ-basalt-011).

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

- REQ-basalt-008 (предпросмотр команды запуска): во вкладке Settings есть
  read-only строка предпросмотра, пересчитываемая при изменении `basalt_path`,
  `basalt_config_dir`, `basalt_extra_args` (debounce допустим). Источник истины
  - бэкенд: `preview_basalt_launch(config)` возвращает
  `LaunchPreview { exe, dir: Option<String>, args: Vec<String>, display: String,
  used_fallback: bool }`. `exe`/`dir`/`args` вычисляются тем же helper-ом
  `launch_config`, что и фактический запуск. `display` - полная строка:
  `cd "<dir>" && "<exe>" <args...>`, без dir - `"<exe>" <args...>`; сегмент
  оборачивается в кавычки при пробеле или `"`, внутри кавычек `"` -> `\"`,
  backslash не трогается. Фронт печатает `display` verbatim и не выполняет
  quoting. `basalt_config_dir` НЕ передаётся флагом `--config`, только как
  рабочая директория; это явно подписано. Пустой dir -> подпись "cwd
  наследуется". Относительный exe при заданном dir -> подпись, что на Windows
  он резолвится от cwd приложения, а не от папки конфига. `start_basalt`
  принимает тот же объект настроек, что и preview; несохранённые правки формы
  входят в оба. Фронт игнорирует ответы preview с устаревшим sequence id. Пока
  последний preview pending (debounce не истёк или ответ ещё не пришёл), Start
  disabled: запуск с устаревшим display невозможен.
  Состояния: первый расчёт "вычисляется", ошибка invoke видна (`role=alert`).

- REQ-basalt-009 (обзор исполняемого файла): у поля `basalt_path` есть кнопка
  обзора, открывающая file picker через уже подключённый
  `@tauri-apps/plugin-dialog` (`open({ multiple:false })`). На Windows фильтр
  `exe` включается по `navigator.userAgent` (без `plugin-os`); на Unix/macOS
  фильтр не навязывается. Ручной ввод пути сохраняется. Выбранный путь
  записывается в `basalt_path` и участвует в предпросмотре (REQ-basalt-008).
  Capability `dialog:default` уже выдана. Новых зависимостей нет.

- REQ-basalt-010 (панель конфига Basalt, чтение и правка): при заданном
  `basalt_config_dir` панель по умолчанию читает
  `<basalt_config_dir>/basalt_config.json`; поле "Файл конфига" с file picker
  позволяет выбрать другой файл (путь живёт в сессии, не в настройках). Панель
  показывает ЗАДАННЫЕ в файле ключи, включая вложенные (`server.*`,
  `engine.*`, элементы `models[]`); массивы индексируются. Для ключей из
  реестра выводится RU подпись и описание в тултипе; для остальных - raw `path`
  + значение. Реестр - точный список подтверждённых ключей: `version`,
  `server.host`, `server.port`, `server.web-port`,
  `server.max-loaded-models`, `server.health-loading`, `models[].model`,
  `models[].alias`, `models[].gpu`, `models[].gpu-mode`,
  `models[].max-running`, `engine.max-context`, `engine.kv` (источник:
  публичная документация `jesdga95/basalt`). CLI-only ключи (`api-key`,
  `config`) помечаются "только CLI". Скалярные значения
  (string/number/boolean) редактируются; null readonly; контрол выбирается по
  ИСХОДНОМУ типу JSON. Числа записываются как JSON numbers, не строки; пустое
  или частичное число -> inline error и Save заблокирован. Значения ключей,
  матчащих `/api[-_]?key|token|secret|password/i`, маскируются (первые 3 +
  последние 4; короче 12 - `****`) с кнопкой "Показать"/"Скрыть"
  (`aria-pressed`). Содержимое файла и значения секретов не логируются. Save
  явный; dirty-индикатор виден; черновик переживает переключение таба; при
  ошибке чтения/записи введённое не теряется, ошибка видна (`role=alert`).
  Save получает из `write_basalt_config` новый `ConfigStamp` и обновляет им
  состояние, поэтому второй Save без правок проходит. Пустой
  `basalt_config_dir` и не выбранный файл -> empty state "Укажите папку или
  выберите файл"; отсутствующий файл -> понятная ошибка. Панель подписана:
  "Менеджер не передаёт --config; файл применится, только если сборка Basalt
  читает его сама" (поведение запуска не меняется, REQ-basalt-002). Панель
  предупреждает, что файл переформатируется (порядок ключей/отступы) и что
  запущенный сервер может перезаписать его до перезапуска.

- REQ-basalt-011 (настройка папки моделей и видимый путь): настройка
  `models_dir` (строка, пусто = default) с полем "Папка моделей", folder picker
  и тултипом. `download_model`, `list_local_models`, `get_models_dir` и слияние
  каталога резолвят папку из ОДНОГО helper-а
  `models_dir(configured: Option<&str>)`: пусто/пробелы ->
  `dirs::download_dir()?.join("basalt-models")`, иначе `PathBuf::from(value)`.
  Команды принимают необязательный `models_dir: Option<String>`; отсутствие
  аргумента = default (обратная совместимость). Скан вынесен в
  `scan_models_in(dir)`: рекурсивный обход с глубиной до 4, симлинк-папки не
  обходятся (циклы невозможны), расширение сравнивается case-insensitive,
  `name` = относительный путь без `.gguf`. Команда
  `get_models_dir(models_dir) -> { path: String, exists: bool }` возвращает
  фактически просканированный путь. Вкладка Models показывает caption
  "Папка моделей: <path>"; empty state говорит "Положите .gguf сюда: <path>".
  Смена `models_dir` (включая успешный Save настроек) и `settingsLoaded`
  перезагружают локальный список и `get_models_dir` и сбрасывают каталог, без
  перезапуска приложения. Тултип папки конфига больше не обещает, что рядом
  ищутся модели: папка конфига - только рабочая директория. Кнопки "Открыть
  папку" нет: `tauri-plugin-opener` в зависимостях отсутствует, и зависимость
  ради неё не добавляется.

- REQ-basalt-012 (слияние каталога с локальными файлами, badge-only):
  `browse_models` сверяет записи каталога с локальными файлами из
  `models_dir(configured)`. Обе стороны нормализуются одинаково: последний
  сегмент пути, lowercase, без `.gguf`/хвоста `-GGUF`, без shard-суффикса
  `-\d{5}-of-\d{5}$`; хвост `-GGUF` срезается у обеих сторон (repo id и stem
  файла). `family_key` (lib.rs:649-685)
  применяет ту же нормализацию (включая `base_model:` tag с org:
  `Qwen/Qwen3-30B-A3B` -> последний сегмент, lowercase) до quant-логики.
  Badge по умолчанию - family: `family_key(repo, tags)` совпал с
  `family_key(local stem, [])` -> "Есть в семействе". Exact проверяется ПЕРВЫМ
  и перекрывает family (N-01): при равенстве нормализованных ключей badge -
  "Скачано", даже если family тоже совпадает. "Скачано" (exact) -
  только когда нормализованный локальный stem равен нормализованному
  последнему сегменту repo id (хвост `.gguf`/`-GGUF` срезан у обеих сторон,
  другого quant-суффикса нет). Пример:
  `Qwen3-30B-A3B-Q4_K_M.gguf` против `Qwen/Qwen3-30B-A3B-GGUF` - family, не
  exact. Слияние выполняется ДО группировки по family (один скан, флаги на
  `ModelInfo` до построения `ModelGroup`), поэтому tags не теряются.
  Совпадение заполняет `ModelInfo.downloaded: bool` (`serde(default)`) и
  `local_file: Option<String>`; badge фокусируемый (`tabIndex=0`,
  `role="note"`, `aria-label`), ограничение и `local_file` - в тултипе
  существующего Tooltip. **Download никогда не скрывается и не отключается
  из-за `downloaded`**; недоступна только на время текущей загрузки
  (`isBusy`), потому что другой quant того же семейства может понадобиться.
  `ModelGroup` получает `downloaded: bool` (любой элемент помечен).
  `search_models` слияние не выполняет: badge только в каталоге
  `browse_models`.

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

- REQ-basalt-016 (повторная загрузка файла): `download_model` всегда берёт
  самый большой GGUF-sibling репозитория (lib.rs:861-882); выбора quant в UI
  нет - это задокументированное ограничение MVP, не фикс. Если
  `<models_dir>/<file_name>` уже существует, UI спрашивает "Файл уже есть,
  скачать заново?"; отказ не меняет файл (ранний ответ "Уже скачано" без
  подтверждения - эквивалент). После подтверждения на POSIX `rename`
  заменяет файл, на Windows целевой файл удаляется перед `rename` (только
  после подтверждения). Ошибка финализации удаляет `.part` и возвращает Err;
  `.part` не остаётся. UI-состояния: подтверждение (dialog-паттерн), отмена,
  ошибка.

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

- Given `models_dir="/data/models"` и там лежит `Model.GGUF`.
  When открывается вкладка Models.
  Then caption показывает `/data/models`; `list_local_models` возвращает
  `Model`; `get_models_dir` возвращает `exists=true`.

- Given настроенная папка не существует.
  When открывается вкладка Models.
  Then пустой список и empty state "Положите .gguf сюда: <path>", без ошибки.

- Given пользователь меняет `models_dir` и сохраняет настройки.
  When Save успешен.
  Then caption, локальный список и каталог обновляются без перезапуска; старые
  badges сброшены.

- Given tmp-папка с `x.gguf`, `nested/a/b/y.gguf`, симлинк-папкой `link/` и
  `z.txt`; плюс файл на глубине 5.
  When вызывается `scan_models_in(tmp)`.
  Then возвращены `x` и `nested/a/b/y` (name - путь без `.gguf`); симлинк-папка,
  не-GGUF и глубина >4 пропущены; цикл симлинков скан не зацикливает.

- Given `Qwen3-30B-A3B-Q4_K_M.gguf` лежит в папке моделей, в каталоге есть
  `Qwen/Qwen3-30B-A3B-GGUF`.
  When открывается каталог.
  Then exact не срабатывает (другой quant), family срабатывает: запись помечена
  "Есть в семействе", `local_file` заполнен, `ModelGroup.downloaded` true;
  Download-кнопка активна.

- Given локально `Qwen3-30B-A3B-GGUF.gguf`, в каталоге
  `Qwen/Qwen3-30B-A3B-GGUF`.
  When открывается каталог.
  Then запись помечена "Скачано" (exact), `local_file` заполнен.

- Given в каталоге `Qwen/Qwen3-30B-A3B-GGUF` с tag `base_model:Qwen/Qwen3-30B-A3B`,
  локально `Qwen3-30B-A3B-Q4_K_M-00001-of-00002.gguf`.
  When строится каталог.
  Then tag нормализован (последний сегмент, lowercase), shard-суффикс срезан:
  badge "Есть в семействе".

- Given локально лежит `Qwen3-30B-A3B-Q8_0-00001-of-00002.gguf`, а в каталоге
  `Qwen/Qwen3-30B-A3B-GGUF`.
  When строится каталог.
  Then shard-суффикс срезан, запись помечена "Есть в семействе" (family),
  Download активна.

- Given запись каталога помечена "Скачано".
  When пользователь нажимает Download у этой записи.
  Then загрузка запускается (кнопка не скрыта и не disabled).

- Given `<models_dir>/Qwen3-30B-A3B-GGUF.gguf` уже существует.
  When пользователь нажимает Download и получает "Файл уже есть, скачать
  заново?".
  Then отказ ничего не меняет; подтверждение перезаписывает файл (на Windows
  target удаляется после подтверждения).

- Given финализация (rename/удаление target) падает.
  When загрузка завершилась.
  Then `.part` удалён, Err содержит путь, старый целевой файл не тронут.

- Given репозиторий содержит несколько quant.
  When пользователь нажимает Download.
  Then скачивается самый большой GGUF-sibling (lib.rs:861-882); выбора quant
  нет - задокументированное ограничение MVP.

- Given `models_dir` вернул Err (например, `download_dir()` недоступен) ИЛИ
  `scan_models_in` вернул Err (например, нет прав на существующую папку).
  When открывается каталог.
  Then `browse_models` возвращает группы с `local_scan_error` (любая ошибка
  скана, не только резолвера), вкладка рендерит каталог и видимую пометку;
  badge отсутствуют.

- Given каталог содержит скачанные и нескачанные записи; у скачанных разные
  downloads, у двух записей равные downloads и имена, различающиеся регистром.
  When список строится.
  Then порядок: скачанные раньше (между собой downloads desc, затем имя asc),
  затем нескачанные (downloads desc, затем имя asc); финальный tiebreak -
  `id`/stem байтами; повторный вызов даёт тот же порядок.

- Given локальный список из `b.gguf`, `A.gguf`, `a.gguf`.
  When список строится.
  Then порядок - имя asc (case-insensitive), ничья `A`/`a` разрешается stem
  байтами; порядок не зависит от `read_dir`.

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