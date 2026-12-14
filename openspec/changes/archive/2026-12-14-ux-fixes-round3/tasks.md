# Tasks: ux-fixes-round3

## Interfaces (заморожены, см. design.md -> Interfaces)
Фронт не начинает F-задачи, зависящие от формы ответа, пока не готова
соответствующая B-задача. JS-аргументы camelCase: `modelsDir`, `modelId`,
`config`, `path`, `value`, `stamp`.

```ts
interface LaunchPreview { exe: string; dir: string | null; args: string[]; display: string; used_fallback: boolean }
interface ModelsDirInfo { path: string; exists: boolean }
interface CatalogResponse { groups: ModelGroup[]; local_scan_error: string | null }
interface ModelInfo { id: string; name: string; downloads: number; likes: number;
  pipeline_tag?: string | null; description?: string | null;
  downloaded?: boolean; local_file?: string | null }
interface ModelGroup { family: string; downloads: number; downloaded: boolean; models: ModelInfo[] }
interface ConfigStamp { mtime_ms: number; size: number }
interface BasaltConfigFile { path: string; value: unknown; stamp: ConfigStamp }
interface AppSettings { basalt_path?: string; basalt_config_dir?: string;
  basalt_url?: string; basalt_extra_args?: string; models_dir?: string;
  tunnel?: Partial<TunnelSettings>; selected_model?: string }
```

## Backend (src-tauri/src/lib.rs)

- [x] B-1  Свой парсер `parse_extra_args(s) -> ParsedArgs { args, used_fallback }`
      (design п.7): ASCII-пробелы вне двойных кавычек; `""` -> пустой токен;
      `"`-конкатенация; backslash и `#` не специальны; незакрытая кавычка ->
      `split_whitespace` + `used_fallback=true`; пустая строка -> `[]`.
      `build_basalt_args` возвращает `.args` (сигнатура для существующих тестов
      сохраняется). Файл: lib.rs:1028-1035.
- [x] B-2  Юнит-тесты парсера: quoted spaces, `--model C:\Models\q.gguf`,
      empty quotes, unbalanced fallback, `#` и одинарная кавычка, несколько
      пробелов. Файл: lib.rs, `mod tests` (lib.rs:1255).
- [x] B-3  `struct LaunchConfig { exe, dir, args }` + `fn launch_config(config)
      -> LaunchConfig` (resolve_basalt_launch + parse_extra_args). Перевести
      `start_basalt` на `config: serde_json::Value` и `launch_config`; health-URL
      брать из того же объекта. Убрать `load_config()` из старта
      (lib.rs:146). Спавн не менять (lib.rs:179-184).
- [x] B-4  `LaunchPreview { exe, dir, args, display, used_fallback }` +
      `fn render_display(&LaunchConfig) -> String`: `cd "<dir>" && "<exe>" args`;
      без dir - без `cd`; кавычки при пробеле/`"`, внутри `"` -> `\"`, backslash
      не трогать. Команда `preview_basalt_launch(config)` (design п.1).
      Файл: lib.rs:1022-1035.
- [x] B-5  Зарегистрировать `preview_basalt_launch` в `invoke_handler`
      (lib.rs:20-40). `start_basalt` остаётся на своём месте.
- [x] B-6  Юнит-тесты: `preview_matches_launch` (тот же exe/dir/args, что у
      `launch_config`), `preview_display_quotes`, empty dir, fallback flag.
- [x] B-7  `fn models_dir(configured: Option<&str>) -> Result<PathBuf, String>`
      (пусто -> `dirs::download_dir()/basalt-models`; иначе PathBuf) и
      `fn scan_models_in(dir) -> Result<Vec<LocalModelInfo>, String>`: рекурсивно,
      глубина <=4, симлинк-папки пропускаются (циклы невозможны),
      `eq_ignore_ascii_case("gguf")`, `name` = относительный путь без `.gguf`,
      отсутствие папки -> `[]`. Файл: lib.rs:837-842, 970-994.
- [x] B-8  Добавить `models_dir: Option<String>` и `overwrite: bool` в
      `download_model` (перед `create_dir_all`, lib.rs:838-842) и `models_dir`
      в `list_local_models` (lib.rs:970-975); exists && !overwrite -> Err
      "Файл уже есть: <path>" (фронт подтверждает и зовёт с overwrite=true);
      после подтверждения на Windows удалить target перед rename; ошибка
      rename удаляет `.part`. Выбора quant нет: всегда самый большой sibling
      (lib.rs:861-882) - ограничение MVP. `dirs::download_dir() == None` ->
      Err (не молчаливый пустой список). `LocalModelInfo { name, size_bytes }`
      не меняется.
- [x] B-9  Команда `get_models_dir(models_dir: Option<String>) -> ModelsDirInfo
      { path, exists }`; регистрация в `invoke_handler`.
- [x] B-10 Юнит-тесты: `models_dir_configured_and_default`,
      `scan_models_in_roundtrip`, `scan_is_case_insensitive` (`X.GGUF`),
      `scan_skips_dirs_and_non_gguf`,
      `scan_recurses_depth_capped_and_skips_symlink_dirs` (nested, симлинк-папка,
      цикл), `get_models_dir_reports_path`.
- [x] B-11 `normalize_model_key`/`exact_key`: последний сегмент, lowercase,
      убрать `.gguf`/хвост `-GGUF`, срезать `-\d{5}-of-\d{5}$` (хвост `-GGUF`
      срезается у обеих сторон).
      `family_key` (lib.rs:649-685) нормализует ОБЕ стороны (последний сегмент,
      lowercase; `base_model:` tag с org) и срезает shard до quant-логики
      (lib.rs:674). Добавить `downloaded: bool` (`#[serde(default)]`) и
      `local_file: Option<String>` в `ModelInfo` (lib.rs:621-629);
      `downloaded: bool` в `ModelGroup` (lib.rs:633-639).
- [x] B-12 Слияние в `browse_models` (lib.rs:689-754) ДО группировки: один
      `scan_models_in(models_dir)`, флаги на каждом `ModelInfo`, затем
      группировка (tags не теряются). family -> "Есть в семействе" (по
      умолчанию), exact -> "Скачано"; `local_file` заполнен;
      `ModelGroup.downloaded = any`. `search_models` (lib.rs:758) не сливает
      флаги.
- [x] B-13 `browse_models(limit, models_dir: Option<String>) ->
      CatalogResponse { groups, local_scan_error }`: Err резолвера ИЛИ Err
      `scan_models_in` (любая ошибка, включая отсутствие прав) -> группы без
      слияния и `local_scan_error=Some(msg)`, не Err.
- [x] B-14 Один компаратор `model_sort_key(downloaded, downloads, name, id)`:
      элементы каталога (lib.rs:751), группы (lib.rs:746), локальный список
      (lib.rs:979-994): downloaded desc, downloads desc, lowercase name asc,
      tiebreak `id`/исходный stem байтами; скачанные между собой downloads
      desc.
- [x] B-15 Юнит-тесты: `normalize_strips_shard_suffix`,
      `family_key_normalizes_org_tag`, `catalog_marks_exact_and_family`
      (`Qwen3-30B-A3B-Q4_K_M` vs `Qwen/Qwen3-30B-A3B-GGUF` -> "Есть в
      семействе"; `Qwen3-30B-A3B-GGUF.gguf` -> "Скачано"),
      `catalog_group_downloaded`, `catalog_degrades_on_scan_error`,
      `catalog_degrades_on_scan_permission_error`, `model_sort_key_orders`
      (tiebreak id/stem байтами), `download_repeat_requires_confirmation`,
      `download_finalize_error_removes_part`.
- [x] B-16 `read_basalt_config(path) -> BasaltConfigFile { path, value, stamp }`
      и `write_basalt_config(path, value, stamp) -> Result<ConfigStamp,String>`
      (design -> "Запись конфига Basalt"): canonical target + восстановление
      `.old` при чтении, mtime+size guard, проверка типов листьев, read-only
      pre-check (`permissions().readonly()` -> отказ), `.bak` per canonical path
      в `HashSet<PathBuf>` в `AppState` (lib.rs:107-111), существующий `.bak`
      не затирать (timestamped), сбой копирования -> отказ, tmp в папке цели +
      права исходника на tmp, rename (POSIX), Windows two-phase `.old.<secs>`
      (уникальное имя, удаление best-effort, восстановление при чтении);
      вернуть новый stamp; ошибки содержат путь, не содержимое.
- [x] B-17 Зарегистрировать `read_basalt_config` / `write_basalt_config` в
      `invoke_handler`.
- [x] B-18 Юнит-тесты конфига: roundtrip; `.bak` = исходные байты; второй
      write не перезаписывает `.bak`; две папки -> два `.bak`; заранее
      существующий `.bak` -> timestamped; mtime-change -> отказ; type-change
      (число строкой) -> отказ; read-only target -> отказ, файл цел; два Save
      подряд с возвращённым stamp проходят; права 0600 сохранены; симлинк
      пишется в canonical target; `.old` восстанавливается при чтении;
      существующий `.old` не блокирует Save; битый JSON/нет файла -> понятная
      ошибка.
- [x] B-19 Убедиться, что `src-tauri/Cargo.toml` не получил новых зависимостей
      (shlex/plugin-opener/plugin-os отсутствуют).

## Frontend (src/App.tsx)

- [x] F-1  Типы: `AppSettings.models_dir?`, `LaunchPreview`, `ModelsDirInfo`,
      `CatalogResponse`, `ModelInfo.downloaded/local_file`,
      `ModelGroup.downloaded`, `ConfigStamp`, `BasaltConfigFile`
      (App.tsx:19-68). Зависит от B-4, B-9, B-11, B-13, B-16.
- [x] F-2  Start: `invoke("start_basalt", { config: settings })` (App.tsx:381);
      кнопка Start disabled при `!settingsLoaded` (подпись "Загрузка
      настроек...") и пока последний preview pending (подпись "Предпросмотр
      обновляется..."). Preview и Start получают один объект. Зависит от B-3.
- [x] F-3  Preview-строка в Settings: debounce 250 мс, invoke
      `preview_basalt_launch({ config: settings })`; sequence ref - ответ со
      старым id игнорируется; рендер `display` verbatim; подписи "Путь конфига
      не передаётся как --config", "cwd наследуется" (пустой dir), предупреждение
      `used_fallback`, подпись про относительный exe на Windows. Состояния:
      первый расчёт "вычисляется", invoke Err -> `role=alert` (design UI states).
      Зависит от B-4.
- [x] F-4  Кнопка обзора exe (рядом с App.tsx:997-1003): `open({ multiple:false,
      filters: navigator.userAgent.includes("Windows") ? [{name:"Executable",
      extensions:["exe"]}] : undefined })`; ручной ввод остаётся. Без новой
      зависимости.
- [x] F-5  Поле "Папка моделей" (`settings.models_dir`) + folder picker +
      тултип; пустое значение = default. Убрать "и моделей" из тултипа папки
      конфига (App.tsx:1008). Передавать `modelsDir` в `download_model`,
      `list_local_models`, `browse_models`, `get_models_dir`. Смена `models_dir`
      + успешный Save -> триггер перезагрузки из F-6. Зависит от B-9, B-13.
- [x] F-6  Models tab: caption "Папка моделей: <path>" из `get_models_dir`;
      empty state "Скачанных моделей нет. Положите .gguf сюда: <path>"
      (App.tsx:824-827). Перезагрузка локального списка и `get_models_dir` со
      сбросом каталога по `settingsLoaded`, смене `models_dir` и успешному Save
      (без перезапуска). Ошибки `list_local_models`/`get_models_dir` видимы
      (`role=alert`), не только console. Зависит от B-9.
- [x] F-7  `loadLocalModels` передаёт `modelsDir` (App.tsx:260-265);
      `handleDownload` тоже (App.tsx:446-465). Перед Download при существующем
      файле показать подтверждение "Файл уже есть, скачать заново?" и звать
      `download_model` с `overwrite:true`; отказ ничего не меняет. После
      скачивания обновлять и локальный список, и каталог (иначе badge отстаёт).
- [x] F-8  `ModelRow` (App.tsx:1195-1227): badge "Скачано" (exact) или
      "Есть в семействе" (family); `local_file` и ограничение в Tooltip;
      badge фокусируемый (`tabIndex=0`, `role="note"`, `aria-label`).
      Download НИКОГДА не скрывается/disabled из-за `downloaded`, только
      `isBusy`. Зависит от B-11/B-13.
- [x] F-9  Каталог рендерится в порядке бэкенда; при `local_scan_error`
      (любая ошибка скана или резолвера) видимая пометка "Локальные файлы не
      проверены: ...", группы всё равно рендерятся. Поиск badge не получает
      (явно).
- [x] F-10 Панель "Конфиг Basalt" в Settings: поле "Файл конфига" + пикер
      (default `<basalt_config_dir>/basalt_config.json`, выбранный путь -
      session state), чтение/запись через B-16, flatten листьев, реестр RU
      label+тултип для точного списка (`version`, `server.host`, `server.port`,
      `server.web-port`, `server.max-loaded-models`, `server.health-loading`,
      `models[].model`, `models[].alias`, `models[].gpu`, `models[].gpu-mode`,
      `models[].max-running`, `engine.max-context`, `engine.kv`), raw
      неизвестные, контрол по исходному типу, числа парсятся в number
      (пусто/частичное -> inline error + Save disabled), маска секретов
      `/api[-_]?key|token|secret|password/i` с кнопкой "Показать"/"Скрыть"
      (`aria-pressed`), dirty-индикатор, Save `aria-busy`, при ошибке введённое
      не теряется, черновик переживает смену таба; после Save заменить
      `ConfigStamp` возвращённым (второй Save без правок проходит). Состояния
      loading/empty/error из design UI states. Зависит от B-16.
- [x] F-11 Подсказки extra-args: убрать "Без кавычек; значения с пробелами не
      поддерживаются" (App.tsx:1057,1070), написать про кавычки и пример
      `--api-key "sk-..."`.

## Docs / spec

- [x] D-1  Дельта `specs/basalt/spec.md`: MODIFIED REQ-basalt-002/-003/-004;
      ADDED REQ-basalt-008..016; явная замена канонических acceptance-примеров
      openspec/specs/basalt/spec.md:104-106 и :124-126. Готово в этом change.
- [x] D-2  При архиве (выполняется на шаге archive, не apply): merge поверх СУЩЕСТВУЮЩЕГО
      `openspec/specs/basalt/spec.md` (REQ-basalt-001..007 уже слиты,
      history:140-141). Применить MODIFIED к REQ-002/-003/-004, добавить
      REQ-008..016, заменить acceptance :104-106/:124-126; не переписывать
      REQ-001 и REQ-005..007.
- [x] D-3  Обновить `README.md:64` (`models_dir`, `get_models_dir`,
      `preview_basalt_launch`, config read/write), `STATUS.md`; версии
      0.2.4 -> 0.2.5 НЕ бампаются в apply (отдельный шаг релиза).

## QA

- [x] QA-1 `cargo test --manifest-path src-tauri/Cargo.toml` зелёный
      (существующие + новые).
- [x] QA-2 `npx tsc --noEmit` и `npm run build` зелёные.
- [ ] QA-3 Ручной прогон UI: preview меняется на каждый ввод (включая
      несохранённые), старые ответы не перетирают новые; пока preview pending,
      Start disabled; Start запускает показанный argv; file picker exe; папка
      моделей и её путь видны; смена папки и успешный Save обновляют caption и
      список без перезапуска; badge exact/family (family по умолчанию),
      Download активна, повторный Download спрашивает "Файл уже есть, скачать
      заново?"; сортировка; панель конфига read/write/dirty/masked/numbers,
      два Save подряд без отказа; состояния loading/empty/error.
- [x] QA-4 Диагностика пути моделей не требует владельца: фактический путь
      виден в Models tab, скан case-insensitive, ошибка `models_dir` показана.
      Живой бинарь basalt-server по-прежнему вне scope.
- [x] QA-5 Локальные гейты AGENTS §5:
      `python3 scripts/lint_hardcodes.py src/`,
      `python3 scripts/check_no_emoji.py src/`,
      `python3 scripts/validate_tokens.py tokens/`,
      `python3 scripts/validate_contrast.py tokens/colors.json`,
      `python3 scripts/validate_theme_refs.py`.

## Gate#2 fixes (2026-12-14)

- [x] TUN-01: отдельные парсеры статусов (`parseBasaltStatus` / `parseTunnelStatus`),
      `running:N` не переименовывается; `scripts/check_status_parse.mjs`.
- [x] SYS-03: child остаётся в состоянии, монитор делает `try_wait`; stop убивает,
      `get_basalt_status` reap-ит мёртвый child; tray quit находит процесс.
- [x] A01: `?blobs=true`, самый большой GGUF-sibling по `size`, имя из `rfilename`,
      raw slash в URL; тесты URL/выбора файла.
- [x] F-01/F-02: панель конфига читает путь при смене папки (debounce 400 мс),
      `configPath` канонизируется после чтения, Save заблокирован при расхождении.
- [x] F-03: Save шлёт только редактируемые поля, `selected_model` не откатывается;
      тест merge.
- [x] F-04: `aria-label` у всех полей Settings и листьев конфига (JSON-path).
- [x] A02: `family_key` срезает только quant/GGUF/shard, сохраняет размер и
      архитектуру; тесты Qwen3-8B/30B/A3B.
- [x] A03/F-05: скан запускается только по сохранённому `models_dir`.
- [x] TUN-02/03/04: супервизор живёт до 10 попыток, reap мёртвого child, guard
      `active` в backoff.
- [x] TUN-05/FLOW-01: `start_tunnel(config)` и сохранённый URL health-poll; тесты
      источника.
- [x] DOC-01: даши убраны из новых файлов; `check_no_emoji.py` по ним зелёный.

## Gate#2 rework (2026-12-14, critic findings 1-5)

- [x] TUN-02: `attempts` считает последовательные неудачи; сброс только после
      60 с живой сессии (`TUNNEL_HEALTHY_SESSION`), 10 попыток -> событие
      `tunnel-restart-failed` + статус stopped; тест `tunnel_attempts_count_*`.
- [x] TUN-03: статус туннеля из живой child (`tunnel_running`), мёртвый child
      очищается; тест `tunnel_status_follows_child_not_active`.
- [x] SYS-03 race: монитор единственный reaper (`reap_basalt`),
      `get_basalt_status` читает `active` без `try_wait`; тест
      `basalt_poll_cannot_steal_exit_from_monitor`.
- [x] Basalt guard: `active` покрывает backoff, повторный Start -> Err; тесты
      `basalt_start_refused_during_backoff`, `basalt_second_start_keeps_single_child`.
- [x] CI: `cargo test --locked` вместо `--no-run`, шаг
      `node scripts/check_status_parse.mjs`.

## Gate#2 recheck (2026-12-14, findings 1-2)

- [x] TUN-03: третье состояние `restarting` (супервизор в backoff, `active=true`,
      child нет); фронт показывает "Перезапускается" и живой Stop, Start скрыт;
      `stop_tunnel` прерывает backoff (`take_tunnel_for_stop`); тест
      `tunnel_backoff_reads_restarting_and_stop_ends_it`.
- [x] SYS-03 race: stale-монитор Basalt не перезаписывает чужой child
      (`b.child.is_some()` в guard после spawn).

ARCHIVED: 2026-12-14
