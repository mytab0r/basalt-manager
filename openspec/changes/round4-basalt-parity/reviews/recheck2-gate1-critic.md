# Recheck 2 Gate #1 (analyze): round4-basalt-parity

Вердикт: FAIL

Проверено: `proposal.md`, `design.md`, `tasks.md`, `specs/basalt/spec.md`,
`specs/ssh-tunnel/spec.md`, `reference/README.md`, канонические спеки
`openspec/specs/{basalt,ssh-tunnel}/spec.md`, код `src-tauri/src/lib.rs`,
`src/App.tsx`, схема `/tmp/basalt_docs_check/basalt_config.schema.json`
(sha256 `918f75c04c4b34e5d9c2306328db52c19a825fdaa6170cdd76a618ae6641863f`).
Код change не реализован, `cargo test` не запускался.

## Статус находок gate1-critic.md

| # | Риск | Статус | Где закрыто / что осталось |
|---|---|---|---|
| 1 | critical | resolved | `design.md:61-70,346-360`, `specs/ssh-tunnel/spec.md:34-44`: серия сбрасывается в 0, короткая/spawn error = +1, max=3 -> failed после 3-й, 4-го spawn нет, тесты в `tasks.md:72-80,151-164`. |
| 2 | critical | resolved | `design.md:71-73`, `specs/basalt/spec.md:56-60,195-199`, `proposal.md:161-169`: 208 имён, 370 путей, раскладка 1/43/162/164, формула 206+164*N при N>=1. Остаточная двусмысленность счётчиков enum/anyOf вынесена в находку 13. |
| 3 | critical | resolved | `design.md:79-85,272-294,324-332`, `specs/basalt/spec.md:52-55,143-171`, `tasks.md:50-58,108-126`: effective config, панель по effective config, подсказка Server, отказ `--model`/`--alias`. |
| 4 | critical | open | `design.md:90-95,280-288`, `specs/basalt/spec.md:147-153`: ручные флаги при непустом поле вырезаются, но краевые формы не определены, см. находку 16. |
| 5 | critical | open | `design.md:96-102`, `specs/basalt/spec.md:110-118`: `/x`, `C:/x`, `\\x`, `\`, `..`, control и коллизия закрыты; `C:x.basalt` и allowlist/percent-encoding не закрыты, см. находку 17. |
| 6 | major | open | `design.md:76-78,406-407,436-448`, `specs/basalt/spec.md:66-69,196-203`: enum/const/anyOf 8 описаны, но 259 multi-type путей и 2 array-пути без контрола, см. находку 13. |
| 7 | major | open | `design.md:109-115,376-384`, `specs/basalt/spec.md:179-185`: extra args и порог >=6 закрыты; percent-encoded вариант не маскируется, см. находку 18. |
| 8 | major | open | `design.md:103-108,297-306`, `specs/basalt/spec.md:165-169,293-302`: per-PID и cleanup есть; stale >24ч удаляет живой файл второго экземпляра, запись config.json не атомарна по правам, см. находку 19. |
| 9 | major | open | `design.md:116-120,470-476`, `proposal.md:187-191`: чистые функции и отказ от cfg(windows)-тестов есть; `build_env_path` всё ещё через `join_paths`, противоречие возврата, Windows only "компиляция" без job, см. находку 20. |
| 10 | major | open | `design.md:121-126,527-529`, `specs/basalt/spec.md:117-123,348-351`: no-resume и `.old.<nanos>` описаны; теста падающего rename и crash-восстановления `.old` нет, см. находку 21. |
| 11 | major | resolved | `design.md:341-343`, `specs/ssh-tunnel/spec.md:15-16`, `tasks.md:75`: stdin null, stdout/stderr piped. |
| 12 | major | open | `design.md:127-131`, `specs/basalt/spec.md:90-98`: `UD-IQ` и no badge для FN есть, но `Q\d+(_K)?` не снимает `Q8_0`, см. находку 14. |
| 13 | major | resolved | `design.md:132-135,449-454`, `specs/basalt/spec.md:325-328`, `tasks.md:93-96`: `setAtPath` создаёт `[]`/`[{}]`, `check_types` разрешает append. Остаток валидации новых элементов вынесен в находку 22. |
| 14 | major | resolved | `design.md:124-126,260-267`, `specs/basalt/spec.md:106-109,229-233`, `tasks.md:131-137`: picker `{modelId, requestSeq}`, radiogroup, stale guard. |
| 15 | major | resolved | `reference/README.md:1-41`: точный argv обоих скриптов и ограничение (`.ps1` не в репо, живой Windows-прогон не выполнен). |
| 16 | minor | resolved | `design.md:138-139,455-457`, `specs/basalt/spec.md:71-73`: `isSecretKey` по точному имени. |
| 17 | minor | resolved | `design.md:461-464`, `specs/basalt/spec.md:69-70,330-333`, `tasks.md:112`: version const readonly, предупреждение и подтверждение Save. |
| 18 | minor | resolved | `design.md:141-142,457-460`, `specs/basalt/spec.md:73-75,335-339`, `tasks.md:112-113`: CLI-only не в absent, подпись и предупреждение. |
| 19 | minor | resolved | `design.md:65-67,361-362`, `specs/ssh-tunnel/spec.md:26-28,89-92`, `tasks.md:72-74`: delay 1..3600, 0 - ошибка. |
| 20 | minor | resolved | `design.md:240-244`, `specs/basalt/spec.md:28-32`: empty state про `.gguf`, `selected_model` не очищается. |

## Статус новых находок recheck-gate1-critic.md

| # | Риск | Статус | Где закрыто / что осталось |
|---|---|---|---|
| 1 | critical | open | tasks в основном синхронизированы (`LaunchPreview`, B-7, B-9, B-11, F-8, F-9, F-11, T-5), но остались B-2 regex, B-8 возврат/`None`, B-9 stale PID, отсутствие multi-type/array и percent-encoded, см. находки 13,14,18,19,20. |
| 2 | major | open | `design.md:279,286-288`, `tasks.md:52`, `specs/basalt/spec.md:156-160`: ведущий `serve` удаляется всегда, добавляется только при effective config или ключе; legacy теряет `serve`, см. находку 15. |
| 3 | major | open | `design.md:436-448`, `specs/basalt/spec.md:66-69,191-203`: контролов для 259 multi-type и 2 array путей нет, см. находку 13. |
| 4 | major | open | `design.md:127-128`, `specs/basalt/spec.md:91-93`, `tasks.md:27-30`: regex `Q\d+(_K)?`, см. находку 14. |
| 5 | major | resolved | `design.md:61-70,346-360`, `specs/ssh-tunnel/spec.md:34-44`: сброс серии в 0, `attempts >= max`, acceptance max=3 согласован. |
| 6 | major | open | `design.md:280-285,289-292`, `specs/basalt/spec.md:149-152,162-165`, `tasks.md:53-55`: хвостовой `--api-key`, следующий токен с `-`, `--model=`/`--alias=` не оговорены, см. находку 16. |
| 7 | major | open | `design.md:96-102,181`, `specs/basalt/spec.md:110-118`: allowlist и percent-encoding URL не заданы, `C:x.basalt` не отвергается явно, см. находку 17. |
| 8 | major | open | `design.md:382-384`, `specs/basalt/spec.md:179-185`, `tasks.md:88-90`: поток секрета и `save_settings` закрыты; percent-encoding не маскируется, см. находку 18. |
| 9 | major | open | `design.md:103-108,301-306`, `specs/basalt/spec.md:165-169,295-302`: stale cleanup по mtime 24ч без проверки PID противоречит "второй экземпляр не трогает чужой файл"; chmod после записи; см. находку 19. |
| 10 | major | open | `design.md:185-186,307-311,516-517`, `tasks.md:59-62`, `design.md:470-476`: `build_env_path` собирает `join_paths`, возврат `Result<OsString,String>` против "empty -> None", Windows job не добавлен, см. находку 20. |
| 11 | minor | open | `design.md:503-532`, `tasks.md:44-49,170-171`: нет seam/теста падающего rename и восстановления `.old` после сбоя между rename, см. находку 21. |
| 12 | minor | open | `design.md:451-454`, `specs/basalt/spec.md:325-328`, `tasks.md:93-96`: append проверяет новые элементы "по типу нового значения", форма элемента `models` не валидируется, см. находку 22. |
| 13 | minor | open | `design.md:349-351`, `specs/ssh-tunnel/spec.md:41-42,89-92`, `tasks.md:72-77`: нечисловой/отрицательный/дробный hand-edited delay/max явно не описан как Err, acceptance только 0/4000/1001, см. находку 23. |

## Статус находок gate1-tester.md и recheck-gate1-tester.md

| ID | Статус | Комментарий |
|---|---|---|
| B-1 | resolved | `tunnel_next_attempt` сброс 0, supervisor-тесты в `design.md:520-523`, `tasks.md:72-79,163-164`. |
| B-2 | resolved | round3 архивирован, канон 001..016, REQ-003 в MODIFIED. |
| B-3 | open | Числа/резолвер закрыты; multi-type и array контролы и двусмысленные счётчики enum/anyOf остались, находка 13. |
| M-1 | resolved | Один алгоритм argv в `design.md:286-288`, `specs/basalt/spec.md:156-160`; legacy serve вынесен в находку 15. |
| M-2 | resolved | Append решение и тесты есть (`design.md:132-135,451-454`); остаток валидации в находке 22. |
| M-3 | resolved | `design.md:328-332`, `specs/basalt/spec.md:52-55,261-265`, `tasks.md:108-110`. |
| M-4 | open | Отказ и подсказка есть, но `--model=...`/`--alias=...` не упомянуты, находка 16. |
| M-5 | open | 0600/0700 в design/spec/acceptance есть; атомарность прав и SPEC REQ-019(ж) без 0700, находка 19. |
| M-6 | open | Правило owner/name есть; allowlist/percent-encoding/C:x.basalt открыты, находка 17. |
| M-7 | open | Чистые хелперы названы; `build_env_path`/`join_paths` и возврат противоречат, находка 20. |
| M-8 | open | Acceptance и примеры есть; regex Q8_0 не закрыт, находка 14. |
| M-9 | open | Per-PID/cleanup в spec/tasks есть; stale 24ч и атомарность прав открыты, находка 19. |
| M-10 | resolved | `design.md:385-396,415-433,470-476`, `tasks.md:138-140`: buffer-only, region/aria-live, порядок схемы, 30 RU_HINTS. |
| N-1 | open | `design.md:57` исправлен, но `specs/basalt/spec.md:11,207` цитирует канон неверно (`:25-38` вместо 25-41; `.gguf` примеры не 104-110, а 419+), находка 25. |
| N-2 | resolved | F-2 ссылается на F-11, F-12 существует, `tasks.md:106-107,144-147`. |
| N-3 | resolved | `design.md:363-364`, `specs/ssh-tunnel/spec.md:51-53,94-96`, `tasks.md:128-130`. |
| N-4 | resolved | delay 1..3600, 0 ошибка в spec/design/tasks. |
| N-5 | resolved | `proposal.md:98-99`, `specs/basalt/spec.md:77-78`: `//` вне scope. |
| N-6 | resolved | >=6 литерал, короткий не трогается, `design.md:109-115,378-379`, `tasks.md:84`. |
| N-7 | resolved | `specs/basalt/spec.md:42-43`, `proposal.md:136-142`: значение ключа, path может быть виден. |
| N-8 | open | Валидация в parse_tunnel_launch заявлена; нечисловые формы и тесты не зафиксированы, находка 23. |
| N-9 | open | size-less 0/Err решения есть, но тест ошибок сети оставлен открытым вопросом, находка 24. |
| N-10 | resolved | `design.md:112-113,383-384`, `specs/basalt/spec.md:183-184`, `tasks.md:88-90`. |
| N-11 | resolved | `design.md:145-146,260-265`, `tasks.md:132-137`. |
| N-12 | open | UI-проверки всё ещё без конкретного harness/команд и маппинга QA, находка 26. |
| NEW-M-1 | open | Основная синхронизация выполнена; остатки перечислены в находках 13,14,18,19,20. |
| NEW-M-2 | resolved | Сброс в 0, acceptance согласован. |
| NEW-M-3 | open | Legacy serve теряется, находка 15. |
| NEW-M-4 | open | Q8_0 не снимается, находка 14. |
| NEW-N-1 | open | Enum 15 путей/9 имён, anyOf 11/8, multi-type 259 путей, array 2 пути; дизайн не фиксирует, что считает скрипт, находка 13. |
| NEW-N-2 | open | Возврат `build_env_path`: `Result<OsString,String>` против "empty -> None", находка 20. |
| NEW-N-3 | open | Формула 370/206+164N исправлена; 0700 в REQ-019(ж) всё ещё только в acceptance, находка 19. |
| NEW-N-4 | resolved | `tasks.md:182-184`, `proposal.md:21-22`: D-3 фиксирует архив round3 и порядок. |
| NEW-N-5 | open | `design.md:46-48` всё ещё `-IQ1_S` без `-UD-`, находка 25. |

## Новые находки

## Находка 15: legacy `serve` теряется при пустом effective config и пустом ключе
- Gate: analyze
- Риск: major
- Доказательство: `design.md:279` удаляет ведущий `serve` безусловно; `design.md:286-288` и `specs/basalt/spec.md:156-160` добавляют `serve` только если effective config или `want_key`. Legacy `basalt_extra_args="serve --port 8080"` при пустых полях даёт `--port 8080`. `tasks.md:52` повторяет `extra_without_leading_serve`. Текущий `lib.rs:1441-1457` передаёт extra args как есть.
- Альтернатива: "пользователи пишут без serve" - rejected: legacy-путь не меняется по REQ-basalt-003, ломается существующий запуск.
- Статус: open
- Исправление: сохранять `had_leading_serve`; если `effective_config` и `want_key` ложны, возвращать `serve` первым токеном. Добавить тест legacy `serve --port 8080` и тест `serve --config ...` без дубля.

## Находка 16: strip ручных флагов не определён на краевых формах и пропускает `--model=`
- Gate: analyze
- Риск: major
- Доказательство: `design.md:280-285` и `specs/basalt/spec.md:149-152` говорят "вырезать ... и их значения (для двухтокенных форм)"; не сказано, что делать с хвостовым `--api-key`/`--api-key-file` без значения и со следующим токеном, начинающимся с `-` (`--api-key --port 8080`): наивное снятие двух токенов съест `--port`. Не зафиксировано, что `secrets` и preview берут значение тем же токенизатором (`--api-key "my key"` -> один токен). Проверка `--model`/`--alias` (`design.md:289-292`, `specs/basalt/spec.md:162-165`) не ловит формы `--model=...`/`--alias=...`.
- Альтернатива: "мусор в extra args не встретится" - rejected: это граница argv и секрета, съеденный чужой флаг меняет запуск.
- Статус: open
- Исправление: описать точный разбор токенов для всех флагов: хвостовой флаг снять без значения; если следующий токен начинается с `-`, считать опцию без значения и не съедать флаг; ловить `=`-формы `--api-key`, `--api-key-file`, `--config`, `--model`, `--alias`; добавить тесты в `launch_config_dedupes_manual_flags` и `model_alias_rejected`.

## Находка 17: allowlist `model_id`/`rfilename` и percent-encoding URL не заданы
- Gate: analyze
- Риск: major
- Доказательство: `design.md:96-102` и `specs/basalt/spec.md:110-118,126-128` перечисляют примеры, а не allowlist. `C:x.basalt` (drive-relative Windows) не отвергается явно; `model_id` не запрещает пробел, `%`, `:`, `\`, ведущую точку; URL собирается из `model_id` без percent-encoding каждого сегмента (текущая `model_files_url` в `lib.rs:1128-1131` вставляет сырой `model_id`; `encode_rfilename` в `lib.rs:1154-1156` кодирует только rfilename). `proposal.md:124-128` и `tasks.md:39-43` не содержат deny/allowlist для этих форм.
- Альтернатива: "HF не пришлёт странное" - rejected: команды вызываются из frontend и до сети; граница доверия должна быть полной.
- Статус: open
- Исправление: ввести regex-allowlist: `model_id` = `[A-Za-z0-9][A-Za-z0-9._-]*/[A-Za-z0-9][A-Za-z0-9._-]*` без `..`; `rfilename` дополнительно отвергать `^[A-Za-z]:`, ведущий `/`/`\`, пустые сегменты, `.`/`..`; percent-encode каждый сегмент после валидации. Добавить тесты `C:x.basalt`, `C:/x.basalt`, `/a`, `a/`, `a//b`, `a\b`, `a b/c`, `%2e%2e`.

## Находка 18: redaction не покрывает percent-encoded/URL-encoded секрет
- Gate: analyze
- Риск: major
- Доказательство: `design.md:109-115,376-384`, `specs/basalt/spec.md:179-185`, `tasks.md:83-90`: маскируется литерал >=6, конструкции `--api-key*` и значение ручного `--api-key`; percent-encoded и `+`-encoded варианты не названы. Поток секрета теперь закрыт: `current_secret` обновляется в `save_settings` и перед spawn/restart.
- Альтернатива: "секрет не попадает в URL" - rejected: ручной legacy `--api-key` при пустом поле остаётся, его значение может попасть в лог в URL/JSON.
- Статус: open
- Исправление: добавить в redaction варианты `urlencoding::encode(secret)` и form-encoded (`+` вместо `%20`) с порогом >=6; тест на строку `key=<encoded>` и `Using API key: <secret>`.

## Находка 19: stale cleanup >24ч удаляет живой файл второго экземпляра; права config.json/каталогов не атомарны
- Gate: analyze
- Риск: major
- Доказательство: `design.md:103-108,297-303` и `specs/basalt/spec.md:165-169,295-302`: имя `api-key.<pid>`, cleanup Stop/spawn error/exhaustion/quit, но setup удаляет `api-key.*` старше 24ч без проверки живого PID. Acceptance `specs/basalt/spec.md:297-298` требует "второй экземпляр не трогает чужой файл"; при работе второго экземпляра >24ч его файл будет удалён, и следующий restart Basalt потеряет ключ. `design.md:304-306`, `specs/basalt/spec.md:300-302`: `save_config` делает `set_permissions(0o600)` после записи, окно 0644 и fail-open при ошибке `set_permissions`; `write_api_key_file` (`design.md:298-300`) не атомарен и не использует `O_NOFOLLOW`/`create_new`. `specs/basalt/spec.md:166-169` REQ-019(ж) не содержит "каталог config 0700", оно только в acceptance `:302`. `tasks.md:63-67` не содержит PID-проверки stale и атомарной записи.
- Альтернатива: "24ч достаточно" - rejected: это live-процесс; "chmod после write" - rejected: окно доступа и молчаливый fail-open.
- Статус: open
- Исправление: stale cleanup удалять только если PID не жив (Unix `kill(pid,0)`, Windows проверка процесса) и старше порога; запись ключа и config.json через временный файл с 0600 до rename, ошибку прав считать ошибкой записи; для существующего каталога `basalt-manager`/`run` выставлять 0700; перенести 0700 в тело REQ-019(ж) и tasks B-9.

## Находка 20: `build_env_path` использует платформенный `join_paths`, тип возврата противоречит; Windows-компиляция не обеспечена
- Gate: analyze
- Риск: major
- Доказательство: `design.md:185-186` объявляет `build_env_path(...) -> Result<OsString, String>`; `design.md:516-517` требует "empty -> None"; `tasks.md:59-62` не фиксирует тип. `design.md:309-310` говорит "собирает configured + inherited ... `join_paths`": `std::env::join_paths` на Linux всегда `:`, тест Windows `;` на Linux не проверит склейку. `design.md:307-308` оставляет незавершённый текст `std::path::MAIN_SEPARATOR? нет, разделитель ОС`. `proposal.md:187-191` QA-14 говорит "только компиляция", но `design.md:119-120,475-476` говорит "Windows build job (если есть)", а CI Linux-only и задачи на Windows job нет.
- Альтернатива: "тестировать только split" - rejected: склейка, пустые сегменты и порядок configured+inherited часть QA-5/QA-14.
- Статус: open
- Исправление: собирать `OsString` вручную по переданному `separator` (или возвращать `String` с явным разделителем); зафиксировать один тип возврата (`Result<Option<OsString>, String>` или `Result<OsString, String>` с особым случаем пусто) во всех местах; убрать `?`-текст; либо добавить Windows `cargo check` job, либо убрать "компиляция" из QA-14 и записать, что Windows-код не компилируется в CI.

## Находка 21: `finalize_download` не имеет seam/теста для падающего rename и восстановления `.old`
- Gate: analyze
- Риск: minor
- Доказательство: `design.md:121-126` и `specs/basalt/spec.md:120-122,348-351` задают `.old.<nanos>` и восстановление; `tasks.md:44-49` требует только "восстановление `.old` при ошибке", `design.md:527-529` не называет тест с инъекцией ошибки rename и не описывает восстановление `.old` при следующем старте после сбоя между rename. `tasks.md:170-171` T-8 упоминает recovery, но без seam. `finalize_download` в `lib.rs:1110-1125` не параметризует rename.
- Альтернатива: "acceptance покрывает" - rejected: acceptance проверяет обрыв скачивания, а не падение второго rename и crash между rename.
- Статус: open
- Исправление: выделить чистый helper с инъекцией rename (или принимать fn-указатель) и добавить unit-тест: существующий dest, первый rename ok, второй Err, dest восстановлен из `.old`; описать восстановление/ручной recovery `.old` при следующем скане/скачивании.

## Находка 22: append в `check_types` не валидирует форму новых элементов
- Gate: analyze
- Риск: minor
- Доказательство: `design.md:451-454` и `specs/basalt/spec.md:325-328` разрешают `b.len() >= a.len()` и говорят "новые индексы проверяются по типу нового значения"; при `models: []` ожидаемый тип нового элемента неизвестен, и append строки/объекта без `model` пройдёт. Схема: `models.items` object, `required: ["model"]`, `unevaluatedProperties: false`.
- Альтернатива: "frontend не пришлёт" - rejected: `write_basalt_config` это trust boundary, type-guard уже существует.
- Статус: open
- Исправление: зафиксировать: для `models` appended элемент обязан быть object с непустой строкой `model` (по типу поля `model`; допустить string/number по схеме, если контрол это поддерживает) и допустимыми ключами; для прочих массивов новый элемент обязан совпадать по типу с существующими (если есть) или быть object/array по структуре исходного; иначе Err. Тесты на append строки в `models` и смену типа существующего элемента.

## Находка 23: hand-edited нечисловой delay/max не описан как Err и не покрыт тестом
- Gate: analyze
- Риск: minor
- Доказательство: `specs/ssh-tunnel/spec.md:41-42,89-92` требует "hand-edited config не подменяется молча дефолтом"; `design.md:349-351` говорит "читает дефолты 10/0 и валидирует диапазоны"; `tasks.md:72-77` только "валидирует диапазоны". Не сказано, что при присутствии ключа со строкой `"abc"`, `null`, отрицательным или дробным числом `parse_tunnel_launch` возвращает Err; acceptance `:89-92` покрывает только 0/4000/1001.
- Альтернатива: "у нас только свои сохранённые поля" - rejected: spec явно упоминает hand-edited config.
- Статус: open
- Исправление: в design/spec/tasks записать: если ключ присутствует, требовать JSON integer в диапазоне, иначе Err; дефолт только при отсутствии ключа. Тесты `"abc"`, `-1`, `1.5`, `null`.

## Находка 24: тест ошибок сети/non-2xx/parse не обеспечен seam
- Gate: analyze
- Риск: minor
- Доказательство: `specs/basalt/spec.md:138-141`, `proposal.md:116-119` требуют Err на network/non-2xx/parse; `design.md:530-531` оставляет открытый вопрос "network commands return Err on non-2xx/parse via mocked URL? Test URL builders and filter pure; no network in cargo tests"; `tasks.md:31-34` только "Тест URL".
- Альтернатива: "проверим руками" - rejected: это регрессионная ветка, которую легко тихо вернуть к пустому каталогу.
- Статус: open
- Исправление: назвать чистую функцию разбора ответа (`catalog_from_response(status, body)`/аналог) и тест на 500, невалидный JSON и обрыв, либо явно записать network-тест как ручной с отдельным чек-листом (не считать его unit-тестом).

## Находка 25: неточные цитаты канона и имена siblings в baseline
- Gate: analyze
- Риск: minor
- Доказательство: `specs/basalt/spec.md:11` "заменяет канон :25-38", но REQ-003 занимает `openspec/specs/basalt/spec.md:25-41`; `:207` ссылается на `.gguf` примеры как `:104-110`, а они на `:419,426,432-460`, `:104-110` это REQ-009; `:103` "канон :249-264", REQ-016 заканчивается на `:259`. `design.md:46-48` пишет `...-UD-IQ1_M`, далее `-IQ1_S` без `-UD-`. `specs/basalt/spec.md:5` не включает MODIFIED REQ-basalt-002, хотя подсказка про `--model` в каноне `:16-24` меняется через REQ-003/019.
- Альтернатива: "ссылки не важны" - rejected: analyze-gate сверяет дельту с каноном по этим строкам.
- Статус: open
- Исправление: обновить диапазоны и имена siblings; добавить REQ-basalt-002 в MODIFIED или явно отметить, что его подсказка переопределена REQ-003/019.

## Находка 26: QA-1 `grep gguf` противоречит обязательному тексту про `.gguf` в UI
- Gate: analyze
- Риск: major
- Доказательство: `proposal.md:111-115` и `tasks.md:144-147` требуют `grep -rni "gguf" src/ src-tauri/src/lib.rs` пустым, кроме теста; при этом `specs/basalt/spec.md:28-32,131-133`, `proposal.md:114-115` и `design.md:240-244` требуют UI-строку "Старые .gguf игнорируются, Basalt использует .basalt" в empty state (файл `src/App.tsx`, текущие строки `:1151,:1404`). Команда QA-1 гарантированно найдёт эту строку.
- Альтернатива: "пусть grep исключает App.tsx" - rejected: это не записано, гейт будет либо красным, либо его проигнорируют.
- Статус: open
- Исправление: разрешить в QA-1 и F-12 ровно две строки уведомления про старые `.gguf` (empty state и, если нужен, tooltip) или проверять отсутствие `.gguf` как формата модели, а не пустой grep; синхронизировать tasks F-12.

## Находка 27: UI-проверки без конкретного harness и маппинга QA
- Gate: analyze
- Риск: minor
- Доказательство: `tasks.md:108-114` F-3 "Проверка: npm run build + UI-сценарий"; `tasks.md:144-147` F-12 "UI-гейт: build + скриншоты 375/768/1280, клавиатура, состояния; маппинг QA-1..15"; `tasks.md:169` T-7 смешивает unit и UI. `design.md:538-540` общая строка без команд/имен harness-файлов.
- Альтернатива: "tester разберётся" - rejected: N-12 требовал конкретных команд или scriptable проверок.
- Статус: open
- Исправление: указать конкретный harness/команды и соответствие QA-1..QA-15, как в проектных UI-гейтах; отделить ручные шаги от unit/script.

## Итого: rework

Статус: FAIL. Блокеров (critical открытых) нет, но major остаются 9:
legacy serve (15), strip краевых форм (16), allowlist/percent-encoding (17),
redaction percent-encoded (18), stale cleanup/атомарность прав (19),
build_env_path/возврат/Windows (20), Q8_0 regex (14),
multi-type/array контролы и счётчики (13), QA-1 grep (26).
Minor открыты: 21,22,23,24,25,27.
Не закрыто 12 из 13 новых находок recheck1; у tester открыто 11 из 25 старых
и 7 из 9 новых (NEW-*); старые критичные закрыты.

Путь отчёта: `/mnt/data/projects/basalt-manager/openspec/changes/round4-basalt-parity/reviews/recheck2-gate1-critic.md`
