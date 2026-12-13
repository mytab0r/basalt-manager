# Design: ui-ux-overhaul

## Aesthetic direction: linear-app (dark-first devtool)
Решение: взять направление `linear-app` из визуальной библиотеки
(design-systems/library.json: linear-app: near-black canvas #08090a, панели
#0f1011, hairline borders #ffffff14, Inter с плотным tracking). Ремэп только
значений в tokens/colors.json (semantic и dark слои), затем пересборка
src/tokens.css через scripts/build_tokens.mjs. Компоненты токены не меняют.

Почему не остальные кандидаты из запроса владельца:
- vercel: светлый маркетинговый #fafafa + pill-кнопки. Жалоба "белый и убогий"
  светлой темой не лечится; направление сайтовой витрины, не плотного devtool.
- stripe: белый canvas, indigo #533afd, маркетинговые градиенты. Тот же отказ.
- raycast: тёмный devtool, близкий вариант, но акцент #ff6363 полосами и
  героем на одну идею; у нас две равные карточки действий, hero-полоса не нужна.
- linear-app: тёмный, плотный, hairline-границы вместо теней, одна сдержанная
  акцентная роль. Подходит окну менеджера сервера/туннеля.

Light тема выводится из той же системы: surface-page sunken #f5f5f3 (НЕ белый),
surface-card #ffffff, hairline border #00000014, тёмная основная по факту
использования. Конкретные hex пинит F-1.2 с проверкой validate_contrast
(MINOR-12): если required pair падает, правим примитив в colors.json, а не
component CSS. Trade-off: тёмная тема будет выглядеть родной, светлая
производной; контраст обеих меряем гейтом, а не на глаз.

Анти-slop контроль (taste/design-taste.md): без indigo-градиента, без
односторонних цветных бордеров на карточках, без четырёх равных акцентов.
Композиция: одна ведущая зона на экране (карточка Basalt с крупной кнопкой
lead, крупнее туннеля), туннель тише (critic C-4). Критерий: h1/display
>=2.5x body (body 16px, display >=40px), проверка taste_audit.mjs без HIGH.
Внизу Server tab summary/footer строка статусов (Basalt/туннель/модель),
всегда видна (critic C-5).

## Theme activation
Сейчас `[data-theme="dark"]` недостижим (F5). Минимально:
- в src/main.tsx до первого рендера читать `prefers-color-scheme` и выставлять
  `data-theme` на documentElement (иначе вспышка неверной темы, critic C-2);
- src/index.css: `@theme inline`, иначе утилиты вида bg-accent не резолвят
  вложенный var(--color-action-primary) и primary кнопки прозрачны (critic
  C-1, проверка probe computed style / verify_states.mjs в light и dark);
- toggle в шапке src/App.tsx (Sun/Moon lucide, aria-label, aria-pressed),
  выбор хранится в localStorage. Новых зависимостей нет.
Trade-off: системная тема может удивить; ручной toggle перекрывает. Не делаем
третью "system" опцию в UI, только факт выбора.

## Hero Start/Stop
Карточки Server tab: кнопка действия на всю ширину карточки (`w-full`),
размер по умолчанию (h-10) или крупнее через класс, подпись со статусом над
ней. Basalt Start: primary (action.primary). Stop: destructive в обоих местах
уже есть, сохраняем, но тоже на всю ширину. Туннель: Start disabled с
подсказкой, если ssh_host пуст (подсказка уже есть текстом, src/App.tsx:398-402,
оставляем и связываем с кнопкой через aria-describedby).
Busy: per-action состояние: кнопка, запустившая invoke, показывает spinner и
`aria-busy`, остальные кнопки не отключаются (F4). Глобальный `loading`
убрать или оставить только для search/download с явным scope.

## SSH hosts: Listbox вместо select и кнопки Search
Паттерн components/forms-advanced.md:26-44 (Select enhanced/Listbox):
- Триггер: кнопка (value или placeholder "Выбрать хост..."), chevron lucide
  ChevronDown с внутренним отступом из токенов, `aria-haspopup="listbox"`,
  `aria-expanded`.
- Попап: `role="listbox"`, опции `role="option"` + `aria-selected`,
  `id` + `aria-activedescendant` не нужен при roving tabindex; проще:
  кнопки-опции внутри listbox, стрелки двигают фокус. Клавиатура: Down/Up,
  Enter/Space выбрать, Esc закрыть и вернуть фокус триггеру, Home/End,
  typeahead по первой букве. Это parity с нативным select без нативного select.
- Lazy-load (MAJOR-8, триггер один, не «или»): `list_ssh_hosts` вызывается при
  открытии вкладки Settings (mount секции Settings). Успех кэшируется на
  сессию (флаг loaded, повторное открытие не перезагружает). Ошибка НЕ
  кэшируется: в попапе retry-кнопка перезагружает, успех после retry
  кэшируется. Состояния попапа: loading (spinner + "Загрузка хостов..."),
  empty ("В ~/.ssh/config нет хостов, заполните вручную", текст уже есть в
  src/App.tsx:271), error (текст ошибки внутри попапа + retry-кнопка).
- Выбор опции заполняет ssh_host/ssh_port ровно как раньше
  (src/App.tsx:582-591): user@host или host, port из конфига если задан.
- Никакого Radix: в package.json его нет, добавляем один компонент
  src/components/ui/listbox.tsx (~120 строк), 8 состояний по таблице CLAUDE.md.
Trade-off: ручной Listbox требует keyboard/axe прогона; зато ноль новых
зависимостей и полный токен-контроль.

## Sticky save bar + настройки не теряются (3, A4)
В Settings: контейнер формы скроллится внутри main (src/App.tsx:350),
save bar ставится `sticky bottom-0` внутри скролл-контейнера секции Settings
с фоном surface-page и верхней hairline границей, кнопка primary на всю
ширину. Сохранение остаётся явным (кнопка), автосейв onBlur отклонён:
trade-off в пользу предсказуемости (неожиданная запись config при каждом
blur, ошибка валидации посреди ввода). Убрать `setTab("server")` при save
(F7): остаёмся в Settings, подтверждение тостом "Настройки сохранены".
- Dirty-индикатор (A4a): снимок загруженных значений при mount; любое отличие
  полей формы -> текст в save bar "Есть несохранённые изменения" (и кнопка
  primary). Окно прячется в tray (src-tauri/src/lib.rs:74-81): перед hide
  несохранённые правки НЕ сбрасываем молча — dirty-текст остаётся при возврате
  окна; отдельную модалку не строим (YAGNI, риск низкий: форма не очищается).
- Гонка загрузки (A4b): `settingsLoaded`/`settingsError` state; Save disabled
  (+ подпись "Загрузка настроек...") пока get_settings не резолвнулся успешно.
  При ошибке загрузки Save остаётся заблокирован, показана ошибка + Retry.
- Защита от гонки (A4b/B-1): guard только на фронте через settingsLoaded:
  Save disabled пока get_settings не резолвнулся, поэтому пустая строка до
  загрузки в save_settings не уходит. Guard пустой строки на бэкенде НЕ
  делаем: при loaded=true пустая строка легальна для любого поля, пишется
  как есть и при чтении резолвится в дефолт (resolve_basalt_launch
  src-tauri/src/lib.rs:886-890: пустой path = дефолтный путь). Явная очистка
  dirty-поля (dirty-трекинг снимка, F-4.3) обязана писать пустую строку,
  иначе вернуть дефолт из UI невозможно. basalt_extra_args исключением не
  является: пустая строка одна для всех полей при loaded=true. Trade-off:
  бэкенд пустую строку не угадывает и не пропускает молча, она видна в
  config.json как пустое значение.
- Битый config (A4в/F9): load_config не молчит: eprintln с путём и причиной;
  save_config перед записью при непарсимости исходника копирует его в
  config.json.bak (уточнить расширение: with_extension("json.bak") даёт
  config.json.bak); ошибка/предупреждение уходит в UI event "config-corrupted"
  или следующим get_settings не применяется — реализация выбирает event,
  фронт показывает тост "config.json повреждён, сохранён в .bak".
  Молчаливая потеря запрещена в spec REQ-basalt-005.

## Basalt flags (1): extra-args raw, структурированные поля — known-gap
Аудит B: бинарь basalt-server в окружении аудита отсутствует, `--help` не снят,
совместимость с llama.cpp НЕ подтверждена ("runs llama.cpp" — только комментарий
src-tauri/src/lib.rs:668 и README). Структурированные поля флагов не выдумываем.

Решение сейчас:
- Одно текстовое поле Settings "Дополнительные аргументы запуска",
  config ключ `basalt_extra_args` (строка). Хелпер
  `build_basalt_args(config) -> Vec<String>` = `split_whitespace` этой строки;
  пустая строка -> пустой vec. Используется в первичном спавне
  (src-tauri/src/lib.rs:123-132, `cmd.args(&args)`) И в рестарте
  (src-tauri/src/lib.rs:198-204), args захватываются при старте вместе с
  exe/dir (паттерн basalt-restart-path), чтобы рестарт не расходился со стартом.
- Tooltip поля: прямое ограничение «без кавычек; значения с пробелами не
  поддерживаются» (B-2: split_whitespace режет по пробелам и кавычки не
  обрабатывает) + примеры `--ctx-size 8192 --threads 8` с оговоркой
  "примеры для llama.cpp-совместимых сборок; зависит от вашей сборки
  basalt-server". Shell-words парсер НЕ реализуем (YAGNI: один пользователь,
  workaround путь без пробелов; ограничение видно до ввода, не после краша).
  Никаких подтверждённых имён в UI-коде до gate#1.
- Валидации имён/чисел нет и быть не может (список неизвестен): бинарь сам
  отклонит чужой флаг; stderr не должен при этом теряться (см. A14: drain, без inherit).
- Gate#1 = known-gap, merge НЕ блокирует (единое правило proposal Out,
  tasks F-7.2/QA-21): follow-up change после снятия `basalt-server --help`
  на живом бинаре владельца решает структурированные поля, port/host
  подсказки про basalt_url и авто --model. До follow-up в этом change только
  raw extra-args; поле port из кандидатов владельца НЕ реализуем.
  QA-harness extra-args здесь: fake-exe stub (скрипт пишет argv в файл).

## selected_model (2): НЕ передаём --model автоматически
F1/A7 фиксируем как дефект UI-обмана ("Выбрана" ничего не запускает), но чиним
честно, а не угадыванием флага:
- `--model` автоматически НЕ добавляем: имя флага не подтверждено (аудит B),
  выдуманный аргумент может уронить старт на сборке без такого флага.
  Риск противоположного решения (передавать): бинарь падает на неизвестном
  аргументе, рестарт-цикл входит в backoff, пользователь видит мигающий crash
  вместо работающего сервера без модели. Риск принятого решения: выбранная
  модель по-прежнему не применяется сама; mitigations ниже делают это видимым.
- На вкладке Server, в карточке Basalt, показываем выбранную модель
  (selectedModel из get_selected_model) строкой статуса и подсказку:
  "Модель применится, если добавить `--model <путь>` в Дополнительные аргументы
  запуска (Settings); зависит от сборки; без кавычек, путь с пробелами
  не поддерживается (B-2)". Путь подсказки: download_dir/
  basalt-models/<stem>.gguf (та же логика, что list_local_models).
- Бейдж "Выбрана" в Models НЕ переименовываем в обманку: это выбор для запуска
  человеком через extra-args. Gate#1 судит: если --help подтвердит --model,
  отдельной доработкой добавляем авто-передачу в обоих спавнах.
- Known-gap фиксируется в spec REQ-basalt-003 и tasks (QA-проверка --help).

## Tooltip
Минимальный компонент src/components/ui/tooltip.tsx по components/atoms.md:217-237:
- показ по hover (delay 300ms) и по focus триггера, скрытие по leave/blur/Esc;
- `role="tooltip"`, триггер `aria-describedby`, max-width 240px токенами;
- токены: surface из темы (тёмная поверхность, белый текст), radius-tooltip,
  shadow-md; без интерактива внутри.
- Триггер: кнопка-иконка lucide `Info` у лейбла поля, размер иконки sm,
  target >= 24px за счёт паддинга ради зоны клика (WCAG 2.5.8).
  Для extra-args: прямо «без кавычек; значения с пробелами не поддерживаются»,
  split по пробелам, примеры llama.cpp-совместимых флагов и оговорка
  "зависит от сборки"; для прочих полей (keepalive) — что
  делает настройка. Тексты из --help до gate#1 не придумываем.
Trade-off: кастомный тултип без Radix приемлем при hover+focus parity;
проверка verify_keyboard и axe обязательна.

## Local models: имя + размер
`list_local_models` возвращает Vec<String> stem-имён (src-tauri/src/lib.rs:838-861).
Меняем результат на Vec<LocalModelInfo>: `#[derive(Serialize)] struct
LocalModelInfo { name: String, size_bytes: u64 }`, serde snake_case без
rename_all; фронт-тип LocalModelInfo {name: string, size_bytes: number}
совпадает дословно (MINOR-10):
entry.metadata().len(), пропуск не .gguf как сейчас. Фронт type меняется в
двух местах (src/App.tsx:149, 213) и рендере (src/App.tsx:498-512).
Позиция: секция первой внутри вкладки Models, до поиска. Пусто: empty state
"Скачанных моделей нет. Скачайте модель ниже или через поиск." с иконкой.
Trade-off: ломает форму команды, но вызывающие только свои (3 места), версии
контракта не существует.

## Persistence и битый config
См. "Sticky save bar + настройки не теряются (3, A4)" выше: dirty-индикатор,
блокировка Save до загрузки (guard только settingsLoaded=false; при
loaded=true пустая строка пишется и равна дефолту), eprintln + .bak +
event в UI при битом config. Плюс QA: save -> перезапуск приложения ->
все поля включая extra-args и keepalive на месте; отдельно сценарий гонки
(A4b: Save сразу после mount не затирает конфиг).

## Дополнительно по аудиту A (состыковки)
- A1 layout: тост lastEvent (src/App.tsx:315-326) вынести из потока
  (absolute overlay внутри root-контейнера или fixed), появление не двигает
  контент. Обе hero-кнопки одинаковой формы на всю ширину карточки.
- A8 toast: close = X (F2), автоскрытие через 5с (setTimeout в useEffect на
  lastEvent, сброс при новом), закрытие кнопкой сразу.
- A10 loading/poll: per-action busy уже в design Hero; poll статуса 3с без
  индикатора — индикатор не нужен как спиннер, достаточно не мигать бэйджи;
  глобальный loading для search/download оставить только со scope на свои
  кнопки (disabled только там), Start/Stop не блокировать.
- A11 download: при total=0 (src-tauri/src/lib.rs:790,807) бэкенд эмитит
  событие с downloaded и total=0, фронт показывает indeterminate бар
  ("Скачивание: N МБ" без процентов) вместо тишины, бар обязателен;
  финальное событие всегда содержит имя выбранного файла файлом file_name
  (поле обязательно, не «если нет»); прогресс не сбрасывается
  молча в finally (src/App.tsx:217-220): после успеха "Скачано", после ошибки
  текст ошибки в блоке прогресса. Отмена скачивания — out of scope (нет
  handle стрима; отдельная задача при необходимости). Молчаливый выбор самого
  большого GGUF (src-tauri/src/lib.rs:747-768): перед скачиванием фронт
  показывает имя файла из события/ответа; менять алгоритм выбора не делаем.
- A12 внешний Basalt (B-4, формат запиннен): spawned `online:{secs}s`,
  external строго `online-ext:{secs}s`, для external secs=0 (started_at нет),
  пример строки verbatim `online-ext:0s`. parseStatus фронта проверяет
  префикс `online-ext:` раньше `online:`, в той же задаче что и бэкенд
  (B-4.1/F-2.3). UI uptime для external не показывает, подпись «запущен вне
  приложения, отвечает на health», кнопка Stop disabled с подсказкой
  "запущен извне, остановите его скриптом", Start при живом внешнем
  возвращает ошибку "уже отвечает на <url>" без второго спавна.
- A14 stdout/stderr (MAJOR-6, запиннено без «или»): piped без читателя
  (src-tauri/src/lib.rs:124-125,199-200; ssh 333-334,403-404 аналогично)
  рискует встать на полном буфере (64КБ). Для обоих Basalt спавнов и ssh
  туннеля (start и supervisor respawn): stdout Stdio::null(), stderr drain
  tokio spawn читает строки в кольцевой буфер (последние 200 строк, для
  лога/UI, eprintln каждой строки), reader живёт до выхода child.
  inherit не используем: в оконном билде без консоли stderr теряется.
- A15 a11y мелочи: aria-label у поиска (src/App.tsx:416-423), chevron у
  "Развернуть/Свернуть" (src/App.tsx:473-475, aria-expanded уже проверить),
  likes в ModelRow если API отдаёт (src/App.tsx:657), скелетон загрузки
  каталога вместо текста (F10).

## Tabs и мелочи
- Settings третьим табом в таббар (role=tablist уже есть), gear-кнопку из
  шапки убрать: один вход в настройки. Дополнить до полного tabs-pattern
  (A9): `aria-controls` на табах, `role="tabpanel"` + `aria-labelledby` на
  панелях, стрелки Left/Right/Home/End по WAI-ARIA tabs pattern.
- Toast close: X icon вместо Square (F2/A8).
- ssh_port ввод: хранить строку, парсить при save (A13/F8); пустое =
  валидационная ошибка текстом, не подмена на 22.
- keepalive: number поле в секции туннеля с Tooltip (A13/F3), диапазон
  0..=3600 валидирует бэкенд в save_settings; 0 = отключён
  (ServerAliveInterval=0), 0 не подменяется дефолтом 30.
