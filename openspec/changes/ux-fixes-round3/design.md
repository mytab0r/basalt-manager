# Design: ux-fixes-round3

## Decision summary
- Preview и Start используют один helper `launch_config(config)` и один объект
  `AppSettings`; `LaunchPreview.display` рендерит бэкенд, фронт печатает verbatim.
- Extra-args парсит собственный минимальный парсер (не shlex): POSIX-семантика
  ломает Windows-пути.
- Конфиг Basalt: generic JSON leaf editor; запись атомарная, с `.bak` per-path,
  mtime-guard, проверкой типов и маскированием секретов.
- Папка моделей: настройка `models_dir` + один helper `models_dir(configured)`.
- Слияние каталога: family по умолчанию, exact только при равенстве
  нормализованных ключей; badge только помечает, Download всегда доступна.
- Сортировка: один компаратор на каталог, группы и локальный список.
- При ошибке `models_dir` каталог деградирует, а не падает.

## Context (факты)
- Start читает config с диска: `let config = load_config()` (src-tauri/src/lib.rs:146),
  `load_config` читает файл (lib.rs:1037-1047); `start_basalt` не принимает
  аргументов, фронт зовёт его без параметров (src/App.tsx:381).
- Спавн: `Command::new(&exe)` + `args` + `current_dir(dir)` (lib.rs:179-184);
  рестарт повторяет захваченные exe/dir/args (lib.rs:204-206, 260-265).
- `resolve_basalt_launch` (lib.rs:1022-1026), `build_basalt_args` (lib.rs:1029-1035).
- `download_model` и `list_local_models` используют
  `dirs::download_dir()?.join("basalt-models")` (lib.rs:838-840, 971-973).
- Download принимает `.GGUF` case-insensitive (lib.rs:867), скан - строго
  `gguf` (lib.rs:987).
- `ModelInfo` (lib.rs:621-629), `ModelGroup` (lib.rs:633-639), `LocalModelInfo`
  (lib.rs:963-967); `family_key` (lib.rs:649-685), quant regex (lib.rs:674).
- `browse_models` сортирует группы и элементы по downloads (lib.rs:746,751).
- Config panel: `AppState` пока без поля для бэкапов (lib.rs:107-111).
- Dialog уже подключён (src/App.tsx:1030; capabilities/default.json:9);
  `plugin-opener` и `plugin-os` отсутствуют (grep пуст).
- Tooltip срабатывает на focus/blur (src/components/ui/tooltip.tsx:120-135);
  Badge - `<span>` (src/components/ui/badge.tsx:26-29), поэтому для тултипа его
  нужно сделать фокусируемым.
- Input поддерживает label/hint/error (src/components/ui/input.tsx:11,26-33).

## Interfaces (заморожены до apply)

Tauri-аргументы на JS - camelCase (`modelsDir`, `modelId`), как существующий
`modelId` в App.tsx:446.

```rust
struct LaunchPreview {
    exe: String,
    dir: Option<String>,
    args: Vec<String>,
    display: String,        // полная строка с cwd, рендерит бэкенд
    used_fallback: bool,    // незакрытая кавычка -> split_whitespace
}
struct ModelsDirInfo { path: String, exists: bool }
struct CatalogResponse { groups: Vec<ModelGroup>, local_scan_error: Option<String> }
struct ConfigStamp { mtime_ms: u64, size: u64 }
struct BasaltConfigFile { path: String, value: serde_json::Value, stamp: ConfigStamp }
```

`ModelInfo` + `downloaded: bool` (`#[serde(default)]`), `local_file: Option<String>`.
`ModelGroup` + `downloaded: bool`.

```rust
#[tauri::command] async fn start_basalt(app, state, config: serde_json::Value) -> Result<String,String>
#[tauri::command] fn preview_basalt_launch(config: serde_json::Value) -> Result<LaunchPreview,String>
#[tauri::command] fn get_models_dir(models_dir: Option<String>) -> Result<ModelsDirInfo,String>
#[tauri::command] async fn download_model(app, model_id: String, models_dir: Option<String>, overwrite: bool) -> Result<String,String>
#[tauri::command] fn list_local_models(models_dir: Option<String>) -> Result<Vec<LocalModelInfo>,String>
#[tauri::command] async fn browse_models(limit: Option<u32>, models_dir: Option<String>) -> Result<CatalogResponse,String>
#[tauri::command] fn read_basalt_config(path: String) -> Result<BasaltConfigFile,String>
#[tauri::command] fn write_basalt_config(path: String, value: serde_json::Value, stamp: ConfigStamp) -> Result<ConfigStamp,String>
```

`Option<String>` в Tauri-команде допускает отсутствие аргумента: старые вызовы
без `modelsDir` продолжают работать (None). `start_basalt` меняет сигнатуру;
единственный вызывающий - src/App.tsx:381, он обновляется в этом же change.

## Options

### 1. Предпросмотр и запуск
- **A (выбрано): один helper + один объект настроек.**
  `fn launch_config(config: &Value) -> LaunchConfig { exe, dir, args }` зовут и
  `start_basalt(config)`, и `preview_basalt_launch(config)`. Start получает с
  фронта тот же объект `settings`, что уходит в preview (включая несохранённые
  правки). Preview возвращает `display`.
  Плюсы: расхождение невозможно по построению; нет quoting в TS.
  Минусы: Start больше не перечитывает диск; для запуска нужны загруженные
  настройки (кнопка Start блокируется при `!settingsLoaded`, как Save).
- **B (отклонено): preview из сохранённого config без аргументов.** Rejected:
  владелец печатает и сразу ждёт preview; показывать сохранённое - вводить в
  заблуждение, а требовать Save перед каждым запуском - лишний шаг.
- **C (отклонено): preview на TS.** Rejected: дублирует парсер и quoting,
  ровно тот риск, из-за которого пункт 1 попал в review.

`display`:
- нет dir: `"<exe>" <args...>` и подпись "cwd наследуется";
- есть dir: `cd "<dir>" && "<exe>" <args...>`;
- сегмент (exe, dir, arg) оборачивается в `"` при наличии ASCII-пробела или `"`;
  внутри кавычек `"` -> `\"`; backslash не трогаем (иначе Windows-путь станет
  нечитаемым; launch не использует shell).
- Если exe относительный и dir задан: подпись "на Windows относительный путь
  резолвится от cwd приложения, не от папки конфига".

### 2. Обзор exe
- **A (выбрано):** `open({ multiple:false, filters: navigator.userAgent.includes("Windows")
  ? [{name:"Executable", extensions:["exe"]}] : undefined })`, тот же dialog-
  плагин. Ручной ввод остаётся. Плюсы: без `plugin-os`, без новой зависимости.
- **B (отклонено):** `plugin-os` / Rust-команда `os_name`. Rejected: лишняя
  зависимость или лишняя команда ради одного фильтра.
- **C (отклонено):** без фильтра. Rejected: на Windows picker покажет все файлы,
  хотя `navigator.userAgent` даёт фильтр бесплатно.

### 3. Панель конфига Basalt
- **A (выбрано): generic JSON leaf editor.**
  - Путь: default `<basalt_config_dir>/basalt_config.json`; поле "Файл конфига"
    + пикер файла. Выбранный путь живёт в state компонента (session-only, не
    новое поле настроек) и передаётся в `read/write_basalt_config(path)`.
  - Пустой `basalt_config_dir` и файл не выбран -> empty state "Укажите папку
    или выберите файл", чтения нет, ошибки нет.
  - Листья: `server.port`, `engine.kv`, `models[0].alias`; массивы индексируются.
  - Реестр подтверждённых ключей (точный список): `version`, `server.host`,
    `server.port`, `server.web-port`, `server.max-loaded-models`,
    `server.health-loading`, `models[].model`, `models[].alias`,
    `models[].gpu`, `models[].gpu-mode`, `models[].max-running`,
    `engine.max-context`, `engine.kv` (RU label + тултип + источник). `models[]`
    индексируется. Остальные - raw `path`.
  - Тип контрола из исходного JSON: string -> Input, number -> Input type=number,
    boolean -> существующий Toggle/Checkbox, null -> readonly.
  - Числа: контрол number парсит ввод в JSON number; пусто/частичное число ->
    inline error, Save заблокирован. Строка, похожая на число, остаётся строкой
    (тип исходного листа не меняется).
  - Секреты: ключи, матчащие `/api[-_]?key|token|secret|password/i`,
    показываются как `abc...wxyz` (первые 3 + последние 4; короче 12 - `****`)
    с кнопкой "Показать"/"Скрыть" (`aria-pressed`). В лог значения не пишутся.
  - CLI-only ключи (`server.api-key`, `server.config`) в реестре помечены
    "только CLI"; если встретились в файле - raw + маска для секрета.
  - Подпись панели: "Менеджер не передаёт --config; файл применится, только
    если сборка Basalt читает его сама." (запуск не меняем, см. REQ-002).
  - Save: `write_basalt_config`; при ошибке редактор сохраняет введённое и
    показывает `role=alert`.
  - Dirty-состояние и черновик живут в App state, поэтому переключение таба не
    теряет правки.
- **B (отклонено): типизированная форма по схеме.** Rejected: ~150 ключей,
  RU-подписи, риск разойтись со сборкой владельца.
- **C (отклонено): только top-level скаляры.** Rejected: рабочие ключи лежат в
  `server`/`engine`/`models[]`.

### 4. Папка моделей: настройка + один resolver
- **A (выбрано):**
  ```rust
  fn models_dir(configured: Option<&str>) -> Result<PathBuf, String> {
      match configured.map(str::trim).filter(|s| !s.is_empty()) {
          Some(p) => Ok(PathBuf::from(p)),
          None => Ok(dirs::download_dir()
              .ok_or("Не удалось определить папку загрузок")?
              .join("basalt-models")),
      }
  }
  ```
  `download_model`, `list_local_models`, `get_models_dir` и слияние в
  `browse_models` зовут её. Публичная команда передаёт `models_dir` из настроек
  (`AppSettings.models_dir` -> JS `modelsDir`).
- Скан: `scan_models_in(dir)` (внутренняя, тестируемая) рекурсивный, глубина
  до 4; симлинк-папки не обходятся (циклы невозможны), symlink-файлы читаются
  как файлы; расширение `eq_ignore_ascii_case("gguf")`; отсутствие папки ->
  `[]`. `LocalModelInfo.name` - относительный путь без `.gguf` (верхний уровень
  - прежний stem); слияние сравнивает `Path::file_stem`.
- Settings: поле "Папка моделей" + folder picker + тултип "Куда качать и где
  искать .gguf. Пусто = папка загрузок/basalt-models. Basalt должен искать
  модели в этой папке." Тултип папки конфига теряет слова про модели
  (src/App.tsx:1008).
- Models tab: caption `Папка моделей: <path>` из `get_models_dir`; empty state
  "Скачанных моделей нет. Положите .gguf сюда: <path>". Перезагрузка локального
  списка и `get_models_dir` со сбросом каталога: `settingsLoaded`, смена
  `models_dir`, успешный Save настроек (без перезапуска).
- **B (отклонено): следовать за `basalt_config_dir`.** Rejected: не
  подтверждено, что сервер ищет модели рядом с конфигом; меняет поведение без
  доказательства.
- **C (отклонено): кнопка "Открыть папку".** Rejected: `tauri-plugin-opener`
  отсутствует; добавлять зависимость ради одной кнопки не нужно.

### 5. Слияние каталога и badge
- **A (выбрано): badge только помечает; family по умолчанию, exact - частный
  случай.**
  - Нормализация обеих сторон одна: последний сегмент пути, lowercase, убрать
    `.gguf`/хвост `-GGUF`, убрать shard `-\d{5}-of-\d{5}$`; хвост `-GGUF`
    срезается и у repo id, и у stem файла.
  - `family_key` (lib.rs:649-685) нормализует `base_model:` tag с org тем же
    правилом (`Qwen/Qwen3-30B-A3B` -> `qwen3-30b-a3b`) и сравнивает с локальным stem;
    срез shard-суффикса - до quant-логики (lib.rs:654-655, 674).
  - Порядок: family match -> "Есть в семействе" (по умолчанию); exact (после
    нормализации stem == последний сегмент repo id) -> "Скачано".
    `Qwen3-30B-A3B-Q4_K_M.gguf` против `Qwen/Qwen3-30B-A3B-GGUF` - family.
  - Слияние выполняется ДО группировки: один `scan_models_in(models_dir)`,
    набор local keys, флаги на каждом `ModelInfo` до построения `ModelGroup`;
    tags не теряются (ModelInfo их не несёт).
  - `ModelGroup.downloaded = models.iter().any(|m| m.downloaded)`.
  - Download не скрывается/не disabled из-за `downloaded` (только `isBusy`).
  - Тултип: ограничение family + `local_file`.
  - Badge фокусируемый (`tabIndex=0`, `role="note"`, `aria-label`), Tooltip.
  - `search_models` badge не получает.
- **B (отклонено): exact stem только.** Rejected: ручная загрузка почти всегда
  с quant-суффиксом, боль владельца остаётся.
- **C (отклонено): скрывать/disable Download.** Rejected: нужный quant нельзя
  скачать.

### 6. Один компаратор
```rust
fn model_sort_key(downloaded: bool, downloads: u64, name: &str, id: &str)
// sort_by: downloaded desc, downloads desc, name.to_lowercase() asc, id/stem bytes asc
```
Скачанные записи не теряют downloads, поэтому внутри downloaded порядок -
downloads desc, затем имя asc. Финальный tiebreak - `id` каталога или исходный
stem локального файла байтами (детерминизм при равных lowercase-именах).
Применяется к элементам каталога после слияния, к группам (downloaded, сумма
downloads, family) и к локальному списку (downloaded=true, downloads=0 ->
имя asc). `sort_by` стабилен, но полный ключ не зависит от порядка входа.

### 7. Парсер extra-args (без shlex)
- **A (выбрано): свой парсер ~20 строк.**
  ```
  state: in_quotes, cur: String, tokens, started
  ch == '"'      -> in_quotes = !in_quotes; started = true
  ascii whitespace && !in_quotes -> flush token, started=false
  иначе          -> cur.push(ch); started = true
  конец: если in_quotes -> fallback split_whitespace, used_fallback=true
  ```
  Свойства: `""` даёт пустой токен; `a"b c"` склеивает в `ab c`; backslash и
  `#` обычные символы; одинарная кавычка обычна; несколько пробелов не дают
  пустых токенов; пустая строка -> `[]`.
  Незакрытая кавычка: весь ввод разбирается прежним `split_whitespace` (запуск
  не блокируется), `LaunchPreview.used_fallback=true`, UI показывает
  предупреждение "Кавычки не закрыты: параметры разобраны без учёта кавычек".
- **B (отклонено): `shlex` 2.x.** Rejected: POSIX-семантика съедает `\` в
  Windows-путях и трактует `#` как комментарий; это регрессия для владельца.
- **C (отклонено): shell_words.** Rejected: та же POSIX-семантика.
- Подсказка UI: "Кавычки поддерживаются: `--api-key \"sk-...\"`. Путь с
  пробелами берите в кавычки." Упоминание "без кавычек" удаляется
  (src/App.tsx:1057,1070).

## Запись конфига Basalt (алгоритм)
1. `read_basalt_config(path)`:
   - пустой path -> Err "Укажите файл конфига";
   - canonical target = `canonicalize(path)`; если path отсутствует, но рядом
     есть `<path>.old[.<secs>]` -> самый новый восстанавливается в path
     (`rename`), чтение продолжается;
   - файла нет -> Err "Файл не найден: <path>";
   - не JSON -> Err "Файл не JSON: <path>: <parse error>"; содержимое не
     логируется;
   - успех -> `{ path, value, stamp: { mtime_ms, size } }` (path - canonical).
2. `write_basalt_config(path, value, stamp) -> Result<ConfigStamp,String>`:
   1. canonical target; re-read исходный файл; если `(mtime_ms, size)` !=
      `stamp` -> Err "Конфиг изменился на диске, перечитайте его" (никакой
      записи). Предел: FAT mtime шаг 2 c, same-size перезапись в тике не
      ловится; hash не добавляем.
   2. Проверить типы: для каждого листового пути исходного JSON новый тип
      (string/number/bool/null) обязан совпадать; иначе Err "Тип значения
      <path> изменён: было <t>, стало <t>". Это ловит число, пришедшее строкой.
   3. `metadata.permissions().readonly()` цели -> Err "Файл только для чтения:
      <path>" (проверяется файл, не папка; read-only папка падает на создании
      tmp). Backup per-path: canonicalize(path) в `HashSet<PathBuf>` в
      `AppState`. Первая запись в сессии для этого пути:
      - `<canonical>.bak` не существует -> `fs::copy(path, <canonical>.bak)`;
      - `<canonical>.bak` существует -> `fs::copy(path,
        <canonical>.<unix_secs>.bak)`;
      - любая ошибка копирования -> Err, запись не выполняется.
      Путь добавляется в HashSet только после успешного копирования.
   4. Записать pretty-JSON в `<canonical>.tmp` в той же папке, `sync_all`;
      permissions исходного файла копируются на tmp (`0600` сохраняется).
   5. POSIX: `fs::rename(tmp, canonical)` (атомарная подмена).
      Windows: `fs::rename(canonical, <canonical>.old.<unix_secs>)` (уникальное
      имя - старый `.old` не блокирует Save) -> `fs::rename(tmp, canonical)` ->
      удалить `.old` best-effort (ошибка удаления не валит Save). При сбое
      второго шага `.old` возвращается на место; при сбое восстановления файл
      остаётся в `.old` и восстанавливается при следующем чтении. Подмена не
      одним вызовом (честно отмечено в spec).
   6. Ошибка -> удалить tmp, вернуть Err с путём (без содержимого). На успехе
      вернуть новый `ConfigStamp`; фронт заменяет им состояние, поэтому второй
      Save без правок проходит.
3. UI-подписи: "Файл будет переформатирован: порядок ключей и отступы могут
   измениться" и "Если Basalt запущен, изменения применятся после перезапуска;
   сервер может перезаписать файл".

## UI states
| Элемент | loading | empty | error | прочее |
|---|---|---|---|---|
| Preview | "вычисляется" при первом расчёте | args пуст -> строка без args | invoke Err -> `role=alert`, текст ошибки | sequence guard: ответ с устаревшим id игнорируется; `used_fallback` -> предупреждение; pending -> Start disabled |
| Config panel | "Чтение конфига..." | папка не задана/файл не выбран -> подсказка; файла нет -> "Файл не найден" | read/write/backup Err -> `role=alert`, введённое не теряется | dirty-индикатор; Save `aria-busy`, при ошибке редактор остаётся; черновик живёт в App state и переживает смену таба |
| Catalog merge | - | локальных файлов нет -> badge нет | `local_scan_error` -> видимая пометка "Локальные файлы не проверены: ...", каталог рендерится | load/failure каталога остаются прежними (App.tsx:919-940) |
| Models tab | существующий | empty state называет путь | `list_local_models`/`get_models_dir` Err -> видимая ошибка, не console-only | caption с фактическим путём; reload по `settingsLoaded`, смене `models_dir`, успешному Save |
| Download | прогресс (существующий) | - | finalize Err -> сообщение, `.part` удалён | exists -> "Файл уже есть, скачать заново?"; отмена оставляет файл; Windows удаляет target только после подтверждения |

A11y: у каждого нового поля - `label` (Input уже поддерживает, input.tsx:11);
dirty/ошибки Save - `role=status`/`role=alert`; badge - фокусируемый, Tooltip
работает на focus (tooltip.tsx:120-135); секрет - кнопка с `aria-pressed`.

## ADR
- Decision: все вычисления запуска (exe, dir, argv, display) живут в бэкенде;
  Start и preview получают один объект настроек.
  Consequences: preview не может разойтись с запуском; Start требует
  загруженных настроек. Rollback: вернуть `start_basalt` без аргументов и
  `load_config` внутри; preview останется.
- Decision: свой парсер вместо shlex.
  Consequences: Windows-пути и `#` сохраняются; нет новой зависимости.
  Rollback: заменить тело парсера на `split_whitespace`.
- Decision: generic JSON leaf editor + атомарная запись.
  Consequences: нет схемной валидации диапазонов, зато работает с любой схемой;
  порядок ключей/форматирование не сохраняются (подписано в UI).
  Rollback: отключить кнопку Save, чтение остаётся.
- Decision: `models_dir` - настройка, default сохраняется.
  Consequences: симптом виден и устраним; путь можно направить туда, где ищет
  сервер. Rollback: игнорировать настройку и вернуть default.

## Verification strategy
`cargo test` (tmp-папки через `std::env::temp_dir`):
- `parse_extra_args_quoted_spaces`: `--api-key "sk-a b"` -> 2 токена.
- `parse_extra_args_windows_path`: `--model C:\Models\q.gguf` -> backslash цел.
- `parse_extra_args_empty_quotes`: `--x ""` -> `["--x",""]`.
- `parse_extra_args_unbalanced`: fallback + `used_fallback=true`.
- `parse_extra_args_hash_and_single_quote`: `--x "#not-a-comment"` ->
  `["--x","#not-a-comment"]`; `--x 'literal'` -> `["--x","'literal'"]`.
- `preview_matches_launch`: `launch_config` для preview == argv/cwd Start.
- `preview_display_quotes`: `"` экранируется, empty dir -> без `cd`.
- `models_dir_configured_and_default`, `scan_models_in_roundtrip`,
  `scan_is_case_insensitive` (`.GGUF`), `scan_skips_dirs`,
  `scan_recurses_depth_capped_and_skips_symlink_dirs` (nested, глубина 5 не
  видна, симлинк-папка пропущена, цикл не зацикливает).
- `get_models_dir_reports_path`.
- `normalize_strips_shard_suffix`, `family_key_normalizes_org_tag`
  (`base_model:Qwen/Qwen3-30B-A3B` + локальный shard),
  `catalog_marks_exact_and_family`: `Qwen3-30B-A3B-Q4_K_M` vs
  `Qwen/Qwen3-30B-A3B-GGUF` -> "Есть в семействе"; `Qwen3-30B-A3B-GGUF.gguf`
  vs тот же repo -> "Скачано"; `catalog_group_downloaded`,
  `catalog_degrades_on_scan_error`, `catalog_degrades_on_scan_permission_error`.
- `model_sort_key_orders`: downloaded desc, downloads desc, name asc, tiebreak
  id/stem байтами; скачанные между собой downloads desc.
- `config_read_write_backup`: tmp JSON -> read -> edit -> write; `.bak` исходные
  байты; второй write не перезаписывает `.bak`; возвращённый `ConfigStamp`
  позволяет второй Save без правок.
- `config_backup_per_path`: две папки -> два `.bak`.
- `config_existing_bak_not_overwritten`: заранее созданный `.bak` -> timestamped.
- `config_write_aborts_on_mtime_change`.
- `config_write_rejects_type_change` (число строкой).
- `config_write_readonly_target`: ошибка, исходный файл цел.
- `config_preserves_0600`: права исходника скопированы на tmp/цель.
- `config_writes_through_symlink`: запись и `.bak` в canonical target, симлинк
  цел; canonicalize Err -> понятная ошибка, записи нет.
- `config_windows_old_restore`: path отсутствует + `<path>.old.<secs>` ->
  восстановлен, чтение продолжается.
- `config_windows_old_collision`: существующий `.old` не блокирует Save
  (уникальное имя; инъекция rename).
- `download_repeat_requires_confirmation`: exists && !overwrite -> Err "Файл уже
  есть", файл не тронут; overwrite -> перезапись.
- `download_finalize_error_removes_part`: сбой rename -> `.part` удалён.

Frontend: `npx tsc --noEmit`, `npm run build`; ручной прогон состояний из
таблицы UI states. Живой basalt-server не требуется.
