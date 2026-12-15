# Gate #1 (recheck, analyze): round6-robust-ui

Дата: 2026-12-15. Код не менялся. Проверены обновлённые proposal.md, design.md,
tasks.md, specs/*, reference/scripts.md, прошлые reviews/gate1-*.md, текущий
код (lib.rs, App.tsx, src/index.css, src/components/ui/*, tokens/*,
scripts/build_tokens.mjs, scripts/validate_contrast.py, package.json, CI,
открытые/архивные openspec changes).

VERDICT: FAIL

## Проверка 16 прошлых находок

| # | Статус | Комментарий |
|---|--------|-------------|
| 1 | частично | effective_config и State у preview заданы (design.md:153-173, T3), но payload preview/start для введённого apiKeyInput не зафиксирован, а State у preview ломает 9 существующих тестов без плана правки (находка 10). |
| 2 | open | Новые hex проходят расчёт, но UI красит ошибки/инфо через icon-токены, а не text-токены (находка 1); команда приёмки падает (находка 10). |
| 3 | open | Механизм назван, но имена переменных и ключей не сходятся с build_tokens/токенами, p-card-lg и border-strong отсутствуют в @theme (находка 2). |
| 4 | resolved | Drawer/dialog, состояния loading/empty/error+retry, формат copy, always-poll и source app описаны (design.md:48-78, specs/ui REQ-ui-001). |
| 5 | resolved | Merge по id, сортировка/окно по seq, key=id, курсор max(seq) и тест merge заданы (design.md:48-60). |
| 6 | resolved | parse_u64_field, диапазоны/ошибки и предspawn-валидация заданы (design.md:175-189, specs/basalt REQ-basalt-022). |
| 7 | open | Единый Mutex/two-phase описаны, но clear противоречит spec/proposal, .old-очистка теряет ключ при краше, init/ошибка миграции не описаны (находки 3-6). |
| 8 | частично | Миграция manual --api-key и MODIFIED REQ-basalt-005 добавлены, но strip_manual_api_key ломает токены с кавычкой, конфликт с новым ключом при save не задан, UI не очищает extra args (находки 5, 7). |
| 9 | частично | Окно 2с, starting, DrainHandles, Stop-отмена, seam и тесты описаны; UI не успевает увидеть starting за 3с polling, spawned_at супервизора не описан (находки 8, 14). |
| 10 | resolved | in_streak, сброс после здоровой сессии и регрессионные тесты воспроизводят реальный код (design.md:230-249). Остаток: противоречие приёмки тоста с count (находка 9). |
| 11 | resolved | Mapping групп, dirty по группам/общий, write-only ключ, clear-флаг, JSON-поля basalt_api_key/_clear и ответ {has_api_key} заданы (design.md:251-288, specs/settings REQ-settings-002). |
| 12 | resolved | flex-wrap tablist, уникальные id/aria-связи, roving/стрелки/Home/End, сохранение draft заданы (design.md:275-280). |
| 13 | частично | T13 переписан на существующие команды, но validate_contrast.py tokens/ падает, нет гейта feedback и node-тестов новых helpers, не учтены тесты preview (находка 10). |
| 14 | open | T0 добавлен, но архивирует только ADDED 017..021/004..006, пропускает 8 MODIFIED и acceptance round4, не описывает перенос change в archive (находка 12). |
| 15 | частично | Logger и State-сигнатуры заданы, но select_model/get_selected_model остаются вне SettingsStore (находка 3); get_basalt_status уже имеет State (находка 13). |
| 16 | частично | console.error убирается, но design противоречит себе про app-лог health (находка 9). |

## Находка 1: тёмный feedback-контраст не долетит до реального UI
- Gate: analyze
- Риск: critical
- Доказательство:
  - design.md:353-365 задаёт dark overrides только для
    `feedback.error-text` (`#fca5a5`), `warning-text`, `success-text`,
    `info-text` и bg/border.
  - src/index.css:16-19: `--color-error: var(--color-feedback-error-icon)`,
    `--color-warning: var(--color-feedback-warning-icon)`,
    `--color-info: var(--color-feedback-info-icon)`,
    `--color-success: var(--color-feedback-success-icon)`.
  - src/App.tsx:1246,1261,1377,1589,1738,2228,2300,2372; input.tsx:47;
    listbox.tsx:192 используют `text-error`/`text-warning`, то есть
    icon-токены `#dc2626`/`#d97706`/`#2563eb`, а не `feedback-*-text`.
    На тёмной карточке `#111113` `#dc2626` даёт 3.91:1, `#2563eb` 3.65:1,
    ниже 4.5:1. Dark override для `feedback-error-text` на это не влияет.
  - `#8b8b94` (5.89/5.59/5.30) и `#78716c` (4.15/3.93/3.73) расчёт проходят;
    light border.strong `#78716c` на `#f5f5f3` = 4.39:1.
- Альтернатива: «перекрасить только feedback-*-text» - rejected because
  отрендеренные классы `text-error`/`text-warning` читают icon-токены.
- Точное исправление: либо перенаправить `--color-error/warning/success/info`
  в @theme на feedback-*-text (и отдельно перевести реальные icon-классы на
  icon-токен), либо добавить dark overrides для icon-токенов с проверкой
  реального computed-контраста; уточнить, что light text.tertiary остаётся
  advisory 2.2:1 (сейчас proposal.md:87 не оговаривает dark для tertiary, а
  specs/ui/spec.md:30 пишет «Dark палитра»); приложить прогон каждого
  фактически используемого класса.

## Находка 2: план токенов всё ещё даёт неопределённые переменные
- Gate: analyze
- Риск: major
- Доказательство:
  - Тени: scripts/build_tokens.mjs:116,124,218,223 эмитит `--shadow-sm/md/lg`
    в обе темы (dark наследует чёрные значения), а design.md:317-326 и
    tasks.md:79-83 требуют `--shadow-elevation-*: none` в dark и
    `@utility shadow-elevation-md { box-shadow: var(--shadow-elevation-md); }`.
    В light `--shadow-elevation-md` не эмитится, значит utility получит
    невалидное значение; источник dark-теней не выбран: design.md:318
    «`shadows.dark` (или `theming.darkShadows`)», tasks.md:80 «shadows.json(dark)».
  - Spacing: design.md:330-333 задаёт semantic `section.gap` и `page.gutter`,
    но в tokens/spacing.json:28-56 есть `page.inline-padding`,
    `page.section-gap`, `card.padding` (24), `card.padding-sm` (16), `card.gap`
    (16); не сказано, добавлять новые ключи или переименовывать, поэтому
    `--space-section-gap`/`--space-page-gutter` из design.md:322-323 могут не
    появиться.
  - design.md:344/T12 требует `p-card-lg (16)`, но semantic `card.padding-lg`
    не определён и в @theme не заведён; `p-card-lg` не сгенерируется.
  - design.md:340,358-359/T12 требует essential границы на
    `--color-border-strong`, но current `@theme inline` (src/index.css:1-23)
    не имеет `--color-strong`; input.tsx:34 уже использует
    `hover:border-strong`, который без темы не существует. Не выбрано:
    `border-strong` через @theme или `border-[var(--color-border-strong)]`.
  - design.md:342-343,348 оставляет `rounded-[var(--radius-card)]` или
    `rounded-card` (последний требует `--radius-card` в @theme, сейчас он
    только в :root tokens.css:140).
  - Сам Tailwind v4 механизм жизнеспособен: `@theme inline --spacing-card:
    var(--space-card-padding)` даст `p-card/gap-card`; `@utility h-control-md`
    и `shadow-elevation-*` валидны как статические utilities; но только при
    едином выборе имён и наличии переменных в обеих темах.
- Альтернатива: «положиться на арбитрейри-классы» - rejected because tasks/T13
  проверяют computed через CDP и требуют токенные классы; смешение двух схем
  вернёт дрейф.
- Точное исправление: зафиксировать один префикс `--shadow-elevation-*` (либо
  использовать существующие `--shadow-*`), источник dark-теней и правило
  миграции `.old`; явно перечислить добавляемые ключи spacing semantic
  (включая card.padding-lg, section.gap, page.gutter) и их значения; добавить
  `--color-strong` в @theme inline или зафиксировать arbitrary-вариант;
  зафиксировать `rounded-card` через @theme radius или только arbitrary.

## Находка 3: select_model обходит SettingsStore и теряет данные при Save
- Gate: analyze
- Риск: critical
- Доказательство:
  - design.md:83-89: `SettingsStore` «единственный владелец записи
    config.json и файла секрета», `save_settings` строит новый config из
    старого config в store (design.md:113-114).
  - design.md:36-42 и T1 (tasks.md:10-16) меняют у
    select_model/get_selected_model только сигнатуру Logger/State; текущие
    lib.rs:1780-1793 продолжают `load_config()` -> правка -> `save_config()`
    мимо SettingsStore и вне его Mutex.
  - Тогда: Save в UI (store.config без выбранной модели) перезаписывает
    config.json и стирает `selected_model`, записанный select_model;
    параллельные запросы снова гоняются; возможен откат ключа в config.json,
    если миграция ещё не прошла. Существующий тест
    merge_settings_form_keeps_selected_model (lib.rs:3126) проходит на функции,
    но реальный поток ломается.
  - Также при переходе на store теряется текущее поведение save_settings при
    повреждённом config.json (lib.rs:2782-2799): backup `.bak`, emit
    `config-corrupted`, reload/перезапись; design.md:36-39 лишь передаёт
    logger в save_config_in, но REQ-basalt-005 (г) (canon:62-65) требует
    событие/ошибку в UI и не потерять файл.
- Альтернатива: «оставить select_model на диске» - rejected because нарушает
  единственное владение и воспроизводит потерю selected_model.
- Точное исправление: перевести select_model/get_selected_model и чтение
  basalt_url в get_basalt_status на SettingsStore под тем же Mutex (или
  зафиксировать отдельный метод store mutate); при загрузке store сохранить
  обработку битого config.json с backup и событием; добавить тест:
  select_model -> save_settings -> selected_model сохранён; параллельный
  select/save не теряет поля.

## Находка 4: clear секрета противоречит spec/proposal и теряет ключ при краше
- Gate: analyze
- Риск: critical
- Доказательство:
  - proposal.md:81-83: «clear оставляет has_api_key=true при ошибке удаления».
  - specs/basalt/spec.md:45-48 (REQ-basalt-023): «clear: секрет -> .old ...
    при ошибке удаления/переименования секрета Err и has_api_key остаётся true».
  - design.md:118-122: «при успехе .old удаляется. Если удаление .old упало,
    активный путь пуст, has_api_key=false; .old подчищается при следующем
    старте». Это прямое противоречие: вернётся Ok/has_api_key=false, а
    секрет остаётся на диске в `.old`.
  - design.md:121-122: `.old` подчищается при следующем старте. При краше
    между `rename(active -> .old)` и `rename(tmp -> active)` (или при clear
    до удаления) активного файла нет, единственная копия в `.old`; очистка
    `.old` на старте её уничтожит. В репозитории уже есть правильный образец
    restore_old_file (lib.rs:2507-2532), но design его не использует.
  - design.md:115-118 описывает rollback из `.old` при ошибке config, но не
    задаёт случай первого ключа (`.old` не существовало): нужно удалить новый
    active-файл, иначе Err при сохранении оставляет has_api_key=true.
- Альтернатива: «оставить Ok при сбое удаления .old» - rejected because
  нарушает принятый контракт clear и оставляет секрет на диске при ложно
  снятом флаге.
- Точное исправление: clear считать успешным только после удаления/атомарной
  подмены; при сбое удаления вернуть Err, восстановить active-файл (или
  оставить has_api_key=true по фактическому наличию файла); при старте
  сначала восстанавливать `.old` в active, если active отсутствует, и только
  потом чистить лишние `.old`; зафиксировать rollback при отсутствии `.old`
  (первый ключ); тесты: сбой remove(.old), сбой rename, краш-восстановление.

## Находка 5: strip_manual_api_key ломает кавычки и конфликт save не задан
- Gate: analyze
- Риск: major
- Доказательство:
  - design.md:136-143/T2 (tasks.md:25-27) предлагает собирать остаток через
    `quote_segment`/`quote_always`. quote_segment (lib.rs:2345-2354) для
    токена с `"` возвращает `"a\"b"`, а parse_extra_args (lib.rs:2022-2057)
    не понимает backslash-escape: переключает in_quotes на каждом `"`, получит
    незакрытую кавычку и `used_fallback=true`, то есть порчу/ошибку на
    следующем чтении. Это класс «не сломать парсинг».
  - design.md:107-114 для save_settings описывает извлечение нового
    `basalt_api_key` (шаг 2) и manual `--api-key` из extra args (шаг 3), но не
    задаёт конфликт, если оба заданы разными значениями (REQ-settings-003
    требует Err для конфликта при миграции; при save это не оговорено).
  - После успешного save_settings ответ содержит только `{has_api_key}`
    (design.md:124-125), а UI хранит `basalt_extra_args` в state; если
    пользователь ввёл manual `--api-key` в extra args и нажал Save, backend
    очистит файл, но UI-поле продолжит показывать секрет и следующий preview
    отправит его снова.
- Альтернатива: «пересобирать строку через quote_segment» - rejected because
  нет round-trip с существующим парсером; «оставить ручной ключ в extra args»
  - rejected because секрет остаётся на диске/в UI.
- Точное исправление: вырезать `--api-key`-спаны из исходной строки без
  ретокенизации (или явно Err на токены, содержащие `"`, без молчаливой
  пересборки); задать Err при конфликте нового ключа и manual-ключа в save;
  возвращать в save_settings очищенные extra args (или перечитывать
  get_settings после Save), чтобы секрет пропадал из UI; тесты round-trip
  с пробелами, кавычками, пустым токеном.

## Находка 6: lifecycle миграции и инициализация SettingsStore не заданы
- Gate: analyze
- Риск: major
- Доказательство:
  - design.md:150-151: «Ошибка миграции: get_settings возвращает Err русский,
    UI показывает error + retry (не грузит пустые настройки). App стартует,
    файлы не тронуты».
  - AppState создаётся в run() до setup (lib.rs:16-25), а load_config сейчас
    читает диск. Не сказано, где выполняется миграция (run/setup/первый
    get_settings), где хранится её ошибка, как retry перезапускает миграцию
    после ручного исправления файла и что делают start_basalt,
    preview_basalt_launch, select_model, get_basalt_status, пока миграция не
    прошла (store.config пуст или устарел).
  - Не задано, когда создаётся secrets snapshot и Logger до первого
    get_settings: drain/логи/redaction могут стартовать без загруженного
    ключа, а save_settings при ошибке миграции не должен писать.
- Альтернатива: «выполнить миграцию в run() и паниковать» - rejected because
  противоречит «App стартует» и UI error+retry.
- Точное исправление: описать поле ошибки/статуса в SettingsStore, порядок
  инициализации (logs/secrets/store + миграция), повтор миграции на
  get_settings/retry, поведение остальных команд при незавершённой миграции
  (Err русский или работа из пустого store без записи), и тест retry после
  исправления файла.

## Находка 7: save_settings не валидирует ключ/clear и не закрывает payload
- Gate: analyze
- Риск: major
- Доказательство:
  - design.md:102-106 перечисляет валидацию tunnel/remote_spec/extra args до
    записи, но не требует проверять типы `basalt_api_key` (строка или
    отсутствие) и `basalt_api_key_clear` (bool); при строке/числе/`null`
    управляющее поле может молча игнорироваться, и пользователь получит
    «Сохранено» без очистки/записи ключа.
  - design.md:281-288 вводит отдельный `apiKeyInput`, но
    specs/settings/spec.md:14-22 требует, чтобы preview до Save использовал
    введённый ключ «через payload preview». В design не сказано, что
    preview_basalt_launch/start_basalt (которые сейчас получают `{config:
    settings}`, App.tsx:542,798) должны включать `apiKeyInput` в config;
    иначе effective_config возьмёт старый store.api_key или ничего.
  - design.md:265-268 держит ключ вне snapshot; не сказано, что preview
    effect (App.tsx:538-563) должен пересчитываться при изменении
    apiKeyInput.
  - design.md:5,109 содержит опечатки `basil_api_key_clear` и
    `basil_api_key`; при буквальном следовании это другой ключ.
- Альтернатива: «положиться на реализатора» - rejected because это контракт
  invoke и граница trust/UI; ошибка типа даёт ложный успех.
- Точное исправление: валидировать типы обоих полей до любых записей и
  возвращать русский Err; зафиксировать, что preview/start payload содержит
  `basalt_api_key: apiKeyInput` (когда непустой) и preview пересчитывается
  от него; исправить опечатки; тест payload preview/start с введённым до Save
  ключом.

## Находка 8: Stop в окне старта недостижим из UI за 2 секунды
- Gate: analyze
- Риск: critical
- Доказательство:
  - design.md:199-225: `start_tunnel` держит окно 2 с и только потом
    возвращает Ok/Err; UI должен показывать `starting`, «Подключение...» и
    давать Stop, отменяющий окно.
  - App.tsx:491 опрашивает get_tunnel_status раз в 3000 мс; App.tsx:826-844
    `runTunnelStart` удерживает `busyTunnelStart=true` до завершения invoke
    (2 с) и обновляет статус только в конце. В это время `tunnelActive`
    (App.tsx:1135-1137) остаётся false по последнему poll, и UI рисует
    disabled Start «Запуск...» вместо Stop (App.tsx:1616-1645).
  - Попадание 3с-poll в 2с окно случайно (примерно 2/3 фазы, но не
    гарантировано), поэтому acceptance «Stop в окне -> отмена» и
    «кнопка Start busy 'Подключение...'» из design.md:205-209,
    specs/ssh-tunnel/spec.md:26-30 не имеют детерминированного UI-пути.
  - Не задано, как отличить Stop-отмену от пользовательского Stop после
    старта: start_tunnel возвращает Ok «Туннель остановлен» после Stop, а
    showEvent в runTunnelStart покажет успешный тост (не ошибку, но возможен
    дубль/неверная семантика).
- Альтернатива: «полагаться на 3с poll» - rejected because окно короче
  интервала и Stop не обязательно появится.
- Точное исправление: задать обязательный optimistic-переход статуса в
  `starting` сразу при запуске runTunnelStart (или отдельный флаг
  startPending, включающий Stop и подпись «Подключение...»), либо чаще
  опрашивать статус, пока висит invoke; зафиксировать в T11, что при
  startPending Stop вызывает stop_tunnel; тест UI-логики/ручной сценарий
  Stop в первые 2 с.

## Находка 9: тост-счётчик и health-лог противоречат backend и друг другу
- Gate: analyze
- Риск: major
- Доказательство:
  - specs/ui/spec.md:42-44: «Given туннель перезапускается 20 раз. Then одно
    событие/тост с числом, в логе одна строка count». Но design.md:236-249
    и specs/ssh-tunnel/spec.md:35-41 делают backend `tunnel-restarting` один
    раз на серию: 20 перезапусков дадут одно событие и count=1 в UI, а не
    «тост с числом»; UI key-дедупликация по `tunnel-restarting` при этом
    почти никогда не сработает (N неоткуда взять). Нужно либо передавать
    attempts/число в payload/событие, либо переформулировать acceptance
    (одно событие + отдельная строка лога с count), не держать двойной
    счётчик.
  - design.md:298-304: «писать одну строку app-лога (через команду? health на
    фронте...)... В лог-буфер health-строки не пишутся (буфер backend)».
    Первое и второе взаимоисключающи; команды для записи app-лога с фронта
    нет и в T1/T11 не добавлено. Какой именно лог/бейдж/toast при переходе
    online<->offline, не тестируемо.
  - design.md:72-78 «ошибка poll ... одна строка/баннер, сброс при успехе»
    не конкретизирует, что пишется и где; drawer error уже имеет отдельный
    статус.
- Альтернатива: «ключевой дедуп в UI и in_streak в backend одновременно» -
  rejected because это две несовместимые модели счёта одного события.
- Точное исправление: выбрать одно поведение: либо backend эмитит событие с
  числом попыток/раз, либо UI не обещает count для tunnel-restarting и
  acceptance проверяет одно событие; для health зафиксировать «без записи в
  лог-буфер», только inline-бейдж и один toast на переход состояния с
  dedupe-флагом; для poll-ошибки выбрать одно (без console.error, состояние
  в drawer).

## Находка 10: verify-план всё ещё содержит неисполнимые проверки и пробелы тестов
- Gate: analyze
- Риск: major
- Доказательство:
  - tasks.md:97 и design.md:366: `python3 scripts/validate_contrast.py tokens/`.
    Фактический запуск: `IsADirectoryError: [Errno 21] ... 'tokens'`
    (scripts/validate_contrast.py:139 читает один файл; нужен запуск без
    аргумента или `tokens/colors.json`). Команда в приёмке не пройдёт.
  - Там же требуется подтвердить «dark feedback-текст >=4.5:1 (вывод
    приложить)», но scripts/validate_contrast.py:22-36 не содержит feedback
    пар (только text primary/secondary/link/on-action, border.strong;
    advisory tertiary). Вывод скрипта не докажет feedback-требование; нужно
    расширить PAIRS или приложить отдельный расчёт contrast.py по
    фактическим классам (см. находку 1).
  - design.md:59-60,399-402 и T8-T10 требуют node-тесты чистой merge/dirty
    логики, но package.json не имеет test runner, а T13 (tasks.md:88-104)
    не добавляет новых `scripts/check_*.mjs` для interactions/logs/settingsGroups;
    существующие check_* проверяют status/schema/config. Итог: ключевые pure
    helper'ы остаются без runnable check. (node в проекте исполняет .ts:
    check_status_parse.mjs уже работает.)
  - design.md:161-162 делает preview_basalt_launch(state, config), но
    существующие тесты вызывают её с одним аргументом (lib.rs:3346,3383,
    4106,4201,4209,4223,4228,4726,4735). В design §10/T3 нет упоминания их
    обновления и внутреннего seam без Tauri State; T3 упоминает новые тесты
    effective_config, но не ломающиеся старые.
  - T13 «UI на Windows через CDP» не задаёт конкретного harness/скрипта и
    остаётся ручным; для 280px/состояний/темы нет автоматического таргета.
- Альтернатива: «прогнать что получится» - rejected because приёмка
  названа проверяемой, а две команды/доказательства фактически не дают
  результата.
- Точное исправление: исправить команду validate_contrast (или поддержать
  каталог), добавить feedback-пары для обеих тем либо отдельный
  contrast-check по классам; добавить `scripts/check_logs_merge.mjs`,
  `scripts/check_settings_groups.mjs` (и прогнать в T13); для preview
  выделить внутреннюю функцию без State, обновить перечисленные тесты или
  перечислить их в T3/§10; для UI описать минимальный harness или явный
  ручной чек-лист с критериями.

## Находка 11: тесты/сообщения статуса туннеля и прочие хвосты плана
- Gate: analyze
- Риск: minor
- Доказательство:
  - design.md:201-202 задаёт `spawned_at=Some(now)` при старте, но при окне
    2с супервизор стартует позже; если он заново ставит spawned_at, порог
    здоровой сессии 60с сдвигается на длительность пробы (сессия 58.5с
    после spawn будет считаться 56.5с). Нужно передать фактический момент
    spawn в супервизор.
  - tunnel_status_line меняет сигнатуру/семантику; кроме 3099-3102 в
    lib.rs:3972,3980 есть ещё вызовы, их нужно обновить (в design/T5
    упомянут только 3094-3102).
- Альтернатива: «оставить как есть» - rejected because off-by-probe на
  границе health и некомпилируемые/устаревшие тесты.
- Точное исправление: передавать spawned_at из start_tunnel в супервизор;
  дополнить список обновляемых тестов/вызовов tunnel_status_line.

## Находка 12: T0 архивация round4 неполна и не задаёт перенос change
- Gate: analyze
- Риск: major
- Доказательство:
  - tasks.md:3-7: «Архивировать round4-basalt-parity в канон ... (REQ-basalt-017..021)
    и ... (REQ-tunnel-004..006)». Но round4-дельта basalt содержит не только
    ADDED 017..021, но и MODIFIED REQ-basalt-002,003,004,008,010,011,012,016
    и раздел Replaced acceptance examples
    (openspec/changes/round4-basalt-parity/specs/basalt/spec.md:9-172,282+).
    Если применить только указанные ADDED, канон останется со старым текстом
    этих 8 требований, хотя код round4 уже в main; round6 считает базу
    «канон после T0».
  - В репозитории архивные changes лежат в openspec/changes/archive/<date>-<id>
    (есть openspec/changes/archive/2026-12-14-ux-fixes-round3), а T0 не говорит
    о переносе каталога round4 в archive, только об обновлении канона; если
    каталог останется в openspec/changes, его дельту можно применить повторно.
  - History канона не содержит записей round4; T0 «обновить History» есть,
    но без перечисления переносимых MODIFIED/acceptance.
- Альтернатива: «архивировать только ADDED» - rejected because канон будет
  противоречить фактическому коду и round6-базе для 005/остальных.
- Точное исправление: в T0 указать: применить всю дельту round4 (8 MODIFIED,
  5 ADDED, replace acceptance examples) в openspec/specs/basalt/spec.md и
  3 ADDED в ssh-tunnel/spec.md, обновить History, перенести
  openspec/changes/round4-basalt-parity в archive с датой; затем проверить
  цели round6 MODIFIED (005, 020, tunnel-005).

## Находка 13: мелкие несоответствия контрактов в design/T
- Gate: analyze
- Риск: minor
- Доказательство:
  - design.md:39-42 перечисляет get_basalt_status среди команд «без State»,
    но lib.rs:677 уже принимает State<'_, AppState>; список поправок
    рискованно вводит дубль.
  - design.md:5,109: `basil_api_key_clear` / `basil_api_key` вместо
    `basalt_api_key_clear` / `basalt_api_key`.
  - design.md:270-274: backend-ошибка маппится в группу «по тексту Err»;
    формат текста не зафиксирован, это хрупкая привязка; лучше явный код
    поля/группы или фиксированный префикс.
- Альтернатива: «оставить текст» - rejected because i18n/формулировка
  разъедется и ошибка попадёт не в ту под-вкладку.
- Точное исправление: исправить имена/список State; зафиксировать способ
  сопоставления backend-ошибки группе (например, ключ `field` в Err или
  детерминированный префикс) и тест.

## Находка 14: переусложнение без закрытия рисков
- Gate: analyze
- Риск: minor
- Доказательство:
  - Одновременно вводится backend `in_streak` (design.md:230-249) и UI
    key/count-дедуп (design.md:292-298), хотя при backend-дедупе tunnel
    событие приходит один раз, а UI-счётчик конфликтует с acceptance
    (находка 9).
  - `SettingsStore` + отдельный `api_key` + зеркальный
    `secrets: RwLock<Vec<String>>` + `effective_config` + миграция в
    `get_settings` + strip/reassembly создают четыре источника правды о
    ключе/конфиге; часть дублирует merge/XML parse-логику.
  - `write_api_key_file_with` сохраняется для per-PID, а `replace_secret_file_with`
    добавляет второй near-identical writer; допустимо для тестов инъекции,
    но нужно явно зафиксировать, что общая часть (tmp/sync/perms/rename)
    одна, иначе два поведения прав.
- Альтернатива: «оставить как есть» - rejected потому что двойной счёт и
  дублирование ключа увеличивают площадь багов; YAGNI требует одну модель.
- Точное исправление: после выбора поведения тоста (находка 9) убрать
  неиспользуемый слой; `effective_config` и `save_settings` использовать один
  merge/clean helper; `replace_secret_file_with` и per-PID writer разделить на
  общий низкоуровневый build без дублирования политики.

## Итого: rework

Остаются блокеры: тёмный feedback реально красится icon-токенами (1),
неопределённые имена токенов/теней/spacing (2), SettingsStore обходит
select_model и теряет selected_model/обработку битого config (3), clear
противоречит spec и теряет `.old` при краше (4), strip_manual_api_key ломает
кавычки (5), lifecycle миграции не описан (6), save_settings не валидирует
ключ и не закрывает payload (7), Stop в 2с окне недостижим в UI (8),
противоречия тоста/health (9), неисполнимый/неполный verify-план (10), T0
неполный (12). После исправления design/tasks/specs нужен ещё один analyze
gate.
