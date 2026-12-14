# Design: round4-basalt-parity

## Decision summary
1. Один хелпер `.basalt` (case-insensitive) на бэкенде и фронте; все
   продуктовые `.gguf` заменяются. Старые `.gguf` игнорируются, UI это
   сообщает, `selected_model` не очищается молча.
2. HF: каталог/поиск по тегу `basalt` (`filter=basalt`), ошибки сети/non-2xx/
   parse -> Err через чистые парсеры. Скачивание через `list_model_files` +
   явный выбор файла; allowlist-валидация `model_id`/`rfilename`; атомарная
   финализация `.old.<nanos>` без resume.
3. Effective config: `basalt_config_file` (явное поле) побеждает; иначе
   ручной `--config` из extra args (не подставляется default); иначе
   существующий `<basalt_config_dir>/basalt_config.json`. При effective config
   `--model`/`--alias` (включая `=`) отклоняются. Ведущий `serve` из extra args
   стрипается только если `serve` добавлен структурно.
4. api-key: непустое поле всегда даёт `--api-key-file`, ручные ключевые
   аргументы вырезаются с предупреждением; пустое поле сохраняет ручной
   `--api-key` и добавляет его значение в redaction. Значение поля никогда не
   в argv при заполненном поле.
5. Туннель: argv 1:1, stdin null, фиксированная `restart_delay_secs`
   (1..3600), `restart_max_attempts` считает последовательные короткие
   сессии (`tunnel_next_attempt`: >=60с -> 0, короткая/spawn error -> +1).
6. Логи: ring 2000 строк `{seq, source, stream, text}`, stdout+stderr обоих
   процессов, `get_logs(since_seq)`/`clear_logs`, polling 1с, redaction
   ключа (литерал >=6, raw и percent-encoded) и `--api-key*`.
7. Конфиг Basalt: вендоренная схема, резолвер покрывает все формы; 208
   уникальных имён и 370 путей; 15 enum-путей/9 имён, 11 anyOf-путей/8 имён,
   259 multi-type путей, 2 array пути; 30 RU_HINTS; 7 разрешённых строк без
   description.
8. Windows: чистые функции с явным разделителем PATH; тесты на Linux;
   Windows job в CI отсутствует, Windows-ветки не компилируются/не
   исполняются в CI.
9. `models_dir` уже перезагружает Models после Save; код не меняется,
   добавляется регрессионный сценарий.

## Baseline и Context
- Канон: `openspec/specs/basalt/spec.md` REQ-basalt-001..016,
  `openspec/specs/ssh-tunnel/spec.md` REQ-tunnel-001..003. round3 архивирован
  2026-12-14 (`openspec/changes/archive/2026-12-14-ux-fixes-round3/`).
- Схема: sha256 `918f75c04c4b34e5d9c2306328db52c19a825fdaa6170cdd76a618ae6641863f`.
  208 уникальных имён, 370 путей (version 1, server 43, engine 162,
  models[] 164). По 370 путям: 15 enum-путей (9 имён), 11 anyOf-путей (8
  имён), 259 multi-type путей (245 `string|number`, 10
  `boolean|string|number`, 2 `string|integer`, 2 `string|integer|null`),
  2 array пути (`engine.control-vector-layer-range`,
  `models[0].control-vector-layer-range`), 1 const (`version`), 7 строк без
  description.
- HF измерено 2026-12-14: `jesdga/Qwen3.8-Flash-Next-Basalt`:
  `library_name=basalt`, tag `basalt`, `pipeline_tag=None`, 11 `.basalt`
  siblings: `Qwen3.8-FN-NVFP4-DQ6_K.basalt`,
  `Qwen3.8-FN-NVFP4-DQ8.basalt`, `Qwen3.8-FN-Q8_0.basalt`,
  `Qwen3.8-FN-UD-IQ1_M.basalt`, `Qwen3.8-FN-UD-IQ1_S.basalt`,
  `Qwen3.8-FN-UD-IQ2_XS.basalt`, `Qwen3.8-FN-UD-IQ3_XXS.basalt`,
  `Qwen3.8-FN-UD-IQ4_XS.basalt`, `Qwen3.8-FN-UD-Q4_K_XL.basalt`,
  `Qwen3.8-FN-UD-Q5_K_XL.basalt`, `Qwen3.8-FN-UD-Q6_K_XL.basalt`.
- Docs: `serve --config`, `api-key`/`api-key-file` CLI-only, `api-key-file`
  прячет ключ из process list, `--model`/`--alias` не с `--config`, `//`
  комментарии в файле.
- Код: canonical line numbers after archive:
  `openspec/specs/basalt/spec.md` REQ-003 :25-41, REQ-004 :43-58,
  REQ-008 :86-105, REQ-010 :114-144, REQ-011 :145-165, REQ-012 :166-193,
  REQ-016 :249-258; `.gguf`-примеры :412-489. `lib.rs:135-149,525-675,
  1441-1457,1518-1539,1615-1651,1794-1851`; `App.tsx:88-96,154-180,
  182-217,209-218,432-433,491-511,538-541,722-760,800-850,983+,1004-1007,
  1316-1755,1758-1806`. `tsconfig.json:10 resolveJsonModule`.
- CI (`ci.yml`) только ubuntu; Windows job отсутствует.

## Решения по gate#1 и recheck
1. Счётчик туннеля: `tunnel_next_attempt(attempts, session)`:
   session >= `TUNNEL_HEALTHY_SESSION` (60s) -> 0; иначе attempts + 1.
   Supervisor: `failures = tunnel_next_attempt(failures, session)`; если
   `restart_max_attempts > 0 && failures >= max` -> `tunnel-restart-failed`
   и выход; иначе респавн. Spawn error: `failures =
   tunnel_next_attempt(failures, 0)` (то есть +1). Успешный spawn счётчик не
   сбрасывает. Acceptance: max=3, три короткие сессии -> failed; здоровая
   сессия сбрасывает в 0, после неё снова нужны max коротких. Существующий
   тест `tunnel_attempts_count_consecutive_short_sessions` (`lib.rs:2774-2786`)
   сохраняется/переименовывается с явной ссылкой и обновляется под 0-based
   семантику. `restart_delay_secs` фиксированная, 1..3600; 0 -> ошибка
   "минимум 1 с".
2. Схема: два числа и счёт по путям: 208 уникальных имён, 370 путей
   (1/43/162/164); 15 enum-путей / 9 имён; 11 anyOf-путей / 8 имён; 259
   multi-type путей; 2 array пути; 7 разрешённых no-description строк;
   30 RU_HINTS. Формула: пустой/отсутствующий `models` -> шаблон
   `models[0]`, 370; N >= 1 существующих моделей -> 206 + 164*N.
   `schemaFields()` даёт 370 для пустого конфига; панель рендерит все, кнопка
   "Показать все (370)". Скрипт проверяет оба числа, раскладку, 15/11/259/2,
   30 RU_HINTS и список 7. Резолвер: `$ref`/`$defs`, `allOf`, `enum` без
   `type`, `anyOf`, `const`, `$ref` в `items`. Контрольная таблица ниже.
3. Effective config: функция `effective_config_file(config)`:
   (а) `basalt_config_file` непуст -> он (explicit);
   (б) иначе ручной `--config <value>`/`--config=<value>` в extra args ->
   это значение (manual; default НЕ подставляется; manual побеждает default,
   но не explicit);
   (в) иначе если `basalt_config_dir` непуст и `<dir>/basalt_config.json`
   существует (fs check) -> он (default);
   (г) иначе None.
   Панель конфига по умолчанию открывает effective config; сессионный
   выбор - override только панели.
   argv: структурный `serve` добавляется, если effective_config есть (explicit/
   manual/default) или `want_key`. Ведущий `serve` из extra стрипается ТОЛЬКО
   если `serve` добавлен структурно; в legacy (нет effective config и нет
   want_key) пользовательский `serve` остаётся на месте.
   При explicit config ручные `--config*` вырезаются и поле побеждает; при
   manual config структурный `--config` не добавляется, токены остаются; при
   default config структурный `--config <default>`. Ручной `--config` при
   отсутствии default делает effective_config manual. `serve` в итоге идёт
   первым: `[serve]? + [--config <explicit|default>]? + [--api-key-file path]?
   + extra_tokens_after_strip`.
   При effective config (любой источник) extra args с `--model`, `--model=`,
   `--alias`, `--alias=` -> Err до spawn и ошибка в preview (`role=alert`,
   Start disabled). Подсказка Server при effective config: "Модели задаются
   в конфиге Basalt: <path>".
4. api-key: при непустом `basalt_api_key` всегда `--api-key-file <path>`,
   ручные `--api-key`, `--api-key=...`, `--api-key-file`, `--api-key-file=...`
   вырезаются из tokens; UI/preview пишут "ручной ключ в аргументах
   игнорируется, используется поле". При пустом поле ручные токены
   остаются; значение `--api-key <v>`/`--api-key=<v>` добавляется в secrets
   redaction; preview маскирует. Значение поля никогда не в argv.
5. Allowlist:
   `model_id`: `^[A-Za-z0-9][A-Za-z0-9._-]{0,95}/[A-Za-z0-9][A-Za-z0-9._-]{0,95}$`
   и запрет подстроки `..`; URL собирается из сегментов после валидации с
   percent-encode каждого сегмента.
   `rfilename`: относительный POSIX путь; сегменты `[A-Za-z0-9._()+ -]+`;
   без `.`/`..`/пустых сегментов; без `\`; не начинается с `/`; без буквы
   диска (`^[A-Za-z]:`); без control chars; длина <= 512; расширение `.basalt`
   case-insensitive. Порядок: `validate_model_id` и
   `validate_rfilename_syntax` до сети; точное совпадение с sibling
   (`validate_rfilename`) после получения списка siblings, до старта
   скачивания. Локальное имя = basename (без путей); коллизия basename в
   models_dir -> ошибка с путём существующего файла без overwrite.
6. Strip ручных флагов выполняется по токенам ПОСЛЕ `parse_extra_args`
   (кавычки уже сняты; значение с пробелом в кавычках = один токен):
   - при explicit config: `--config` + следующий токен (если есть и не
     начинается с `-`) или `--config=...`; при value-форме вырезаются оба
     токена; trailing `--config` без значения вырезается, флаг отмечается в
     `ignored_manual_flags`; если следующий токен начинается с `-`, он НЕ
     съедается, флаг считается без значения и вырезается;
   - при want_key: то же для `--api-key`, `--api-key=...`, `--api-key-file`,
     `--api-key-file=...`: значение снимается только если следующий токен
     есть и не начинается с `-`;
   - manual config (при отсутствии explicit): токены не вырезаются; значение
     берётся тем же правилом для `effective_config_file` и secrets;
   - `--model`/`--alias` ловятся и в форме `--flag=value`.
7. api-key файл: `<config_dir>/basalt-manager/run/api-key.<pid>` (per-PID).
   Каталоги config и run: `create_dir_all` + на Unix `set_permissions(0700)`
   (best-effort, ошибка не валит); файл пишется атомарно: tmp в run с 0600
   (Unix OpenOptions mode), содержимое ключ+`\n`, sync, rename, set_permissions
   0600 (ошибка -> ошибка запуска). Cleanup: Stop, spawn error, supervisor
   exhaustion, tray quit. Setup stale cleanup удаляет `run/api-key.<pid>`
   только если mtime старше 24ч И pid != текущего И pid не жив (Unix
   `kill(pid, 0)`/проверка процесса на Windows; при недоступности проверки не
   удалять). Второй живой экземпляр не трогается.
   `save_config`: на Unix tmp `<config>.tmp.<pid>` с OpenOptions mode 0600,
   write + sync_all, rename (двухфазно при существующем dest на Windows),
   затем set_permissions 0600; ошибка set_permissions = ошибка записи.
   config.json и tmp на Unix ВСЕГДА 0600 (независимо от наличия ключа);
   каталоги config и run 0700 (Unix, best-effort set_permissions и на
   существующий); Windows ACL не меняется и риск документируется.
8. Redaction логов: существующий regex + литерал секрета (только длина >=6)
   + его percent-encoded формы (urlencoding::encode(secret) и вариант с `+`
   вместо `%20`, тоже только >=6) + маскирование конструкций `--api-key <v>`,
   `--api-key=<v>`, `--api-key-file <path>`, `--api-key-file=<path>` ->
   `[REDACTED]`. Секреты хранятся в разделяемом
   `Arc<RwLock<Vec<String>>>` в `AppState`; обновляются перед spawn/restart,
   в `save_settings` (при изменении ключа), очищаются при Stop. Список
   секретов = непустой `basalt_api_key` + значение ручного `--api-key` из
   extra args (если поле пустое; если есть оба - оба значения тоже
   маскируются). Drain читает shared-состояние (не снимок). Тесты: raw,
   URL-encoded, короткий <6 не трогает лог.
   `LaunchConfig.api_key` = поле, иначе значение ручного `--api-key`.
9. Скачивание: без resume (70..192 GB, повтор с нуля); `.part` удаляется при
   отмене/ошибке. Финализация `finalize_download_with(part, dest, old,
   rename_fn)` (инъекция rename для тестов): если dest существует, rename
   dest -> `<dest>.old.<nanos>` (сбой первого rename -> dest не тронут,
   Err); rename part -> dest (сбой второго -> восстановить old -> dest,
   вернуть Err с путём old); успех -> удалить old best-effort. Перед
   сканом и скачиванием `recover_old_downloads(models_dir)` обходит
   каталог (рекурсивно, глубина 4): для каждого `<base>.old.<digits>` если
   dest отсутствует -> восстанавливает самый новый old в dest (остальные old
   того же dest удаляет), если dest существует -> удаляет old best-effort.
   Stale picker:
   `{modelId, requestSeq}`, ответ только для актуального репо; Download
   disabled без выбора; empty state "В репозитории нет .basalt файлов";
   `role="radiogroup" aria-label="Файл модели"`, roving tabindex, стрелки/
   Home/End, Enter выбирает, Escape закрывает и возвращает фокус на Download.
10. family: `normalize_model_key` (exact) НЕ снимает quant. `family_key`
    quant-суффикс с якорем конца:
    `(?i)(?:UD-(?:IQ|Q)\d+(?:_[A-Z0-9]+)*|NVFP4(?:-DQ\d+(?:_K)?)?|DQ\d+(?:_K)?|Q\d+(?:_[A-Z0-9]+)*|MXFP8|FP8|FP4|BF16|F16|F32)$`.
    Тесты: `Qwen4-35B-A3B-Q8_0.basalt` -> `qwen4-35b-a3b` (family к
    `Qwen4-35B-A3B-Basalt`); `Qwen3.8-FN-Q8_0.basalt` -> `qwen3.8-fn`
    (no badge к `Flash-Next`, документировано); `Qwen3.8-FN-UD-IQ1_M.basalt`
    -> `qwen3.8-fn`; также `Q4_0`, `Q6_K`, `Qwen3.8-FN-UD-Q4_K_XL`,
    `NVFP4`, `NVFP4-DQ6_K`, `DQ8`; `Qwen3.8-FN-NVFP4-DQ8` -> `qwen3.8-fn`.
11. `setAtPath` создаёт `{}`/`[]`/`models[0]` (отсутствующий `models` ->
    `[{}]`). `check_types`: существующие индексы строго; append в массив
    (`b.len() >= a.len()`) разрешён, новые элементы валидируются:
    для `models` каждый appended элемент - JSON object с непустой строкой
    `model`; для прочих массивов при непустом original тип каждого нового
    элемента равен типу элементов original (скаляр того же JSON-типа), при
    пустом original - скаляр string/number/boolean; иначе Err. Тесты:
    `models: []` -> `[{model:"m.basalt"}]`; смена типа `models[0].model` ->
    Err; append строки в `models` -> Err; append неверного типа в прочий
    массив -> Err.
12. `merge_env_path(existing: &OsStr, configured: &str, sep: char) ->
    Option<OsString>`: configured trim/пусто -> None; иначе split по `sep`
    (trim, drop empty), existing split через `std::env::split_paths`
    (реальная ОС), склейка вручную через `sep` (без `join_paths` порядок:
    configured части, затем existing; пустые не добавляются). В spawn/restart
    `sep = path_list_separator()` (`;` Windows, `:` иначе), `cmd.env("PATH",
    ...)` только при Some. Тесты на Linux с `;` и `:`.
13. Прочее: `isSecretKey` по точному имени (`api-key`, `api_key`, `apikey`,
    `token`, `secret`, `password`, `passwd`), не подстрокой; version const 2
    readonly, отсутствующий "Задать 2", version !=2 warning + подтверждение
    Save; CLI-only не в absent, при raw "только CLI, в файле не работает" +
    предупреждение; old `.gguf` notice; `selected_model` не очищается; toast
    задержки из payload `tunnel-restarting`; tunnel ranges валидируются в
    save_settings и parse_tunnel_launch (presence non-integer -> Err);
    list/browse/search ошибки -> Err, чистые парсеры; size-less 0 в конце;
    picker semantics. `parse_hf_models_response(status, body)` и
    `basalt_files_from_siblings(&Value)` тестируются на fixture JSON без сети.

## Контрольная таблица схемы (370 путей)
| Форма | Путей / имён | Контрол | Правило записи |
|---|---|---|---|
| `boolean` | - | checkbox | boolean |
| `number`/`integer` | - | number Input | конечное число, ошибка поля иначе |
| `string` | - | text Input | строка |
| `enum` (без type, включая mixed values) | 15 / 9 | Listbox с typed values | тип выбранного enum-значения (число остаётся числом); существующий тип не меняется |
| `const` (`version=2`) | 1 | readonly, absent "Задать 2" | 2 |
| `anyOf` | 11 / 8 | text Input | existing number + конечное число -> number; existing boolean (`kv-pool`) `true`/`false` -> boolean, иначе ошибка; absent/string -> string, кроме absent `kv-pool` `true` -> boolean true |
| existing array в `anyOf` (9 путей: `server.image-url-host`, `image-dir`, `script`, `allowed-host`, `cors-origin`, `engine.gpu`, `gpu-share`, `models[].gpu`, `gpu-share`) | 9 из 11 anyOf | textarea JSON-массива | по правилам array: JSON.parse, массив, типы элементов (`string|number` или `number`), invalid -> inline error, Save блокирован |
| multi-type 259: `string\|number` 245, `boolean\|string\|number` 10, `string\|integer` 2, `string\|integer\|null` 2 | 259 | text Input | existing string -> строка; existing number -> конечное число (integer где integer), иначе ошибка поля; existing boolean -> `true`/`false` -> boolean, иначе ошибка; existing null -> readonly; absent -> строка |
| `array` (`engine.control-vector-layer-range`, `models[0].control-vector-layer-range`) | 2 | textarea JSON-массива | JSON.parse; не массив/неверные типы элементов -> ошибка поля, Save блокирован |
| `null` (existing) | - | readonly | не меняется |
Во всех случаях non-finite/несоответствие типу -> inline error, Save
заблокирован; `write_basalt_config` type-guard дополнительно проверяет.

## Interfaces (заморожены до apply)

### AppSettings
```ts
interface AppSettings {
  basalt_path?: string;
  basalt_config_dir?: string;
  basalt_config_file?: string;
  basalt_api_key?: string;
  basalt_env_path?: string;
  basalt_url?: string;
  basalt_extra_args?: string;
  models_dir?: string;
  tunnel?: Partial<TunnelSettings>;
  selected_model?: string;
}
interface TunnelSettings {
  ssh_host: string; ssh_port: number; remote_spec: string;
  keepalive_secs: number;
  restart_delay_secs: number;     // default 10, 1..3600
  restart_max_attempts: number;   // default 0 = без лимита, 0..1000
}
```

### Rust
```rust
const MODEL_EXT: &str = "basalt";
const TUNNEL_HEALTHY_SESSION: Duration = Duration::from_secs(60);
fn is_model_ext(path: &Path) -> bool;
fn strip_model_ext(s: &str) -> String;
fn validate_model_id(model_id: &str) -> Result<(), String>;
fn validate_rfilename_syntax(rfilename: &str) -> Result<(), String>;
fn validate_rfilename(rfilename: &str, siblings: &[ModelFile]) -> Result<(), String>;
fn basalt_files_from_siblings(siblings: &[Value]) -> Vec<ModelFile>;
fn parse_hf_models_response(status: u16, body: &str) -> Result<Vec<Value>, String>;
fn parse_model_files_response(status: u16, body: &str) -> Result<Vec<ModelFile>, String>;
fn encode_model_id(model_id: &str) -> String; // percent-encode segments
fn effective_config_file(config: &Value) -> Option<PathBuf>;
fn merge_env_path(existing: &OsStr, configured: &str, sep: char) -> Option<OsString>;
fn path_list_separator() -> char; // ';' windows else ':'
fn tunnel_next_attempt(attempts: u32, session: Duration) -> u32; // >=60 -> 0 else +1
fn ssh_args(launch: &TunnelLaunch) -> Vec<String>;
fn api_key_file_name(pid: u32) -> String;
fn run_api_key_path_in(base: &Path, pid: u32) -> PathBuf;
fn write_api_key_file(path: &Path, key: &str) -> Result<(), String>;
fn is_pid_alive(pid: u32) -> bool;
fn cleanup_stale_key_files(run_dir: &Path, now: SystemTime, current_pid: u32);
fn finalize_download_with<F>(part: &Path, dest: &Path, old: &Path, mut rename_fn: F) -> Result<(), String>
  where F: FnMut(&Path, &Path) -> std::io::Result<()>;
fn recover_old_downloads(models_dir: &Path);

struct LaunchConfig {
  exe: String, dir: Option<String>, args: Vec<String>,
  env_path: Option<OsString>, used_fallback: bool,
  needs_api_key_file: bool, api_key: Option<String>,
  effective_config: Option<String>, ignored_manual_flags: Vec<String>,
}
fn launch_config(config: &Value) -> LaunchConfig;

#[derive(Serialize, Clone)]
pub struct LaunchPreview {
  pub exe: String, pub dir: Option<String>, pub args: Vec<String>,
  pub display: String, pub used_fallback: bool, pub redacted: bool,
  pub effective_config: Option<String>, pub ignored_manual_flags: Vec<String>,
}
#[derive(Serialize, Clone)]
pub struct LogLine { pub seq: u64, pub source: String, pub stream: String, pub text: String }
#[derive(Serialize, Clone)]
pub struct ModelFile { pub rfilename: String, pub size_bytes: u64 }

#[tauri::command] fn get_logs(since_seq: Option<u64>) -> Result<Vec<LogLine>, String>;
#[tauri::command] fn clear_logs(state: State<'_, AppState>);
#[tauri::command] async fn list_model_files(model_id: String) -> Result<Vec<ModelFile>, String>;
#[tauri::command] async fn download_model(app, model_id: String, rfilename: String,
  models_dir: Option<String>, overwrite: bool) -> Result<String, String>;
```
`AppState` содержит `logs: Arc<Mutex<LogBuffer>>` и
`secrets: Arc<RwLock<Vec<String>>>`. `download_model` чистая логика
проверяется через helpers; сетевые ошибки - `parse_hf_models_response`
fixtures.

## Детали по областям

### Models / HF
- `walk_models` (`lib.rs:1318-1323`), `normalize_model_key` (`:830-840`,
  `.basalt`/`-basalt`), `local_match` (`:878-901`), `build_catalog`
  (`:924-928`). `family_key` regex из решения 10.
- `browse_models`/`search_models` URL `filter=basalt`, тег `basalt`,
  `pipeline_tag` не обязателен; ответ через `parse_hf_models_response`
  (non-2xx/parse JSON -> Err). `list_model_files` `model_files_url`,
  `parse_model_files_response(status, body)` (non-2xx/invalid JSON -> Err,
  извлекает siblings и вызывает `basalt_files_from_siblings`: size-less 0,
  size desc, 0 в конце, rfilename asc), `validate_model_id` до URL;
  `encode_model_id` сегментов.
- `download_model`: `validate_model_id` + `validate_rfilename_syntax` до
  сети; после получения siblings `validate_rfilename(rfilename, siblings)`,
  до старта скачивания; локальное имя basename, коллизия -> Err с путём,
  `overwrite` через `finalize_download_with`;
  `recover_old_downloads(models_dir)` перед сканом и скачиванием; поток
  `.part`, ошибка потока удаляет `.part`.
- `list_local_models`/`scan_models_in` вызывают `recover_old_downloads(dir)`
  до скана.
- UI: empty state + notice `.gguf`, `selected_model` не очищается;
  `modelStem` `.basalt`; picker state/sequence/radiogroup; Download disabled
  без выбора; после success refresh local/catalog/badge.

### Запуск
- `effective_config_file` по решению 3 (fs check default; manual config
  извлекается токенами после parse_extra_args).
- `launch_config`: tokens = parse_extra_args; `explicit` = trim field;
  `manual_config` value; `default_config` fs; effective; `want_key`; strip
  по решению 6; `serve` structural if `effective_config.is_some() ||
  want_key`; strip leading `serve` only if structural; build args
  `[serve]? + [--config explicit|default]? + [--api-key-file]? + extra`;
  `ignored_manual_flags`; `model/alias` reject if effective; `api_key` =
  field or manual key; `secrets` for state = nonempty field + manual key;
  `env_path = merge_env_path(existing PATH, field, path_list_separator())`.
- `start_basalt` before spawn: write key file if needs; set secrets before
  spawn; `AppState.secrets` - shared `Arc<RwLock<Vec<String>>>`, drain читает
  его из AppState; clone снимка не используется. Restart reuses args/env/key
  file; cleanup on Stop, spawn error, supervisor exhaustion, tray quit; setup
  stale cleanup.
- `save_config` perms/tmp per решение 7; `save_settings` обновляет secrets
  при изменении ключа (и manual extra key), валидирует tunnel ranges.
- preview `render_display` маскирует `--api-key*` значения; `redacted`;
  `ignored_manual_flags`; `effective_config`; model/alias error.
- Settings UI новые поля; preview deps; Server hint; panel default
  effective config; сессионный override.

### Туннель
- `ssh_args` ровно; host `-` reject; stdin null, stdout/stderr piped.
- `TunnelLaunch` delay default 10, max 0; `parse_tunnel_launch`: отсутствует
  -> default; присутствует нечисловой/отрицательный/дробный/null/вне
  диапазона -> Err русский (delay 1..3600, max 0..1000).
- Supervisor: `failures = tunnel_next_attempt(failures, session)`; limit
  `max>0 && failures >= max` -> failed (payload attempts/delay), active=false,
  cleanup; else payload `{delay_secs}`, fixed delay loop with Stop check,
  spawn; spawn error `failures = tunnel_next_attempt(failures, 0)`, check
  limit, delay, retry. `TUNNEL_MAX_ATTEMPTS` удалить (лимит из настройки).
- UI fields + toast payload delay_secs fallback 10.

### Логи
- Ring 2000; `push`; clear keeps seq; drain stdout+stderr source/stream;
  stderr echo eprintln, stdout buffer only; redaction per решение 8 with
  shared `Arc<RwLock<Vec<String>>>`; `read()` per line.
- `get_logs(since)`; UI region/aria-live off, polling 1s, autoscroll,
  copy/clear, empty.

### Конфиг
- Схема import; resolver; schemaFields 370 / N; controls table; absent
  rows; RU_HINTS 30; fallback list 7; isSecretKey exact; CLI-only;
  version const warning/confirm; `setAtPath`; `check_types` append rules;
  panel effective default; `//` comment warning; strict JSON limit.

## ADR
- ADR-1: `--api-key-file` per-PID вместо `--api-key` при заполненном поле;
  docs index.md:79; cleanup и stale по dead PID.
- ADR-2: HF `filter=basalt` без `pipeline_tag` (измерено pipeline_tag=None).
- ADR-3: effective config с fs fallback; manual `--config` побеждает default,
  explicit побеждает manual.
- ADR-4: retry считает короткие сессии, reset 0; spawn не сбрасывает.
- ADR-5: динамический flatten схемы, 30 RU_HINTS. Точный список ключей с RU
  подписями и описаниями (остальные берут description схемы):
  `version`, `server.host`, `server.port`, `server.web-host`,
  `server.web-port`, `server.max-loaded-models`, `server.health-loading`,
  `server.max-payload-mib`, `server.max-queue`, `server.lazy`, `server.debug`,
  `server.open`, `server.allowed-host`, `server.cors-origin`, `models[].model`,
  `models[].alias`, `models[].gpu`, `models[].gpu-mode`, `models[].max-running`,
  `models[].vision`, `models[].kv`, `models[].max-context`,
  `models[].temperature`, `models[].top-p`, `engine.kv`, `engine.max-context`,
  `engine.vram-reserve-mib`, `engine.expert-cache`, `engine.resident-experts`,
  `engine.conversation-cache-disk-mib`. Скрипт `check_basalt_schema.mjs`
  проверяет, что ровно эти 30 ключей (по `registryKey`) есть в RU_HINTS и
  существуют в схеме. Точный список ключей с RU
  подписями и описаниями (остальные берут description схемы):
  `version`, `server.host`, `server.port`, `server.web-host`,
  `server.web-port`, `server.max-loaded-models`, `server.health-loading`,
  `server.max-payload-mib`, `server.max-queue`, `server.lazy`, `server.debug`,
  `server.open`, `server.allowed-host`, `server.cors-origin`, `models[].model`,
  `models[].alias`, `models[].gpu`, `models[].gpu-mode`, `models[].max-running`,
  `models[].vision`, `models[].kv`, `models[].max-context`,
  `models[].temperature`, `models[].top-p`, `engine.kv`, `engine.max-context`,
  `engine.vram-reserve-mib`, `engine.expert-cache`, `engine.resident-experts`,
  `engine.conversation-cache-disk-mib`. Скрипт `check_basalt_schema.mjs`
  проверяет, что ровно эти 30 ключей (по `registryKey`) есть в RU_HINTS и
  существуют в схеме.
- ADR-6: без resume; атомарная `.old.<nanos>` финализация + recovery.

## Verification strategy
Unit (Rust):
- extension, family regex real names (`Qwen4-35B-A3B-Q8_0`, `Q8_0`,
  `Q4_0`, `Q6_K`, `UD-Q4_K_XL`, `UD-IQ1_M`, `NVFP4`, `NVFP4-DQ6_K`, `DQ8`,
  `Qwen3.8-FN-*`), exact no quant strip.
- `parse_hf_models_response` fixtures: 200 valid, 404/non-2xx, invalid JSON;
  `basalt_files_from_siblings` filter/sort/size 0; `validate_model_id`
  allowlist cases incl `../x`, `a?b/c`, `a#b/c`, `a/b/c`, `/a`, `a/`, `a//b`,
  `a\b`, `%2e%2e`, `C:x`; `validate_rfilename_syntax` до сети и
  `validate_rfilename` после siblings incl `C:x.basalt`,
  `/x.basalt`, `C:/x.basalt`, `a\b`, `sub/x.basalt`, control, length >512,
  segment spaces/parens accepted, spaces trailing; encode_model_id.
- `launch_config`: effective config explicit/manual/default/none;
  `legacy_serve_preserved` (`serve --port 8080` stays); `serve --config` with
  effective; dedupe 8 forms + quoted values with spaces + trailing flag +
  next-token-starts-dash; manual config vs default; explicit wins manual;
  model/alias both forms; no key legacy manual stays; secrets field+manual.
- `merge_env_path` both separators, empty -> None, inherited preserved;
  `tunnel_next_attempt` reset 0/short +1; existing test updated; `ssh_args`;
  host dash; `parse_tunnel_launch` absent defaults, `"abc"`, `-1`, `1.5`,
  `null`, 0/4000/1001 errors.
- supervisor short delay/Stop/exhaustion (fake ssh), stdin EOF via stub;
  `finalize_download_with` success/existing/first rename fail/second rename
  fail/old removed; `recover_old_downloads` sweep (dest отсутствует -> restore
  newest old; dest есть -> old удалён; вложенные); `parse_model_files_response`
  fixtures 200/404/500/invalid JSON; `check_types` append models empty,
  models object, invalid string append, existing type change; `setAtPath`
  pure TS logic (src/lib/config.ts) automated by scripts/check_config_helpers.mjs.
- logs ring cap/overflow, get_logs since, clear keeps seq; redaction raw,
  URL-encoded, `+` encoded, short <6; `current_secret` save_settings/spawn/
  restart/Stop; permissions Unix config.json/tmp 0600 always, dirs 0700, run key 0600;
  stale cleanup dead/live/current pid and 24h.

Frontend/build:
- `npm run build` (tsc+vite).
- `node --experimental-strip-types scripts/check_config_helpers.mjs`: pure
  `setAtPath` из `src/lib/config.ts` (отсутствующий `models` -> `[{}]`,
  `models: []` -> entry, вложенные массивы/объекты).
- `node scripts/check_basalt_schema.mjs`: 208 names, 370 rows,
  1/43/162/164, 7 no-desc exact list, 15 enum paths/9 names, 11 anyOf
  paths/8 names, 259 multi-type (245/10/2/2), 2 array paths, 30 RU_HINTS;
  prints `OK 208 names / 370 rows`.
- UI checks: `npm run build`, project UI checklist
  (`/mnt/data/projects/basalt-manager/CLAUDE.md` verification protocol),
  screenshots 375/768/1280, keyboard pass, states; map QA-10/QA-11.
- Windows: pure logic tested on Linux; Windows job absent, Windows branches
  not compiled/run in CI (state honestly).

Docs: README, feature-map, reference/README.md, tasks D-3 archive order.
