# Design: round6-robust-ui

Решения окончательные, альтернатив нет. База: канон после T0 (round4
архивирован). Tauri-команды и invoke-имена не меняются. `save_settings`
возвращает `{ has_api_key: bool, basalt_extra_args: string }`.

## 1. Логи: буфер и Logger

`LogLine { id: u64, seq: u64, source: String, stream: String, text: String,
count: u64 }`. `id` = seq создания (стабилен), `seq` = курсор обновлений.
`push(source, stream, redacted_text)` вызывается только с redacted текстом:
если хвост deque совпадает по `(source, stream, text)`, то `count += 1`,
`seq = next_seq; next_seq += 1`; иначе новая запись `id = seq = next_seq`,
`count = 1`, push_back; при `len > 2000` pop_front. Повтор capacity не
занимает. `since(Some(s))` = `seq > s`; обновлённая запись приходит следующим
poll. `clear()` не сбрасывает next_seq. Поля аддитивны.

Logger: `#[derive(Clone)] struct Logger { logs: Arc<Mutex<LogBuffer>>,
secrets: Arc<RwLock<Vec<String>>> }`, методы `line(source, stream, text)`
(redaction snapshot -> push) и `app(stream, msg)` (line("app", ...) + eprintln
echo). Точки eprintln заменяются на logger.app: lib.rs:478, 489, 545, 551,
559, 889, 2398, 2415, 2792; lib.rs:306 остаётся echo. `load_config`/`save_config`
заменяются на SettingsStore (§2), их ошибки логируются logger.app. Команды
`select_model`, `get_selected_model`, `get_settings` получают
`State<'_, AppState>`; `get_basalt_status`, `save_settings`, `start_tunnel`,
`start_basalt` уже имеют State, `preview_basalt_launch` получает State
(сейчас без него, T5). JS-вызовы не меняются.

## 2. SettingsStore: единый владелец config/secret

`AppState.settings: Arc<Mutex<SettingsStore>>`, создаётся в `run()` до
manage: `SettingsStore::load(config_path, secret_path)` читает config.json и
`secrets/api_key`, помещает скопированный ключ в `secrets` snapshot и
запускает миграцию (§4). Поля: `config: Value` (без ключа после миграции),
`api_key: Option<String>`, `has_api_key: bool`, `migration_error: Option<String>`,
`corrupted_backup: Option<PathBuf>`.
API store (все под одним Mutex):
- `config(&self) -> &Value`, `has_api_key()`, `migration_error()`;
- `selected_model(&self)`, `set_selected_model(&mut self, id)` (сохраняет
  через `persist_config`, при migration_error Some возвращает Err русский
  "Исправьте ошибки настроек перед изменением модели");
- `persist_config(&mut self)` = атомарная запись config.json (существующий
  save_config_in), backup .bak и событие config-corrupted при битом файле;
- `save_form(&mut self, payload, logger, app) -> Result<SaveResult, String>`
  (§4);
- `effective_config(&self, incoming_form: &Value) -> Value` (§5).
Битый config.json при init: копия `.json.bak`, `config = {}`,
`corrupted_backup = Some(bak)`; `setup` эмитит `config-corrupted`, logger.app
пишет строку. Повреждение при save_form: backup `.bak`, emit
`config-corrupted`, продолжение с {} как сейчас (REQ-basalt-005г).
Команды: `get_settings` берёт `store.config` (clone), вырезает служебные
поля, добавляет `has_api_key`, `migration_error` (string|null). `select_model`
и `get_selected_model` работают через store под тем же Mutex; `sync`:
select_model -> save_settings сохраняет selected_model. `get_basalt_status`
читает `store.config.basalt_url` вместо диска. Старые `load_config`/
`save_config` удаляются; все тесты используют temp-dir store.

## 3. Секрет: файл, замена, clear

Путь `config_dir/basalt-manager/secrets/api_key` (0700/0600 Unix; Windows
профиль пользователя). Общая низкоуровневая часть с per-PID writer:
`write_tmp_secret(dir, data, perms_fn) -> PathBuf` (tmp+write+sync+perms).
`write_api_key_file_with` для run/api-key.<pid> сохраняет текущее поведение
и тесты. `replace_secret_file_with(ops, path, key)` с инъекцией ops
(rename/remove/set_perms/write_config) и Windows-веткой (rename на
отсутствующий путь):
- Новый ключ: staged tmp с perms ДО rename; если active есть -> rename
  active -> `.old.<nanos>`; rename tmp -> active (сбой -> вернуть `.old`);
  записать merged config (save_config_in). Сбой config -> удалить новый
  active, вернуть `.old` (если `.old` не было, active удаляется), Err.
  Успех -> удалить `.old`; ошибка удаления `.old`: warning logger.app, не
  ошибка (active новый ключ). Краш-точки: до rename tmp активен старый;
  между active->.old и tmp->active: только `.old`; между tmp->active и
  config: active новый, `.old` старый; recovery на старте: если active
  отсутствует/пуст и есть валидный `.old` -> восстановить его в active,
  затем stale `.old` удалять только при существующем непустом active,
  остальные stale логировать и держать до успешной очистки.
- Clear: не создаёт `.old` (в отличие от replace). Порядок удаления: сначала
  все stale `.old` (ошибка -> Err, active НЕ удаляется), затем active. Под
  Mutex: записать config без ключа (сбой -> секрет и store не тронуты);
  затем удалить stale `.old`, затем active. Ошибка удаления любого файла ->
  Err, store api_key/has_api_key остаются true
  (если active ещё на месте), secrets не очищаются; если active удалён, но
  часть stale `.old` осталась — Err/has_api_key=true, повторный Save
  повторяет очистку; успех (все удалены) -> api_key=None, has_api_key=false,
  secrets обновлены. Recovery на старте не восстановит clearance, потому
  что успешный clear не оставляет `.old`.
- Валидация payload ДО любых записей: `basalt_api_key` отсутствует или
  string; `basalt_api_key_clear` отсутствует или bool; иначе Err русский.
  Новая nonempty строка + clear=true -> Err. Пустая строка без clear =
  ключ не менять. Служебные поля удаляются из settings до merge.

## 4. Миграция и save_form

Источники: поле `basalt_api_key` в config.json и ручной `--api-key` в
`basalt_extra_args`. `strip_manual_api_key(src) -> Result<(String,
Option<String>), String>`: парсер с позициями (`parse_extra_spans`,
повторяет логику parse_extra_args: пробелы, двойные кавычки, склейка
`a"b c"`, без backslash-escape). Возвращает исходную строку с удалёнными
только byte-span токенов: `--api-key` + следующий value token либо
`--api-key=<v>`; разделитель между удаляемыми токенами тоже удаляется,
остальной текст сохраняется байт-в-байт; висящий `--api-key` или
`--api-key=` без значения -> Err, хвостовой пробел после удаления
срезается. Если строка не парсится
(незакрытая кавычка, used_fallback), value token в кавычках или содержит
пробел/кавычку, либо есть несколько разных key-значений -> Err русский,
ничего не пишется. Конфликт manual с полем config / новым ключом / clear:
разные значения -> Err; одинаковые -> дедуп и strip; clear + manual -> Err;
поле `basalt_api_key` в config.json против существующего файла секрета:
разные значения -> Err, одинаковые -> дедуп+strip.
`migrate_candidate(candidate) -> Result<(Value, Option<String>), String>`:
находит ключ(и), при конфликте Err; пишет ключ в secret-файл (replace
§3), затем config без поля ключа и с очищенным `basalt_extra_args`.
Lifecycle:
- `SettingsStore::load` (init в run): читает config+secret; если есть поле
  ключа или manual ключ, вызывает migrate_candidate; на успехе store.config
  обновлён, файлы записаны; на Err store.config остаётся исходным (файлы не
  тронуты), `migration_error = Some(msg)`, `api_key`/`has_api_key` по
  secret-файлу; миграция повторяется при каждом `get_settings` (без Err
  ответа), при `save_settings` и явном retry-клике через get_settings.
- `get_settings` всегда Ok: config без поля ключа + `has_api_key` +
  `migration_error`. UI грузится, показывает баннер migration_error в группе
  Запуск.
- `save_form`: валидация payload -> merged candidate = store.config + payload
  без служебных полей -> `migrate_candidate(candidate)`: Err -> Err русский
  без записи (migration_error остаётся); успех -> запись config, store
  обновляется, migration_error=None, secrets snapshot обновляются, ответ
  `{has_api_key, basalt_extra_args}` (очищенные аргументы для UI).
- start/preview/redaction работают при migration_error: effective_config
  (§5) содержит manual key из extra args, `secrets_from_config` маскирует его
  как существующий manual путь.
UI: `AppSettings.migration_error?: string | null`; баннер с текстом и
кнопкой "Повторить" (вызывает loadSettings); поле extra args показывает
очищенное значение после Save из ответа.

## 5. Effective config и preview/start

`effective_config(store, incoming: &Value) -> Value`: база = store.config;
поверх применяются обычные поля incoming (служебные
`basalt_api_key_clear`/`basalt_api_key` снимаются); ключ = непустое
`incoming.basalt_api_key`, иначе `store.api_key`; в результат кладётся
`basalt_api_key` только в памяти. Один helper merge/clean используется и в
save_form. Применение:
- `preview_basalt_launch(state, config)`: команда строит effective_config; для
  тестов чистое ядро `preview_basalt_effective(effective: &Value) ->
  Result<LaunchPreview, String>` (без State). 9 тестовых вызовов
  (lib.rs:3346, 3383, 4106, 4201, 4209, 4223, 4228, 4726, 4735) переводятся
  на ядро/helper.
- `start_basalt(state, app, config)`: effective_config -> launch_config,
  per-PID key file, secrets_from_config/effective; restart_secret_values из
  того же effective.
- `save_form`: после миграции store.api_key обновлён; secrets обновляются
  функцией `secrets_from_effective(&Value)` (переименованный
  secrets_from_config, сигнатура &Value сохраняется).
Payload фронта для preview/start: `{...settings, ...(apiKeyInput ?
{basalt_api_key: apiKeyInput} : {})}`; clear не передаётся; preview effect
зависит от apiKeyInput. Сохранённый ключ в payload не попадает.

## 6. Валидация tunnel

`parse_u64_field(tunnel, key, default, min, max, label)`:
отсутствие ключа -> default; присутствующий не u64 (null/строка/дробное/
отрицательное) -> Err "Некорректное значение <key>: ожидалось целое число
от <min> до <max>"; вне -> Err значение + диапазон. Поля: ssh_port default
22, 1..=65535, label "порт SSH"; keepalive_secs default 30, 0..=3600;
restart_delay_secs default 10, 1..=3600, label "сек"; restart_max_attempts
default 0, 0..=1000. Применяется в parse_tunnel_launch и save_form до
записи; validate_keepalive вызывает те же helper'ы. start_tunnel отклоняет
до spawn.

## 7. Туннель: старт, Stop, серия

`const TUNNEL_START_PROBE: Duration = Duration::from_millis(2000)`;
seam `start_tunnel_with(spawn_fn, probe, ...)`; production spawn_ssh, probe
2 с; тесты подменяют spawn (sh -c) и probe.
- start_tunnel: валидация -> session_id++, active=true, starting=true,
  started_at=Some(now); spawn Err -> active=false, starting=false,
  started_at=None, session_id++, Err русский. Успех: child в state,
  spawn_log_drain (DrainHandles: stdout handle, stderr join handle + shared
  last_stderr), `spawn_instant = Instant::now()`, probe.
- get_tunnel_status: при starting возвращает "starting" без try_wait и без
  очистки child; tunnel_running не мутирует child при starting. Статусная
  строка `tunnel_status_line(running, active, starting, failed, uptime)`:
  starting -> "starting"; running -> "running:Ns" (если !failed); failed ->
  "failed"; active -> "restarting"; иначе "stopped". Обновить вызов
  lib.rs:944 и тесты 3100-3102, 3972, 3980; get_tunnel_state — источник
  подробностей для UI.
- Проба: шаг 50 мс, try_wait под мьютексом (без await под ним). Выход:
  child=None, дождаться stderr join (timeout 500 мс), взять shared
  last_stderr; cleanup active=false, starting=false, started_at=None,
  session_id++, Err "Не удалось подключиться: <stderr или код>"; supervisor
  не стартует. Жив в конце окна: starting=false; supervisor получает
  `spawn_instant` (не ставит spawned_at заново) и Ok(PID).
- Stop в окне: stop_tunnel инкрементит session_id, забирает child,
  starting=false; проба видит смену session_id -> state не трогает, возвращает
  `Ok("Туннель остановлен")`. Ошибки нет.
- Supervisor: логику failures/max (lib.rs:831-892) НЕ менять. Добавить
  `in_streak: bool`: первый рестарт серии (`!in_streak`) эмитит
  `tunnel-restarting` `{delay_secs, attempts: failures}` и ставит true;
  последующие попытки серии событие не эмитят (только ssh-лог). После
  реальной сессии >= TUNNEL_HEALTHY_SESSION (tunnel_next_attempt сбросил
  failures в 0) `in_streak=false`. Ошибка spawn в backoff-цикле инкрементит
  failures и проверяется max сверху; regression-тест: 120 с сессия + 3
  spawn fail при max=3 -> failed; короткие сессии -> failed; max=0 -> без
  failed; одно событие на серию, снова после здоровой.
- UI: `deriveTunnelUi(status, pendingStart)` в src/lib/status.ts.
  runTunnelStart сразу ставит `tunnelStarting=true` (optimistic, до await
  invoke): показывается "Подключение...", Start disabled/busy, Stop виден и
  активен; Stop вызывает stop_tunnel; finally снимает tunnelStarting и
  вызывает refreshStatuses; Ok("Туннель остановлен") = отмена без тоста,
  Err = error-тост, успех = тост запуска. Poll 3 с получает backend
  `starting` read-only. `parseTunnelStatus` понимает starting.
- shortcut: `// shortcut: ssh args без ConnectTimeout (паритет скрипта);
  blackhole-хост показывает running до выхода ssh; upgrade: добавить
  ConnectTimeout=10 и обновить тест ssh_args.`

## 8. Тосты, health, статус-строка

- Backend: tunnel-restarting один раз на серию с payload {delay_secs,
  attempts}; tunnel-restart-failed/basalt-restart-failed один раз;
  basalt-crashed один на краш.
- UI showEvent(msg, opts?: {key?: string}): state {key, text, count,
  expiresAt}; тот же key -> count++, текст `text (xN)`, таймер 5 с от
  повтора; другой key заменяет; без key обычное поведение. Для
  tunnel-restarting число xN не накручивается (событие одно, count=1), текст
  "Туннель перезапускается через N с (попытка K)" приходит из payload.
- Health: `refreshStatuses` не пишет console.error и не пишет в backend
  лог. Хранить `prevHealthRef`; переход online->offline: один
  showEvent("Basalt не отвечает {...}", {key:"health-offline"}) + бейдж
  "не отвечает"; повторные offline тики тост не повторяют; возврат online
  сбрасывает key (и prevHealth) без тоста. Ошибка invoke того же типа.
- Ошибка poll логов: состояние `logsError` в drawer (error + Повторить),
  без console.error; сброс при успехе.
- Статус-строка внизу вне scrollable main на всех вкладках: Basalt,
  Туннель (с "Подключение..."), модель, кнопка "Логи" (aria-expanded,
  aria-controls, без badge-счётчика).

## 9. Ящик логов

Кнопка «Логи» в статус-строке; drawer (dialog aria-modal, focus trap,
Escape/закрытие возвращают фокус на кнопку). Состояния: loading первого
запроса, empty ("Логов пока нет" / "Basalt запущен вне приложения: вывод
недоступен"), error+Повторить. Список role=log aria-live=off tabIndex=0,
автоскролл только у низа. Строка `[source/stream] text` + ` (повтор x N)`
при count>1. Copy копирует видимые строки в этом же формате. Merge: Map по
id; сортировка и trim 2000 по seq; key={line.id}; курсор max(seq), clear
курсор не сбрасывает; polling всегда активен (interval 1 с, busyRef).

## 10. Settings UI

`settingsSection` 5 групп; mapping в `src/lib/settingsGroups.ts`
(поле->группа, dirty по группе + общий, ошибки по группам). В dirty:
поля, непустой apiKeyInput, clear-флаг. Клиентская валидация до invoke
заполняет errorsByGroup; при Save с ошибками: не вызывать invoke, открыть
первую группу с ошибкой, фокус в первое поле (aria-invalid/
aria-describedby), маркер ошибки на под-вкладке. Backend Err (после
валидной формы) показывается общим тостом и inline в активной группе, без
маппинга по тексту. Ключ: write-only input, placeholder "Ключ сохранён"
при has_api_key, кнопка "Очистить ключ" (флаг clear в dirty), ввод нового
снимает clear. После Save: apiKeyInput="", clear=false, has_api_key из
ответа, basalt_extra_args из ответа, snapshot обновлён. Разметка:
`tab-settings`/`panel-settings`; под `subtab-settings-<g>` /
`subpanel-settings-<g>`, aria-controls/labelledby, roving tabindex,
ArrowLeft/Right/Home/End; tablist flex-wrap (280px две строки, подписи
целые, overflow-x нет); главные табы flex-wrap; draft сохраняется.

## 11. Токены, тема, компоненты

### build_tokens.mjs
- GROUPS: добавить `[['spacing.semantic'], 'space-']` -> `--space-card-padding`,
  `--space-card-padding-sm`, `--space-card-padding-lg`, `--space-card-gap`,
  `--space-section-gap`, `--space-page-inline-padding`,
  `--space-page-inline-padding-lg`. Ключи: существующие page.inline-padding,
  page.inline-padding-lg, page.section-gap, card.padding, card.padding-sm,
  card.gap; новые card.padding-lg=16px, section.gap=12px. Значения compact:
  card.padding 12, padding-sm 8, padding-lg 16, card.gap 8, section.gap 12,
  page.inline-padding 12, inline-padding-lg 24 (4px сетка). Дублей имён нет:
  page.section-gap -> --space-page-section-gap, section.gap ->
  --space-section-gap.
- shadows: единый namespace существующих имён `--shadow-sm/md/lg/xl/2xl`
  (уже эмитятся). Добавить `shadows.dark.elevation` (JSON: копия ключей
  sm..2xl со `$value: "none"`). В build_tokens.mjs dark-эмит уже пишет
  `--shadow-*` из `shadows.elevation` (build_tokens.mjs:220-225) — заменить
  источник на `shadows.dark.elevation` при наличии, НЕ добавлять второй
  emit в тот же bucket (Set оставит первое значение и none не применится).
  Никаких `--shadow-elevation-*`.
- sizing.json control: md 32px, sm 28px (xs 24, lg 36), эмитятся как
  `--size-control-md/sm` существующим `size-` GROUPS.

### index.css
- `@theme inline`: `--color-error: var(--color-feedback-error-text)`,
  `--color-warning: ...warning-text`, `--color-success: ...success-text`,
  `--color-info: ...info-text`; `--color-strong:
  var(--color-border-strong)` (создаёт цветовую утилиту `border-strong`,
  отдельный `@utility border-strong` НЕ дублировать); 12 алиасов для badge
  (`--color-fb-success-bg/text/border`, `--color-fb-warning-...`,
  `--color-fb-error-...`, `--color-fb-info-...` = var(--color-feedback-...)),
  badge.tsx переводится на `bg-fb-*`/`text-fb-*`/`border-fb-*` (иначе
  Tailwind v4 не генерирует классы feedback-*); иконки при необходимости
  `text-[var(--color-feedback-*-icon)]`.
- `@utility` (единственный способ, без @theme spacing):
  `h-control-md, h-control-sm, w-control-md, p-card, p-card-lg, p-card-sm,
  gap-card, gap-section, px-page, px-page-lg, rounded-card` с точными var:
  height/width: var(--size-control-*); padding: var(--space-card-padding*);
  gap: var(--space-card-gap)/var(--space-section-gap); padding-inline:
  var(--space-page-inline-padding*); border-radius: var(--radius-card).
- Тени: только `shadow-[var(--shadow-sm|md|lg)]` arbitrary-классы.

### colors.json dark
surface page #09090b, card #111113, raised #17171a, sunken #050506; text
primary #f4f4f5, secondary #a1a1aa, tertiary #8b8b94; border.strong #78716c;
border.default rgba(255,255,255,0.08) декоративный. Dark overrides feedback:
error text #fca5a5 bg #2a1215 border #7f1d1d; warning #fcd34d / #2a2110 /
#78350f; success #86efac / #0f2418 / #166534; info #93c5fd / #111c2e /
#1e3a8a. Light: text/border/feedback не меняются; light tertiary остаётся
advisory (2.19:1, не required, честно в спеке). Action.primary dark
монохромный без изменений. Essential границы Input/Button secondary:
border-strong.

### Компоненты (полный список)
- button.tsx: `h-10` -> `h-control-md`, `h-9` -> `h-control-sm`,
  `h-10 w-10` -> `h-control-md w-control-md`, `px-4` -> `px-3`, secondary
  border -> `border-strong`.
- input.tsx: убрать `py-2`, добавить `h-control-md px-3`, border ->
  `border-strong` (hover/focus/error сохранить), label gap 4px.
- card.tsx: `p-6` -> `p-card`, `shadow-sm` -> `shadow-[var(--shadow-sm)]`,
  `rounded-lg` -> `rounded-card`.
- App.tsx:1507 lead card `p-6` -> `p-card-lg`, `shadow-sm` ->
  `shadow-[var(--shadow-md)]`, `rounded-lg` -> `rounded-card`; App.tsx:1472
  toast `shadow-lg` -> `shadow-[var(--shadow-lg)]`; секции `p-4` ->
  `p-card`, `gap-4` -> `gap-section`; `rounded-lg` -> `rounded-card`; общий
  контейнер `px-4` -> `px-page md:px-page-lg`.
- badge.tsx: `bg-feedback-*` -> `bg-fb-*` (bg/text/border для success,
  warning, error; neutral без изменений). Перед правкой grep всех
  `rounded-lg`, `shadow-`, `p-6`, `p-4`, `h-10`, `h-9` и заменить в
  UI-файлах.

### validate_contrast.py
Запуск: `python3 scripts/validate_contrast.py` (default
tokens/colors.json; каталог скрипт не принимает). Расширить PAIRS
(required, обе темы): text.primary/secondary/link на page и card;
text.on-action на action.primary; border.strong на page и card;
feedback.error/warning/success/info-text на свои *-bg и на page.
DARK_PAIRS (required только dark): text.tertiary на page и card >=4.5.
Light tertiary остаётся в ADVISORY. Выход (PASS строки) приложить в T13.

## 12. Паритет и проверки

Fixture `tests/fixtures/script_parity.json` (без ключа) + Rust-тест argv
launch/preview/ssh_args и reference/scripts.md ссылается на fixture.
Node check-скрипты: `scripts/check_logs_merge.mjs` (merge/sort/trim/format
copy), `scripts/check_settings_groups.mjs` (mapping/dirty/errors) через
`node --experimental-strip-types`, добавить в T13 и CI.

## 13. Детальный статус, Windows no-console-window, live-логи

### Windows no-console-window (REQ-basalt-025)
`#[cfg(windows)] fn hide_console(cmd: &mut Command) {
  use std::os::windows::process::CommandExt;
  cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
}` и `#[cfg(not(windows))] fn hide_console(_: &mut Command) {}`.
Вызывается в `spawn_ssh`, в `start_basalt` перед `cmd.spawn()`, в
restart_cmd (start_basalt supervisor) и в любом новом дочернем процессе.
Никаких `CREATE_NEW_CONSOLE`; stdout/stderr остаются piped. Unit-тест
cfg(windows) проверяет, что helper собирается и возвращает 0 ошибок
(сборка), поведение окна проверяется вручную/скриншотом на Windows в T14.

### get_tunnel_state (REQ-tunnel-009)
TunnelState хранит `pid: Option<u32>`, `attempts: u32`,
`next_retry_at: Option<Instant>`, `last_error: Option<String>`, `failed:
bool`. Команда `get_tunnel_state() -> TunnelStateInfo` (Serialize, поля snake_case): `{ state: "starting"|"running"|
"restarting"|"failed"|"stopped", pid: Option<u32>, uptime_secs: u64,
attempts: u32, delay_secs: u64, next_retry_in_secs: Option<u64>,
last_error: Option<String> }`. Вычисление state: starting при
TunnelState.starting; running при живом child и не failed; restarting при
active && (backoff или проба повторного spawn); failed при failed (max
попыток исчерпан) до Stop/Start; stopped иначе. `get_tunnel_status` остаётся
строковой compatibility-командой (тот же state-строковый формат:
starting/running:Ns/restarting/failed/stopped). Read-only: в starting
get_tunnel_state не делает try_wait и не очищает child. `next_retry_in_secs`
= ceil((next_retry_at - now).max(0)); attempts = failures текущей серии
(1 после первого короткого обрыва, 0 только после здоровой сессии >= 60 с,
REQ-tunnel-005); next_retry_at и last_error сбрасываются при успешном
spawn/восстановлении.
App-логи (Logger.app, source app, stream ВСЕГДА stderr) в supervisor/start,
точные тексты из кода: "Туннель: соединение потеряно" (подряд идущие
одинаковые строки сворачиваются LogBuffer в count), "Туннель: попытки
исчерпаны (N)", "Туннель восстановлен (PID N)", "Туннель: ошибка запуска
ssh: <err>", "Туннель запущен (PID N)". last_error заполняется последней
redacted строкой stderr/ошибкой spawn/исчерпанием и очищается при успешном
запуске/восстановлении.

### get_server_info (REQ-basalt-026)
`get_server_info(state) -> ServerInfo`: `{ state: "running"|"external"|
"offline"|"stopped", spawned: bool, external: bool, health_ok: bool,
pid: Option<u32>, uptime_secs: u64, url: String, selected_model:
Option<String>, logs_available: bool, last_error: Option<String> }`.
running = spawned && health_ok; offline = spawned && !health_ok;
external = !spawned && health_ok; stopped иначе. pid из BasaltState.child,
uptime из started_at, url из status_url/store, selected_model из
store.config, logs_available = spawned (внешний процесс stdout/stderr
недоступен), last_error из последнего crash/restart/health error.
App-логи сервера: crash/restart/failed уже идут через Logger.app; health
переход offline -> одна app-строка не пишется (см. §8: health только UI).

### UI статус и live-логи (REQ-ui-005)
App опрашивает `get_server_info` и `get_tunnel_state` каждые 1000 мс, если
tunnel.state in {starting, restarting} или server.state/busy переходный
(spawned && !health_ok, запуск/остановка в процессе), иначе 3000 мс.
Polling логов всегда 1 с независимо от вкладок и состояния.
Server-карточка и нижняя статус-строка: Basalt "Запущен (онлайн)" /
"Внешний" / "Не отвечает" / "Остановлен", PID, uptime, URL,
selected_model, last_error при ошибке; туннель "Подключение..." /
"Запущен (PID, uptime)" / "Перезапуск через N с (попытка X)" / "Ошибка:
last_error" / "Остановлен". Остальные 3 с. Кнопка Логи доступна всегда;
drawer показывает строки live (данные приходят из всегда активного poll).
Source отображается: basalt -> "Basalt", ssh -> "SSH", app -> "Приложение"
(формат `[Basalt/stdout]`); copy того же вида. Empty внешнего Basalt:
"Basalt запущен вне приложения: его stdout/stderr недоступны; логов
приложения-обёртки нет". Toast по-прежнему не спамит: tunnel-restarting
одно событие на серию; постоянный статус restarting и таймер берутся из
get_tunnel_state, не из toast.

## 14. Совместимость и тесты

- Логи: обновить ожидания `logs_ring_cap_overflow_clear`,
  `get_logs_since_and_clear_helpers`, `redact_log_line_secrets`; новые тесты
  агрегации/переполнения/обновлённого since/log_app.
- Store/секрет: обновить `current_secret_updated_on_save_settings` (4483),
  `save_settings_secrets_update_and_stop_clear` (4681), тесты
  `secrets_from_config`/`set_secrets_from_config` (4158-4198), preview-тесты
  9 вызовов (3346, 3383, 4106, 4201, 4209, 4223, 4228, 4726, 4735), тесты
  `select_model`/`get_selected_model`; сохранить `write_api_key_file_with`
  (4269, 4697), `take_and_cleanup_key_file` (4669), save_config 0600 (4317).
  Новые: миграция поля/manual (кавычки, `--api-key=v`, пробелы, конфликт,
  неоднозначность), replace сбои rename/perms/config, clear сбой config и
  delete, краш-recovery `.old`, select_model -> save_settings сохраняет
  selected_model, параллельные команды, migration_error/retry, типы
  payload.
- Tunnel: `tunnel_attempts_count_consecutive_short_sessions` (3845-3870),
  `parse_tunnel_launch_ranges_and_defaults` (3896-3935), статус-тесты
  (3100-3102, 3972, 3980), `ssh_args_matches_script` (3111) не меняется;
  новые: окно/Stop/spawn-fail/stderr join/in_streak; get_tunnel_state поля
  и state-переходы, app-логи туннеля, get_server_info поля/state,
  hide_console cfg(windows) сборка; строковая get_tunnel_status совместима.
- Frontend: типы LogLine, AppSettings (has_api_key, migration_error),
  formatLogLine, parseTunnelStatus starting, deriveTunnelUi, showEvent,
  страницы/под-вкладки; node check-скрипты.
