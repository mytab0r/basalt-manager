# Proposal: round4-basalt-parity

## Summary
Приложение должно заменить два PowerShell-скрипта владельца (`start-basalt.ps1`
и `tunnel-to-vps.ps1`) и работать с настоящим форматом Basalt: модели
`.basalt`, полная схема `basalt_config.json`, панель логов процессов.
Основание: публичные `docs/configuration/models.md`,
`docs/configuration/index.md` и `basalt_config.schema.json` проекта
`jesdga95/basalt` (снимок 2026-12-14, sha256
`918f75c04c4b34e5d9c2306328db52c19a825fdaa6170cdd76a618ae6641863f`),
код `src-tauri/src/lib.rs`, `src/App.tsx`, `openspec/feature-map.md`.

## Baseline
- Канонические спеки: `openspec/specs/basalt/spec.md` (REQ-basalt-001..016),
  `openspec/specs/ssh-tunnel/spec.md` (REQ-tunnel-001..003).
- `ux-fixes-round3` уже архивирован в канон 2026-12-14
  (`openspec/changes/archive/2026-12-14-ux-fixes-round3/`); отдельной
  неархивированной дельты нет.
- Эта change применяется поверх канона: MODIFIED REQ-basalt-003, 004, 008,
  010, 011, 012, 016; ADDED REQ-basalt-017..021; ADDED REQ-tunnel-004..006.
- Порядок apply: только после архива round3 (уже выполнено). D-3 фиксирует
  это в tasks.

## Problem / motivation
1. Basalt использует `.basalt`. В коде `.gguf` захардкожен в 75 местах
   (3 в `src/`, 63 в `src-tauri/src/lib.rs`, 9 в `README.md`/
   `openspec/feature-map.md`): скан, каталог/поиск по тегу `gguf`,
   скачивание, family/бейджи, тексты UI. Репозитории Basalt имеют
   `library_name=basalt`, тег `basalt` и много `.basalt` файлов разных
   квантов (измерено: `jesdga/Qwen3.8-Flash-Next-Basalt` - 11 файлов,
   70..192 GB). Автовыбор одного файла неверен: нужен явный выбор.
2. Запуск не воспроизводит `start-basalt.ps1`: нет `--config`,
   `--api-key-file`, PATH-префикса из venv CUDA DLL и подкоманды `serve`.
   Канонический REQ-basalt-003 запрещал структурированные поля до живого
   `--help`; gate#1 разрешил их на основе публичной документации
   (`docs/configuration/index.md:14,41,78-79`), парсер extra args не
   меняется (MODIFIED REQ-basalt-003).
3. `spawn_ssh` почти совпадает со скриптом, но supervisor использует
   растущую задержку и лимит, который не может сработать на реальном обрыве:
   `ssh` успешно спавнится против недоступного хоста
   (`lib.rs:135-149,600-670`). Нужны фиксированная задержка, счётчик
   коротких сессий и явный контракт лимита.
4. Логи процессов не видны: `spawn_stderr_drain` читает только stderr в
   общий буфер 200 строк без источника; stdout отбрасывается; секрет
   `--api-key` отдельно не маскируется (`lib.rs:166-202,271,364,565`).
5. Панель конфига покрывает 13 ключей. Схема Basalt содержит 208 уникальных
   имён и 370 редактируемых путей для пустого конфига: `version` 1,
   `server` 43, `engine` 162, `models[]` 164 на индекс. Остальные ключи
   raw, отсутствующие не видны.
6. `rfilename` из HF может содержать подпапки и опасные сегменты; текущая
   проверка basename не отвергает абсолютные пути и не защищает от коллизии
   локальных имён.

## Scope

### In scope
- Один хелпер `.basalt` (case-insensitive) на бэкенде и фронте; замена всех
  продуктовых `.gguf` в скане, каталоге, поиске, скачивании, family, бейджах,
  UI, README, feature-map.
- HF: каталог/поиск по тегу `basalt` (`filter=basalt`), ошибки сети/non-2xx/
  parse возвращаются как Err (`parse_hf_models_response`,
  `parse_model_files_response`); список `.basalt` файлов с размерами
  (size-less `size_bytes=0` в конце), явный выбор файла; allowlist-валидация
  `model_id` и синтаксиса `rfilename` до сети, точное совпадение с sibling
  после получения списка; атомарная финализация `.old.<nanos>` с recovery
  sweep без resume и без отмены активного скачивания.
- Запуск: `basalt_config_file`, `basalt_api_key`, `basalt_env_path`;
  effective config: `basalt_config_file` (поле) > ручной `--config` из extra
  args (manual побеждает default, но не поле) > существующий
  `<basalt_config_dir>/basalt_config.json`; argv
  `[serve]? + [--config explicit|default]? + [--api-key-file path]? + extra`;
  ведущий `serve` стрипается только если `serve` добавлен структурно;
  один `launch_config` для preview/spawn/restart; PATH-префикс через
  `merge_env_path`; при непустом `basalt_api_key` значение только через файл
  `<run>/api-key.<pid>` (ручные `--api-key*` вырезаются с предупреждением),
  при пустом поле ручной `--api-key` из extra args остается, его значение
  добавляется в redaction; маскирование в preview/UI/логах; отказ
  `--model`/`--alias` (включая `=`) при effective config.
- Туннель: argv 1:1 со скриптом, stdin null, `restart_delay_secs` (default
  10, минимум 1), `restart_max_attempts` (0 = без лимита; >0 = число
  последовательных коротких сессий до failed), `TUNNEL_HEALTHY_SESSION=60`,
  `tunnel_next_attempt`; toast берёт задержку из события.
- Логи: ring buffer 2000 строк `{seq, source, stream, text}`, stdout+stderr
  обоих процессов, `get_logs(since_seq)`, `clear_logs`, панель Server,
  копировать/очистить/автоскролл/a11y, redaction ключа (литерал >=6, raw и
  percent-encoded варианты) и `--api-key*`/`--api-key-file*`; shared
  `Arc<RwLock<Vec<String>>>` обновляется в save_settings/spawn/restart.
- Конфиг Basalt: вендоренная схема, резолвер `$ref/$defs/allOf/enum без
  type/anyOf/const/$ref в items`, 208 имён и 370 путей, absent "не задано",
  RU-словарь 30 частых ключей, description схемы для остальных, fallback для
  7 строк без description, version const 2 readonly, предупреждение при
  version != 2, CLI-only ключи не в absent-списке.
- Скрипт-паритет: `reference/README.md` с точным argv (ключ `<REDACTED>`);
  сами `.ps1` в репо не кладутся.

### Out of scope
- Resume/HTTP Range для 70..192 GB и отмена активного скачивания (команды
  cancel нет): повтор начинает заново; `.part` не resumable и удаляется при
  ошибке потока (при закрытии/убийстве процесса `.part` может остаться). Это
  явный лимит.
- Автоматическая передача `--model` из `selected_model`.
- OS keyring для секрета (новая зависимость).
- Отдельные UI-кнопки add/remove элементов массивов: существующие массивы
  (включая array-ветку 9 anyOf-путей) редактируются как JSON textarea с
  валидацией; отсутствующий anyOf по умолчанию задается строкой (для
  `kv-pool` литерал `true` -> boolean).
- Полный ручной перевод всех 208 описаний.
- Живой Windows-прогон `ssh.exe`/Basalt; CI Windows-ветки rename/ACL не
  исполняет.
- Внешние туннели/процессы в логах.
- Комментарии `//` в `basalt_config.json`: панель читает strict JSON и при
  сохранении их теряет (документированный лимит).
- i18n, `get_model_info` UI, прочие пункты backlog.

## Impacted domains
- `basalt`: запуск, модели, скачивание, скан, логи, конфиг.
- `ssh-tunnel`: argv, stdin, supervisor, задержка/лимит.
- Файлы: `src-tauri/src/lib.rs` + tests, `src/App.tsx`,
  `src/data/basalt_config.schema.json` (новый),
  `scripts/check_basalt_schema.mjs` (новый), `reference/README.md` (новый),
  `README.md`, `openspec/feature-map.md`.

## Acceptance criteria
- QA-1: Продуктовый код и UI не используют `.gguf` как модель:
  `grep -rni "gguf" src/ src-tauri/src/lib.rs` пуст, кроме теста, что
  `.gguf` игнорируется, и ровно одной UI-строки уведомления "старые .gguf
  игнорируются, Basalt использует .basalt" в `src/App.tsx`. Скан папки с `M.basalt`, `X.BASALT`, `old.gguf`
  возвращает `M`, `X`; empty state говорит "старые .gguf игнорируются,
  Basalt использует .basalt"; `selected_model` не очищается молча.
- QA-2: `browse_models`/`search_models` используют `filter=basalt` и тег
  `basalt`, не `gguf`; `parse_hf_models_response` и
  `parse_model_files_response` на fixture 404/500/invalid JSON возвращают Err
  (не пустой каталог). `list_model_files` возвращает все
  `.basalt` siblings, size-less `size_bytes=0` и последними.
- QA-3: Многофайловый репозиторий показывает выбор файла с размерами;
  Download disabled без выбора; ответ списка применяется только для
  выбранного репо (requestSeq); панель `role="radiogroup"` со стрелками/
  Home/End/Enter/Escape и возвратом фокуса; пустой список `.basalt` - empty
  state; после успеха badge/список обновляются.
- QA-4: Allowlist: `model_id` по regex
  `^[A-Za-z0-9][A-Za-z0-9._-]{0,95}/[A-Za-z0-9][A-Za-z0-9._-]{0,95}$` без
  `..`; отвергает `../x`, `a?b/c`, `a#b/c`, `a/b/c`, `/a`, `a/`, `a//b`,
  `a\b`, `%2e%2e/x`. `validate_model_id` и синтаксис `rfilename`
  проверяются до сети; точное совпадение с sibling - после получения списка
  siblings, до старта скачивания. `rfilename` - относительный POSIX путь, сегменты
  `[A-Za-z0-9._()+ -]+`, без `.`/`..`/пустых, без `\`, без ведущего `/`,
  без буквы диска (`C:x.basalt`), без control, <=512, `.basalt` ci, точное
  совпадение с sibling; локальное имя = basename; коллизия возвращает
  ошибку с путём существующего файла без overwrite.
- QA-5: Effective config: explicit `basalt_config_file`; иначе ручной
  `--config` из extra args (manual побеждает default, не подставляется
  `<dir>/basalt_config.json`); иначе существующий
  `<basalt_config_dir>/basalt_config.json`. argv: `[serve]? + [--config
  explicit|default]? + [--api-key-file path]? + extra`; ведущий `serve`
  стрипается только если `serve` добавлен структурно
  (`legacy_serve_preserved`). Dedupe по токенам после `parse_extra_args`:
  `--config`, `--config=`, `--api-key`, `--api-key=`, `--api-key-file`,
  `--api-key-file=`, ведущий `serve`, хвостовой `--config`; значения с
  пробелом в кавычках; следующий токен с `-` не съедается. При effective
  config `--model`/`--model=`/`--alias`/`--alias=` отклоняются русской
  ошибкой, preview error + Start disabled; подсказка Server "Модели задаются
  в конфиге Basalt: <path>".
- QA-6: При непустом `basalt_api_key` значение никогда не в argv: ручные
  `--api-key*` вырезаются, добавляется `--api-key-file
  <config_dir>/basalt-manager/run/api-key.<pid>` (tmp 0600+sync+rename,
  каталоги config/run 0700 Unix), UI/preview предупреждают "ручной ключ
  игнорируется". Cleanup: Stop, spawn error, supervisor exhaustion, tray
  quit. Setup stale удаляет только `api-key.<pid>` старше 24ч с чужим
  неживым pid; живой второй экземпляр не тронут. `config.json` пишется
  атомарно tmp 0600 и имеет 0600 (Unix) всегда; каталоги config/run 0700
  (Unix). PATH-префикс
  через `merge_env_path` применяется к start и restart; пустое поле PATH не
  меняет.
- QA-7: `ssh_args` ровно `-N -T -p <port> -o BatchMode=yes -o
  ServerAliveInterval=<keepalive> -o ServerAliveCountMax=3
  -o ExitOnForwardFailure=yes -o StrictHostKeyChecking=accept-new
  -R <spec> <host>`; stdin null, stdout/stderr piped; host с `-` отклоняется.
  `restart_delay_secs` 1..3600 (0 = ошибка "минимум 1 с"), фиксированная
  пауза, Stop прерывает. `restart_max_attempts=3`: spawn ok, ssh exit через
  1с, три коротких сессии -> failed; `0` - без лимита; здоровая сессия >=60с
  сбрасывает серию в 0 (`tunnel_next_attempt`), после неё снова нужны max
  коротких; spawn error считается +1; hand-edited `"abc"`/`-1`/`1.5`/`null`
  в parse_tunnel_launch -> Err. Toast берёт задержку из payload.
- QA-8: `get_logs` возвращает stdout+stderr обоих процессов с source/stream
  и монотонным seq; ring 2000 строк, переполнение вытесняет старые;
  `clear_logs` не сбрасывает seq; панель показывает строки, копирует,
  очищает, автоскроллит при нахождении внизу; `role="region"
  aria-label="Лог процессов" aria-live="off"`; порядок = seq.
- QA-9: Redaction: существующий regex + литерал секрета (только длина >=6) +
  его percent-encoded формы (`urlencoding::encode` и `+`-вариант, >=6) +
  значение `--api-key` из extra args + маскирование `--api-key*` форм;
  короткий ключ не ломает лог; secrets в `Arc<RwLock<Vec<String>>>`
  обновляются в `save_settings`, spawn, restart и очищаются Stop; ключ не в
  `eprintln`, буфере, preview, ошибках.
- QA-10: `schemaFields()` для пустого/отсутствующего `models` = 370 путей
  (шаблон `models[0]`) и 208 уникальных имён; раскладка 1/43/162/164; для
  N>=1 = 206+164*N; по 370 путям 15 enum-путей/9 имён, 11 anyOf-путей/8
  имён, 259 multi-type (245/10/2/2), 2 array, 7 no-description, 30
  RU_HINTS; fallback "Описание отсутствует в схеме." ровно для `version`,
  `engine.diag-gpu-ref`, `engine.diag-gpu-trace`, `engine.diag-sleep-refuse`,
  `models[].diag-gpu-ref`, `models[].diag-gpu-trace`,
  `models[].diag-sleep-refuse`; `scripts/check_basalt_schema.mjs` проверяет
  все числа и печатает `OK 208 names / 370 rows`.
- QA-11: Панель конфига по умолчанию открывает effective config, сессионный
  выбор - override; absent-ключ задаётся контролом таблицы (boolean/number/
  string/enum Listbox typed/const readonly/anyOf text/multi-type text/array
  textarea JSON); неверный тип/JSON -> inline error, Save блокирован;
  `setAtPath` вынесен в `src/lib/config.ts` (unit-тест
  `scripts/check_config_helpers.mjs`: отсутствующий `models` -> `[{}]`,
  `models: []` -> `[{...}]`) и создаёт `{}`/`[]`/`models[0]`; `check_types` разрешает append
  (`models: []` -> `[{model:"..."}]`), проверяет appended `models` как object
  с непустой строкой `model`, прочие appended элементы по типу элементов;
  смена типа существующего элемента и append строки в `models` -> Err.
  `version=3` предупреждает и требует подтверждение; CLI-only не в absent,
  при raw "только CLI, в файле не работает"; `isSecretKey` по точному имени,
  `tokenizer`/`tokens-file` не маскируются. `.bak`/stamp/readonly/symlink/
  permissions/atomic не ломаются.
- QA-12: family: repo `Qwen4-35B-A3B-Basalt` + локальный
  `Qwen4-35B-A3B-Q8_0.basalt` -> family badge (`qwen4-35b-a3b`); repo
  `jesdga/Qwen3.8-Flash-Next-Basalt` + `Qwen3.8-FN-Q8_0.basalt` ->
  `qwen3.8-fn`, документированный no badge (FN != Flash-Next);
  `Qwen3.8-FN-UD-IQ1_M.basalt` -> `qwen3.8-fn`; также `Q4_0`, `Q6_K`,
  `UD-Q4_K_XL`, `NVFP4`, `NVFP4-DQ6_K`, `DQ8`; exact не снимает quant.
- QA-13: Скачивание: `.part`, при существующем dest двухфазный rename через
  `.old.<nanos>` с восстановлением `.old` при ошибке (тесты через инъекцию
  rename: успех/существующий/сбой 1-го/сбой 2-го/recovery); `.part`
  удаляется при ошибке потока; отмена активного скачивания и resume не
  реализованы (70..192 GB, повтор с нуля) - явно в spec/proposal.
- QA-14: Windows-логика тестируется на Linux чистыми функциями с явным
  разделителем (`merge_env_path(existing, configured, sep)`, `ssh_args`,
  `api_key_file_name(pid)`); `cfg(unix)` только права; cfg(windows)-тестов
  нет. В CI сейчас только ubuntu, Windows job отсутствует; Windows-ветки
  rename/ACL не компилируются и не исполняются в CI; живой Windows-прогон
  не выполнен.
- QA-15: `models_dir` после Save обновляет caption/список/каталог без
  перезапуска; до Save не влияет (существующий `appliedModelsDir`,
  `src/App.tsx:318,476-484,845`).

## Risks / unknowns
- HF API `filter=basalt` возвращает также производные/не-текстовые
  репозитории; фильтр только по тегу, `pipeline_tag` не обязателен
  (измерено: у `jesdga/Qwen3.8-Flash-Next-Basalt` `pipeline_tag=None`).
- Badge family остаётся эвристикой; сокращение `FN` против `Flash-Next` даёт
  no badge. Ложных exact не допускается; sidecar-связь не вводится.
- Пример `Qwen4-35B-A3B-Q8_0.basalt` для QA-12 - фикстура: публичный repo
  сейчас содержит `MXFP8`/`NVFP4` (проверено 2026-12-14), тест использует
  синтетический sibling.
- Секрет в config.json: на Unix config.json и tmp всегда 0600 (tmp 0600+sync+rename), каталоги config/run 0700; Windows ACL не проверяется в CI; Windows job в CI отсутствует.
- Схема может измениться; снимок и sha фиксируются, counts перепроверяются
  скриптом.
- Комментарии `//` в конфиге Basalt strict JSON не поддерживает; панель их
  теряет при Save (вне scope).
- Копирование в буфер через `navigator.clipboard` может быть недоступно;
  fallback - тост с ошибкой.

## References
- `docs/configuration/models.md`: `model` = `.basalt`, пути относительны
  файлу конфига.
- `docs/configuration/index.md:14,40-41,78-79`: `serve --config`,
  `api-key`/`api-key-file` CLI-only, `api-key-file` прячет ключ из process
  list, `--model`/`--alias` не с `--config`, `//`-комментарии.
- `basalt_config.schema.json`: 208 уникальных имён, 370 путей (1/43/162/164;
  при N>=1 206+164*N), 15 enum-путей/9 имён, 11 anyOf-путей/8 имён, 259
  multi-type путей (245/10/2/2), 2 array пути, 7 строк без description,
  30 RU_HINTS.
- `src-tauri/src/lib.rs:135-149` (tunnel counter), `:172-202` (redact/drain),
  `:234-405` (start/restart), `:525-675` (tunnel supervisor),
  `:830-1350` (models), `:1374-1505` (launch/preview), `:1518-1539`
  (save_config), `:1615-1651` (check_types), `:1794-1851` (settings).
- `src/App.tsx:88-96` (AppSettings), `:154-180` (flatten/setAtPath),
  `:182-217` (registry/modelStem), `:209-218` (tunnel defaults),
  `:432-433` (restart toast), `:491-511` (preview), `:538-541` (config path),
  `:722-760` (download), `:800-850` (save settings), `:983+` (Server),
  `:1004-1007` (model hint), `:1316-1755` (settings UI), `:1758-1806`
  (ModelRow).
- `openspec/feature-map.md` (S-01, M-01..M-05, ST-01..ST-11, T-01..T-10,
  SYS-02).
