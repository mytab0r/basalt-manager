# Recheck Gate #1 (analyze): round4-basalt-parity

Вердикт: FAIL

Проверено: `gate1-critic.md`, `gate1-tester.md`, обновлённые
`proposal.md`, `design.md`, `tasks.md`, `specs/basalt/spec.md`,
`specs/ssh-tunnel/spec.md`, `reference/README.md`, текущий код
`src-tauri/src/lib.rs`, `src/App.tsx`, канонические спеки и схема
`docs/configuration/basalt_config.schema.json` (sha256
`918f75c04c4b34e5d9c2306328db52c19a825fdaa6170cdd76a618ae6641863f`,
загружена 2026-12-14). Код change не реализован, `cargo test` не запускался.
Живой Windows-прогон не выполнялся.

## Статус старых находок критика

| # | Риск | Статус | Где закрыто / что осталось |
|---|---|---|---|
| 1 | critical | открыто частично | `design.md:61-70`, `specs/ssh-tunnel/spec.md:34-44` исправили сброс по здоровой сессии, но `tunnel_next_attempt` возвращает 1 после здоровой сессии: счётчик коротких сессий получает off-by-one, см. новую находку 5. |
| 2 | critical | закрыто | `design.md:71-78`, `qa`/`specs/basalt/spec.md:52-78,190-201`: зафиксированы 208 уникальных имён и 370 путей, blocks 1/43/162/164, скрипт проверяет оба числа. |
| 3 | critical | закрыто в design/spec, открыто в tasks | `design.md:79-85,272-294,324-332`, `specs/basalt/spec.md:142-171`: effective config и подсказка `--model` исправлены; `tasks.md:107-113` не содержит смены default path панели и подсказки Server, см. новую находку 1. |
| 4 | critical | закрыто в design/spec | `design.md:89-95,280-288`, `specs/basalt/spec.md:148-152,271-283`: ручные `--api-key*` вырезаются при заполненном поле, при пустом остаются с redaction. Остались краевые случаи strip, см. новую находку 6. |
| 5 | critical | закрыто с краевыми дырами | `design.md:96-102`, `specs/basalt/spec.md:109-113,238-247`: абсолютные пути, `..`, `\` и коллизия basename закрыты. Не отвергается `C:x.basalt` (drive-relative), см. новую находку 7. |
| 6 | major | закрыто частично | `design.md:75-78,435-447`, `specs/basalt/spec.md:65-68`: `anyOf`, `const`, enum без type, `$ref` в items добавлены; не описан контроль для 245 multi-type путей (`["string","number"]`), см. новую находку 3. |
| 7 | major | частично открыто | `design.md:109-115`, `specs/basalt/spec.md:178-183`: значение `--api-key` из extra args и минимум 6 символов добавлены; percent/URL-encoded вариант не маскируется, `LaunchConfig.api_key` для ручного значения не зафиксирован, см. новую находку 8. |
| 8 | major | частично открыто | `design.md:103-108,297-306`, `specs/basalt/spec.md:165-168,293-300`: per-PID файл, 0600/0700, cleanup добавлены; stale cleanup старше 24ч удаляет файл живого второго экземпляра, а запись config.json с ключом имеет TOCTOU, см. новую находку 9. |
| 9 | major | закрыто с остатками | `design.md:116-120,469-475`, `proposal.md:187-191`: чистые функции с separator и отказ от cfg(windows) тестов есть. `build_env_path` всё ещё упоминает `join_paths` с платформенным разделителем, Windows job не добавлен, см. новую находку 10. |
| 10 | major | закрыто с мелкими остатками | `proposal.md:88-89`, `design.md:121-126`, `specs/basalt/spec.md:117-121,346-349`: resume явно вне scope, двухфазный rename `.old.<nanos>` и восстановление описаны. Нет теста на падающий rename и на восстановление после сбоя между rename, см. новую находку 11. |
| 11 | major | закрыто в design/spec, открыто в tasks/тестах | `design.md:341-343`, `specs/ssh-tunnel/spec.md:15-16`: stdin null и stdout/stderr piped зафиксированы. `tasks.md:72-77` не требует stdin null и тест EOF, см. новую находку 1. |
| 12 | major | открыто частично | `design.md:127-131`, `specs/basalt/spec.md:90-98`: `UD-IQ` и `NVFP4-DQ6_K` покрыты, no badge для `FN` документирован. Regex `Q\d+(_K)?` не снимает `Q8_0`, что противоречит QA-12 и acceptance family, см. новую находку 4. |
| 13 | major | закрыто | `design.md:132-135,448-453`, `specs/basalt/spec.md:323-326`: `setAtPath` создаёт `[]`, `check_types` разрешает append в `models: []`. Валидация новых элементов в append тавтологична, см. новую находку 12. |
| 14 | major | закрыто в design/spec, открыто в tasks | `design.md:124-126,260-267`, `specs/basalt/spec.md:106-108,230-231`: `{modelId, requestSeq}`, radiogroup, Escape. `tasks.md:126-131` не содержит requestSeq и keyboard-модель. |
| 15 | major | закрыто с ограничением | `reference/README.md`: точный argv обоих скриптов зафиксирован, ключ `<REDACTED>`, живого Windows-прогона нет. sha256 исходных `.ps1` нет, но они недоступны; ограничение явно записано. |
| 16 | minor | закрыто | `design.md:138-139,454-456`, `specs/basalt/spec.md:70-72`: `isSecretKey` по точному имени; `tokenizer`/`tokens-file` не маскируются. |
| 17 | minor | закрыто в design/spec, открыто в tasks | `design.md:460-463`, `specs/basalt/spec.md:67-69,328-331`: version const readonly, предупреждение и подтверждение Save; `tasks.md:107-113` не содержит этих требований. |
| 18 | minor | закрыто в design/spec, частично в tasks | `design.md:141-142,456-459`, `specs/basalt/spec.md:72-74,333-337`: CLI-only не в absent, подпись и предупреждение; `tasks.md:107-113` не содержит подписи и предупреждения. |
| 19 | minor | закрыто в design/spec, противоречит tasks | `design.md:65-67,361-362`, `specs/ssh-tunnel/spec.md:26-28,89-92`: delay 1..3600, 0 ошибка; `tasks.md:78-81` всё ещё говорит `0..3600`. |
| 20 | minor | закрыто | `design.md:240-244`, `specs/basalt/spec.md:29-32`: empty state сообщает про `.gguf`, `selected_model` не очищается. |

## Статус старых находок тестера

| ID | Статус | Комментарий |
|---|---|---|
| B-1 | открыто частично | Контракт переписан, но off-by-one сброса в 1, см. новую находку 5. |
| B-2 | закрыто | `ux-fixes-round3` архивирован, канон содержит REQ-basalt-001..016; MODIFIED REQ-basalt-003 есть в delta. |
| B-3 | открыто частично | 208/370, список 7 description и anyOf исправлены; multi-type контролы и `Q8_0` не закрыты. |
| M-1 | открыто частично | Один алгоритм argv и 8 dedupe-вариантов есть; удаление ведущего `serve` ломает legacy без config/key, см. новую находку 2. |
| M-2 | закрыто | Append в существующий массив и `models: []` описаны; новые элементы проверяются слабо, см. новую находку 12. |
| M-3 | закрыто в design/spec, открыто в tasks | Default panel = effective config описан; задачи и интерфейс не обновлены, см. новую находку 1. |
| M-4 | закрыто в design/spec, открыто в tasks | Отказ `--model`/`--alias` и подсказка есть; задачи на refusal/hint отсутствуют; форма `--model=...` не оговорена, см. новую находку 1. |
| M-5 | открыто частично | 0600 config.json есть в design/spec; tasks не содержит, запись не атомарна по правам, см. новую находку 9. |
| M-6 | открыто частично | `model_id` валидируется по списку примеров; allowlist не задан, см. новую находку 7. |
| M-7 | открыто частично | Помощники с base/path и separator названы; tasks всё ещё старые, `join_paths` игнорирует separator, см. новую находку 10. |
| M-8 | открыто | `Q8_0` не снимается regex из spec/QA-12, см. новую находку 4. |
| M-9 | открыто частично | Per-PID и cleanup в spec есть; tasks B-7 старые, stale cleanup удаляет живой чужой файл, см. новую находку 9. |
| M-10 | закрыто | Design фиксирует buffer-only, role/region/aria-live, порядок absent, полный список 30 RU_HINTS. |
| N-1 | закрыто частично | design baseline исправлен на tsconfig:10; `tasks.md:100` всё ещё `tsconfig.json:17`. |
| N-2 | открыто | `tasks.md:106` всё ещё ссылается на несуществующий F-12. |
| N-3 | закрыто в design/spec, открыто в tasks | Payload delay и acceptance есть; задачи F-6 не обновляют toast, см. новую находку 1. |
| N-4 | закрыто в design/spec, противоречит tasks | 0 отклоняется по spec; `tasks.md:78-81` оставляет 0..3600. |
| N-5 | закрыто | `//` комментарии явно out of scope и предупреждение в REQ-basalt-010. |
| N-6 | закрыто | Минимум 6 символов и тест короткого ключа зафиксированы. |
| N-7 | закрыто | QA-6 и REQ-basalt-008 говорят о значении ключа, путь файла может быть виден. |
| N-8 | закрыто частично | Диапазоны валидируются в parse_tunnel_launch; нечисловое/отрицательное значение `as_u64` всё ещё может молча стать дефолтом, см. новую находку 13. |
| N-9 | закрыто | Ошибки Err, size-less 0 в конце, rfilename asc зафиксированы. |
| N-10 | закрыто в design/spec, открыто в tasks | `save_settings` обновляет secret по design; `tasks.md:92-94` не содержит save_settings, см. новую находку 8. |
| N-11 | закрыто частично | Radiogroup/стрелки/Escape есть в design; нет в REQ-basalt-016 и `tasks.md:126-131`. |
| N-12 | открыто | `tasks.md:107-113,145-146` всё ещё ручные проверки без конкретного harness/команд. |

## Новые находки

## Находка 1: tasks.md не обновлён под design/spec и противоречит принятым решениям
- Gate: analyze
- Риск: critical
- Доказательство: `tasks.md:48-53` (B-6) не описывает effective config, `--model`/`--alias`,
  `ignored_manual_flags`, `effective_config`, удаление `serve`; `tasks.md:54-61` (B-7)
  требует фиксированный `run/api-key` без PID и cleanup только Stop/quit/setup;
  `tasks.md:62-66` (B-8) требует старый `build_env_path(Option<&str>)` и `cfg(windows)`
  тест; `tasks.md:78-81` (B-11) разрешает delay `0..3600`; `tasks.md:101-106` (F-2)
  считает только 208 ключей, ссылается на F-12, не содержит anyOf/const/370; `tasks.md:141-144`
  (F-10) требует непустые description вместо разрешённого списка 7; `tasks.md:155-156`
  (T-3) печатает `OK 208 keys` вместо `OK 208 names / 370 rows`; `tasks.md:16-17`
  интерфейс `LaunchPreview` без `effective_config`/`ignored_manual_flags`; нет задач на
  default config path панели (`design.md:328-332`), подсказку Server (`design.md:324-327`),
  version warning/readonly, CLI-only labels, toast delay, radiogroup/requestSeq, stdin null.
- Альтернатива: "design главнее, задачи исправят по ходу" - rejected: задачи это план
  apply и тестов; расхождение по пути ключа, правам и диапазонам даст неверную реализацию.
- Статус: open
- Исправление: переписать B-6..B-12, F-1..F-11, T-2..T-3 под финальные решения:
  `api-key.<pid>`, delay 1..3600, 208/370/9/8/7, effective config, ignored flags,
  preview error, radiogroup/requestSeq, stdin null, save_settings secret, toast delay,
  default panel file, Server hint; добавить поля в `LaunchPreview` и тесты.

## Находка 2: legacy extra args теряет ведущий serve
- Gate: analyze
- Риск: major
- Доказательство: `design.md:279` всегда удаляет ведущий `serve` из extra args;
  `design.md:286-288` и `specs/basalt/spec.md:155-159` добавляют `serve` только если
  `effective_config || want_key`. При пустом effective config и пустом ключе старые
  аргументы `basalt_extra_args="serve --port 8080"` превращаются в `--port 8080`, что
  ломает legacy запуск и `launch_config_legacy_unchanged` (`tasks.md:53`).
- Альтернатива: "пользователи всегда пишут без serve" - rejected: legacy-путь и
  parser extra args не меняются по REQ-basalt-003, а текущий код передаёт args как есть.
- Статус: open
- Исправление: сохранять `had_leading_serve`; если `effective_config`/`want_key` ложны,
  возвращать `serve` на место. Добавить тест legacy `serve --port 8080` и тест
  `serve --config ...` при effective config.

## Находка 3: multi-type ключи схемы и mixed enum не имеют контрола и типа записи
- Gate: analyze
- Риск: major
- Доказательство: в схеме (sha256 выше) 135 уникальных имён (27 server + 108 engine)
  с `type: ["string","number"]`, 5 с `["boolean","string","number"]`, 2 с
  `["string","integer"]`, 1 с `["string","integer","null"]`; `server.health-loading`
  имеет enum из строк `"200"/"503"` и чисел `200/503`. `design.md:75-78` описывает
  только enum, const, anyOf и обычные типы; `design.md:435-443` не задаёт выбор
  `union-text` и не говорит, как писать multi-type absent-ключ. `SchemaField.control`
  содержит `union-text`, но правила нет. `specs/basalt/spec.md:65-68,195-201` считает
  только "9 enum без type, 8 anyOf", не упоминая 135 multi-type имён.
- Альтернатива: "открывать все multi-type как text Input и писать строкой" - rejected
  без явного правила: существующий число-лист (`server.port: 8080`) при изменении
  строкой отвергается `check_types`; mixed enum Listbox теряет исходный JSON-тип.
- Статус: open
- Исправление: в design и REQ-basalt-021 зафиксировать control table для multi-type:
  отсутствующий ключ -> text Input с правилом "число писать числом, иначе строкой"
  или всегда строкой; для существующего листа сохранять исходный тип (число -> number
  Input, строка -> text); для `health-loading` Listbox хранит typed value и не меняет
  тип существующего значения. Добавить тест схемы на 135/5/2/1 и тест сохранения
  существующего number и enum-number.

## Находка 4: regex `Q\d+(_K)?` не снимает `Q8_0`
- Gate: analyze
- Риск: major
- Доказательство: `design.md:127-131` и `specs/basalt/spec.md:88-98` задают quant
  суффикс `Q\d+(_K)?`; он не матчит `Q8_0` (после `Q8` идёт `_0`). QA-12 и acceptance
  `specs/basalt/spec.md:339-344` требуют `Qwen4-35B-A3B-Q8_0.basalt` -> family badge
  для repo `Qwen4-35B-A3B-Basalt`; без снятия `Q8_0` family_key даёт
  `qwen4-35b-a3b-q8_0` против `qwen4-35b-a3b`, badge не появляется. Тест
  `family_key_real_basalt_names` (`design.md:504-505`) обязательно это поймает.
- Альтернатива: "тест использует синтетический sibling" - rejected: `Q8_0` реально
  встречается в siblings `Qwen3.8-FN-Q8_0`, а acceptance обещает снятие.
- Статус: open
- Исправление: заменить шаблон на `Q\d+(?:_\d+|_K)?` (с учётом `Q4_K_M`, `Q8_0`)
  либо явный набор; в spec/design/QA-12 и tasks B-2 зафиксировать одну regex; добавить
  `Qwen3.8-FN-Q8_0` и `Qwen4-35B-A3B-Q8_0` в тест. Уточнить, что exact-нормализация
  не снимает quant (иначе пример станет exact, а не family).

## Находка 5: «сессия >=60с сбрасывает серию в 1» даёт off-by-one лимит
- Gate: analyze
- Риск: major
- Доказательство: `design.md:346-360` и `specs/ssh-tunnel/spec.md:34-44,80-83`
  сохраняют `tunnel_next_attempt`: после здоровой сессии возвращается 1. Затем первая
  короткая сессия даёт `attempts = tunnel_next_attempt(1, short) = 2`. При
  `restart_max_attempts=3` после здоровой сессии failed сработает уже на второй
  короткой сессии (`2` -> `3`), а не на третьей; при `max=2` - на первой. Это
  противоречит формулировке "предел последовательных коротких сессий" и acceptance
  `specs/ssh-tunnel/spec.md:43-44` (3 сессии -> failed). Существующий код и тест
  `src-tauri/src/lib.rs:142-147,2774-2785` закрепляют возврат 1.
- Альтернатива: "1 означает номер следующего запуска" - rejected: лимит и acceptance
  считают именно короткие сессии, а `attempts` после короткой проверяется по `>= max`.
- Статус: open
- Исправление: после здоровой сессии возвращать 0 (или считать `short_failures`
  отдельно), сохранить `attempts >= max` для max=3; обновить `design.md:346-360`,
  REQ-tunnel-005 и тест `tunnel_attempts_count_consecutive_short_sessions`; acceptance
  "61с, затем 3 короткие -> failed" при max=3.

## Находка 6: strip ручных `--api-key`/`--config` не определён на краевых формах
- Gate: analyze
- Риск: major
- Доказательство: `design.md:280-285` и `specs/basalt/spec.md:148-159` говорят
  "удалить ... и их значения (для двухтокенных форм)"; не сказано, что делать с
  хвостовым `--api-key`/`--api-key-file` без значения (для `--config` хвостовой
  оговорён), и что делать, если следующий токен сам начинается с `-` (`--api-key
  --port 8080`): наивное снятие двух токенов удалит `--port` и оставит `8080`.
  Не зафиксировано, что `secrets` и preview извлекают значение тем же парсером при
  кавычках/пробелах (`--api-key "my key"` -> один токен `my key`), и что
  `--model`/`--alias` проверяются в том числе в форме `--model=...`.
- Альтернатива: "пользователь сам не пишет мусор" - rejected: это граница argv и
  секрета; молча съеденный чужой флаг меняет запуск.
- Статус: open
- Исправление: в design описать точный разбор токенов: для двухтокенной формы
  снимать значение только если оно есть; если следующий токен начинается с `-`,
  считать опцию без значения (оставить предупреждение) и не съедать следующий флаг;
  хвостовой `--api-key`/`--api-key-file` снимать без значения; значения с пробелами
  брать из токенизатора `parse_extra_args`; `--model`/`--alias` ловить и с `=`.
  Добавить тесты на все формы в `launch_config_dedupes_manual_flags`.

## Находка 7: валидация `model_id`/`rfilename` не задана как allowlist
- Gate: analyze
- Риск: major
- Доказательство: `design.md:96-102` и `specs/basalt/spec.md:109-113` перечисляют
  только примеры (`../x`, `a?b/c`, `a#b/c`, `a/b/c`, `/x`, `C:/x`, `\\x`, `\`, `..`,
  control). Не отвергаются `C:x.basalt` (drive-relative Windows), `/a` и `a/`
  для model_id (ровно один `/` подразумевает непустые owner/name, но не записано),
  `a//b`, `a\b`, пробелы/`%2f`/`%` в `model_id`, ведущая `/` в сегменте; URL
  собирается как `api/models/{model_id}` без percent-encoding (`lib.rs:1128-1130`).
  `Path::basename` для `rfilename` также не спасает на Windows от `C:x.basalt`.
- Альтернатива: "странные символы HF не пришлёт" - rejected: входные команды
  вызываются из frontend и создают сетевой запрос; валидация границы доверия должна
  быть полной, а не списком примеров.
- Статус: open
- Исправление: ввести regex/allowlist: `model_id` = `[A-Za-z0-9][A-Za-z0-9._-]*/[A-Za-z0-9][A-Za-z0-9._-]*`
  без `..`, ведущего `-` и control; `rfilename` дополнительно отвергать
  `^[A-Za-z]:` и ведущий `/`/`\`, пустые сегменты, `.`/`..`; при сборке URL
  percent-encode каждый сегмент после валидации. Добавить тесты `C:x.basalt`,
  `/a`, `a/`, `a//b`, `a\b`, `a/b c`, `%2e%2e`.

## Находка 8: redaction не покрывает percent-encoded секрет и не задан поток секрета в drain
- Gate: analyze
- Риск: major
- Доказательство: `design.md:376-384` перечисляет литерал >=6 и `--api-key*`, но
  не маскирует URL/percent-encoded варианты, которые старый critic #7 требовал;
  `specs/basalt/spec.md:178-183` тоже не говорит о них. `design.md:382-384` говорит
  `secrets` = поле + значение `--api-key` из extra args, но `LaunchConfig.api_key`
  (`design.md:195`) не определено, а `tasks.md:92-94` (B-14) обновляет
  `current_secret` из `launch_config.api_key` только перед spawn/restart и очищает
  Stop/quit, не упоминая `save_settings`; `spawn_log_drain(..., secret)` получает
  секрет параметром, то есть снимок, а не обновляемое состояние. Если ручной
  `--api-key` не попадает в `launch_config.api_key`, он вообще не окажется в
  `current_secret`.
- Альтернатива: "секрет не попадает в URL, потому что ключ в файле" - rejected:
  ручной legacy `--api-key` разрешён при пустом поле и может попасть в лог Basalt как
  URL/JSON-значение; это отдельный путь.
- Статус: open
- Исправление: явно определить `LaunchConfig.api_key = поле, иначе значение ручного
  --api-key из extra`; drain читает shared `current_secret` (Arc) и/или получает
  обновление при `save_settings`, а не только снимок; добавить redaction для
  percent-encoded (`urlencoding::encode(secret)`, `+` variant) и тесты на строку
  `Using API key: <secret>` и `key=<encoded>`. Обновить tasks B-14 и QA-9.

## Находка 9: stale cleanup `api-key.*` удаляет ключ живого второго экземпляра; запись config.json не атомарна по правам
- Gate: analyze
- Риск: major
- Доказательство: `design.md:103-108,303` и `specs/basalt/spec.md:165-168,295-296`
  велят `setup` удалять `api-key.*` с mtime > 24ч. Если второй экземпляр приложения
  работает больше 24ч, его `api-key.<pid>` будет удалён при запуске нового экземпляра;
  при следующем restart Basalt `--api-key-file` уже отсутствует. Второй экземпляр не
  запрещён (single-instance плагина нет). `design.md:304-306` и acceptance
  `specs/basalt/spec.md:298-300` выставляют 0600 на `config.json` после записи через
  `save_config`; между созданием и chmod файл с ключом имеет 0644 по umask, а ошибка
  `set_permissions` оставит ключ доступным. На Unix `run` каталог должен быть 0700 и
  для уже существующего каталога от старой версии, не только при create_dir_all.
  `tasks.md:54-61` всё ещё описывает фиксированный путь без PID и не содержит этих прав.
- Альтернатива: "24ч достаточно" - rejected: это live-процесс, его PID и файл нужны
  для restart; удаление по возрасту не проверяет владельца. "chmod после write" -
  rejected: это окно и молчаливый fail-open при ошибке.
- Статус: open
- Исправление: stale cleanup удалять только файлы, чей PID не жив (Unix `kill(pid,0)`;
  Windows проверка процесса) и/или старше порога с проверкой PID; при коллизии PID
  писать атомарно через временный файл с 0600; `save_config` создавать временный файл
  с 0600 (OpenOptions mode/O_NOFOLLOW на Unix) до atomic rename и считать ошибку chmod
  ошибкой записи; `create_dir_all` + `set_permissions(0o700)` для существующего
  `basalt-manager` и `run`. Обновить tasks B-7 и acceptance.

## Находка 10: `build_env_path` с явным separator всё равно использует платформенный `join_paths`
- Gate: analyze
- Риск: major
- Доказательство: `design.md:116-118,307-311` подписывает
  `split_env_path(configured, separator)` и `build_env_path(configured, inherited,
  separator)`, но затем пишет "собирает ... `join_paths`". `std::env::join_paths` на
  Linux всегда использует `:`; тест Windows-разделителя `;` с `build_env_path`
  на Linux получит `:` и не проверит Windows-ветку. `tasks.md:62-66` (B-8) всё ещё
  описывает другую сигнатуру и `cfg(windows)` тест. В design нет Windows job, хотя
  `proposal.md:190-191` говорит "только компиляция": `ci.yml` только ubuntu, значит
  Windows `#[cfg(windows)]` код даже не компилируется в CI.
- Альтернатива: "тестировать только split" - rejected: склейка PATH с пустыми
  сегментами и порядок configured + inherited тоже часть контракта QA-5.
- Статус: open
- Исправление: собирать `OsString` вручную с переданным `separator` (или возвращать
  `String` с явным separator), а `std::env::join_paths` использовать только на
  реальной платформенной ветке; тесты для `;` и `:` на Linux. Добавить Windows
  `cargo check` job в CI или явно записать "Windows-код не компилируется в CI" и
  убрать слово "компиляция" из QA-14. Обновить tasks B-8.

## Находка 11: двухфазный rename скачивания не имеет теста на падение и на сбой между rename
- Gate: analyze
- Риск: minor
- Доказательство: `design.md:121-126` и `specs/basalt/spec.md:117-121,346-349`
  задают `.old.<nanos>` и восстановление при ошибке; `design.md:503-531` в
  Verification strategy не перечисляет тест `finalize_download` с существующим
  файлом, ошибкой второго rename и восстановлением `.old`; `tasks.md:41-47` не
  требует такого теста. При падении процесса между двумя rename остаётся
  `<dest>.old.<nanos>` без dest; `restore_old_file` для моделей не вызывается.
- Альтернатива: "acceptance покрывает" - rejected: acceptance проверяет сценарий
  обрыва, но не падающий rename и не crash-восстановление.
- Статус: open
- Исправление: добавить unit-тест с fake rename-функцией/инъекцией ошибки и тест
  восстановления `.old` при следующем старте скачивания/скана (или явно записать
  остаточный `.old` как ручной recovery). Указать тест в tasks B-5 и design.

## Находка 12: append в `check_types` не задаёт валидацию новых элементов
- Gate: analyze
- Риск: minor
- Доказательство: `design.md:450-453` и `specs/basalt/spec.md:323-326` разрешают
  `b.len() >= a.len()` и говорят "новые индексы проверяются по типу нового значения";
  это тавтология: при исходном `models: []` backend не знает тип элемента, а при
  добавлении второго объекта в `models` типа проверяются только существующий индекс 0.
  Новый элемент может быть строкой или объектом без `model`, если frontend/raw invoke
  пришлет такое значение; `models` в схеме `minItems: 1` и `items` object.
- Альтернатива: "frontend никогда не пришлёт неверное" - rejected: `write_basalt_config`
  это команда trust boundary и type-guard уже существует для этого.
- Статус: open
- Исправление: в design/spect зафиксировать: для `models` appended элемент обязан быть
  object с непустой строкой `model` (или валидировать форму по первому элементу/схеме),
  иначе Err; для прочих массивов - новый элемент должен иметь тот же JSON-тип, что и
  элементы исходного массива (если они есть), иначе object/array структура. Добавить
  тест на append строки в `models` и тест на смену типа существующего элемента.

## Находка 13: hand-edited нечисловой delay/max может молча стать дефолтом
- Gate: analyze
- Риск: minor
- Доказательство: `specs/ssh-tunnel/spec.md:41-42,89-92` требует валидировать
  delay/max и в `parse_tunnel_launch`, не подменять молча; `design.md:350-351`
  говорит "читает дефолты 10/0 и валидирует диапазоны". Если поле задано строкой
  `"abc"`, отрицательным числом или `null`, `as_u64()` вернёт None, и код с
  fallback `unwrap_or(10)`/`unwrap_or(0)` молча подставит дефолт, что противоречит
  "не подменяется молча". Acceptance покрывает только числовые 0/4000/1001.
- Альтернатива: "у нас только свои сохранённые поля" - rejected: spec явно
  упоминает hand-edited config.
- Статус: open
- Исправление: если ключ присутствует, требовать JSON integer в диапазоне и
  возвращать Err на нечисловой/строковый/отрицательный/дробный; дефолт применять
  только при отсутствии ключа. Добавить тесты `"abc"`, `-1`, `1.5`, `null`.

## Итого: rework

Статус: FAIL. Блокеров (critical) 1 новая (устаревшие tasks; в старых
critical #1 частично, #3/#4 закрыты в design/spec но не в tasks), major
остаётся 10 (старые частично открытые + новые 2,3,4,5,6,7,8,9,10 и
задачи). Нужен повторный gate после синхронизации tasks.md и исправления
перечисленных контрактов.

Путь отчёта: `/mnt/data/projects/basalt-manager/openspec/changes/round4-basalt-parity/reviews/recheck-gate1-critic.md`
