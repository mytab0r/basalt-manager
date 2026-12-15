# Gate #1 (pre-code), tester: round6-robust-ui

Дата: 2026-12-15
Скоуп: proposal.md, design.md, tasks.md, specs/*/spec.md, reference/scripts.md; сверка с текущим кодом (lib.rs, App.tsx, src/lib/status.ts, src/components/ui/*, tokens/*, scripts/*, .github/workflows/ci.yml, canonical openspec/specs/*).
Код change не реализован; Gate #2 не применим.

## Вердикт

GATE #1: FAIL
Причина: контракт ключа и preview/start не замкнут, предложенная тёмная палитра не проходит требуемый контраст, механизм токенов/приёмка не реализуемы описанными средствами, панель логов и стартовое окно туннеля имеют незакрытые состояния/гонки, база дельт не совпадает с каноном.

## Блокеры

- B1. Ключ API не доходит до preview/start. `get_settings` отдаёт config без `basalt_api_key` (design.md:66-69), а UI передаёт в `preview_basalt_launch` и `start_basalt` тот же объект `settings` (App.tsx:542, App.tsx:798). `launch_config` решает `want_key`/`--api-key-file` только по полю `config.basalt_api_key` (lib.rs:2229-2245, lib.rs:2303). Design.md:79-82 говорит "содержимое файла читается в эффективный config в памяти", но не задаёт функцию/путь инъекции секрета в config для preview и start и не описывает паритет argv preview/start (design.md:205-209, specs/settings/spec.md:13-16). Сейчас после миграции preview потеряет `--api-key-file` и разойдётся с запуском; start не получит ключ. Нужно явно зафиксировать: backend для preview и start строит effective config из payload + сохранённого секрета (+ clear/новый ключ), не возвращая ключ в get_settings.

- B2. Тёмная палитра противоречит контраст-гейту и собственной спецификации. Предложенный `border.strong #52525b` на `surface.page #09090b` даёт 2.57:1 (нужно 3.0:1: scripts/validate_contrast.py PAIRS, specs/ui/spec.md:18), на card `#111113` 2.44:1. `text.tertiary #71717a` на page даёт 4.12:1 (specs/ui/spec.md:18 требует текст 4.5:1; validate_contrast это advisory, но требование spec жёсткое). `border.default rgba(255,255,255,0.08)` используется как видимая граница Input и secondary Button (src/components/ui/input.tsx:31, src/components/ui/button.tsx:17), для UI-границы нужно 3:1. Design.md:177-193 не даёт проходящих значений и не решает, какие компоненты переходят на border.strong.

- B3. Механизм токенов в design §7 не реализуем описанным способом. `scripts/build_tokens.mjs` берёт dark-оверрайды только из `colors.json` -> dark (build_tokens.mjs:102-108) и применяет их к цветам и теням/focus-ring (build_tokens.mjs:220-224); `theming.json` и density он не читает, spacing/sizing/borders эмитятся один раз в :root (build_tokens.mjs:111-227). Поэтому "shadows none in dark через colors/theming" и "compact density по умолчанию в theming.json" (design.md:186, 193-195) ничего не изменят без правки build_tokens. Плюс компоненты используют фиксированные Tailwind-классы, а не токены: button.tsx:19-21 (`h-10`, `h-9`, `h-10 w-10`), card.tsx:9,20 (`shadow-sm`, `p-6`), App.tsx:1507 (`p-6`, `shadow-sm`, `rounded-lg`). Смена только tokens/*.json не даст "контролы 32px, gap 12px, теней нет" (specs/ui/spec.md:7-13, 28-29). T6/T10 не содержат карты замены классов/как токены попадают в @theme spacing/size/radius.

- B4. Приёмка T11/acceptance неисполнима в этом репозитории как написана. В package.json нет `npm test` и `npm run test:gates` (tasks.md:26); CI запускает `npm test --if-present` и node-скрипты check_* (.github/workflows/ci.yml test job). `scripts/accuracy_report.mjs` проверяет kit examples/harnesses (scripts/accuracy_report.mjs:29-108), а не `src/App.tsx` и не Tauri-приложение; `verify_responsive.mjs`, `verify_states.mjs`, `measure_render.mjs` требуют HTML-harness (verify_responsive.mjs:80-84), которого для приложения нет, а App требует Tauri invoke. Поэтому "обе темы проходят accuracy_report", "computed размеры совпадают", "280..951", "все состояния" и "смоук реального рендера" не имеют запускаемого таргета. Нужно определить harness для App (mock invoke) либо заменить на конкретные достижимые проверки (какие скрипты, какие файлы, что вручную).

- B5. Панель логов описана не полностью. REQ-logs-001 требует loading, empty (различать нет логов и внешний Basalt), error с повтором, доступ с любой вкладки, сохранение seq (specs/logs/spec.md:7-12). REQ-logs-002 требует выбрать и зафиксировать в design формат копирования с count (specs/logs/spec.md:16-18). В design.md:26-35 нет выбора формы панели (внизу/дровер/раздел), нет состояний loading/error/retry, нет формата копирования, нет смены React key с `line.seq` на `id` (App.tsx:1702-1703), а фронтовый `LogLine` не имеет `id`, `count` и source `app` (App.tsx:78-83). T7 слишком крупная. Поллинг сейчас только при `tab === "server"` (App.tsx:570): нужно явно задать жизненный цикл (поллить всегда или переоткрывать с since), иначе "при переключении вкладки поллинг не теряет seq" не определено.

- B6. Гонка стартового окна туннеля не закрыта. В design.md:101-121 `starting=true` на 2 с, а `get_tunnel_status` опрашивается раз в 3 с и вызывает `tunnel_running`, который делает `child.try_wait()` и обнуляет `child` при выходе (lib.rs:173-181, lib.rs:944-948). Опрос статуса может забрать exit-код/сбросить child во время окна; тогда `start_tunnel` не отличит естественный ранний выход от Stop и может потерять текст stderr/статус. Нужно запретить `get_tunnel_status`/`tunnel_running` мутировать child при `starting` или хранить результат пробы. Также не задано состояние при ошибке `spawn_ssh` в самом `start_tunnel` (после установки active/starting): `?` оставит active=true/starting=true. В UI Stop показывается только при `tunnelActive` (running/restarting) (App.tsx:1137, 1616-1648), а `busyTunnelStart` держит кнопку Start заблокированной на время окна; нужно решить, показывать ли Stop в starting, иначе описанная гонка Stop недостижима из UI.

- B7. Хранение/миграция ключа противоречива и недоспецифицирована.
  1) design.md:59-60 предписывает переиспользовать `write_api_key_file_with`, но она на Windows удаляет старый файл до rename (lib.rs:1885-1888), а design.md:89-92 утверждает "пока tmp не переименован, исходный файл цел". Противоречие: нужен порядок без окна или явное признание риска.
  2) Не задан контракт ошибки миграции: `get_settings` возвращает Err (UI не загрузит настройки) или Ok + предупреждение ("работать из памяти", design.md:85-95), и как в этом случае возвращается config без ключа и выставляется `has_api_key`.
  3) Не сказано явно, что `basalt_api_key` вырезается из `settings` до `merge_settings`/`save_config` (lib.rs:2806, lib.rs:2818), иначе Save может снова записать ключ в config.json.
  4) Флаг `basalt_api_key_clear` "на верхнем уровне payload" (design.md:70) не согласован с сигнатурой `save_settings(app, state, settings)` (lib.rs:2780): нужен явный аргумент/форма invoke.
  5) Не перечислены изменения существующих тестов, которые вызывают `launch_config`/`secrets_from_config`/`set_secrets_from_config` с `basalt_api_key` в config (lib.rs:4158-4198, lib.rs:4484-4490, lib.rs:4683-4690); при новой семантике "ключ из файла" они сломаются или должны сохранить обратную совместимость поля.

- B8. База дельт не совпадает с каноном. round6 ссылается на базу REQ-basalt-001..021 и REQ-tunnel-001..006 (specs/basalt/spec.md:3, specs/ssh-tunnel/spec.md:3) и модифицирует REQ-tunnel-005 (specs/ssh-tunnel/spec.md:4, 9). В каноне openspec/specs/basalt/spec.md только до REQ-basalt-016, в openspec/specs/ssh-tunnel/spec.md только REQ-tunnel-001..003: round4-basalt-parity не архивирован в канон. MODIFIED REQ-tunnel-005 не имеет цели в каноне; архивация round6 без round4 невозможна. Нужно архивировать round4 или явно записать stacked base.

## Замечания (не блокеры, но закрыть до apply)

- N1. Посылка proposal #4 не воспроизводится в текущем коде. В supervisor (lib.rs:801-892) ветка `Err(e)` на spawn инкрементит failures и остаётся во внутреннем цикле (lib.rs:888-891); возврата в wait-loop 814-825 с чтением child=None нет, сброса через старый `spawned_at` нет. Сценарий "здоровая 120 с, затем 3 ошибки spawn -> failed" вероятно уже проходит. T3 стоит переформулировать под реальный дефект (и зафиксировать базовый тест до правки), иначе задача и acceptance вводят в заблуждение.

- N2. Dirty-индикатор: specs/settings/spec.md:25 требует "по текущей группе и общий", design.md:168-170 говорит "сравнивает весь snapshot, индикатор на активной под-вкладке и на Save". Нужно reconcile и описать dirty для нового поля ключа, флага clear, `has_api_key`.

- N3. Оболочка/статус-строка и доступ к логам: specs/ui/spec.md:22-25 и specs/logs/spec.md:7 требуют статус-строку внизу с Basalt, туннелем, моделью и доступом к логам; в design §6-7 этого нет, T9/T10 не покрывают. Settings-под-вкладки (5 штук) на 280px требуют явного решения по переносу/скроллу tablist (specs/ui/spec.md:25, acceptance 280px). Фраза "Пустые вкладки не рендерятся (Конфиг показывается если есть schema panel, всегда)" (design.md:176-177) противоречива.

- N4. `save_settings` молча принимает невалидный `ssh_port` типом (проверка только `as_u64`, lib.rs:2814-2816; строка/null пропускаются). REQ-basalt-023 закрывает только `start_tunnel`/`parse_tunnel_launch`; стоит либо валидировать и на Save, либо явно вынести в out of scope.

- N5. Маршрутизация app-логов: `save_config`/`load_config` вызываются из `select_model`, `get_selected_model`, `get_basalt_status` без `State` (lib.rs:1780-1793, lib.rs:2392); design.md:42-45 не перечисляет, как они получат `logs`. Не учтён `eprintln!` lib.rs:545 ("Basalt restarted successfully"). `get_settings` тоже без `State`, а миграция/лог требуют доступа к буферу.

- N6. `tunnel_status_line` меняет сигнатуру ради `starting`; существующий тест lib.rs:3099-3102 и T3/T11 не упоминают обновление теста. `TUNNEL_START_PROBE` не описана как тестовый seam; для теста "ранний выход ssh" нужен способ подмены процесса (сейчас `spawn_ssh` жёстко `Command::new("ssh")`, lib.rs:745-750).

- N7. Fixture скриптов: REQ-settings-001 (specs/settings/spec.md:7-17) требует fixture, воспроизводящий оба скрипта, но ни design, ни T12 не задают путь/формат/тест; `basalt_env_path` из reference/scripts.md (Windows-путь) в fixture нужно проверить. T12 "Windows-проверка прав" в Linux CI неисполнима, только мануальная.

- N8. Health check: design.md:154-156 говорит "только смена состояния ... пишет одну строку app или меняет бейдж", "или" не тестируемо; REQ-logs-003 (specs/logs/spec.md:20-22) жёстче. Зафиксировать, что именно пишется/не пишется.

- N9. `showEvent(msg, key)` меняет контракт всех вызовов (~20 в App.tsx); не задано, что происходит с тостами действий (save/start/stop) без key, и не сбрасывается ли таймер при повторе (5 с истекают раньше при late repeat).

- N10. `set_secrets_from_config`/`secrets_from_config` должны учитывать постоянный файл секрета, но текущие сигнатуры принимают только `serde_json::Value` (lib.rs:2193, 2210). Нужно зафиксировать новые сигнатуры (путь/содержимое секрета) и какие тесты обновляются.

## Limits

- Проверка статическая по документам и текущему коду; change не реализован, живых прогонов `cargo test`, UI и Windows нет.
- Контраст посчитан по предложенным в design hex (WCAG формула); полный output validate_contrast для новых значений не запускался, т.к. токены не изменены.
- Сверял только заявленные области; живой ssh к VPS, как и указано в proposal, вне проверки.
