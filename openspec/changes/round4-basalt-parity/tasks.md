# Tasks: round4-basalt-parity

## Interfaces (заморожены, см. design.md -> Interfaces)
JS-аргументы camelCase: `modelId`, `rfilename`, `modelsDir`, `overwrite`,
`sinceSeq`, `path`, `value`, `stamp`, `config`.

```ts
interface AppSettings { basalt_path?: string; basalt_config_dir?: string;
  basalt_config_file?: string; basalt_api_key?: string; basalt_env_path?: string;
  basalt_url?: string; basalt_extra_args?: string; models_dir?: string;
  tunnel?: Partial<TunnelSettings>; selected_model?: string }
interface TunnelSettings { ssh_host: string; ssh_port: number; remote_spec: string;
  keepalive_secs: number; restart_delay_secs: number; restart_max_attempts: number }
interface ModelFile { rfilename: string; size_bytes: number }
interface LogLine { seq: number; source: "basalt" | "ssh"; stream: "stdout" | "stderr"; text: string }
interface LaunchPreview { exe: string; dir: string | null; args: string[];
  display: string; used_fallback: boolean; redacted: boolean;
  effective_config: string | null; ignored_manual_flags: string[] }
```

## Backend (src-tauri/src/lib.rs)

- [x] B-1  `MODEL_EXT="basalt"`, `is_model_ext`, `strip_model_ext`;
      заменить `walk_models` (lib.rs:1318-1323), `normalize_model_key`
      (:830-840: `.basalt`/`-basalt`, exact НЕ снимает quant), `local_match`
      (:878-901), `build_catalog` (`local_file` = `<file>.basalt`, :924-928).
      Тест `model_ext_case_insensitive`.
- [x] B-2  `family_key` (:843-875): quant-регекс с якорем конца
      `(?i)(?:UD-(?:IQ|Q)\d+(?:_[A-Z0-9]+)*|NVFP4(?:-DQ\d+(?:_K)?)?|DQ\d+(?:_K)?|Q\d+(?:_[A-Z0-9]+)*|MXFP8|FP8|FP4|BF16|F16|F32)$`.
      Тесты: `Qwen4-35B-A3B-Q8_0` -> `qwen4-35b-a3b`; `Qwen3.8-FN-Q8_0` ->
      `qwen3.8-fn`; `Qwen3.8-FN-UD-IQ1_M` -> `qwen3.8-fn`; `Q4_0`, `Q6_K`,
      `UD-Q4_K_XL`, `NVFP4`, `NVFP4-DQ6_K`, `DQ8`, `Qwen3.8-FN-NVFP4-DQ8 -> qwen3.8-fn`.
- [x] B-3  URL-хелперы `catalog_url(limit)`, `search_url(q, limit)`,
      `encode_model_id` (percent-encode сегментов); `filter=basalt`, без
      обязательного `pipeline_tag`; чистые парсеры
      `parse_hf_models_response(status, body)` (non-2xx/invalid JSON -> Err) и
      `basalt_files_from_siblings(&Value)` (только `.basalt`, size-less 0,
      size desc, 0 в конце, rfilename asc). `browse_models` (:959-1017),
      `search_models` (:1019-1075) используют парсеры; ошибки -> Err.
      Фикстуры JSON (valid, 404/500, invalid JSON) без сети.
- [x] B-4  `ModelFile`, `validate_model_id`: regex
      `^[A-Za-z0-9][A-Za-z0-9._-]{0,95}/[A-Za-z0-9][A-Za-z0-9._-]{0,95}$` и
      запрет подстроки `..`; `parse_model_files_response(status, body)`
      (non-2xx/invalid JSON -> Err; 200 -> siblings через
      `basalt_files_from_siblings`); `list_model_files(model_id)` (валидация
      до URL, `model_files_url`, `parse_model_files_response`, ошибки -> Err);
      фикстуры 200/404/500/invalid JSON;
      регистрация в `invoke_handler` (:22-44). Тесты `../x`, `a?b/c`,
      `a#b/c`, `a/b/c`, `/a`, `a/`, `a//b`, `a\b`, `%2e%2e/x`, `-a/b`,
      `ok/repo`, `org/model.v1_test`.
- [x] B-5  `validate_rfilename_syntax(rfilename)` до сети: относительный
      POSIX путь; сегменты `[A-Za-z0-9._()+ -]+`; без `.`/`..`/пустых
      сегментов; без `\`; не начинается с `/`; без буквы диска
      (`^[A-Za-z]:`); без control; длина <=512; `.basalt` ci. Точное
      совпадение с sibling - отдельно `validate_rfilename(rfilename,
      siblings)` после получения списка siblings, до старта скачивания.
      Тесты `/x.basalt`, `C:/x.basalt`, `C:x.basalt`, `\\x.basalt`,
      `sub\\x.basalt`, `../x.basalt`, `a/./b.basalt`, `a//b.basalt`,
      control, длина >512, `sub/x.basalt` (принимается при наличии), имена
      с пробелом/скобками (принимаются).
- [x] B-6  `download_model(model_id, rfilename, models_dir, overwrite)`:
      до сети `validate_model_id` + `validate_rfilename_syntax`; после
      получения siblings - `validate_rfilename(rfilename, siblings)` до
      старта скачивания; локальное имя = basename; коллизия basename без
      overwrite -> Err с путём существующего файла; без resume; отмена и
      резюм не реализованы, `.part` удаляется при ошибке потока; `finalize_download_with<F>(part, dest, old,
      rename_fn)` (инъекция rename): dest exists -> rename dest ->
      `<dest>.old.<nanos>` (сбой первого -> dest не тронут, Err); rename part
      -> dest (сбой второго -> recovery old -> dest, Err с путём old); успех
      -> удалить old best-effort. `recover_old_downloads(models_dir)` обходит
      каталог рекурсивно (глубина 4): `<base>.old.<digits>`; dest отсутствует
      -> rename newest old -> dest (остальные old того же dest удалить); dest
      существует -> удалить old best-effort. Вызывать перед сканом
      (`scan_models_in`/`list_local_models`) и перед download. Удалить
      `pick_largest_gguf`/fallback. Тесты всех веток finalize + recovery
      sweep (restore/delete/nested/multiple old) под `test_dir`.
- [x] B-7  `effective_config_file`: explicit `basalt_config_file`; иначе
      manual `--config`/`--config=` из tokens extra (default НЕ подставляется);
      иначе существующий `<basalt_config_dir>/basalt_config.json`; иначе None.
      `LaunchConfig` + `launch_config`: tokens = `parse_extra_args`; strip по
      токенам: при explicit - `--config` + следующий (если есть и не `-`) или
      `--config=`; при want_key - `--api-key`, `--api-key=`, `--api-key-file`,
      `--api-key-file=` (+ значение только если не `-`); trailing флаг
      вырезается, следующий `-` не съедается; `ignored_manual_flags`;
      structural `serve` при effective_config или want_key; ведущий `serve`
      стрипается только если structural, иначе остается (legacy); argv
      `[serve]? + [--config explicit|default]? + [--api-key-file path]? +
      extra_tokens`; manual config не вырезается и structural `--config` не
      добавляется; отказ `--model/--model=/--alias/--alias=` при effective
      config; `LaunchConfig.api_key = field else manual --api-key`; secrets =
      field + manual key. Тесты: explicit/manual/default/none;
      `legacy_serve_preserved`; `serve --config` при effective; 8 dedupe
      форм (`--config`, `--config=`, `--api-key`, `--api-key=`,
      `--api-key-file`, `--api-key-file=`, ведущий `serve`, хвостовой
      `--config`); quoted values with spaces; next-token starts `-`;
      manual-vs-default; explicit-vs-manual; model/alias both forms; legacy
      manual key stays.
- [x] B-8  `merge_env_path(existing: &OsStr, configured: &str, sep: char) ->
      Option<OsString>`: configured trim/пусто -> None; split by sep (trim,
      drop empty); existing split через `std::env::split_paths`; ручная
      склейка через sep (не join_paths). `path_list_separator()` -> `;`
      Windows, `:` иначе. Spawn/restart `cmd.env("PATH", ...)` при Some.
      Тесты на Linux с `;` и `:`, пусто -> None, inherited сохранён.
- [x] B-9  api-key файл: `api_key_file_name(pid)` = `api-key.<pid>`,
      `run_api_key_path_in(base, pid)`, `write_api_key_file(path, key)`:
      каталоги config и run 0700 на Unix (create_dir_all + best-effort
      set_permissions 0700); запись атомарная через tmp 0600 + sync + rename
      + set_permissions 0600 (ошибка = ошибка запуска). Cleanup: Stop, spawn
      error, supervisor exhaustion, tray quit. Setup `cleanup_stale_key_files`:
      удалить `api-key.<pid>` только если mtime >24ч, pid != current и
      `!is_pid_alive(pid)`; живой второй экземпляр не трогать. `save_config`
      (:1518-1539): Unix tmp 0600 + sync + rename + set_permissions 0600
      (ошибка chmod = ошибка записи), config.json и tmp ВСЕГДА 0600 на Unix
      (независимо от ключа), каталоги config/run 0700 (best-effort и на
      существующий). Unix-тесты под `test_dir` (помощники с base/path, не
      `dirs::config_dir`).
- [x] B-10 `render_display`/`preview_basalt_launch` (:1480-1504):
      маскировать `--api-key <v>`/`--api-key=<v>` в display и args,
      `redacted=true`, `effective_config`, `ignored_manual_flags`; значение
      поля не в argv; model/alias error в preview. Тесты
      `preview_masks_api_key`, `preview_matches_launch`.
- [x] B-11 Туннель: `TunnelLaunch` + delay default 10 (1..3600), max default
      0 (0..1000); `ssh_args(&TunnelLaunch)` без `--`; host `-` reject; stdin
      null, stdout/stderr piped; `tunnel_next_attempt(attempts, session)`:
      >=60s -> 0, иначе +1; supervisor: `failures = tunnel_next_attempt(
      failures, session)`, limit `max>0 && failures >= max` -> failed, иначе
      фиксированная пауза (Stop прерывает) + spawn; spawn error `failures =
      tunnel_next_attempt(failures, 0)` + проверка лимита. Удалить
      `TUNNEL_MAX_ATTEMPTS` (константа и использование в supervisor);
      сохранить/обновить тест `tunnel_attempts_count_consecutive_short_sessions`
      (lib.rs:2774-2786) без этой константы, под reset 0. Тесты: `ssh_args_matches_script`,
      stdin EOF через stub, supervisor short delay/Stop/limit/healthy reset,
      spawn error limit.
- [x] B-12 `validate_keepalive` (:1794-1806) расширить delay 1..3600 (0 ->
      "минимум 1 с") и max 0..1000; `save_settings` вызывает. `parse_tunnel_
      launch`: отсутствующий ключ -> дефолт; присутствующий нечисловой/
      строковый/отрицательный/дробный/null/вне диапазона -> Err русский (не
      молчаливый дефолт). Тесты `"abc"`, `-1`, `1.5`, `null`, 0, 4000, 1001,
      отсутствие -> дефолты. Событие `tunnel-restarting` payload
      `{ delay_secs }`.
- [x] B-13 Логи: `LogLine`, `LogBuffer { next_seq, lines }`, `LOG_CAP=2000`;
      `redact_log_line(line, secrets)`: regex + литерал >=6 + percent-encoded
      (`urlencoding::encode(secret)` и `+`-вариант для пробелов, >=6) +
      `--api-key*`/`--api-key-file*` значения -> `[REDACTED]`; `spawn_log_drain`
      для stdout+stderr с source/stream; заменить `stderr_buffer` (:166);
      оба потока piped (:271,364,565); stderr eprintln, stdout только буфер.
      Тесты raw, URL-encoded, `+`, короткий <6 не ломает лог.
- [x] B-14 `secrets: Arc<RwLock<Vec<String>>>` в `AppState`; drain читает
      shared-состояние; состав = непустой `basalt_api_key` + значение ручного
      `--api-key` из extra args (оба, если есть); обновлять перед spawn/
      restart, в `save_settings`, очищать при Stop. Тесты `current_secret_
      updated_on_save_settings`, spawn/restart/stop.
- [x] B-15 `get_logs(since_seq)` -> строки `seq > since` по возрастанию;
      `clear_logs` очищает buffer без сброса seq; регистрация (:22-44).
      Тесты кольца (2000, переполнение), `get_logs_since`, clear.
- [x] B-16 `check_types` (:1615-1651): существующие индексы строго; append
      (`b.len() >= a.len()`) разрешен: для `models` каждый appended элемент -
      object с непустой строкой `model`; для прочих массивов при непустом
      original тип нового элемента = тип элементов original (скаляр того же
      JSON-типа), при пустом original - скаляр string/number/boolean; иначе
      Err. Тесты: `models: []` -> `[{model:"m.basalt"}]`; смена типа
      `models[0].model` -> Err; append строки в `models` -> Err; append
      неверного типа в прочий массив -> Err.

## Frontend (src/App.tsx, src/data)

- [x] F-1  `src/data/basalt_config.schema.json` (sha256
      `918f75c04c4b34e5d9c2306328db52c19a825fdaa6170cdd76a618ae6641863f`).
      `resolveJsonModule` уже true (`tsconfig.json:10`).
- [x] F-2  `resolveSchemaNode` (`$ref/$defs`, `allOf`, `enum` без type,
      `anyOf`, `const`, `$ref` в items); `schemaFields()`: пустой/отсутствующий
      `models` -> 370 путей (шаблон `models[0]`), 208 имён, блоки
      1/43/162/164; N >= 1 -> 206 + 164*N; по 370 путям 15 enum/9 имён,
      11 anyOf/8 имён, 259 multi-type (245/10/2/2), 2 array; 7 no-description;
      RU_HINTS 30 (список design); контролы по таблице design. Скрипт F-11
      проверяет.
- [x] F-3  Панель конфига: default = effective config (explicit, иначе
      manual --config, иначе default файл; сессионный выбор - override
      панели); объединение реальных листьев и schemaFields(); absent
      "не задано", "Показать все (370)", поиск; контролы: boolean, number,
      string, enum Listbox typed, const readonly/"Задать 2", anyOf text
      (existing array в anyOf -> textarea JSON), multi-type text с правилами
      типа, array textarea JSON с валидацией,
      null readonly; ошибки полей блокируют Save; version !=2 warning +
      подтверждение; CLI-only не в absent, при raw "только CLI, в файле не
      работает" + предупреждение; `isSecretKey` exact set; маски; dirty;
      `//`-комментарии warning. Проверка: `npm run build` + UI-сценарий.
- [x] F-4  Pure `setAtPath` (и `flattenLeaves` при необходимости) вынести в
      `src/lib/config.ts`: создаёт `{}`/`[]`/`models[0]` (отсутствующий
      `models` -> `[{}]`); фронт валидирует append-типы по схеме; backend
      `check_types` B-16. Node unit-тест
      `scripts/check_config_helpers.mjs` (`node --experimental-strip-types
      scripts/check_config_helpers.mjs`): отсутствующий `models` -> `[{}]`,
      `models: []` -> `[{...}]`, вложенные пути.
- [x] F-5  Settings: `basalt_config_file` (Input + json picker),
      `basalt_api_key` (password + показать/скрыть, `aria-pressed`),
      `basalt_env_path` (Input + folder picker, разделитель ОС, пример);
      disabled до loaded, dirty, в `handleSaveSettings` (:800-850).
- [x] F-6  Preview effect (:491-511): новые поля, effective config,
      `ignored_manual_flags` warning, `redacted`, model/alias error
      `role=alert` + Start disabled; api-key не логируется.
- [x] F-7  Server hint (:1004-1007): при effective config "Модели задаются в
      конфиге Basalt: <path>"; иначе старая подсказка.
- [x] F-8  Tunnel settings: delay (1..3600, default 10), max (0..1000,
      default 0), inline ошибки, `DEFAULT_TUNNEL` (:209-214), Save; toast
      `tunnel-restarting` берёт `delay_secs` из payload (fallback 10, убрать
      хардкод :432-433).
- [x] F-9  Models: `modelStem` `.basalt`; empty state/tooltip, old `.gguf`
      notice, `selected_model` не очищается; picker `{modelId, requestSeq,
      files, loading, error}`, stale guard; `role="radiogroup"
      aria-label="Файл модели"`, roving tabindex, стрелки/Home/End, Enter
      выбирает, Escape закрывает и возвращает фокус на Download; Download
      disabled без выбора; size-less 0; empty "В репозитории нет .basalt
      файлов"; collision error; badge refresh после success.
- [x] F-10 Логи: панель Server после туннеля, polling 1с `get_logs`,
      накопление по seq, копировать/очистить, автоскролл, `role="region"
      aria-label="Лог процессов" aria-live="off"`, empty "Логов пока нет".
- [x] F-11 `scripts/check_basalt_schema.mjs`: JSON parse/resolver; проверяет
      208 имён, 370 путей, 1/43/162/164, 7 no-description (точный список),
      15 enum-путей/9 имён, 11 anyOf-путей/8 имён, 259/(245,10,2,2), 2
      array, 30 RU_HINTS; exit 0 и строка `OK 208 names / 370 rows`.
- [x] F-12 Убрать `.gguf` из продуктовых строк; `grep -rni "gguf"
      src/ src-tauri/src/lib.rs` пуст, кроме теста, что `.gguf`
      игнорируется, и ровно одной UI-строки уведомления "старые .gguf
      игнорируются, Basalt использует .basalt" в `src/App.tsx`. Проверено:
      `npm run build`, `node --experimental-strip-types scripts/check_config_helpers.mjs`,
      `node scripts/check_basalt_schema.mjs`, `node scripts/check_status_parse.mjs`,
      `grep -rni "gguf" src/`. UI-скриншоты и полный UI-checklist не приложены.

## Tests / verification

- [x] T-1  `cd src-tauri && cargo test`: все новые тесты; сохранить
      `tunnel_attempts_count_consecutive_short_sessions` (обновить reset 0,
      явная ссылка на lib.rs:2774-2786); никаких cfg(windows)-тестов.
- [x] T-2  Обновить существующие тесты под `.basalt`: `scan_models_in_roundtrip`
      (:2328), `scan_skips_dirs_and_non_gguf` (:2351), `family_key_*`,
      `download_url_targets_largest_sibling` -> list/validation,
      `preview_matches_launch`, `write_basalt_config_core`.
- [x] T-3  `npm run build` зелёный;
      `node --experimental-strip-types scripts/check_config_helpers.mjs`
      зелёный; `node scripts/check_basalt_schema.mjs` печатает
      `OK 208 names / 370 rows` (плюс проверяет 15/11/259/2, 30 RU_HINTS,
      7 no-description).
- [x] T-4  Чистые фикстуры без сети: `parse_hf_models_response` и
      `parse_model_files_response` (200/404/500/invalid JSON),
      `basalt_files_from_siblings` (size-less 0 в конце,
      сортировка), `validate_model_id`/`validate_rfilename` allowlist cases.
- [ ] T-5  Stub Basalt (argv/env в файл): start + restart одинаковы; explicit/
      manual/default effective config; `legacy_serve_preserved`; dedupe 8 форм
      + quoted values; PATH `;`/`:`; `--model`/`--alias` (обе формы)
      отклонены; ключ не в argv; per-PID cleanup Stop/spawn error/supervisor
      exhaustion/tray quit; stale dead pid >24ч. (частично: unit-level, без процессного stub)
- [ ] T-6  Stub ssh/supervisor: `ssh_args`, stdin EOF; короткая задержка;
      Stop в паузе; max=3 три коротких -> failed; max=0 без failed; spawn
      error limit; healthy session reset 0 + снова max коротких; hand-edited
      `"abc"`/`-1`/`1.5`/`null` -> Err; toast payload delay. (частично: unit-level, без процессного stub)
- [ ] T-7  Логи: ring 2000/переполнение; `get_logs(since)`; clear не сбрасывает
      seq; redaction raw, URL-encoded, `+`, короткий <6; shared secrets
      обновляется в save_settings/spawn/restart и очищается Stop.
      (Частично: покрыто helper/unit-тестами; process-тесты lifecycle secrets/cleanup
      для save_settings/spawn/restart/Stop не выполнены, backend дополняет helper-тесты.)
- [x] T-8  Конфиг: пустой -> 370; задать `server.debug`, `models[0].model`,
      `engine.kv`; enum typed; anyOf/multi-type правила; array textarea JSON
      invalid -> ошибка; models [] -> entry; смена типа существующего ->
      Err; append строки -> Err; version 3 warning; CLI-only labels; `.bak`/
      stamp/readonly/symlink/permissions; save_config config.json/tmp 0600
      always, dirs 0700 Unix (с ключом и без).
- [x] T-9  Модели: validation order (`validate_model_id` +
      `validate_rfilename_syntax` до сети; `validate_rfilename` после
      siblings); picker requestSeq/stale, radiogroup keyboard, empty,
      size-less, collision, finalize success/existing/first-rename-fail/
      second-rename-fail/recovery sweep (`recover_old_downloads`: restore/
      delete/nested/multiple old), no resume; отмена активного скачивания не
      реализована (вне scope); family acceptance реальных имён
      (`Qwen4-35B-A3B-Q8_0`, `Qwen3.8-FN-Q8_0`, `Qwen3.8-FN-UD-IQ1_M`).
- [ ] T-10 `models_dir`: после Save caption/список/каталог обновлены, до
      Save нет; old `.gguf` notice; `selected_model` не очищен. (Оставлено `[ ]`: регрессионная проверка есть только на code-level, `appliedModelsDir` guard, без UI-прогона.)

## Docs / inventory

- [x] D-1  `README.md`: `.basalt`, effective config, api-key file, PATH,
      tunnel delay/max (1..3600), logs, new commands/signatures, no-resume,
      strict JSON limit, Windows CI limit.
- [x] D-2  `openspec/feature-map.md`: M-01..M-05, S-01, ST-01/04/10, T-10,
      SYS-02, logs row; old `.gguf` notice.
- [x] D-3  Baseline/archive: `ux-fixes-round3` уже архивирован 2026-12-14 в
      `openspec/changes/archive/2026-12-14-ux-fixes-round3/`; канон содержит
      REQ-basalt-001..016. round4 применяется поверх канона; порядок:
      применить round4 после уже выполненного архива round3, затем
      архивировать round4 в тот же канон. Номера 017..021 / 004..006
      свободны (проверено).
- [x] D-4  `reference/README.md` с точным argv обоих скриптов (ключ
      `<REDACTED>`); `.ps1` в репо не добавлять; живой Windows-прогон
      отметить как невыполненный.
