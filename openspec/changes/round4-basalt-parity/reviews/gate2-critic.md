# Gate #2 (post-code), critic: round4-basalt-parity

Дата: 2026-12-14
Worktree: `/mnt/data/projects/basalt-manager/.claude/worktrees/round4-basalt-parity`
Ветка: `feat/round4-basalt-parity`, коммит `1cb8393`
Область: `proposal.md`, `design.md`, `tasks.md`, delta-спеки `specs/basalt/spec.md` и `specs/ssh-tunnel/spec.md` против кода `src-tauri/src/lib.rs`, `src/App.tsx`, `src/lib/config.ts`, `src/lib/basaltSchema.ts`, `src/data/basalt_config.schema.json`, `scripts/check_*.mjs`, `.github/workflows/ci.yml`, `README.md`, `openspec/feature-map.md`. Код не менялся.

## Проверки, которые я запустил

- `node scripts/check_basalt_schema.mjs` -> `OK 208 names / 370 rows`, exit 0.
- `node --experimental-strip-types scripts/check_config_helpers.mjs` -> `config helpers OK`, exit 0.
- `npm run build` -> `tsc && vite build` успешно.
- `sha256sum src/data/basalt_config.schema.json` -> `918f75c04c4b34e5d9c2306328db52c19a825fdaa6170cdd76a618ae6641863f` совпал со спекой.
- `python3 scripts/check_no_emoji.py src/` и `python3 scripts/lint_hardcodes.py src/` -> OK.
- `grep -rni "gguf" src/ src-tauri/src/lib.rs` -> только `src/App.tsx:1730` и тест `src-tauri/src/lib.rs:3352-3353`.
- `cargo test` не перезапускал (по вводным уже 95 passed), Windows target не компилировал, UI в браузере не снимал.

## Находка 1: Первое сохранение config.json на Windows гарантированно падает
- Gate: review
- Риск: critical (blocker)
- Доказательство: `src-tauri/src/lib.rs:2380-2381` безусловно вызывает `two_phase_rename(&tmp, path)` на Windows, а `two_phase_rename` в `src-tauri/src/lib.rs:2565-2568` первым шагом делает `rename(canonical, old)` и возвращает ошибку, если canonical ещё не существует. На чистой установке `config.json` отсутствует, поэтому `save_settings`, `save_config` (включая `select_model`) падают с "Не удалось записать ...". Design.md:154-156 требует "rename (двухфазно при существующем dest на Windows)". Старый код в main использовал `std::fs::write` и создавал файл на первом сохранении, так что это регрессия для Windows. CI этот путь не проверяет (`cfg!(windows)` на ubuntu false), и тесты `two_phase_rename` покрывают только случай существующего dest.
- Альтернатива: "Windows ветка не тестируется в CI, можно оставить" rejected: это ломает базовый сценарий первого Save на целевой платформе владельца и прямо противоречит design.md:155.
- Исправление: в `save_config_in` делать `if cfg!(windows) && path.exists() { two_phase_rename(&tmp, path)? } else { rename(&tmp, path) ... }`; добавить тест на helper с отсутствующим dest (например, отдельная функция `commit_config_replacement(tmp, path, windows: bool)` или тест `two_phase_rename` на отсутствующий canonical, ожидающий запасной rename, если переписать функцию) и по возможности `cargo check --target x86_64-pc-windows-msvc` в CI для компиляции Windows-веток.
- Статус: open

## Находка 2: Старый supervisor туннеля может поднять лишний ssh и потерять новый child после Stop + Start
- Gate: review
- Риск: major
- Доказательство: `src-tauri/src/lib.rs:782-858`. У supervisor нет поколения/эпохи сессии, он проверяет только `guard.active` (`:792`, `:830`, `:843`). Сценарий: ssh упал, supervisor в цикле паузы `:828-834`; пользователь нажал Stop (`take_tunnel_for_stop` `:894-900` ставит `active=false`), статус сразу показывает stopped, пользователь нажал Start: `start_tunnel` `:758-773` ставит `active=true`, спавнит новый child и новый supervisor. Старый supervisor просыпается от `sleep(1s)`, видит `active == true`, доигрывает остаток паузы, спавнит ssh со своим старым `launch` (`:839-841`) и в `:842-847` проверяет только `guard.active`, после чего перезаписывает `guard.child = Some(c)`. Handle нового child из нового Start просто дропается (tokio `Child` без `kill_on_drop` не убивает процесс), остаётся orphan ssh, а два supervisor-polling петли работают по одному общему child. Это нарушает REQ-tunnel-005(г) "после Stop новых spawn нет". Существующий тест `tunnel_backoff_reads_restarting_and_stop_ends_it` (`lib.rs:3890-3908`) проверяет только helper `take_tunnel_for_stop`, не гонку supervisor.
- Альтернатива: "Stop всегда ждёт выхода supervisor перед возвратом" rejected: peek не делает join, UI кнопку Start получает по статусу раньше; "проверять guard.child.is_none() перед spawn" rejected как недостаточно: старый supervisor всё равно должен не трогать чужую сессию, нужен идентификатор поколения.
- Исправление: добавить `session_id: u64` (или `Arc<AtomicU64>`/epoch) в `TunnelState`, увеличивать его в `start_tunnel` и `take_tunnel_for_stop`; supervisor захватывает свой id и на каждом пробуждении/перед spawn/под lock проверяет `guard.session_id == my_id`, иначе выходит; при успешном spawn проверять и `guard.child.is_none()`. Добавить интеграционный тест supervisor (stub ssh) на Stop в паузе + немедленный Start, проверить, что после Stop старый supervisor не спавнит и не перезаписывает child.
- Статус: open

## Находка 3: local_match снова снимает расширение через file_stem и ломает семейные бейджи для имён с точками
- Gate: review
- Риск: major
- Доказательство: `src-tauri/src/lib.rs:1084-1101`. `scan_models_in`/`walk_models` (`:1723`) уже сохраняют `LocalModelInfo.name` без расширения через `with_extension("")`. В `local_match` `stem_of` применяет `Path::file_stem()` ещё раз. Для реального имени из QA-12 `Qwen3.8-FN-Q8_0.basalt` в списке лежит `Qwen3.8-FN-Q8_0`, `file_stem()` даёт `Qwen3` (отрезает `.8-FN-Q8_0`), поэтому `normalize_model_key`/`family_key` видят `qwen3`, а не `qwen3.8-fn`. Для точного совпадения `org/Model.v1-Basalt` + локальный `Model.v1.basalt` получается `model` против `model.v1` и exact пропадает. Тесты `family_key_keeps_size_strips_quant` (`:2901-2921`) и `catalog_marks_exact_and_family` (`:3410-3428`) проверяют `family_key` отдельно и `local_match` на именах без внутренних точек, поэтому дефект не пойман. Код `local_match` предсуществовал, но change меняет REQ-basalt-012 и QA-12 с реальными именами `Qwen3.8-*` и заявляет family acceptance без теста на `local_match`.
- Альтернатива: "оставить как есть, в QA-12 для Flash-Next и FN всё равно no badge" rejected: для `Qwen3.8-Flash-Next-Basalt` + локальный `Qwen3.8-Flash-Next-Q8_0.basalt` бейдж семейства обязан быть, а его нет; exact для имён с точками тоже сломан.
- Исправление: убрать `stem_of`/`file_stem` из `local_match` и передавать `l.name` напрямую в `normalize_model_key`/`family_key` (они сами снимают `.basalt` и `-basalt`), либо использовать `strip_model_ext`. Добавить тест `catalog_marks_exact_and_family` для `Qwen3.8-Flash-Next-Basalt` + `Qwen3.8-Flash-Next-Q8_0` и `Qwen3.8-FN-Q8_0` (no badge к Flash-Next).
- Статус: open

## Находка 4: Модельный picker нельзя закрыть клавиатурой в loading, error и empty состояниях
- Gate: review
- Риск: major
- Доказательство: `src/App.tsx:2680-2760`. Обработчик Escape висит на внешнем `<div>` picker (`:2683-2688`). В состояниях `picker.loading`, `picker.error` и `picker.files.length === 0` (`:2690-2696`) внутри этого div нет ни одного фокусируемого элемента; кнопка "Закрыть" рендерится только в ветке с файлами (`:2756-2758`). Фокус после открытия остаётся на кнопке Download строки вне picker, поэтому keydown не всплывает в div, Escape ничего не делает, кнопки закрытия в пустом/ошибочном состоянии нет. После загрузки файлов фокус переносится на опцию (`:2643-2651`), там Escape работает, но при пустом списке "В репозитории нет .basalt файлов" панель не закрыть, кроме повторного клика Download. REQ-basalt-016/QA-3 требует пустое состояние и Escape закрывает с возвратом фокуса.
- Альтернатива: "повторный клик Download переоткрывает picker" rejected: клавиатурного и явного способа закрыть пустой/ошибочный picker нет, контракт нарушен.
- Исправление: рендерить кнопку "Закрыть" во всех состояниях picker (loading/error/empty/files); слушать Escape на обёртке строки/на документе (useEffect keydown пока picker открыт) или сделать контейнер focusable и фокусировать его при loading; вернуть фокус на Download через `closeFilePicker`. Добавить UI/клавиатурный тест на открытие picker для репозитория без `.basalt` и на Escape во время loading.
- Статус: open

## Находка 5: При ошибке preview остаётся старый preview и старый effective_config
- Gate: review
- Риск: major
- Доказательство: `src/App.tsx:532-548`. В `.catch` выставляется `previewError`, но `preview` не очищается. Далее `src/App.tsx:636-637` при `!previewPending && preview` берёт `preview.effective_config` даже когда `previewError` не null. Если до ошибки был effective config A, затем пользователь включил `--model foo` (preview отклонён) или изменил пути настроек так, что preview падает, панель и Server hint (`:1517-1520`) продолжают показывать A, `pre` в Settings (`:2197`) показывает старую команду, а `resolvedConfigPath` может продолжить читать/держать старый файл. Пока pending после правки (`:533-549`) `pre` тоже показывает старый display, потому что условие `previewPending && !preview` не скрывает уже существующий preview.
- Альтернатива: "Start всё равно disabled, старый preview безвреден" rejected: пользователь видит устаревшую команду и путь конфига рядом с ошибкой, а панель конфига может открыть/поддержать файл, не соответствующий отклонённым настройкам; это расходится с REQ-basalt-008 (источник истины launch_config) и QA-5.
- Исправление: в `.catch` делать `setPreview(null)` (и/или вычислять `effectiveConfigPath` только при `preview && !previewError`, иначе `derivedEffectiveConfig`); в `pre` при `previewPending` показывать "вычисляется..." или скрывать старое значение. Тест: preview error скрывает старый display/effective_config.
- Статус: open

## Находка 6: Процессные acceptance QA-6/QA-7 и тест T-7 заявлены сильнее, чем проверено
- Gate: review
- Риск: major
- Доказательство: `tasks.md:259-261` T-7 отмечен `[x]` с формулировкой "shared secrets обновляется в save_settings/spawn/restart и очищается Stop", но единственный тест `current_secret_updated_on_save_settings` (`src-tauri/src/lib.rs:4410-4421`) вызывает только `set_secrets_from_config` и ручной `clear`, не вызывая команды `save_settings`/`start_basalt`/restart/`stop_basalt`. `tasks.md:250-258` T-5 и T-6 оставлены `[ ]` (честно), но proposal QA-6 (cleanup `api-key.<pid>` на Stop, spawn error, supervisor exhaustion, tray quit) и QA-7 (max=3 три короткие сессии -> failed; max=0; spawn error -> лимит; Stop прерывает паузу; toast payload) не имеют процессного или stub-теста: есть только `tunnel_next_attempt` (`:3773-3799`), `ssh_args_matches_script` (`:3801-3820`), `take_tunnel_for_stop` (`:3890-3908`) и состояния без supervisor. `tasks.md:275-276` T-10 и `F-12` (`:222-230`) при этом: F-12 отмечен `[x]` с "UI verification: скриншоты 375/768/1280, клавиатурный проход", артефактов прогона нет. Это делает недоказанными несколько acceptance и создаёт риск, что реальные баги (например, находка 2) не ловятся.
- Альтернатива: "unit-уровня достаточно" rejected: cleanup-ветки и supervisor-гонка находятся в async-коде команд, unit-хелперы их не исполняют; T-7 не соответствует своему описанию.
- Исправление: снять `[x]` с T-7 либо дописать тесты на cleanup/secret lifecycle (вынести cleanup-функцию состояния и тестировать); закрыть T-5/T-6 stub-процессами (фейковый exe/ssh) или явно перенести соответствующие QA в out-of-scope с пометкой; добавить артефакты UI-прогона или снять UI-пункт с F-12 и оставить T-10 открытым.
- Статус: open

## Находка 7: Toast `tunnel-restart-failed` показывает `[object Object]`
- Gate: review
- Риск: minor
- Доказательство: backend `src-tauri/src/lib.rs:810-814` эмитит `tunnel-restart-failed` с JSON-объектом `{attempts, delay_secs}`, а frontend `src/App.tsx:473-475` типизирует payload как `string` и вставляет `event.payload` в toast. В результате показывается "Туннель не восстановился: [object Object]". Payload не описан в README:99 как объект (строка про failed не уточняет payload).
- Альтернатива: "payload не важен" rejected: пользователь видит битый текст события об исчерпании лимита.
- Исправление: типизировать payload `{attempts?: number; delay_secs?: number}`, форматировать текст ("Туннель не восстановился после N попыток"), либо эмитить строку; синхронизировать README:99; добавить тест парсинга payload на frontend или вынести форматирование в helper.
- Статус: open

## Находка 8: README и feature-map содержат фактические расхождения с кодом
- Gate: review
- Риск: minor
- Доказательство:
  - `README.md:79` приписывает `write_basalt_config` "на Unix config.json и tmp всегда 0600, каталоги config/run 0700". На деле `write_basalt_config_core` (`lib.rs:2579-2645`) пишет переданный `basalt_config.json` и копирует права исходного файла (`:2629`), а `config.json`/tmp 0600 и каталоги 0700 относятся к `save_config_in`/`write_api_key_file` (`:2338-2393`, `:1806-1852`).
  - `README.md:64` для `get_tunnel_status` указывает только `running:<uptime>s` / `stopped`, хотя код (`lib.rs:882-890`) и `src/lib/status.ts:16-19` возвращают `restarting`.
  - `README.md:100` описывает `download-progress` без `file_name`, хотя backend (`lib.rs:1001-1008`, `:1642`, `:1667`) и REQ-016 его передают.
  - `README.md:140` утверждает, что Windows-логика покрыта чистыми unit-функциями, проверенными на Linux; при этом Windows-ветка `save_config_in` (`lib.rs:2380`) не покрыта тестом и сломана (находка 1).
  - `openspec/feature-map.md:75` T-10 утверждает "config, перечитанный на рестарте" и "keepalive берётся заново из config". Код `start_tunnel` один раз парсит `TunnelLaunch` (`lib.rs:756`, `:772`, `:781`) и supervisor переиспользует захваченный launch, а REQ-tunnel-005(г) требует именно этого.
  - `openspec/feature-map.md:72,74` T-07/T-09 всё ещё ссылаются на старые строки App.tsx/lib.rs и старые дефекты "start читает диск (TUN-05)", "parseStatus мапит running: в online (TUN-01)"; `:57,58,76,77` ST-13/ST-14/T-11/T-12 помечены "нет spec", хотя change добавляет REQ-basalt-019/020 и REQ-tunnel-005/006; `:23` S-07, `:34` M-04 тоже "нет spec". D-2 обязывал обновить только часть строк, но строка T-10 обновлена неверно, а старые строки вводят в заблуждение.
- Альтернатива: "документация не блокирует" rejected как minor, но при исправлении кода стоит синхронизировать, иначе будущий читатель получит ложные факты.
- Исправление: переписать README:64/79/100/140 по фактическому поведению; обновить feature-map T-10 (launch захвачен на старте), T-07/T-09, убрать "нет spec" у строк с REQ-019/020/005/006 и поправить ссылки на REQ-tunnel-005/006.
- Статус: open

## Находка 9: Ошибка chmod в write_api_key_file оставляет секретный файл на диске, а Windows rename не перезаписывает существующий файл
- Gate: review
- Риск: minor
- Доказательство: `src-tauri/src/lib.rs:1841-1850`: `rename(tmp, path)` успешен, затем `set_permissions(0600)` может вернуть Err; функция возвращает Err, файл с ключом уже лежит по `path`, а `start_basalt` (`:383-387`) вызывает `write_api_key_file(...)?` и не удаляет его (переменная `key_file` ещё None). По спецификации QA-6 ошибка chmod = ошибка записи и cleanup ключа на ошибках запуска. На Windows `std::fs::rename(&tmp, path)` (`:1841`) не перезаписывает существующий файл: если ключ того же PID остался после падения приложения (stale cleanup удаляет только >24ч), следующий Start упадёт на rename.
- Альтернатива: "оставшийся файл уберёт stale cleanup" rejected: 24 часа секрет лежит на диске без cleanup, а на Windows повторный запуск с тем же PID может сломаться.
- Исправление: в `write_api_key_file` при ошибке после rename удалять `path` перед возвратом Err (или удалять в `start_basalt` по известному пути); на Windows перед rename удалять/переименовывать существующий path (или использовать `write_api_key_file` через замену с `.old`/best-effort), а также чистить свой `api-key.<pid>` на старте. Тест: ошибка set_permissions (можно через инъекцию или read-only parent) не оставляет файл; Windows-логика честно отмечена как некомпилируемая в CI.
- Статус: open

## Находка 10: Маскировка preview не срабатывает для значения --api-key, начинающегося с дефиса
- Gate: review
- Риск: minor
- Доказательство: `src-tauri/src/lib.rs:2095-2117` `mask_api_key_args`: для `--api-key` маскирует следующий токен только при `!starts_with('-')`; `manual_api_key_value` (`:2056-2073`) также пропускает значение, начинающееся с `-`, поэтому `secrets_from_config` (`:2127-2142`) не добавит его в redaction. Вход `basalt_extra_args = "--api-key -secret123"` даёт `preview.args`/`display` с открытым `-secret123` и `redacted=false`. Лог-редакция `redact_log_line` (`:254`) такую форму замаскирует flag-regex, но preview/display и literal secrets нет. REQ-basalt-008/QA-9 требует маскировать значения `--api-key <v>` в display и args. Значение с ведущим дефисом может быть легальным токеном (parse_extra_args возвращает его как значение), а решение "не съедать следующий токен с -" относится к strip дублей, не к маскированию.
- Альтернатива: "такой ключ невозможен" rejected: api-key это произвольная строка, валидации формата ключа нет; в preview это утечка секрета.
- Исправление: в `mask_api_key_args` и `manual_api_key_value` считать значением следующий токен после `--api-key`, если он есть и не является другим известным флагом из набора (`--config`, `--api-key*`, `--model`, `--alias` и т.п.), либо маскировать любой следующий токен независимо от дефиса для preview/redaction, сохранив отдельное правило strip. Добавить тест `preview_masks_api_key` с `--api-key -secret123` и `secrets_from_config`.
- Статус: open

## Находка 11: Отмена скачивания отсутствует, хотя QA-13 требует удаление .part при отмене
- Gate: review
- Риск: minor
- Доказательство: `src-tauri/src/lib.rs:1567-1673`: `download_model` не имеет токена отмены и команды abort; UI (`src/App.tsx:906-942`) не имеет кнопки отмены, только ожидание invoke. При ошибке потока `.part` удаляется (`lib.rs:1652-1655`), но при закрытии приложения или убийстве процесса во время скачивания `.part` остаётся (сканирование его игнорирует, следующий запуск перезапишет, но явного cleanup нет). QA-13 буквально: "`.part` удаляется при отмене/ошибке". Proposal кладёт "resume" вне scope, но не отмену.
- Альтернатива: "отмена не входит в интерфейсы" rejected: acceptance QA-13 и out-of-scope формулировка говорят об отмене; надо либо реализовать, либо явно сузить спеку/QA-13 и убрать слово "отмена".
- Исправление: либо добавить `cancel_download` (AtomicBool/AbortHandle в state, удаление `.part` в задаче при флаге и в UI кнопка "Отменить"), либо явно зафиксировать в proposal/spec/tasks, что отмена не реализована, и убрать "отмене" из QA-13; дополнительно можно чистить stale `.part` при старте сканирования (с осторожностью к параллельным загрузкам). Тест на удаление `.part` при ошибке уже есть, тест на cancel нужен при реализации.
- Статус: open

## Находка 12: Скрипт проверки схемы не проверяет sha256 и зависит от самого резолвера
- Gate: review
- Риск: minor
- Доказательство: `scripts/check_basalt_schema.mjs:1-123` импортирует `schemaFields` из `src/lib/basaltSchema.ts` и проверяет итоги его работы (числа путей/имён/видов). Файл-снимок `src/data/basalt_config.schema.json` по sha256 совпал вручную, но скрипт не сверяет sha256 и не проверяет сырой JSON независимо от резолвера. Если резолвер перепутает два свойства так, что счётчики останутся 208/370/15/11/259/2, скрипт пройдёт. QA-21 фиксирует sha256 вендоренной схемы, а F-11 заявляет проверку схемы скриптом; это пробел тестируемости, не поведенческий баг.
- Альтернатива: "ручной sha достаточно" rejected для гейта, который заявлен как автоматическая проверка вендоренной схемы.
- Исправление: в `scripts/check_basalt_schema.mjs` добавить `createHash("sha256")` над файлом и assert равенства `918f75c04c4b34e5d9c2306328db52c19a825fdaa6170cdd76a618ae6641863f` (или обновлять константу вместе со снимком); дополнительно можно проверить набор имён/путей независимым обходом сырого JSON хотя бы для ключевых блоков (server 43, engine 162, models 164).
- Статус: open

## Итого: rework (FAIL)

Вердикт: FAIL, нужен rework. Блокер 1 (Windows первое сохранение config.json), major 5 (гонка supervisor туннеля после Stop+Start, family match с точками, picker не закрывается в loading/error/empty, stale preview при ошибке, неподтверждённые процессные acceptance и завышенный T-7), minor 6 (toast payload, README/feature-map, cleanup ключа/chmod и Windows rename, маскировка ключа с дефисом, отсутствие отмены скачивания, скрипт схемы без sha256). Зелёные команды (`check_basalt_schema`, `check_config_helpers`, `npm run build`, lint) не закрывают эти дефекты, потому что ни один из них не исполняет Windows-ветку, async supervisor-гонку, реальный local_match на имени с точкой и не проверяет UI picker.

Ключевые файлы для исправления: `/mnt/data/projects/basalt-manager/.claude/worktrees/round4-basalt-parity/src-tauri/src/lib.rs`, `/mnt/data/projects/basalt-manager/.claude/worktrees/round4-basalt-parity/src/App.tsx`, `/mnt/data/projects/basalt-manager/.claude/worktrees/round4-basalt-parity/README.md`, `/mnt/data/projects/basalt-manager/.claude/worktrees/round4-basalt-parity/openspec/feature-map.md`, `/mnt/data/projects/basalt-manager/.claude/worktrees/round4-basalt-parity/scripts/check_basalt_schema.mjs`.
