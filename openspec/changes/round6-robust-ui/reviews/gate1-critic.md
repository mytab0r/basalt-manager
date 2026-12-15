# Gate #1 (analyze): round6-robust-ui

VERDICT: FAIL

Проверено: proposal.md, design.md, tasks.md, delta specs
(`specs/basalt|logs|settings|ssh-tunnel|ui`), reference/scripts.md, код
`src-tauri/src/lib.rs`, `src/App.tsx`, `src/lib/status.ts`,
`src/components/ui/*`, `tokens/*.json`, `src/tokens.css`,
`scripts/build_tokens.mjs`, `scripts/validate_contrast.py`,
`src-tauri/src/lib.rs` тесты, `openspec/specs/*`, `package.json`,
`.github/workflows/ci.yml`. Код не менялся, change не реализован.
`python3 scripts/validate_contrast.py` (текущая база) проходит; расчёты для
предложенной палитры ниже получены по формуле WCAG.

## Находка 1: сохранённый ключ не попадает в preview/start/redaction
- Gate: analyze
- Риск: critical
- Доказательство:
  - design.md:66-70: `get_settings` больше не возвращает `basalt_api_key`.
  - src/App.tsx:404-405: `settings` = ответ `get_settings`; App.tsx:542:
    `preview_basalt_launch` получает `{ config: settings }`; App.tsx:798:
    `start_basalt` получает `{ config: settings }` с тем же объектом.
  - src-tauri/src/lib.rs:2228-2233: `launch_config` читает ключ только из
    `config["basalt_api_key"]`; lib.rs:2298-2300/2288-2293 решает
    `needs_api_key_file` по этому полю; lib.rs:410/455/2210
    `set_secrets_from_config` тоже только из переданного `config`.
  - design.md:58-59: «содержимое постоянного файла читается в эффективный
    config в памяти для запуска и redaction» — не указано, кто и где
    подмешивает секрет в `config` команд `preview_basalt_launch` и
    `start_basalt` (у preview сейчас вообще нет `State`).
- Альтернатива: «фронт держит ключ в памяти после ввода» — rejected because
  ключ сохранён на диск до перезапуска и после рестарта приложения форма пуста;
  без инъекции из файла запуск пойдёт без `--api-key-file`, а redaction не
  знает литерал ключа.
- Точное исправление: зафиксировать helper `effective_launch_config(&self,
  form_config)` (секрет из файла + непустое несохранённое значение формы),
  применять его в `preview_basalt_launch`, `start_basalt` (включая
  restart_secret_values и `set_secrets_from_config`) и в `save_settings` до
  `launch_config`/redaction; тест: `config` без `basalt_api_key`, на диске
  secrets/api_key = `sk-...` -> preview показывает `--api-key-file`,
  start пишет per-PID файл и маскирует ключ в логах.
- Статус: open

## Находка 2: предложенная тёмная палитра проваливает контраст до реализации
- Gate: analyze
- Риск: critical
- Доказательство:
  - design.md:188-192: `border.strong #52525b` на `surface.page #09090b`.
    Расчёт WCAG: 2.57:1. `scripts/validate_contrast.py:28` требует
    `semantic.border.strong` vs `surface.page` >= 3.0 — REQUIRED пара
    падает.
  - design.md:190: `text.tertiary #71717a` на `#09090b` = 4.12:1 < 4.5
    (advisory в валидаторе, но REQ-ui-002 требует «текст 4.5:1», placeholder
    uses tertiary).
  - design.md:191-192: «destructive и feedback без изменений». В тёмной
    теме нет feedback-override (tokens/colors.json:225-256): `text-error` =
    `feedback-error-icon #dc2626` на `#111113` = 3.91:1, `#09090b` =
    4.12:1; `text-info` `#2563eb` на `#111113` = 3.65:1; форма использует
    `text-error` для текста ошибок (App.tsx:1246,1261,1377,1589 и др.).
  - Светлая тема: `text.tertiary` advisory 2.19:1 остаётся как сейчас.
- Альтернатива: «числа возьмём из гейта после реализации» — rejected
  because design уже фиксирует конкретные hex, которые заведомо ниже
  минимума; итерация будет заново переделывать палитру.
- Точное исправление: выбрать `border.strong` >= 3:1 на `#09090b`
  (например `#78716c` = 4.15:1 или светлее), `text.tertiary` >= 4.5:1
  (например `#8b8b94` = 5.89:1); добавить dark override для
  `feedback.error-text`/`info-text` (светлые оттенки >= 4.5:1),
  `warning/success` проверить; в acceptance сослаться на реальный вывод
  `validate_contrast.py` и `measure_render.mjs`/`verify_states.mjs`.
- Статус: open

## Находка 3: план токенов плотности/теней не долетает до рендера
- Gate: analyze
- Риск: critical
- Доказательство:
  - design.md:172-197 предполагает менять `tokens/spacing.json`
    (`semantic.card.padding` 12, `section.gap` 12), `tokens/sizing.json`
    (`control.md` 32, `sm` 28), `tokens/theming.json` (density compact по
    умолчанию), `tokens/shadows.json`/`colors.theming` (dark elevation ->
    none).
  - `scripts/build_tokens.mjs:114-133`: `GROUPS` мапит `spacing.scale` ->
    `--space-*`, но `spacing.semantic` не эмитится; `theming.json` вообще не
    читается (нет плотности/`[data-density]`); dark-override применяется
    только к цветам и ref-подстановкам (`build_tokens.mjs:104-111,220-225`),
    литеральные shadow-значения в dark не меняются, а `emit()` для dark
    отбрасывает не-цветовые значения.
  - Компоненты используют Tailwind-классы без токенов:
    `src/components/ui/button.tsx:12-16` (`h-10`, `h-9`), `card.tsx:10`
    (`p-6`, `shadow-sm`, `rounded-lg`), `App.tsx:1507` (`p-6`,
    `shadow-sm`), `App.tsx:1472` (`shadow-lg`); `Input` высоту не задаёт
    (py-2 + text-sm = ~38px), а не 32px.
  - acceptance proposal.md:80 и specs/ui/spec.md:27-30 требуют computed
    контролы 32px, gap 12, теней нет.
- Альтернатива: «менять только tokens/*.json» — rejected because
  `spacing.semantic` и density/theming не имеют потребителя, вычисленные
  размеры не изменятся; пришлось бы подменять значения классов.
- Точное исправление: в design зафиксировать механизм (расширить
  `build_tokens.mjs` для semantic spacing/density и dark shadow override,
  либо маппинг Tailwind `@theme` на `--space-*`/`--size-control-*`/тень), в
  T10 перечислить конкретные файлы/классы компонентов (`Button`, `Input`,
  `Card`, `App.tsx`), убрать `shadow-sm`/`shadow-lg` в dark; добавить
  рендер-проверку computed height/box-shadow/gap из `tokens.css`.
- Статус: open

## Находка 4: контракт панели логов и копирования не решён в design
- Gate: analyze
- Риск: major
- Доказательство:
  - specs/logs/spec.md:7-18 требует: доступность с любой вкладки, размещение
    («панель внизу/выдвижная панель или отдельный раздел» — выбрать),
    состояния loading/empty/error с retry, автоскролл только у низа,
    копирование с count или последней строкой «выбрать и зафиксировать в
    design».
  - design.md:6-50: описаны только `LogLine`, `push`, polling-курсор и UI
    map; нет размещения/разметки/a11y (dialog/region, Escape, focus),
    состояний загрузки/пустого/ошибки чтения и retry, формата копирования;
    design.md:141-157 описывает только тосты/health-check.
  - `src/App.tsx:80-85`: `LogLine.source` union `"basalt" | "ssh"`, а
    design вводит `source="app"` (design.md:38-46) без изменения типа;
    App.tsx:568-610 поллинг включается только при `tab === "server"`.
- Альтернатива: «решит реализатор по ходу» — rejected because acceptance
  и спека явно делегируют выбор в design; без него копирование и пустые
  состояния проверяются только вкусом.
- Точное исправление: в design §1 зафиксировать: панель внизу/
  status-bar drawer с кнопкой «Логи» из любой вкладки, разметку
  (region/dialog, aria-controls, aria-live=off, focus-возврат), состояния
  loading/empty (различать нет логов / внешний Basalt)/error+retry, формат
  copy (`... (xN)` или последняя строка — одно значение), всегда-включённый
  polling вне зависимости от tab, расширение `source` до `"app"` и
  обновление `formatLogLine`.
- Статус: open

## Находка 5: обрезка UI-списка логов по id ломает порядок после переприсвоения seq
- Gate: analyze
- Риск: major
- Доказательство:
  - design.md:10-14: обновлённая запись сохраняет старый `id` и получает
    новый `seq`; design.md:31-35: «Map перестраивается по `id` … Сортировка
    по `seq`, обрезка до 2000 по `id` хвоста».
  - Если обрезать «по id хвоста» (последние 2000 id), обновлённая строка с
    маленьким id выпадет из окна, хотя по seq она последняя; либо порядок
    хвоста по id не совпадает с порядком отображения по seq.
  - `src/App.tsx:1703`: React key `line.seq`; при переприсвоении seq
    строка перемонтируется, а по контракту ключ — `id`.
  - Пересечение старых/новых ответов не описано: `logPollBusyRef`
    (App.tsx:574) сериализует опрос, но при отмене/ремоунте tab эффект
    сбрасывает `cancelled`, а курсор и map живут в App — нужно зафиксировать,
    что после `clear` курсор сохраняется (design.md:25,41) и старые записи
    не возвращаются.
- Альтернатива: «обрезка по id хвоста» — rejected because id не является
  порядком актуальности после re-seq.
- Точное исправление: в design записать: сортировка и обрезка до 2000 по
  `seq` после merge по `id`; `key={line.id}`; курсор = max(seq) за всё
  время; тест UI-merge: 2001 запись + обновление старой tail-записи -> она
  остаётся и получает count; после clear новые записи приходят по cursor.
- Статус: open

## Находка 6: валидация `parse_tunnel_launch` не описана в design
- Gate: analyze
- Риск: major
- Доказательство:
  - design.md не содержит раздела/решения про `parse_tunnel_launch`:
    `grep -n "parse_tunnel_launch\|keepalive\|ssh_port" design.md` пусто;
    только tasks.md:10 (T4) и proposal.md:23-26,76-77.
  - proposal.md:76-77 требует отклонять `restart_max_attempts`/`keepalive`
    строкой/null, но `restart_max_attempts` уже валидируется
    `parse_tunnel_range` (lib.rs:733-734), а `parse_tunnel_launch_ranges_and_defaults`
    (lib.rs:3896-3935) уже покрывает `restart_delay_secs`/`restart_max_attempts`;
    незакрыты именно `ssh_port` и `keepalive_secs` (lib.rs:718-732
    `unwrap_or`).
  - `parse_tunnel_range` при `min==1 && n==0` возвращает «минимум 1 с»
    (lib.rs:700-702), что для порта даст неверную единицу, если
    переиспользовать без правки.
  - REQ-basalt-023 (specs/basalt/spec.md:20-26) требует ошибку на русском
    для строки/null/отрицательного/дробного/вне диапазона и дефолт только
    для отсутствующего ключа; `null` присутствующий должен быть Err, а не
    default.
- Альтернатива: «просто заменить unwrap_or на parse_tunnel_range» —
  rejected because текст ошибки порта будет про секунды, а `null`/дробное
  надо явно проверить тестами.
- Точное исправление: добавить в design §2/новый раздел точный контракт:
  `parse_tunnel_range` с корректной единицей/сообщением (или отдельный
  helper для порта), keepalive 0..=3600 и port 1..=65535, присутствующий
  `null`/строка/дробное -> Err, отсутствие ключа -> 30/22; тесты на все
  случаи из REQ-basalt-023, включая `start_tunnel` до spawn.
- Статус: open

## Находка 7: запись/очистка секрета не атомарна и не описана для сбоев
- Gate: analyze
- Риск: major
- Доказательство:
  - `src-tauri/src/lib.rs:1885-1890`: на Windows существующий файл ключа
    удаляется ДО `rename`; при сбое rename старый ключ уже потерян.
    lib.rs:1892-1894: при ошибке `set_perms` файл удаляется — замена ключа
    через `save_settings` уничтожает и старый, и новый ключ (config.json
    уже без ключа).
  - design.md:70-73: `save_settings` пишет новый файл секрета «затем
    config», но валидация (`validate_keepalive`, remote_spec, merge) и
    `save_config` могут упасть после записи файла (lib.rs:2809-2820):
    секрет уже заменён, пользователь видит Err.
  - design.md:85-97: миграция вызывается из `get_settings` (read-команда) —
    две параллельные команды (`get_settings` при старте + `save_settings`/
    `start`) не сериализованы; в `AppState` нет мьютекса настроек/секрета.
  - design.md:96-97: «При clear: удалить файл секрета после успешной
    записи config (без ключа)» — если удаление файла упадёт, следующий
    `get_settings` снова увидит непустой файл (`has_api_key=true`), ключ
    «воскреснет» после того, как пользователь нажал «Очистить».
  - `has_api_key` возвращается в JSON `get_settings`; не сказано, что он не
    попадает в config.json при сохранении и не участвует в dirty.
- Альтернатива: «оставить текущий `write_api_key_file_with`» — rejected
  because он удаляет secret на ошибке chmod/rename; для миграции это
  переживаемо (ключ ещё в config.json), для замены/очистки — нет.
- Точное исправление: зафиксировать в design: единый `Mutex` на
  settings/secrets-операции; валидировать payload до любых записей;
  временный файл + атомарная замена с сохранением старого ключа до успеха
  (Windows two-phase как `commit_config_replacement`), rollback при сбое
  config; clear — удалить файл, при ошибке вернуть Err и не писать config
  без ключа / не выставлять `has_api_key=false`; `has_api_key` — только в
  ответе; тесты с инъекцией сбоев записи/rename/permissions и параллельных
  вызовов.
- Статус: open

## Находка 8: ручной `--api-key` в extra args остаётся в config.json; канон не обновлён
- Gate: analyze
- Риск: major
- Доказательство:
  - design.md:70-80 переносит только поле `basalt_api_key`; но
    `basalt_extra_args` может содержать `--api-key sk-...` (существующий
    пример App.tsx и спека REQ-basalt-003; тест lib.rs:4161,4486).
    `save_settings` merge пишет extra args в config.json как строку
    (lib.rs:2807,2404-2424) — байты ключа остаются на диске, что нарушает
    REQ-settings-001 (specs/settings/spec.md:10-16 «config.json не содержит
    байтов ключа; секрет не попадает в argv/логи/UI»).
  - design.md:74 меняет семантику `basalt_api_key: ""` на «не менять», а
    канонический REQ-basalt-005 (openspec/specs/basalt/spec.md:60-71)
    требует писать пустую строку любого поля как есть; delta specs/basalt
    помечает только ADDED 022/023, MODIFIED нет.
  - design.md:79: `set_secrets_from_config`/`secrets_from_config` теперь
    должны брать ключ из файла, но существующие unit-тесты
    `current_secret_updated_on_save_settings` (lib.rs:4483-4494) и
    `save_settings_secrets_update_and_stop_clear` (lib.rs:4681-4695)
    передают config JSON с `basalt_api_key`; design.md:205-210 упоминает
    только фронтенд-тесты и не описывает, как чистая функция получает файл
    (сигнатура/инъекция).
- Альтернатива: «оставить ручной ключ в extra args» — rejected because
  тогда приёмочный критерий «config.json не содержит байтов ключа»
  невыполним для пользовательского сценария из подсказки.
- Точное исправление: решить судьбу ручного `--api-key` в extra args
  (запрещать при сохранении с русской ошибкой и/или вырезать в
  secret-файл), добавить MODIFIED REQ-basalt-005 в delta и уточнить
  `secrets_from_config` как чистый `secrets_from_config(&effective)` с
  инъекцией файла до вызова; перечислить обновляемые тесты.
- Статус: open

## Находка 9: честный старт туннеля не покрывает медленный сбой, гонку stderr и Stop
- Gate: analyze
- Риск: major
- Доказательство:
  - design.md:101-124: окно 2 с + «проверка последней строки stderr» без
    синхронизации с `drain_stream` (lib.rs:297-310), который читает stderr
    асинхронно в отдельной tokio-задаче; при быстром выходе ssh `try_wait`
    может увидеть exit раньше, чем последняя строка попадёт в буфер ->
    Err без текста ssh, что ломает REQ-tunnel-007 (specs/ssh-tunnel:20-27)
    и acceptance «показана ошибка с текстом ssh».
  - design.md:105-113: через 2 с живой ssh считается успешным. Для
    недоступного хоста/DNS/чёрной дыры TCP ssh без `ConnectTimeout` может
    висеть десятки секунд (argv фиксирован `ssh_args`, lib.rs:739-759,
    паритет с reference/scripts.md:13), поэтому start вернёт Ok «запущен»,
    статус `running`, а supervisor с `max_attempts=0` (дефолт) будет вечно
    ретраить; proposal.md:27-28 («неверный ключ/хост даёт ложный успех»)
    закрывается только для быстрого отказа ключа.
  - design.md:114-118: Stop во время окна возвращает Err «Туннель
    остановлен»; `runTunnelStart` показывает любую ошибку как `showEvent`
    (App.tsx:821-844) — пользователь, нажавший Start затем Stop, получит
    тост-ошибку. `parseTunnelStatus` (src/lib/status.ts:1-3,16-21) не имеет
    статуса `starting`; `tunnelActive = tunnelRunning || tunnelRestarting`
    (App.tsx:1135-1137) не покажет кнопку Stop и не разблокирует состояние
    в окне.
  - В tasks.md T3 нет теста на гонку Stop-во-время-окна и на живой
    fake-ssh с 2с окном; design.md:212 упоминает `TUNNEL_START_PROBE`, но
    константа/точка инъекции в tasks/design не зафиксирована.
- Альтернатива: «добавить `ConnectTimeout` в ssh_args» — rejected без
  решения о паритете с reference/scripts.md:13 и тестом
  `ssh_args_matches_script`; но и «оставить 2с» без оговорки противоречит
  цели владельца.
- Точное исправление: в design зафиксировать: shared `last_stderr` или
  join drain до Err (таймаут чтения stderr); явный выбор — либо
  `ConnectTimeout` (и обновление паритета/теста), либо статус `starting`
  до первого успешного признака с документированной границей и acceptance
  только для reachable-хоста; `StatusInfo` + UI для `starting`; Stop во
  время окна — отменённый/Ok-результат без error-тоста; тестовая точка
  `TUNNEL_START_PROBE=0` и тесты stop-during-window + spawn-fail.
- Статус: open

## Находка 10: условие эмита `tunnel-restarting` не срабатывает после здоровой сессии
- Gate: analyze
- Риск: major
- Доказательство:
  - design.md:143-147: «`tunnel-restarting` эмитится только при входе в
    серию (`failures == 1`) и после сброса серии здоровая сессия -> снова
    первый рестарт».
  - lib.rs:163-169: `tunnel_next_attempt(attempts, session)` при
    `session >= 60s` возвращает `0`, а не `1`; значит после здоровой сессии
    при следующем реальном выходе `failures == 0`, условие `failures == 1`
    ложно — событие (и тост) не эмитится, хотя это первый рестарт новой
    серии. То же для max=1: после сброса failures=0 < 1 -> рестарт без
    события, что допустимо подавлением, но противоречит тексту «снова
    первый рестарт».
  - design.md:128-137: секция 4 противоречива сама себе: «Wait-loop
    различает Exit и SpawnFailed» и тут же «при ошибке spawn spawned_at=None
    ... без ожидания wait-loop». Неясно, какой цикл и где проверяется
    `max_attempts` после ошибки spawn (сейчас `spawn_ssh` в backoff-цикле,
    lib.rs:872-892, а проверка лимита — в начале цикла, lib.rs:834-848).
- Альтернатива: «проверять `failures <= 1`» — rejected because при
  `failures==0` после сброса пары и при первичном выходе разрешит лишние
  события; нужен явный признак «в серии».
- Точное исправление: переписать §4 без смешения циклов: отдельный
  `in_streak: bool` или `attempts` (0 = серия не начата), эмит при входе в
  серию (первый restart после healthy/старта), тесты: 120с здоровая сессия
  -> 3 ошибки spawn при max=3 -> failed; короткие сессии -> failed; max=0
  -> без failed; проверка, что событие `tunnel-restarting` одно на серию и
  снова появляется после новой здоровой сессии.
- Статус: open

## Находка 11: dirty по группам, ошибки между под-вкладками и состояние API-ключа не спроектированы
- Gate: analyze
- Риск: major
- Доказательство:
  - proposal.md:47-48 и specs/settings/spec.md:25-27 требуют dirty по
    группам и видимость ошибки на вкладке группы; design.md:163-166
    оставляет сравнение всего snapshot и показывает индикатор на активной
    под-вкладке: если изменено поле «Туннель», а открыта «Запуск», индикатор
    врёт про группу; при ошибке валидации на другой группе Save показывает
    тост (App.tsx:1047-1057), а inline-ошибка скрыта во вкладке — нет
    маркера вкладки/автоперехода.
  - design.md:66-75: `has_api_key` и write-only поле; не сказано, что после
    успешного Save введённое значение ключа очищается из React state
    (`settings.basalt_api_key` сейчас остаётся и входит в snapshot
    App.tsx:1006-1014), что `has_api_key` нужно добавить в `AppSettings`
    (App.tsx:131-143) и обновлять после save/clear, что флаг clear входит в
    dirty-сравнение, и что `has_api_key` не сохраняется в config.json.
  - design.md:72: «новый флаг на верхнем уровне payload» не привязывает
    имя параметра Tauri: существующие вызовы используют camelCase
    (`{ sinceSeq }` App.tsx:577), Rust-аргумент `basalt_api_key_clear`
    ожидает JS `basaltApiKeyClear`; несовпадение даст ошибку invoke.
- Альтернатива: «dirty по всему snapshot» — rejected because
  противоречит явному требованию proposal/spec «dirty по группам».
- Точное исправление: в design описать маппинг поле -> группа и
  вычисление dirty по группе (+ общий); маркер ошибки на вкладке/переход
  к первой вкладке с ошибкой при Save; очистку поля ключа после успешного
  Save, обновление `has_api_key`, включение clear-флага в dirty; точное
  имя Tauri-аргумента `basaltApiKeyClear` (Option<bool>) и тест вызова.
- Статус: open

## Находка 12: 5 под-вкладок на 280px без решения по переполнению и a11y
- Gate: analyze
- Риск: major
- Доказательство:
  - specs/settings/spec.md:19-28 и specs/ui/spec.md:24-25 требуют 5
    под-вкладок (Запуск, Туннель, Конфиг Basalt, Модели, Дополнительно) и
    отсутствие overflow на 280px; текущие главные табы — обычный flex без
    переноса/скролла (`App.tsx:1483`: `flex gap-1 px-4 pt-3`), на 280px три
    таба уже впритык; 5 русских подписей в той же строке гарантированно
    вызовут горизонтальный overflow или сжатие/обрезку текста.
  - design.md:158-170: «те же правила клавиатуры, что у главных табов»,
    но не задаёт `aria-controls`/`aria-labelledby`/`id` для уникальных
    `tabpanel`, поведение overflow (scrollable с видимой подсказкой или
    перенос) и фокус на узкой ширине.
  - `.claude/rules/components.md` требует видимую подсказку у скрытого
    overflow; mobile-first база.
- Альтернатива: «положиться на verify_responsive» — rejected because
  гейт только поймает overflow, но не a11y-связи и не видимость скролла;
  design должен задать решение заранее.
- Точное исправление: в design §6 зафиксировать разметку tablist/subtab
  panel с уникальными id и aria-связями, roving tabindex/стрелки, и
  узкоширинное поведение (например, горизонтальный скролл tablist с
  видимым краевым градиентом/индикатором или перенос на 2 строки без
  обрезки), проверить 280px и 382/385/594/669/951.
- Статус: open

## Находка 13: задачи верификации ссылаются на несуществующие команды и не покрывают миграцию/окно/паритет
- Gate: analyze
- Риск: major
- Доказательство:
  - tasks.md:26-31 (T11): `npm test`, `npm run test:gates`,
    `accuracy_report.mjs`, `verify_responsive.mjs --scale=1.25`,
    `verify_states.mjs`, смоук рендера. В `package.json` scripts только
    dev/build/preview/tauri — `npm test` и `test:gates` отсутствуют; CI
    запускает `npx tsc --noEmit`, `npm run build`, `node
    scripts/check_status_parse.mjs`, `check_basalt_schema.mjs`,
    `check_config_helpers.mjs`, `cargo test --locked`
    (.github/workflows/ci.yml:47-118). T11 в текущем виде невыполним.
  - tasks.md:30 (T12): «Проверить паритет fixture из reference/scripts.md
    без секрета» — в change нет файла fixture, только проза
    reference/scripts.md; не заданы путь/формат/тест, который воспроизводит
    оба скрипта (REQ-settings-001).
  - tasks.md T5 «тесты write/read/migrate» без сценариев инъекции сбоев и
    Windows-ветки; `write_api_key_file_with` не имеет `windows`-параметра
    (в отличие от `commit_config_replacement`), проверить Windows-ветку
    CI-тестом нельзя; T12 «Windows-проверка прав файла ключа» без команды/
    ответственного/критерия.
  - tasks.md T3 не содержит теста честного старта/гонки Stop; design.md:212
    обещает `TUNNEL_START_PROBE`, но это не задача и не контракт.
- Альтернатива: «запустить то, что есть» — rejected because T11 задаёт
  ложный набор гейтов; проверяемый план должен состоять из существующих
  команд и названных unit/UI проверок.
- Точное исправление: переписать T11 на реальные команды (`cargo test
  --locked`, `npx tsc --noEmit`, `npm run build`, node-скрипты, `DS_REQUIRE_BROWSER=1
  node scripts/accuracy_report.mjs`, `node scripts/verify_responsive.mjs
  --scale=1.25`, `verify_states.mjs`); добавить в T5/T12 явный fixture-файл
  и тест паритета argv/launch_config, инъекцию Windows-ветки и сбоев
  chmod/rename; в T3 — тесты окна и Stop-гонки.
- Статус: open

## Находка 14: база delta-спек не совпадает с каноном, capability logs дублируется
- Gate: analyze
- Риск: major
- Доказательство:
  - specs/ssh-tunnel/spec.md:3-16: «База: openspec/specs/ssh-tunnel/spec.md
    (REQ-tunnel-001..006), MODIFIED REQ-tunnel-005», но
    openspec/specs/ssh-tunnel/spec.md заканчивается на REQ-tunnel-003
    (round4-дельта REQ-tunnel-004..006 не архивирована).
  - specs/basalt/spec.md:3: база REQ-basalt-001..021, ADDED 022/023, но
    канон openspec/specs/basalt/spec.md заканчивается на REQ-basalt-016
    (017..021 из round4 не архивированы); REQ-basalt-020 (логи) живёт в
    round4-дельте, а новый change заводит отдельную capability `logs`
    (specs/logs/spec.md) — двойное владение логами и ссылки на
    несуществующие в каноне требования.
  - openspec/changes/round4-basalt-parity не архивирован (при этом
    смержен в main: git log ba70a9b и др.).
- Альтернатива: «применить round6 поверх round4-дельты» — rejected
  because OpenSpec-канон не содержит текста MODIFIED REQ-tunnel-005 и
  REQ-basalt-020/021; MODIFIED без базового требования нельзя валидировать.
- Точное исправление: до apply архивировать round4-basalt-parity (или
  явно зафиксировать цепочку дельт), для логов решить — MODIFIED
  REQ-basalt-020 либо перенос требования в capability `logs` с удалением/
  заменой, и обновить ссылки/нумерацию.
- Статус: open

## Находка 15: неопределённые сигнатуры и пропущенные диагностические точки
- Gate: analyze
- Риск: minor
- Доказательство:
  - design.md:38-49 предлагает «`fn log_app(...)` (или структуру `Logger`
    с тем же буфером)» и «через опциональный `&LogBuffer`» — решение не
    зафиксировано; `load_config()` (lib.rs:2392) вызывается из команд без
    `State` (`select_model` lib.rs:1781, `get_selected_model` lib.rs:1790),
    а также из `get_basalt_status` (lib.rs:678).
  - design.md:41-46 перечисляет замену eprintln 478,489,551,559,889, 2398,
    2415, 2792; не упомянут eprintln гонки/старта? (lib.rs:306 — echo,
    остальные перечислены), но `clear_secrets`/Stop и `basalt-restarted`
    (lib.rs:545) тоже диагностика, которую пользователь не увидит в логе.
- Альтернатива: «оставить eprintln» — rejected because proposal п.2
  требует diagnostics приложения в буфере.
- Точное исправление: выбрать `Logger`/функцию и точный список вызовов с
  `Arc<Mutex<LogBuffer>>` + `Arc<RwLock<Vec<String>>>`, определить, как
  команды без State логируют ошибки (или не логируют), обновить тесты.
- Статус: open

## Находка 16: health-check всё ещё пишет console.error каждые 3с
- Gate: analyze
- Риск: minor
- Доказательство:
  - design.md:154-157: при обрыве health/invoke «ошибки invoke ... не
    показывают тост и не пишут лог на каждый опрос».
  - src/App.tsx:389-398: `refreshStatuses` в `catch` делает
    `console.error("Failed to get status:", error)` каждые 3 секунды;
    design не говорит убрать/дедуплицировать этот вывод, а требование
    владельца — без спама ошибок.
- Альтернатива: «оставить console.error» — rejected because это спам в
  консоль и шум в devtools; для UI незаметно, но противоречит духу
  REQ-logs-003.
- Точное исправление: логировать только при смене состояния
  (online -> error) или один раз на серию, тогда же писать строку `app`.
- Статус: open

## Итого: rework

Основные блокеры: ключ не доходит до launch/preview/redaction (1), палитра
не проходит контраст (2), токены плотности/теней не связаны с рендером (3),
не решены контракт логов (4-5), валидация (6), атомарность секрета (7-8),
честный старт и события туннеля (9-10), под-вкладки/ключ в UI (11-12),
невыполнимый verify-план (13) и база delta-спек (14). После исправления
design/tasks/specs и повторного analyze-gate можно переходить к коду.
