# Use-case audit: Settings (ux-fixes-round3)

Date: 2026-12-14
Tester: feature-map-audit / Settings surface
Scope: `git diff main...HEAD`, `openspec/feature-map.md` (Settings Basalt + Flows),
`openspec/changes/ux-fixes-round3/{proposal,design,tasks,specs/basalt/spec.md}`.
Code: `src/App.tsx` (ветка), `src-tauri/src/lib.rs`.

## Evidence actually run

- `cargo test --manifest-path src-tauri/Cargo.toml`: 57 passed, 0 failed.
  Покрыты: парсер extra-args, `launch_config`/`preview`, `models_dir`/скан,
  merge каталога, чтение/запись конфига (bak, mtime, read-only, 0600, symlink, .old).
- `npx tsc --noEmit`: EXIT 0.
- UI вживую не запускался (нет webview в этой сессии). Находки ниже подтверждены
  кодом по file:line и юнит-тестами, но не кликом. Помечено в Assumptions.

## Количество юзкейсов

Сгенерировано 75 юзкейсов (UA-01..UA-75) по 8 группам поверхности:
exe 6, папка конфига 5, папка моделей 7, предпросмотр 10, аргументы 10,
панель конфига 26, сохранение настроек 7, первый запуск 4.
Классы на каждый юзкейс: happy, empty, error, worst-case, повторное, первый запуск.

## Инвентарь юзкейсов

| ID | Use case | Expected |
|----|----------|----------|
| UA-01 | exe пустой + Start | запуск `basalt-server` из PATH |
| UA-02 | exe пустой + preview | exe `basalt-server`, совпадает со Start |
| UA-03 | exe относительный + папка конфига | подпись про cwd приложения на Windows |
| UA-04 | exe с пробелами | display в кавычках, argv без кавычек |
| UA-05 | exe несуществующий + Start | понятная ошибка, приложение живо |
| UA-06 | кнопка обзора exe | Windows: фильтр exe; ручной ввод сохранён |
| UA-07 | папка конфига пустая | подпись "cwd наследуется" |
| UA-08 | folder picker папки конфига | путь записан в поле |
| UA-09 | папка конфига не существует | ошибка старта видна |
| UA-10 | тултип папки конфига | не обещает модели рядом |
| UA-11 | смена папки конфига в сессии | панель конфига читает `<dir>/basalt_config.json` |
| UA-12 | папка моделей пустая | caption = путь по умолчанию |
| UA-13 | folder picker папки моделей | путь записан, caption обновился |
| UA-14 | папка моделей валидна | caption + список моделей |
| UA-15 | папка моделей не существует | empty state называет путь, без ошибки |
| UA-16 | нет прав на папку моделей | `local_scan_error` видим, каталог рендерится |
| UA-17 | смена папки моделей + Save | список/caption без рестарта |
| UA-18 | ввод папки моделей посимвольно | минимум вызовов, без мигания (debounce) |
| UA-19 | правка exe/config_dir/extra_args | preview пересчитан |
| UA-20 | быстрый ввод | debounce, не заваливать бэкенд |
| UA-21 | старый ответ пришёл после нового | игнорируется (sequence guard) |
| UA-22 | preview pending + Start | Start disabled, подпись "Предпросмотр обновляется..." |
| UA-23 | ответ preview пришёл | Start снова активен |
| UA-24 | незакрытая кавычка | warning `used_fallback`, запуск не блокирован |
| UA-25 | папка конфига задана | подпись "не передаётся как --config" |
| UA-26 | ошибка invoke preview | видна, `role=alert` |
| UA-27 | первый расчёт | "вычисляется..." |
| UA-28 | unsaved правки + Start | запуск ровно с показанным argv |
| UA-29 | extra_args пусто | argv [] |
| UA-30 | лишние пробелы | пустых токенов нет |
| UA-31 | `--api-key "sk-a b"` | `[--api-key, sk-a b]` |
| UA-32 | `--model C:\Models\q.gguf` | backslash сохранён |
| UA-33 | `"#not-a-comment"` | `#` не комментарий |
| UA-34 | `'literal'` | одинарная кавычка обычна |
| UA-35 | `--x ""` | один пустой токен |
| UA-36 | `a"b c"` | один токен `ab c` |
| UA-37 | незакрытая кавычка | fallback split_whitespace + flag |
| UA-38 | подсказка extra_args | кавычки + пример `--api-key "sk-..."` |
| UA-39 | default файл конфига из папки | читается при открытии панели |
| UA-40 | папка пуста, файл не выбран | empty state "Укажите папку или выберите файл" |
| UA-41 | picker другого файла | выбранный файл прочитан |
| UA-42 | ручной путь + Save | запись в файл, показанный в поле |
| UA-43 | файл отсутствует | понятная ошибка |
| UA-44 | битый JSON | ошибка, не падение |
| UA-45 | неизвестный ключ | raw path + значение; реестр: RU label + тултип |
| UA-46 | правка числа | запись JSON number, не строка |
| UA-47 | пустое/частичное число | inline error, Save заблокирован |
| UA-48 | boolean | чекбокс, пишется bool |
| UA-49 | null | readonly |
| UA-50 | секрет | маска, "Показать/Скрыть", aria-pressed |
| UA-51 | секрет | значение не в логах |
| UA-52 | черновик конфига | переживает смену таба |
| UA-53 | Save конфига | `.bak` равен исходным байтам |
| UA-54 | второй файл в сессии | свой `.bak`, первый не изменён |
| UA-55 | `.bak` уже был | новый timestamped, старый цел |
| UA-56 | файл изменён basalt на диске | Save отклонён "изменился на диске" |
| UA-57 | файл read-only | Save отклонён, файл цел |
| UA-58 | путь симлинк | запись в canonical, симлинк цел |
| UA-59 | файл 0600 | после Save остаётся 0600 |
| UA-60 | остаток `.old.<secs>` | восстановлен при чтении |
| UA-61 | два Save подряд без правок | оба проходят (новый stamp) |
| UA-62 | быстрый двойной клик Save | без ложной ошибки/двойной записи |
| UA-63 | `models: []` или пустой объект | ключ виден/редактируем |
| UA-64 | ошибка записи | введённое не теряется |
| UA-65 | правка формы | dirty-индикатор появился/погас |
| UA-66 | sticky bar | Save всегда доступен внизу |
| UA-67 | Save настроек после select_model | `selected_model` на диске не откатывается |
| UA-68 | невалидный SSH порт | Save заблокирован, сообщение |
| UA-69 | keepalive 0 / 3600 / 3601 | 0 и 3600 ок, 3601 отказ |
| UA-70 | ошибка Save настроек | видимый тост |
| UA-71 | config.json битый | `.bak` + событие `config-corrupted` |
| UA-72 | get_settings падает | inline error + retry |
| UA-73 | settings не загружены | Start и Save disabled |
| UA-74 | первый запуск | preview считается, тема/статус работают |
| UA-75 | первый запуск без папки конфига | панель конфига показывает empty state |

## Находки

| ID | Severity | Surface | Use case | Expected | Actual (file:line) | Fix |
|----|----------|---------|----------|----------|--------------------|-----|
| F-01 | blocker | Панель конфига | UA-11, UA-39, UA-40, UA-75 | При заданной `basalt_config_dir` панель читает `<dir>/basalt_config.json` (REQ-010) | Панель не читается, если папку задали в этой же сессии. Effect загрузки зависит только от `[tab, settingsLoaded, loadConfigFile]`; смена `resolvedConfigPath` (App.tsx:548-550) его не запускает (`src/App.tsx:580-587`). Пока `configValue === null`, ветка рендера даёт `null`, секция пустая (`src/App.tsx:1500-1505`). Починка только через "Обновить" или переключение таба | Триггерить загрузку на смену `settings.basalt_config_dir` (сброс `configLoadedPathRef` + `loadConfigFile(resolvedConfigPath)`), ручной ввод пути оставить на кнопке/Enter, чтобы не читать на каждый keystroke |
| F-02 | major | Панель конфига | UA-11, UA-42 | Save пишет в файл, который показан в поле "Файл конфига" | Поле показывает `resolvedConfigPath` и редактируемо (`src/App.tsx:1472-1475`), а Save пишет в старый `configTarget` (`src/App.tsx:618-626`, ставится при load `:552-570`). Ручная правка пути или смена папки конфига оставляет target прежним: Save молча перезаписывает другой файл. `.bak` снижает риск, но не устраняет запись не туда | Save disabled, пока нормализованный `resolvedConfigPath != configTarget`; либо сначала read нового пути; либо поле read-only до "Обновить" |
| F-03 | major | Сохранение настроек | UA-67 | Merge сохраняет свежий `selected_model` (REQ-basalt-005) | `setSettings(s)` кладёт в форму весь config, включая `selected_model` (`src/App.tsx:371`); Save шлёт `{...settings}` (`src/App.tsx:804-810`), а бэкенд перезаписывает ключи (`src-tauri/src/lib.rs:1617-1622`). После выбора модели в этой сессии Save настроек откатывает `selected_model` к значению, прочитанному при старте | Отправлять только поля формы (`basalt_path`, `basalt_config_dir`, `basalt_url`, `basalt_extra_args`, `models_dir`, `tunnel`), не `selected_model`. Заодно убрать его из dirty-сравнения |
| F-04 | major | a11y всех полей Settings | UA-06, UA-08, UA-13, UA-39..UA-64 | У каждого input есть программное имя (P0, project rules) | Подписи это `<span>`, не `<label>`, `htmlFor`/`aria-label` нет; `Input` поддерживает `label`, но он не передан. exe (`src/App.tsx:1303-1315`), папка конфига (`:1342-1351`), папка моделей (`:1375-1384`), URL (`:1408-1417`), extra_args (`:1424-1433`), файл конфига (`:1468-1477`), поля листьев конфига (`:1520-1566`). Placeholder не заменяет label | Передать `label` в `<Input>` или связать `htmlFor`/`id`; числам и секретам дать `aria-label` |
| F-05 | minor | Папка моделей | UA-18 | Перезагрузка списка на смену папки/Save, не на каждый keystroke | Effect на `settings.models_dir` перезагружает local models и сбрасывает каталог на каждый символ (`src/App.tsx:484-494`), по два invoke на keystroke; список мигает | Дебаунс или триггер на blur/Save (уже есть перезагрузка в `handleSaveSettings`) |
| F-06 | minor | Панель конфига | UA-63 | Заданные ключи видны и редактируемы (REQ-010) | `flattenLeaves` возвращает `[]` для пустого объекта/массива, ключ исчезает: `models: []` или `server: {}` не показаны (`src/App.tsx:167-178`) | Показывать пустой контейнер отдельным read-only leaf с подписью "пусто" |
| F-07 | minor | Панель конфига | UA-62 | Быстрый двойной Save безопасен | `handleSaveConfig` не блокирует синхронно (`configSaving` вступает позже, `src/App.tsx:618-634`); два invoke уходят с одним `stamp`, второй может упасть "Конфиг изменился на диске" или переписать дважды (`src-tauri/src/lib.rs:1588-1596`) | Guard `useRef` (savingRef) на входе, либо ранний return при `configSaving` |
| F-08 | minor | exe / папка конфига | UA-01, UA-07 | Пустое или пробельное значение = значение по умолчанию | Фильтр только `!s.is_empty()`, без trim (`src-tauri/src/lib.rs:1205-1206`): строка из пробелов становится exe или cwd; preview показывает `"   "`, spawn падает с непонятной ошибкой | `.trim()` до проверки и использовать trimmed значение |
| F-09 | minor | Панель конфига | UA-50 | Маскируются только секреты | `isSecretKey` ищет подстроку в последнем сегменте (`src/App.tsx:217-220`), поэтому `model.tokenizer` тоже маскируется и read-only до "Показать" | Матчить целый сегмент (`/^(api[-_]?key|token|secret|password)$/i`) или список ключей |
| F-10 | enhancement | Панель конфига | UA-55 | `.bak` с суффиксом `<unix_secs>` (REQ-015) | Используется `unix_nanos` (`src-tauri/src/lib.rs:1490`). Работает и уникальнее, но буквально расходится с spec | Обновить spec на наносекунды или привести код к секундам |

## Map delta (openspec/feature-map.md)

Карта описывает Settings до этого change: нет предпросмотра, обзора exe, папки
моделей и панели конфига, а лимит ST-04 устарел (`split_whitespace`).

- Settings Basalt: добавить
  - ST-07 "Предпросмотр команды запуска": `preview_basalt_launch` (`App.tsx:496-514`),
    states: вычисляется / ошибка `role=alert` / `used_fallback`; debounce 250 мс,
    sequence guard, Start disabled при pending.
  - ST-08 "Обзор исполняемого файла": picker + Windows-фильтр `exe` (`App.tsx:1316-1335`).
  - ST-09 "Папка моделей": поле + picker + тултип, default
    `download_dir()/basalt-models`, caption и empty state в Models (`App.tsx:1370-1400`;
    `lib.rs:1103-1120`).
  - ST-10 "Панель конфига Basalt": read/write, реестр RU, raw неизвестные, маска
    секретов, числа, dirty, Save + `.bak`/mtime/read-only/symlink/`.old`/permissions
    (`App.tsx:1465-1600`; `lib.rs:1588-1614`).
  - ST-11 "Аргументы": свой парсер вместо `split_whitespace`; кавычки, backslash,
    `#`, `""`, fallback (`lib.rs:1218-1257`).
- Правки существующих строк:
  - ST-02: тултип больше не обещает, что рядом ищутся модели.
  - ST-04: лимит заменить на "кавычки поддерживаются, незакрытая кавычка ->
    fallback с предупреждением".
  - ST-06: добавить, что форма не должна отправлять `selected_model` (F-03).
  - M-01: папка моделей настраиваемая, скан рекурсивный (глубина 4,
    case-insensitive), caption и empty state показывают путь.
  - M-03: каталог сливается с локальными файлами: badge exact/family,
    `local_scan_error` деградирует без падения.
- Flows: добавить "Flow 9: настроить запуск через preview" (правка полей ->
  preview -> Start с тем же объектом) и "Flow 10: править basalt_config.json"
  (папка -> файл -> правка -> Save -> `.bak` -> второй Save). В Flow 4 шаг 5
  обновить: кавычки в extra_args поддерживаются.

## Assumptions / limits

- UI не запускался: нет webview. F-01/F-02/F-03 подтверждены чтением состояния
  React и цепочки invoke, а не кликом; поведение детерминировано кодом.
- Windows-ветка (two-phase rename, `.old`) проверена тестами на Linux и текстом
  spec; реальный Windows не прогонялся.
- Вне scope этого surface: скачивание (повтор, `.part`), supervisor туннеля,
  сортировка моделей (отдана другому тестеру), живой бинарь basalt-server.
