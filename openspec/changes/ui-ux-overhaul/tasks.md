# Tasks: ui-ux-overhaul

Status: DONE=✓  TODO=☐  BLOCKED=⏸

## Сквозной тонкий срез (первая задача)

- [ ] T-0.1  Тонкий срез Settings+Basalt (упрощён, B-3): только хелпер resolve +
  поле + tooltip + fake-exe. (Backend) хелпер `build_basalt_args`
  (split_whitespace) проброшен в первичный спавн и рестарт с захватом args
  как exe/dir; guard пустой строки НЕ делаем (B-1/B-3.1: при loaded=true
  пустая строка легальна везде). (Frontend) поле "Дополнительные аргументы
  запуска" с Tooltip (примеры + прямое ограничение «без кавычек; значения
  с пробелами не поддерживаются») и минимальный dirty-флаг этого поля;
  Save заблокирован до get_settings (settingsLoaded). Acceptance: unit-тест
  на build args (пустая строка -> [], "--ctx-size 8192 --threads 8" -> 4
  токена) + fake-exe stub тест спавна args (скрипт пишет argv в файл,
  проверка в QA-12). Живой basalt-server и ps НЕ требуются. Files:
  src/App.tsx, src/components/ui/tooltip.tsx, src-tauri/src/lib.rs.
  Готово-когда: cargo test + tsc/build зелёные, fake-exe argv файл содержит
  токены. Покрывает минимально F-4.3/F-6.x/F-7.1/B-1.x/B-3.1: там verify not redo.

## Frontend (React + Tailwind v4)

### Theme & tokens
- [ ] F-1.0  --theme inline fix (critic C-1): src/index.css `@theme inline`,
  чтобы bg-accent и прочие утилиты резолвили var(--color-action-primary).
  Проверка: probe computed style primary кнопки (background не transparent)
  + verify_states.mjs на hero кнопках в light и dark. File: src/index.css
- [ ] F-1.1  Theme activation (A3/F5, critic C-2): в src/main.tsx до рендера
  читать `prefers-color-scheme`, выставлять `data-theme` на `documentElement`
  (без вспышки неверной темы); toggle Sun/Moon в шапку (src/App.tsx:292-312)
  с `aria-pressed`, сохранение выбора в localStorage. Files: src/main.tsx, src/App.tsx
- [ ] F-1.2  Пересобрать tokens/colors.json под `linear-app` (MAJOR-7/MINOR-12,
  critic C-3). Источник: tokens/colors.json; src/tokens.css генерируется
  scripts/build_tokens.mjs, скрипт НЕ редактировать. Примитив-план: сначала
  primitive стопы (серые, accent) hex только в примитивах, semantic и dark
  ссылаются на примитивы. Dark: canvas #08090a, panel #0f1011, hairline
  #ffffff14, accent #e5e5e6. Light: surface-page #f5f5f3 (sunken, НЕ белый),
  surface-card #ffffff, hairline #00000014, остальное зеркально. Финальные
  hex подтвердить F-1.3 validate_contrast: упал required pair, правим
  примитив и пересобираем. Files: tokens/colors.json, src/tokens.css (generated)
- [ ] F-1.3  `scripts/validate_contrast.py` итеративно до 0 ошибок обе темы; `scripts/check_no_emoji.py`, `scripts/lint_hardcodes.py` зелёные. Gate: accuracy_report.mjs N/N.

### Hero Start/Stop (Server tab, A1)
- [ ] F-2.0  Focal point (critic C-4): карточка Basalt lead (крупнее карточки
  туннеля, primary кнопка Basalt крупнее/ведущая, туннель тише), h1/display
  >=2.5x body (body 16px, display >=40px). Проверка: scripts/taste_audit.mjs
  без HIGH по типу и единообразию на Server. File: src/App.tsx
- [ ] F-2.1  Карточка Basalt: primary/destructive `w-full` на всю ширину карточки вместо `self-start` внизу (src/App.tsx:365-375); busy: spinner + `aria-busy` только на запустившей кнопке. File: src/App.tsx
- [ ] F-2.2  Карточка Туннель: та же форма `w-full` вместо кнопки в шапке справа (src/App.tsx:388-396); Start disabled + подсказка при пустом ssh_host через `aria-describedby`. File: src/App.tsx
- [ ] F-2.3  Статус внешнего Basalt (A12/B-4): формат строго `online-ext:{secs}s`,
  external secs=0, пример verbatim `online-ext:0s`; parseStatus в src/App.tsx
  проверяет префикс `online-ext:` раньше `online:` (та же задача что B-4.1,
  не отдельная стыковка). UI uptime для external не показывает (подпись
  «запущен вне приложения»), Stop disabled с подсказкой, Start при живом
  внешнем показывает ошибку бэкенда. File: src/App.tsx (парсер статуса, кнопки карточки Basalt)
- [ ] F-2.4  Выбранная модель на Server (A7/F1, design п.2): строка "Выбранная модель: <stem>" + подсказка про `--model` в extra-args, если selectedModel задан; если не задан — без подсказки. File: src/App.tsx (карточка Basalt)
- [ ] F-2.5  Summary/footer (critic C-5): внизу Server tab одна строка статусов
  (Basalt: статус, Туннель: статус, модель: stem), secondary/mono, всегда
  видна. File: src/App.tsx

### SSH hosts: Listbox вместо select + lazy-load (A2)
- [ ] F-3.1  Новый компонент: src/components/ui/listbox.tsx по components/forms-advanced.md:26-44. Триггер-кнопка с chevron, попап listbox, опции-кнопки, roving tabindex, keyboard parity (Down/Up, Enter, Esc, Home/End, typeahead, aria-activedescendant или roving-focus — один вариант). 8 состояний. File: src/components/ui/listbox.tsx
- [ ] F-3.2  Заменить нативный `<select value="">` (src/App.tsx:580-598) на Listbox; кнопку Search (src/App.tsx:599-601) убрать. File: src/App.tsx
- [ ] F-3.3  Lazy-load (MAJOR-8, spec REQ-tunnel-001): триггер единственный,
  открытие вкладки Settings (mount секции Settings в src/App.tsx).
  Успех кэшируется на сессию (loaded, повторное открытие не перезагружает).
  Ошибка НЕ кэшируется: retry-кнопка в попапе перезагружает, успех после
  retry кэшируется. Состояния loading/empty/error внутри попапа. File: src/App.tsx
- [ ] F-3.4  `scripts/lint_native_select.py` 0 findings, `scripts/verify_keyboard.mjs` на Listbox, axe. Gate: accuracy_report.mjs.

### Settings: sticky save, dirty, гонка загрузки (A4)
- [ ] F-4.0  Input компонент (critic C-7): src/components/ui/input.tsx по
  components/atoms.md (sizes, error, disabled, focus ring токеном), заменить
  дубли классов инпутов Settings на Input во всех полях секции. 8 состояний.
  Files: src/components/ui/input.tsx, src/App.tsx
- [ ] F-4.1  Sticky save bar (src/App.tsx:518-641): `sticky bottom-0 border-t border-edge bg-page p-3`, кнопка primary `w-full`. Файл: src/App.tsx
- [ ] F-4.2  Settings load state: `settingsLoaded`/`settingsError`; Save disabled пока get_settings не резолвнулся, при ошибке текст + Retry. Убрать `setTab("server")` после save (src/App.tsx:259), тост "Настройки сохранены". File: src/App.tsx (mount useEffect src/App.tsx:151-156, handleSaveSettings)
- [ ] F-4.3  Dirty-индикатор: снимок загруженных значений; отличие формы -> текст "Есть несохранённые изменения" в save bar. File: src/App.tsx. covered by T-0.1, verify not redo. Явная очистка dirty-поля пишет пустую строку (B-1).
- [ ] F-4.4  Toast (A8/F2 + A1 overlay): X вместо Square (src/App.tsx:7,322-324), автоскрытие 5с, контейнер absolute/fixed overlay вне потока (src/App.tsx:315-326 не двигает layout). File: src/App.tsx
- [ ] F-4.5  ssh_port (A13/F8): хранить string, парсить при save; пустое -> валидационная ошибка, не `|| 22` (src/App.tsx:620). File: src/App.tsx
- [ ] F-4.6  Поле keepalive_secs в секции туннеля с Tooltip (A13/F3). File: src/App.tsx:624-635

### Models tab: downloaded наверху, прогресс, a11y (A5, A11, A15)
- [ ] F-5.1  Секция "Скачанные модели" первой в Models (до поиска каталога): всегда рендерится (src/App.tsx:492-514 сейчас внизу и только при length>0); пустой -> empty state "Скачанных моделей нет. Скачайте модель ниже или через поиск." File: src/App.tsx
- [ ] F-5.2  Тип localModels {name, size_bytes}[], formatBytes(size) в строке, Выбрать/Выбрана. Files: src/App.tsx:99-103, 213, 498-512
- [ ] F-5.3  Прогресс скачивания (A11): total=0 -> indeterminate бар обязателен
  (не только текст) "Скачивание: N МБ" по событию downloaded; после finally не сбрасывать молча: успех "Скачано <имя>", ошибка текстом в блоке прогресса (src/App.tsx:217-220, 429-439). Отмена — out (нет handle). File: src/App.tsx
- [ ] F-5.4  a11y мелочи (A15/F10): aria-label у поля поиска (src/App.tsx:416-423), chevron у Развернуть/Свернуть + aria-expanded (src/App.tsx:473-475), likes в ModelRow если поле есть в API (src/App.tsx:657), скелетон загрузки каталога вместо текста "Загрузка..." File: src/App.tsx
- [ ] F-5.5  Inline error/empty/retry при browse ошибке каталога (F10, src/App.tsx:174 тост-only). File: src/App.tsx

### Tooltip component
- [ ] F-6.1  Новый компонент: src/components/ui/tooltip.tsx по components/atoms.md:217-237 и accessibility/aria-patterns.md:377-404. Hover delay 300ms, focus, Esc, max-width 240px, role="tooltip", aria-describedby на триггере. Tokens surface/tooltip-text/radius-tooltip/shadow-md. File: src/components/ui/tooltip.tsx. covered by T-0.1, verify not redo
- [ ] F-6.2  Использовать в Settings: extra-args (примеры llama.cpp + оговорка про сборку + прямо «без кавычек; значения с пробелами не поддерживаются», B-2; эта часть covered by T-0.1, verify not redo), keepalive, basalt_path/config_dir/url по месту. Триггер Info icon, padding до 24px target. File: src/App.tsx (секции Settings)

### Basalt extra-args section (без gate#1: только raw строка)
- [ ] F-7.1  Поле "Дополнительные аргументы запуска" в секции Basalt Settings: string state, Tooltip (F-6.2) с ограничением «без кавычек; значения с пробелами не поддерживаются», placeholder-пример, сохранение в том же save_settings payload ключом `basalt_extra_args`. File: src/App.tsx:520-567. covered by T-0.1, verify not redo
- ⏸ F-7.2  Gate#1 (known-gap, merge НЕ блокирует, единое правило proposal Out/
  design/QA-21): снять `basalt-server --help` на живом бинаре владельца в
  follow-up change, там подтвердить имена/типы/дефолты (в т.ч. --model) и
  решить структурированные поля. В этом change только raw extra-args;
  acceptance extra-args = fake-exe stub (QA-12), не живой бинарь.

### Tabs fix (A9)
- [ ] F-8.1  Settings третьим табом (src/App.tsx:330-346): `["settings", "Настройки", Settings]`, gear из шапки убрать (src/App.tsx:303-310). Полный pattern: aria-controls на табах, role=tabpanel+aria-labelledby на панелях, стрелки Left/Right/Home/End. File: src/App.tsx
- [ ] F-8.2  Критерий измеримый: focus-visible ring 2px токеном accent виден на
  всех интерактивах активного таба (табы, toggle, hero кнопки) в light и dark.
  Проверка: scripts/verify_states.mjs (focus состояние) + ручной Tab.
  Панели не рендерят скрытый контент (tabpanel hidden). File: src/App.tsx

### Loading / poll (A10/F4)
- [ ] F-9.1  Per-action busy вместо глобального loading (src/App.tsx:95,178-189): disabled+spinner только на кнопке операции; Start/Stop/disable search/download не блокируются чужой операцией. Poll 3с — без изменений поведения (бэйджи не мигают). File: src/App.tsx
- [ ] F-9.2  Человеческий текст ошибок (critic C-6): prefix map в error state
  тоста (invoke/network/parse kinds -> русская фраза «что случилось и что
  делать»); сырой TypeError, stack и serde текст пользователю не показываем
  (полный текст только в лог). File: src/App.tsx (обёртка ошибок invoke)

## Backend (Rust, src-tauri/src/lib.rs)

### Extra-args pass-through (A6, аудит B)
- [ ] B-1.1  Хелпер `build_basalt_args(config) -> Vec<String>`: `basalt_extra_args` строкой split_whitespace; без ключа/пусто -> []. Unit-тесты: пусто, 4 токена, лишние пробелы. File: src-tauri/src/lib.rs (new fn рядом с resolve_basalt_launch:886-890). covered by T-0.1, verify not redo
- [ ] B-1.2  `start_basalt`: `cmd.args(&args)` (src-tauri/src/lib.rs:123-132). File: src-tauri/src/lib.rs. covered by T-0.1, verify not redo
- [ ] B-1.3  Рестарт (src-tauri/src/lib.rs:198-204): args захватить при старте вместе с exe/dir (паттерн basalt-restart-path), `restart_cmd.args(&args)`. File: src-tauri/src/lib.rs. covered by T-0.1, verify not redo
- [ ] B-1.4  `--model` НЕ передаём автоматически (design п.2, known-gap до gate#1): selected_model не читается спавнами. Если F-7.2 подтвердит --model — отдельная доработка B-1.1. File: src-tauri/src/lib.rs

### list_local_models: name + size (A5)
- [ ] B-2.1  `Vec<LocalModelInfo>` (src-tauri/src/lib.rs:838-861): `#[derive(Serialize)]
  struct LocalModelInfo { name: String, size_bytes: u64 }`, serde snake_case
  без rename_all (MINOR-10); фронт-тип LocalModelInfo {name,size_bytes}
  совпадает дословно. entry.metadata().len(), не-GGUF/dirs пропуск как сейчас.
  File: src-tauri/src/lib.rs
- [ ] B-2.2  Обновить/добавить тесты под новую форму (существующие src-tauri/src/lib.rs:1051-1132). File: src-tauri/src/lib.rs

### Настройки не теряются (A4)
- [ ] B-3.1  Гонка, НЕ guard пустой строки (B-1): в save_settings guard пустой
  строки нет; при loaded=true пустая строка любого поля пишется как есть
  и равна дефолту при резолве на чтении. Защита только фронт
  settingsLoaded=false (F-4.2). basalt_extra_args исключением не является.
  Unit-тест на merge: пустая строка по dirty-ключу пишется пустой, прочие
  ключи не тронуты. File: src-tauri/src/lib.rs. covered by T-0.1, verify not redo
- [ ] B-3.2  Битый config (src-tauri/src/lib.rs:892-898,900-907): load_config eprintln с путём при parse error; save_config при непарсимости исходника копирует в .bak перед записью; emit "config-corrupted" для тоста в UI. File: src-tauri/src/lib.rs
- [ ] B-3.3  keepalive_secs: валидация на бэкенде в save_settings (не только
  фронт), диапазон 0..=3600. 0 = отключён (ssh ServerAliveInterval=0),
  0 не подменяется дефолтом 30. Вне диапазона или нечисло: Err на русском.
  File: src-tauri/src/lib.rs

### Внешний Basalt и двойной запуск (A12)
- [ ] B-4.1  Статус различает spawned vs external-health (src-tauri/src/lib.rs:251-281):
  spawned `online:{secs}s`, external строго `online-ext:{secs}s`, external
  secs=0 (started_at нет), пример verbatim `online-ext:0s`. Парсер
  src/App.tsx parseStatus обновляется в ЭТОЙ ЖЕ задаче: префикс
  `online-ext:` проверяется раньше `online:`. Фронт uptime для external не
  показывает. Files: src-tauri/src/lib.rs + src/App.tsx (F-2.3)
- [ ] B-4.2  `start_basalt` при живом внешнем (health ok, child нет): Err "Basalt уже отвечает на <url> извне..." вместо второго процесса. File: src-tauri/src/lib.rs:110-119

### Скачивание (A11)
- [ ] B-5.1  Событие прогресса при total=0 (src-tauri/src/lib.rs:790,807-819): emit с downloaded,total=0,percent=0; фронт показывает indeterminate бар. File: src-tauri/src/lib.rs
- [ ] B-5.2  Выбор самого большого GGUF (src-tauri/src/lib.rs:747-768) не меняем;
  финальное событие прогресса ОБЯЗАТЕЛЬНО содержит file_name выбранного файла
  (поле DownloadProgress добавляем если нет, не условно «если нет»). При
  total=0 фронт показывает indeterminate бар (B-5.1/F-5.3). File: src-tauri/src/lib.rs

### stdout/stderr спавнов (A14)
- [ ] B-6.1  stdio запиннена (MAJOR-6): Basalt оба спавна (src-tauri/src/lib.rs:124-125,
  199-200) И ssh туннель (start 333-334 и supervisor respawn 403-404):
  stdout Stdio::null(), stderr drain tokio spawn (чтение строк в кольцевой
  буфер последние 200 строк для лога/UI + eprintln), reader живёт до выхода
  child. inherit запрещён (оконный билд без консоли, stderr потеряется).
  File: src-tauri/src/lib.rs

## QA Gates

### Automated
- [ ] QA-1  `cargo test` зелёный (существующие + build_basalt_args + merge пустой строки + LocalModelInfo).
- [ ] QA-2  `tsc` + `vite build` зелёные.
- [ ] QA-4  `scripts/check_no_emoji.py` — 0 findings.
- [ ] QA-5  `scripts/lint_hardcodes.py` — 0 findings.
- [ ] QA-7  `scripts/verify_keyboard.mjs` на Listbox, Tooltip и Tabs (стрелки) — pass.
- [ ] QA-8  `scripts/axe_audit.mjs` — 0 violations.
- [ ] QA-9  `scripts/accuracy_report.mjs` — N/N pass.
- [ ] QA-9b  `scripts/verify_responsive.mjs` 375/768/1280 без overflow; `scripts/verify_states.mjs` на Settings/Listbox/hero.

### Manual scenarios
- [ ] QA-10  Save settings -> перезапуск приложения -> все поля на месте (basalt_path, config_dir, url, tunnel, keepalive, extra_args, selected_model из get_selected_model). Скриншот/чек-лист.
- [ ] QA-11  (A4b/B-1 гонка и очистка) Save сразу после открытия Settings, до
  загрузки: кнопка disabled. После загрузки явная очистка dirty-поля: Save
  пишет пустую строку, при чтении резолвится в дефолт; остальные поля
  конфига не затёрты (проверить config.json до/после).
- [ ] QA-12  Extra-args fake-exe harness (НЕ живой basalt-server): basalt_path =
  fake-exe stub (скрипт пишет argv построчно в файл) -> Start: argv файл
  содержит токены extra-args; stub падает ненулевым -> рестарт получает те
  же argv; stderr stub (строка ошибки) виден в drain-буфере/eprintln, не
  теряется в пайпе (A14/MAJOR-6). Ту же проверку гоняет T-0.1 acceptance.
- [ ] QA-13  Models пустая папка -> empty state наверху; непустая -> размер у каждой.
- [ ] QA-14  SSH listbox: loading -> список без кнопки Search; выбор заполняет ssh_host/ssh_port; пустой ~/.ssh/config -> empty текст внутри попапа.
- [ ] QA-15  Theme: prefers-color-scheme dark -> dark при старте; toggle переключает и запоминает выбор после рестарта.
- [ ] QA-16  Toast: X вместо Square, автоскрытие ~5с, layout не прыгает (overlay).
- [ ] QA-17  Внешний Basalt: запустить процесс извне, отвечающий на health ->
  бэкенд отдаёт строку `online-ext:0s`, карточка показывает external,
  uptime не показан, Stop недоступна с подсказкой, Start даёт ошибку, не
  второй процесс.
- [ ] QA-18  Скачивание при total=0 (локальный/mock если возможно): indeterminate прогресс виден; по завершении "Скачано <имя>", прогресс не исчезает молча в пустоту.
- [ ] QA-19  Dirty: изменить поле, свернуть окно в tray, вернуть — текст "Есть несохранённые изменения" на месте, Save пишет.
- [ ] QA-20  Responsive/клавиатура: 375/768/1280 скриншоты Server/Models/Settings; Tab/стрелки по табам и Listbox с клавиатуры.
- [ ] QA-21  Gate#1 (known-gap, merge НЕ блокирует): follow-up change после
  снятия `basalt-server --help` с живого бинаря владельца решает --model и
  структурированные поля. В этом change acceptance extra-args = fake-exe
  stub (QA-12). Единое правило: proposal Out, F-7.2, design.

## Cross-cutting / sequence
Первая задача — T-0.1 (тонкий срез Settings+extra-args+тест сборки args). Дальше параллельно: F-1.* токены/тема, F-3.* Listbox+lazy-load, F-5.* Models, B-2.* размер, B-3.* настройки, B-4.* external, B-5.* download, B-6.* stdio. F-7.2 (gate#1) — known-gap, merge НЕ блокирует; follow-up change после --help
с живого бинаря владельца; acceptance extra-args здесь = fake-exe stub (QA-12).
