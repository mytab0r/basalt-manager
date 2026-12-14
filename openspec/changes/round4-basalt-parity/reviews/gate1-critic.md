# Gate #1 (analyze): round4-basalt-parity

VERDICT: FAIL

Проверено: proposal.md, design.md, tasks.md, delta specs, код
`src-tauri/src/lib.rs`, `src/App.tsx`, `src/lib/status.ts`, канонические
спеки, внешние доки и схема jesdga95/basalt (raw.githubusercontent.com,
2026-12-14), HF API (2026-12-14). Код не менялся, `cargo test` не
запускался: change не реализован. Живой Windows-прогон не выполнялся.

## Находка 1: лимит попыток туннеля не может сработать на реальном обрыве
- Gate: analyze
- Риск: critical
- Доказательство:
  - design.md:269-275: счётчик здоровых сессий и `tunnel_next_attempt`
    предлагается удалить; лимит остаётся только при `restart_max_attempts > 0`.
  - specs/ssh-tunnel/spec.md:34-37: "Успешный spawn сбрасывает счётчик
    попыток для режима `>0`".
  - specs/ssh-tunnel/spec.md:65-74: при падении ssh через 1 секунду после
    трёх неудачных перезапусков должно быть событие `tunnel-restart-failed`.
  - lib.rs:136-149: текущий код прямо фиксирует, что ssh спавнится успешно
    даже против недоступного хоста, поэтому сброс по факту spawn ничего не
    доказывает; `tunnel_next_attempt` считает только короткие сессии.
  - lib.rs:600-670: supervisor спавнит и сразу возвращается в polling.
- Альтернатива: "считать только ошибки spawn" - rejected: при обрыве
  соединения spawn почти всегда успешен, лимит становится декоративным и
  противоречит собственному acceptance example.
- Статус: open
- Точное исправление: не сбрасывать счётчик при успешном spawn. Считать
  последовательные сессии короче порога (например 60 секунд), сбрасывать
  только после длинной сессии. Обновить REQ-tunnel-005 и acceptance:
  "spawn успешен, ssh выходит через 1 секунду, 3 раза, затем failed".
  Добавить unit-тест на счётчик без спавна процесса.

## Находка 2: acceptance "все 208 ключей" невыполним, у панели 370 путей
- Gate: analyze
- Риск: critical
- Доказательство:
  - design.md:27-28: "всего 208 уникальных ключей".
  - design.md:349-355: панель строится по блокам `version`, `server.*`,
    `engine.*`, `models[]`.
  - proposal.md:138-143 (QA-10) и specs/basalt/spec.md:176-184 требуют
    показать "все 208 ключей".
  - Подсчёт по `basalt_config.schema.json` (jesdga95/basalt, 2026-12-14):
    `server` 43, `modelSettings` 28, `engineFlags` 134, собственных ключей
    `models[]` 2, пересечений `modelSettings` и `engineFlags` нет.
    Уникальных имён: 1 + 43 + 162 + 2 = 208. Редактируемых путей:
    `version` 1 + `server` 43 + `engine` 162 + `models[]` 164 = 370.
  - design.md:339: `SchemaField.type` не описывает `anyOf`; 8 ключей схемы
    имеют `anyOf`, а не `type` (см. находку 6).
- Альтернатива: "показывать только 208 уникальных имён" - rejected:
  `engine.kv` и `models[0].kv` это разные настройки с разными путями; без
  обоих путей панель не покрывает схему.
- Статус: open
- Точное исправление: зафиксировать два разных числа. QA-10: 370 путей
  при 208 уникальных именах. `schemaFields()` обязан выдавать 370 путей:
  `version`, 43 `server.*`, 162 `engine.*`, по 164 на каждый индекс
  `models[]`. Кнопка "Показать все" показывает 370. Скрипт
  `check_basalt_schema.mjs` проверяет оба числа. Добавить тест рендера,
  который считает строки панели, а не только JSON-ключи.

## Находка 3: замена start-basalt.ps1 по умолчанию не происходит, панель конфига не связана с запуском
- Gate: analyze
- Риск: critical
- Доказательство:
  - proposal.md:23-27 и design.md:187-193: цель - заменить скрипт, ядро
    которого `serve --config <file>` (внешние docs index.md:14).
  - design.md:190-215: `--config` добавляется только при непустом
    `basalt_config_file`; при пустом `basalt_config_dir` используется только
    как cwd. Существующий пользователь с `basalt_config_dir` и
    `<dir>/basalt_config.json` после обновления запускает Basalt без
    `--config`; конфиг-файл не применяется.
  - src/App.tsx:538-543: панель конфига читает
    `<basalt_config_dir>/basalt_config.json` или `configPath` (сессионный
    state). Это не `settings.basalt_config_file`, поэтому выбор файла в
    панели не влияет на Start.
  - src/App.tsx:800-850: `handleSaveSettings` сейчас отправляет старый набор
    полей; design.md:416-421 и tasks.md:114-118 требуют новые поля, но связи
    "файл панели = basalt_config_file" нет.
  - src/App.tsx:1004-1007: подсказка "Добавьте `--model ...`". Внешние docs
    index.md:40: `--model` и `--alias` несовместимы с `--config`; при новом
    запуске с `--config` подсказка ведёт к ошибке Basalt.
  - proposal.md:74-77: автоматическая передача `--model` оставлена вне
    scope, но текст подсказки не меняется.
- Альтернатива: "оставить как есть, пользователь сам задаст новое поле" -
  rejected: это регрессия для существующего конфига и прямое невыполнение
  требования "заменить скрипты".
- Статус: open
- Точное исправление: при пустом `basalt_config_file` и существующем
  `<basalt_config_dir>/basalt_config.json` передавать его как `--config`
  (или предзаполнять поле), либо сделать поле обязательным с явной ошибкой.
  Сделать выбор файла в панели конфига единственным источником
  `basalt_config_file`. Убрать/переписать подсказку `--model` при
  `--config`: модель задаётся в `models[]` файла. Добавить acceptance:
  старый config без нового поля, Start, Basalt получает `--config`.

## Находка 4: extra-args `--api-key` отменяет защиту ключа и попадает в argv
- Gate: analyze
- Риск: critical
- Доказательство:
  - design.md:201: `has_key` включает `--api-key`, `--api-key-file` и их
    `=`-формы.
  - design.md:206-209: если `has_key`, структурный `--api-key-file` не
    добавляется; фактический argv остаётся с ручным `--api-key <value>`.
  - specs/basalt/spec.md:249-253: acceptance прямо разрешает "фактический
    spawn получает реальное значение (legacy путь extra_args)".
  - proposal.md:109-115 (QA-4): "api-key не попадает в argv, display, логи,
    ошибки". Это противоречит acceptance выше.
  - Внешние docs index.md:78-79: `api-key` только CLI, `api-key-file`
    прячет ключ из process list.
- Альтернатива: "ручной `--api-key` имеет приоритет" - rejected: это
  тихая утечка секрета в список процессов и нарушение собственной
  security-гарантии.
- Статус: open
- Точное исправление: если `basalt_api_key` непустой и в extra-args есть
  `--api-key` или `--api-key-file`, возвращать ошибку с просьбой убрать
  ручной флаг (или вырезать его и использовать файл, но только с явным
  предупреждением). То же для `basalt_config_file` и ручного `--config`:
  ошибка или зафиксированный приоритет, но не тихое игнорирование поля.
  Обновить acceptance example 249-253 и QA-4. Добавить тесты:
  `structured_key_rejects_manual_api_key`,
  `structured_config_rejects_manual_config`.

## Находка 5: валидация rfilename не отвергает абсолютный путь, а basename теряет подпапку
- Gate: analyze
- Риск: critical
- Доказательство:
  - design.md:167-177: проверка "`Path::new(rfilename).file_name()` совпадает
    с `rfilename.rsplit('/').next()`". Для `/x.basalt` и `C:/x.basalt` обе
    стороны дают `x.basalt`, то есть проверка всегда истинна для любого пути
    с `/`; абсолютный путь не отвергается.
  - design.md:173-175: локальное имя = basename. Для `sub/x.basalt` и
    `other/x.basalt` оба файла лягут в `<models_dir>/x.basalt`; второй
    вызов упрётся в "Файл уже есть" и с подтверждением перезапишет первый.
  - specs/basalt/spec.md:93-101 и 216-226: "только basename без `..`, `\`,
    абсолютных путей". design.md и tasks.md:41-47 не дают проверки
    абсолютного пути.
  - design.md:460-463: тест `download_rejects_bad_rfilename`; в списке
    случаев нет `/x.basalt` и `C:/x.basalt`.
- Альтернатива: "basename достаточно, HF-репозитории плоские" - rejected:
  схема и API допускают подпапки; проверка обязана отвергать то, что
  заявлено, и не создавать коллизии.
- Статус: open
- Точное исправление: явно отвергать `Path::is_absolute()`, префикс диска
  (`^[A-Za-z]:[\\/]`), UNC, `\` и компонент `..`; либо сохранять
  относительный путь внутри `models_dir` с проверкой
  `canonicalize(target).starts_with(canonical_models_dir)`, либо явно
  отвергать `/`. Обновить acceptance под выбранный вариант. Добавить тесты
  `/x.basalt`, `C:/x.basalt`, `sub/x.basalt`, `a/../b.basalt` и коллизию
  двух подпапок.

## Находка 6: 8 ключей схемы с anyOf не представлены в SchemaField и контролах
- Gate: analyze
- Риск: major
- Доказательство:
  - Схема: `image-url-host`, `image-dir`, `script`, `allowed-host`,
    `cors-origin`, `gpu`, `gpu-share` имеют
    `anyOf: [{type: ["string","number"]}, {type: "array", ...}]`; `kv-pool`
    имеет `anyOf: [{const: true}, {type: ["string","integer"]}]`.
  - design.md:335-342: резолвер разворачивает только `$ref`/`allOf`;
    `SchemaField.type` это `boolean|number|string|enum`.
  - proposal.md:74-76: отсутствующий union string/array "задаётся строкой".
    Для `kv-pool` это не покрывает `true`; для `gpu`/`gpu-share` строку
    `"0,1"` docs принимают, но это не зафиксировано в интерфейсе.
- Альтернатива: "все 8 свести к текстовому Input" - accepted только если
  это записать в контракт и acceptance; сейчас design маскирует проблему.
- Статус: open
- Точное исправление: добавить в `SchemaField` явное поле `anyOf` или тип
  `union`, описать контрол для каждого из 8 ключей, зафиксировать `kv-pool`
  как boolean/string/number. Добавить проверку, что все 8 присутствуют в
  панели с рабочим контролом и сохраняются без смены типа.

## Находка 7: redaction логов не знает ключ из extra-args и не покрывает короткий/URL-encoded секрет
- Gate: analyze
- Риск: major
- Доказательство:
  - design.md:288-299: `secrets` пополняется из `launch_config.api_key`,
    то есть только из `basalt_api_key`; значение из
    `--api-key <value>` в extra-args в список секретов не попадает.
  - specs/basalt/spec.md:158-163: redaction перечисляет литеральное
    значение текущего `basalt_api_key` и конструкции `--api-key*`.
  - specs/basalt/spec.md:249-253: сам acceptance использует ключ в
    extra-args; строка лога вида `Using API key: sk-secret123` не содержит
    `--api-key` и не будет замаскирована.
  - lib.rs:172-181: существующий regex; design.md:290: замена
    `replace(secret, ...)` без минимальной длины и без percent-decoding.
- Альтернатива: "extra-args это legacy, пользователь сам виноват" -
  rejected: QA-9 и цель "ключ не в логах" относятся к секрету, а не к
  источнику настройки.
- Статус: open
- Точное исправление: извлекать значения `--api-key`/`--api-key-file` из
  `parse_extra_args` и добавлять в `secrets`; не заменять секреты короче
  разумного порога (например 6 символов) без границ токена; проверять
  percent-encoded и URL-encoded варианты; добавить тесты на строку
  `Using API key: <secret>` и `key=<encoded>`. Ключ из extra-args не
  должен попадать в буфер даже если поле `basalt_api_key` пустое.

## Находка 8: файл api-key один на всех, без блокировки, cleanup не покрывает все выходы
- Gate: analyze
- Риск: major
- Доказательство:
  - design.md:216-224: фиксированный путь
    `<config_dir>/basalt-manager/run/api-key`, без PID/случайного имени и
    без lock.
  - design.md:244-248 и tasks.md:54-61: cleanup только Stop, quit, setup;
    исчерпание supervisor Basalt (lib.rs:343-400, 10 попыток) не указано.
  - lib.rs:410-432: `stop_basalt` забирает child из state до `kill().await`;
    guard `basalt_start_guard` (lib.rs:204-210) в этот момент уже разрешает
    новый Start, поэтому старый и новый процессы могут пересечься, а
    cleanup файла может удалить ключ нового запуска.
  - Cargo.toml: нет `tauri-plugin-single-instance`; два экземпляра
    приложения делят один файл.
- Альтернатива: "фиксированный путь проще" - rejected: цена это гонка
  секрета и удаление чужого файла; для одного процесса можно оставить
  путь, но нужен lock и имя с PID.
- Статус: open
- Точное исправление: имя файла с PID или случайным суффиксом, либо lock
  на каталог; cleanup на всех терминальных путях, включая исчерпание
  supervisor; не удалять файл, пока жив процесс, который его использует;
  на Unix `O_NOFOLLOW`/`O_EXCL`; добавить тест stop/start и второго
  экземпляра.

## Находка 9: Windows-поведение не проверяется, cfg(windows) тесты на Linux не компилируются
- Gate: analyze
- Риск: major
- Доказательство:
  - tasks.md:62-66 (B-8): "Windows-ветка через `cfg(windows)`; минимум:
    пусто -> None"; на Linux CI эта ветка не компилируется.
  - design.md:486-497: Windows-проверки отнесены к ручным; CI
    `.github/workflows/ci.yml:15` и `:55` и `:78` на `ubuntu-latest`,
    `cargo test` на `:104` только Linux.
  - QA-5/QA-7 (proposal.md:116-127) требуют проверки разделителя `;`,
    Windows-путей и argv ssh; живой Windows-ПК недоступен.
- Альтернатива: "проверим на Windows позже" - rejected: это основной
  целевой сценарий (PowerShell-скрипты, nvidia DLL), а не край.
- Статус: open
- Точное исправление: вынести чистые функции с параметром разделителя
  (`build_env_path(configured, separator)`), `ssh_args`, quoting,
  `rfilename` и пути api-key; тестировать оба разделителя на Linux. Для
  `ssh.exe`/known_hosts добавить Windows job или явный manual-gate с
  подписанным чек-листом. Пока этого нет, не заявлять QA-5/QA-7 зелеными.

## Находка 10: скачивание 70..192 ГБ без resume, а Windows-финализация может потерять старый файл
- Gate: analyze
- Риск: major
- Доказательство:
  - design.md:172-177: `.part`/`finalize` сохраняются без изменений.
  - src-tauri/src/lib.rs:1162-1279: при ошибке потока `.part` удаляется,
    продолжения с Range нет.
  - src-tauri/src/lib.rs:1110-1125: на Windows `finalize_download` сначала
    удаляет целевой файл, затем делает rename; при ошибке rename старый
    файл уже потерян, хотя комментарий :1109 обещает "old file kept".
  - HF API: `Qwen3.8-Flash-Next-Basalt` siblings 70..192 ГБ; обрыв на
    таком размере начинает скачивание с нуля.
- Альтернатива: "resume вне scope" - rejected: 192 ГБ и `.part` уже есть в
  коде; отсутствие resume это не мелочь, а основной риск скачивания.
  Если resume сознательно вне scope, это нужно записать в Out of scope и
  не называть `.part` атомарной гарантией.
- Статус: open
- Точное исправление: сохранять `.part` при сетевой ошибке и продолжать
  через HTTP Range (проверять ETag/Content-Length); либо явно объявить
  отсутствие resume. Для Windows: rename старого файла в `.old`, затем
  rename нового, при ошибке восстановить `.old`; тест с существующим
  файлом и падающим rename. Тест на повторное скачивание после обрыва.

## Находка 11: ssh stdin не null, хотя spec это утверждает; задача этого не требует
- Gate: analyze
- Риск: major
- Доказательство:
  - design.md:261-263: "stdio (stdin/null, stderr piped)" названо уже
    совпадающим.
  - specs/ssh-tunnel/spec.md:19-20: "Stdio: stdin null, stdout и stderr
    piped".
  - src-tauri/src/lib.rs:552-568: `.stdin(...)` не вызывается; по
    умолчанию stdin наследуется.
  - tasks.md:72-77 (B-10): меняет `ssh_args` и `--`, stdin не упоминает.
- Альтернатива: "GUI-приложение все равно без stdin" - rejected: контракт
  spec неверен, а ssh может читать родительский stdin; это надо либо
  исправить, либо убрать из spec.
- Статус: open
- Точное исправление: добавить `.stdin(std::process::Stdio::null())` в
  `spawn_ssh` (и в supervisor, если спавн отдельный) и тест через
  stub-`ssh`, который читает stdin и должен получить EOF. Либо убрать
  "stdin null" из REQ-tunnel-004.

## Находка 12: family_key не снимает реальные UD-IQ суффиксы, а бейдж после скачивания не появится
- Gate: analyze
- Риск: major
- Доказательство:
  - HF siblings `jesdga/Qwen3.8-Flash-Next-Basalt` (2026-12-14):
    `Qwen3.8-FN-NVFP4-DQ6_K.basalt`, `Qwen3.8-FN-UD-IQ1_M.basalt`,
    `Qwen3.8-FN-UD-IQ2_XS.basalt`, `Qwen3.8-FN-UD-IQ3_XXS.basalt`,
    `Qwen3.8-FN-UD-IQ4_XS.basalt`, `Qwen3.8-FN-UD-Q4_K_XL.basalt` и др.
  - design.md:139-143: добавляет `UD-Q...`, но не `UD-IQ...`; фактический
    `UD-IQ1_M` останется в family key.
  - design.md:156-159 уже признаёт, что `FN` не совпадает с
    `Flash-Next`; после скачивания из `jesdga/Qwen3.8-Flash-Next-Basalt`
    локальный `Qwen3.8-FN-Q8_0` не получит ни exact, ни family badge.
  - specs/basalt/spec.md:75-78 и 82-85: badge "Скачано" должен быть
    справочным, но пользователь ожидает его после скачивания.
- Альтернатива: "badge это эвристика, пропуск допустим" - rejected для
  сценария "только что скачал из этого репозитория": можно сохранить
  `model_id`/`rfilename` рядом с файлом и дать точное совпадение.
- Статус: open
- Точное исправление: добавить `UD-IQ[0-9].*` (и другие реальные
  варианты) в quant-regex; при скачивании сохранять связь
  `rfilename -> model_id` (маленький sidecar или запись в config.json) и
  использовать ее для exact badge; добавить тест на фактический список
  siblings.

## Находка 13: setAtPath не создает массив models, а type-guard отвергает пустой массив
- Gate: analyze
- Риск: major
- Доказательство:
  - src/App.tsx:169-180: при отсутствующем `models` и пути
    `models[0].model` создается объект `{0: {...}}`, а не массив; JSON
    получит `"0"`, схема требует массив.
  - design.md:385-393: "создать `{}` или `[]` по следующему сегменту";
    это изменение интерфейса `setAtPath`, но точный контракт не заморожен.
  - lib.rs:1615-1651: `check_types` для массивов требует одинаковую длину;
    если `models` уже пустой массив, добавление `models[0]` отклоняется.
  - Схема: `models` обязателен, `minItems: 1`; конфиг без `models` уже
    невалиден для Basalt.
- Альтернатива: "просто создать models[0]" - rejected: текущий код создаст
  объект, type-guard отклонит пустой массив, acceptance T-6 не пройдет.
- Статус: open
- Точное исправление: в `setAtPath` создавать массив, если следующий
  сегмент число; для `models` разрешить добавление первого элемента при
  пустом массиве (или отказывать с понятной ошибкой "моделей нет, файл
  невалиден"); тест на отсутствующий `models`, пустой массив и успешную
  запись `models[0].model`.

## Находка 14: выбор файла при скачивании не защищен от устаревшего ответа
- Gate: analyze
- Риск: major
- Доказательство:
  - design.md:178-185: `handleDownload` вызывает `list_model_files` и
    раскрывает панель; состояние панели и его связь с `ModelRow` не
    описаны.
  - tasks.md:126-131 (F-7): тот же сценарий без request id.
  - src/App.tsx:722-760: один `busyDownloadId`; src/App.tsx:1758-1806:
    `ModelRow` не имеет своего состояния. Два быстрых клика по разным
    строкам или повторный клик может открыть панель для устаревшего
    запроса.
- Альтернатива: "busyDownloadId блокирует все" - rejected: это одна
  строка; второй клик перезаписывает id, первый ответ приходит позже.
- Статус: open
- Точное исправление: хранить `{modelId, requestId}` для панели выбора;
  игнорировать ответ, если requestId не совпадает; блокировать повторный
  клик по той же строке и уметь закрыть панель. Тест: два клика подряд,
  список файлов открывается только для последнего.

## Находка 15: 1:1 паритет со скриптами заявлен, но сами скрипты в change отсутствуют
- Gate: analyze
- Риск: major
- Доказательство:
  - proposal.md:4-6, design.md:187, specs/ssh-tunnel/spec.md:10-13:
    заявлен точный паритет `start-basalt.ps1` и `tunnel-to-vps.ps1`.
  - В репозитории нет `.ps1` (поиск по проекту, кроме `node_modules`);
    change не содержит вложений, sha или дословного текста скриптов.
  - QA-7 (proposal.md:121-127) и acceptance ssh-tunnel:53-59 проверяют
    argv, но сверить его не с чем, кроме текста самого change.
- Альтернатива: "владелец помнит скрипты" - rejected: gate обязан иметь
  воспроизводимое доказательство, иначе "1:1" это лозунг.
- Статус: open
- Точное исправление: приложить оба скрипта (или их sha256 и дословный
  argv) к change, добавить fixture-тест точного argv и отдельный тест
  для `start-basalt.ps1`. Если скрипты недоступны, понизить claim до
  "совпадает с текущим кодом + docs" и отметить непроверенное.

## Находка 16: isSecretKey маскирует 11 несекретных ключей схемы
- Gate: analyze
- Риск: minor
- Доказательство:
  - src/App.tsx:204-206: regex `api[-_]?key|token|secret|password` по
    последнему сегменту.
  - Схема: под regex попадают `tokenizer`, `tokens`, `tokens-file`,
    `fit-max-tokens`, `video-max-tokens`, `turn-token`, `tail-role-token`,
    `reasoning-budget-tokens`, `thinking-loop-tokens`,
    `conversation-cache-min-tokens`, `conversation-cache-disk-min-tokens`.
  - design.md:398-402 сохраняет `isSecretKey` для панели конфига.
- Альтернатива: "пользователь нажмет Показать" - rejected: 11 полей,
  включая путь `tokenizer`, выглядят как секреты и блокируют ввод.
- Статус: open
- Точное исправление: заменить regex на явный список секретных ключей
  (по схеме секретов в ней нет; `api-key` CLI-only вообще не ключ файла)
  или на аннотацию в схеме. Добавить тест, что `tokenizer` и
  `tokens-file` не маскируются.

## Находка 17: версия схемы новее не обнаруживается, существующий version не readonly
- Gate: analyze
- Риск: minor
- Доказательство:
  - design.md:356-370 и specs/basalt/spec.md:172-184 описывают const
    `version` = 2 и readonly.
  - src/App.tsx:1546-1602: существующие leaves рендерятся по типу JSON;
    существующий `version` попадет в числовой Input, а не в readonly.
  - Схема: `version` имеет только `const: 2`; runtime-проверки версии и
    предупреждения "файл новее вендоренной схемы" нет.
- Альтернатива: "version 3 маловероятна" - rejected: вендоринг схемы уже
  признает риск изменения; без проверки панель ложно обещает "все ключи".
- Статус: open
- Точное исправление: если `version` присутствует и не 2, показывать
  предупреждение и не разрешать Save без подтверждения; применить
  schema-тип к существующим листьям, чтобы const был readonly. Добавить
  тест на `version: 3`.

## Находка 18: CLI-only server.api-key/server.config невалидны в файле, но показаны как настройки
- Gate: analyze
- Риск: minor
- Доказательство:
  - Внешняя схема: top-level `additionalProperties: false`,
    `server.additionalProperties: false`; `models.items` и `engine` имеют
    `unevaluatedProperties: false`.
  - docs index.md:41: "api-key cannot be in a file"; index.md:78-79:
    api-key/api-key-file только command line.
  - src/App.tsx:198: `CLI_ONLY_KEYS` содержит `server.api-key` и
    `server.config`; design.md:371-373 предлагает оставить их
    "только CLI" как unknown raw.
- Альтернатива: "сохранить как unknown" - accepted для сохранения данных,
  но rejected как UI-подпись: файл с ними Basalt отвергнет.
- Статус: open
- Точное исправление: не показывать `server.api-key`/`server.config` как
  валидные настройки; при наличии unknown-ключей показывать
  предупреждение "Basalt отвергнет неизвестные ключи". Не пытаться
  "исправить" их удалением без отдельного решения по type-guard.
  
## Находка 19: restart_delay_secs = 0 дает плотный цикл респавна
- Gate: analyze
- Риск: minor
- Доказательство:
  - design.md:81-82 и specs/ssh-tunnel/spec.md:27-30: диапазон 0..3600,
    default 10; 0 разрешен.
  - design.md:269-275: пауза равна `restart_delay_secs`; при 0 и
    `restart_max_attempts = 0` цикл "spawn, exit, spawn" без задержки.
- Альтернатива: "0 это осознанный выбор" - accepted только если добавить
  предупреждение и защиту; сейчас это способ повесить CPU.
- Статус: open
- Точное исправление: минимальное значение 1 секунда или явное
  предупреждение и ограничение частоты; тест на 0.

## Находка 20: старые локальные .gguf исчезают из UI без миграционного сообщения
- Gate: analyze
- Риск: minor
- Доказательство:
  - specs/basalt/spec.md:14-17 и 195-203: `.gguf` теперь игнорируется.
  - src-tauri/src/lib.rs:1292-1333: скан вернет только `.basalt`; старые
    файлы в `models_dir` перестанут отображаться.
  - design.md:146-149: меняются только тексты; предупреждения о старых
    файлах или о `selected_model`, указывающем на `.gguf`, нет.
- Альтернатива: "Basalt не умеет .gguf, значит файлы мусор" - accepted для
  скана, rejected для UX: пользователь видит пустой список и не понимает,
  куда делись модели.
- Статус: open
- Точное исправление: одноразовое сообщение "старые .gguf не отображаются,
  перекачайте .basalt" или строка в empty state; не терять
  `selected_model` молча.

## Что не проверено
- Живой Basalt и `ssh` на Windows не запускались.
- `cargo test`/`npm run build` не запускались: change не реализован.
- Внешняя схема и HF API прочитаны 2026-12-14; если Basalt изменится,
  counts и имена файлов надо перепроверить.
- Точный текст `start-basalt.ps1` и `tunnel-to-vps.ps1` в change
  отсутствует.

## Итого: rework

Блокеры (critical): 5.
Мажоры: 10.
Миноры: 5.
