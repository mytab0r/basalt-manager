# Proposal: ui-ux-overhaul

## Summary
UX/UI overhaul приложения по замечаниям владельца: видимые Start/Stop, авто-подгрузка
SSH-хостов без лишней кнопки, branded aesthetic вместо голой белой темы, sticky save
в Settings, всегда видимые скачанные модели с размером, настраиваемые флаги Basalt
с тултипами, замена нативного `<select>` на Listbox. Плюс находки аналитика по коду
(7 пунктов). Бэкенд: только проброс аргументов в `start_basalt` и размер в
`list_local_models`; новых команд нет.

## Problem / Motivation
Замечания владельца (цитаты переведены в задачи в tasks.md):

1. "Где кнопки запуска и остановки basalt сервера и туннеля?" Кнопки есть
   (src/App.tsx:365-396), но `self-start`, узкие, внизу карточек Server tab.
   Владелец их не видит. Нужны видные primary кнопки на всю ширину действия.
2. "Зачем лишняя кнопка поиска серверов для туннеля, почему нельзя получать их
   сразу по нажатию на раскрывающийся список". `sshHosts` грузятся только по
   кнопке Search (src/App.tsx:266-276, кнопка src/App.tsx:599-601). Нужно:
   lazy-load `list_ssh_hosts` при открытии вкладки Settings (mount секции
   Settings, триггер один), кнопку поиска убрать.
3. "Почему интерфейс белый и убогий, это самый красивый дизайн для 2026?"
   Сейчас голые токены без направления (src/tokens.css:4-55, синий #2563eb и
   белое все). Dark-блок токенов есть (src/tokens.css:243), но `data-theme`
   нигде в src не выставляется: подтверждено grep, тема всегда светлая.
   Нужно: branded aesthetic через токены, обе темы проходят validate_contrast.
   Отдельно critic critical 1: src/index.css `@theme` без `inline`, поэтому
   `bg-accent` не резолвит вложенный `var(--color-action-primary)` (primary
   кнопки прозрачны в light); фикс `@theme inline`, проверка probe computed
   style и verify_states.mjs.
4. "Где кнопка сохранения настроек, мне что каждый раз после обновления заново
   указывать всё?" Кнопка есть (src/App.tsx:637), `self-start`, внизу длинной
   формы. Персистентность по коду выглядит рабочей: `save_settings` мерджит в
   config (src-tauri/src/lib.rs:915-933), `get_settings` при mount
   (src/App.tsx:151-156, src-tauri/src/lib.rs:910-912). Подтверждённого бага
   персистентности не найдено; нужна ручная проверка save -> restart приложения
   (ручной сценарий QA-10 в tasks.md). Нужно минимум: sticky save bar на всю ширину секции Settings.
5. "Почему не показаны модели которые уже скачаны и доступны для запуска?"
   Секция рендерится только при `localModels.length > 0` и стоит внизу вкладки
   Models (src/App.tsx:492-514). Нужно: секция "Скачанные модели" всегда видна,
   наверху вкладки Models, empty state если пусто, у каждой модели размер файла
   и кнопка Выбрать/состояние "Выбрана".
6. "Где настройки конфига базальта? Сразу видно что можно настраивать, размер
   контекстного окна или флаги, рядом с каждой настройкой описание в тултипе."
   В Settings только `basalt_path`/`basalt_config_dir`/`basalt_url`
   (src/App.tsx:520-567). Нужна секция "Параметры Basalt".
   Аудит B (research): Basalt запускается БЕЗ аргументов в обоих местах спавна
   (src-tauri/src/lib.rs:123-132 первичный, 198-204 рестарт; grep флагов в репо
   пуст). "Basalt runs llama.cpp" — только комментарий (src-tauri/src/lib.rs:668)
   и README; бинаря basalt-server в окружении аудита нет, `--help` не проверялся,
   совместимость с llama.cpp-флагами НЕ подтверждена. Поэтому структурированные
   поля флагов НЕ выдумываем: одно поле "Дополнительные аргументы запуска"
   (raw string, split_whitespace -> Command::args в обоих спавнах) с Tooltip-
   примерами и оговоркой "зависит от сборки". Подтверждение `--help` живого
   бинаря на машине владельца остаётся known-gap (gate#1): до него
   структурированные поля в этот change не добавляются. Gate#1 merge НЕ
   блокирует (единое правило: proposal Out, tasks F-7.2/QA-21, design): это
   known-gap, структурированные поля уходят в follow-up change после снятия
   `--help` с живого бинаря владельца. QA-harness для extra-args в этом change:
   fake-exe stub (скрипт пишет argv в файл), не живой basalt-server.
7. Нативный `<select>` (src/App.tsx:580) нарушает house rule: нужен Listbox или
   Combobox pattern (components/forms-advanced.md:26-44), иначе
   `scripts/lint_native_select.py` FAIL. Блокер.

Находки аналитика (каждая стала задачей в tasks.md):

- F1. Баг: `selected_model` не применяется при запуске. `select_model` пишет
  ключ в config (src-tauri/src/lib.rs:864-870), но `start_basalt` config по
  этому ключу не читает и аргументы процессу не передаёт вообще
  (src-tauri/src/lib.rs:110-132). Выбор модели в UI сейчас ничего не меняет.
  Тот же пропуск в цикле авто-рестарта (src-tauri/src/lib.rs:198-203).
- F2. Toast close-кнопка рисует Square (иконка Stop) вместо X
  (src/App.tsx:322-324). Square импортируется и для кнопок Stop
  (src/App.tsx:367, 390): одна иконка на два разных действия.
- F3. `keepalive_secs` туннеля: бэкенд читает при старте (src-tauri/src/lib.rs:315-319)
  и в supervisor (src-tauri/src/lib.rs:395), фронт сохраняет (src/App.tsx:255),
  но поля ввода в форме Settings нет (только ssh_host, ssh_port, remote_spec:
  src/App.tsx:604-634). Настроить keepalive из UI невозможно.
- F4. Один глобальный `loading` (src/App.tsx:95, 178-189): любая операция
  (скачивание модели, поиск) disables все кнопки, включая Start/Stop.
  Плюс loading выглядит как disabled (нет spinner/`aria-busy`), что читается
  как "нельзя", а не "в процессе".
- F5. Dark theme мертва: блок `[data-theme="dark"]` (src/tokens.css:243-305)
  недостижим, атрибут в src не выставляется (grep). Приложение всегда светлое
  независимо от ОС. Часть жалобы 3.
- F6. Вкладка Settings не в таббаре: навигация содержит только Сервер и Модели
  (src/App.tsx:330-346), Settings открывается только gear-кнопкой в шапке
  (src/App.tsx:303-310), без `role="tab"` и без aria-состояния выбранности.
- F7. Сохранение настроек прыгает на вкладку Server (src/App.tsx:259):
  пользователь теряет контекст формы. Со sticky save bar это станет заметнее.
- F8. SSH порт: `parseInt(e.target.value) || 22` (src/App.tsx:620): поле нельзя
  очистить, при вводе значение прыгает на 22.
- F9. `load_config` при битой JSON молча возвращает `{}` (src-tauri/src/lib.rs:892-898),
  следующий save перезапишет конфиг пустым мерджем: молчаливая потеря настроек.
- F10. Состояния загрузки Models вкладки: только текст "Загрузка списка моделей..."
  (src/App.tsx:457), ошибка browse только через toast (src/App.tsx:174):
  нет inline error/empty/retry состояния.

Находки аудита A (UX-состыковки, file:line проверены; уже покрыто выше отмечено):

- A1 (major, частично F2/F4). Hero-кнопки асимметричны: Basalt внизу карточки
  `self-start` (src/App.tsx:365-375), туннель справа в шапке карточки
  (src/App.tsx:388-396), глаз их не находит как пару. Тост lastEvent
  (src/App.tsx:315-326) в потоке документа сдвигает layout при появлении.
  Решение: обе primary/destructive во всю ширину карточки; тост как overlay
  (absolute/fixed, без сдвига) с автоскрытием (см. A8).
- A2 (major, уже в change). SSH hosts грузятся только по кнопке Search
  (src/App.tsx:266-276, кнопка 599-601), select при открытии пуст. Подтверждено:
  автозагрузка при открытии вкладки Settings (mount секции) есть в пунктах 2, F-3.3 и
  REQ-tunnel-001, дубля не плодим.
- A3 (major, = F5). Dark тема мертва: блок `[data-theme="dark"]`
  (src/tokens.css:243) есть, но `data-theme` нигде не выставляется,
  `prefers-color-scheme` нет, тумблера нет; branded aesthetic не применён.
- A4 (critical). Настройки теряются тремя путями:
  (а) save внизу скролла без dirty-индикатора, окно прячется в tray
  (src-tauri/src/lib.rs:74-81) — правки молча теряются при закрытии окна;
  (б) гонка: `settings` стартует `{}` (src/App.tsx:108), Save до резолва
  `get_settings` уносит пустые строки, бэкенд мержит их по ключам пустой строкой
  (src-tauri/src/lib.rs:918-921);
  (в) битый config.json молча -> `{}` без лога (src-tauri/src/lib.rs:892-898) (= F9).
- A5 (major, = пункт 5). Локальные модели внизу под каталогом до 100 шт
  (src/App.tsx:492-514), при 0 секция отсутствует.
- A6 (critical, = пункт 6, уточнён аудитом B). Настроек конфига Basalt нет:
  только path/config_dir/url, `start_basalt` без аргументов
  (src-tauri/src/lib.rs:123-132). Нужны флаги + tooltip у каждого поля;
  решение по честному unknown — raw extra-args, см. пункт 6 и design.md.
- A7 (critical, = F1, решение design.md). Выбранная модель не применяется:
  `handleSelectModel` пишет `selected_model` (src-tauri/src/lib.rs:864-870),
  UI показывает "Выбрана", но start/restart `--model` не передают
  (src-tauri/src/lib.rs:123-128, 198-203).
- A8 (major, = F2 + автоскрытие). Тост close = иконка Square (src/App.tsx:322)
  как кнопка Stop; автоскрытия тоста нет.
- A9 (major). Нативный select (src/App.tsx:580) с захардкоженным value; табы без
  `aria-controls`/`tabpanel`/стрелок; Settings нет в таббаре, только gear без
  подписи (src/App.tsx:303-310) (= пункт 7, F6).
- A10 (major, = F4). Один глобальный loading (src/App.tsx:178-189) блокирует все
  кнопки; poll 3с без индикатора.
- A11 (major). Прогресс скачивания исчезает в finally (src/App.tsx:217-220);
  при total=0 события нет (src-tauri/src/lib.rs:807-819), отмены нет, бэкенд
  молча качает самый большой GGUF (src-tauri/src/lib.rs:747-768).
- A12 (major). Внешний Basalt неотличим: health `online:0` -> UI кнопка
  "Остановить", stop падает "не запущен" (src-tauri/src/lib.rs:245-247);
  двойной запуск при живом внешнем не запрещён.
- A13 (minor, = F3/F8). `keepalive_secs` нет поля в UI; порт при очистке
  прыгает в 22 (src/App.tsx:620).
- A14 (minor). Нет логов процесса: stdout/stderr piped и не читаются
  (src-tauri/src/lib.rs:124-125) — риск вставания на заполнении буфера пайпа.
- A15 (minor, = F10). a11y мелочи: поиск без label (src/App.tsx:416-423),
  "Развернуть/Свернуть" текстом без шеврона (src/App.tsx:473-475), likes не
  показывается, нет скелетона загрузки каталога.

## Scope
### In
- Frontend (src/App.tsx, src/components/ui/*, токены):
  - Hero Start/Stop basalt и туннеля: primary/destructive во всю ширину карточки
    (A1: Basalt внизу `self-start` src/App.tsx:365-375 и туннель в шапке
    src/App.tsx:388-396 приводятся к одной форме).
  - Listbox для SSH-хостов вместо `<select>` и кнопки Search; lazy-load при
    открытии вкладки Settings (mount секции): успех кэшируется на сессию,
    ошибка не кэшируется, в попапе retry-кнопка.
  - Branded aesthetic через токены (design.md), активация темы в src/main.tsx
    до рендера по prefers-color-scheme + toggle в шапке (src/App.tsx); фикс
    `@theme inline` в src/index.css (critic C-1/C-2); обе темы проходят
    validate_contrast.
  - Sticky save bar в Settings на всю ширину, без прыжка на Server tab; dirty-
    индикатор и блокировка Save до загрузки get_settings (A4a/A4b).
  - Секция "Скачанные модели" наверху вкладки Models, всегда видима, empty state,
    размер файла, Выбрать/Выбрана.
  - Поле "Дополнительные аргументы запуска" (raw string) в секции Basalt с Tooltip
    (pattern components/atoms.md:217-237; hover 300мс+focus, max-width 240px;
    aria-patterns.md:377-404); структурированные поля — только после gate#1.
  - Поле keepalive_secs; вкладка Settings в таббаре с aria-controls/tabpanel;
    per-action busy вместо глобального loading (A10); X вместо Square в toast и
    автоскрытие тоста (A8); фикс ввода ssh_port (A13); overlay-тост без сдвига
    layout (A1); a11y мелочи поиска/группировки (A15).
  - Компонент Input (src/components/ui/input.tsx) вместо дублей классов инпутов
    (critic C-7); focal point: карточка Basalt lead и h1 display >=2.5x body,
    summary/footer строка статусов внизу Server tab (critic C-4/C-5);
    человеческий текст ошибок через prefix map вместо сырого TypeError (C-6).
  - Скачивание (A11): не-number total даёт indeterminate прогресс вместо тишины,
    visible-состояние после finally, подтверждение выбора самого большого GGUF.
  - Внешний Basalt (A12): статус различает "запущен нами" и "внешний, отвечает
    на health"; Остановить для внешнего недоступна/объяснена, двойной запуск
    при живом внешнем запрещён ошибкой.
- Backend (src-tauri/src/lib.rs):
  - Сборка аргументов basalt одним хелпером для start и restart: только
    extra-args из поля выше (split_whitespace -> Command::args). `--model`
    автоматически НЕ передаём (не подтверждено, design.md п.2; известный gap).
  - `list_local_models`: вернуть имя и размер файла (существующая команда,
    меняется только форма результата).
  - Битый config: eprintln-лог + .bak копия перед перезаписью + ошибка/event
    в UI, вместо молчаливой потери (A4в/F9); Save заблокирован пока
    settingsLoaded=false, поэтому пустая строка-гонка в save_settings не уходит
    (A4б). При loaded=true пустая строка легальна для любого поля и пишется
    как есть (явная очистка = дефолт при резолве на чтении, B-1).
    basalt_extra_args исключением не является.
  - stdout/stderr спавнов (A14/MAJOR-6): stdout=null, stderr drain фоновой
    tokio-задачей в кольцевой буфер для лога/UI, для обоих спавнов Basalt и
    для ssh туннеля (start и supervisor respawn). inherit не используем: в
    оконном билде без консоли stderr теряется невидимо.

### Out
- Новые бэкенд-команды. Кроме проброса флагов и размера в `list_local_models`
  бэкенд не расширяется.
- Редактирование ~/.ssh/config из приложения, tray-меню, updater.
- Новые провайдеры моделей, изменение пайплайна скачивания.
- Флаги Basalt без подтверждения из `basalt-server --help`: в этом change не
  реализуем. Gate#1 (known-gap) merge НЕ блокирует: follow-up change после
  снятия `--help` с живого бинаря владельца. QA-harness extra-args здесь:
  fake-exe stub (скрипт пишет argv в файл), не живой basalt-server.

## Impacted domains
- `specs/basalt/spec.md`: запуск с моделью и флагами, размер скачанных моделей,
  персистентность настроек.
- `specs/ssh-tunnel/spec.md`: авто-подгрузка хостов, keepalive в UI.

## Acceptance criteria
- [ ] Start/Stop basalt и туннеля видны без скролла на вкладке Server, на всю
      ширину карточки. Проверка: ручной прогон, скриншот 1280 и 375.
- [ ] Открытие списка SSH-хостов само грузит хосты; кнопки Search нет;
      `lint_native_select.py` зелёный, `<select>` в src отсутствует (grep).
      Проверка: grep + ручной прогон + verify_keyboard по Listbox.
- [ ] Обе темы (light/dark) проходят `scripts/validate_contrast.py`;
      `scripts/check_no_emoji.py` и `scripts/lint_hardcodes.py` зелёные.
- [ ] Save bar виден при скролле Settings; сохранение не уводит с вкладки;
      после перезапуска приложения значения на месте, включая флаги и keepalive.
      Проверка: QA-10 ручной сценарий.
- [ ] Секция "Скачанные модели" видна всегда наверху вкладки Models; при пустом
      списке empty state с подсказкой; у модели размер и кнопка Выбрать.
      Проверка: ручной прогон на пустой и непустой папках.
- [ ] Закрытие/скрытие окна в tray с несохранёнными правками их не теряет молча:
      dirty-индикатор виден, Save до загрузки get_settings заблокирован, пустая
      строка гонки не затирает конфиг. Проверка: QA-сценарий A4.
- [ ] Extra-args из Settings попадают в процесс при старте и рестарте; `--model`
      автоматически не добавляется (gap до подтверждения --help).
      Проверка: unit-тест сборки args + fake-exe stub (argv в файл) при старте
      и рестарте, живой basalt-server не требуется; на Server видна выбранная
      модель и подсказка про ручной `--model` в extra-args.
- [ ] Поле extra-args имеет Tooltip (hover и focus) с явным ограничением
      «без кавычек; значения с пробелами не поддерживаются». Проверка: fake-exe
      argv файл + keyboard focus на триггере тултипа.
- [ ] Внешний Basalt: строка статуса строго `online-ext:0s` (external, uptime
      не показан). Проверка: QA-17 ручной сценарий с внешним процессом.
- [ ] `cargo test`, `tsc` + build зелёные.

## Risks / unknowns
- Список флагов Basalt не подтверждён (gate#1, аудит B): бинарь не подтверждён,
  структурированные llama.cpp флаги не выдумываем. До подтверждения --help
  живого бинаря на машине владельца работает только raw extra-args (gate#1
  merge не блокирует, follow-up change отдельно); если сборка
  флаг не принимает, процесс упадёт с его stderr — mitigations: drain stderr без inherit, stdout null (A14/MAJOR-6) и подсказка в Tooltip, структурированные поля не планируем.
- Взаимодействие поля port и `basalt_url` health check: сейчас статус читает
  URL из config (src-tauri/src/lib.rs:256-260). Если порт орудует отдельно,
  статус соврёт. В этом change поле port не добавляем; финальный вариант
  решает follow-up change после gate#1.
- Ручной Listbox без Radix (зависимости нет, package.json): риск a11y-регрессий.
  Митигация: keyboard gate + axe + ручной клавиатурный прогон.
- Ремэп токенов под aesthetic может не пройти контраст с первого раза:
  итерации validate_contrast до зелёного, числа не заявлять без гейта.

## References
- src/App.tsx:95, 151-156, 178-189, 246-276, 303-310, 322-324, 330-347,
  353-408, 457, 492-514, 518-641
- src-tauri/src/lib.rs:110-132, 144-145, 198-203, 256-260, 315-319, 395,
  724-726, 838-876, 880-933, 976-989
- src/tokens.css:4-55, 243-305; src/index.css:1-20
- components/forms-advanced.md:26-44; components/atoms.md:217-237
- openspec/changes/basalt-restart-path/ (parity start/restart, REQ-basalt-001)
