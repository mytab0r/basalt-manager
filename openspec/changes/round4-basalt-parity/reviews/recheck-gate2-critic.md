# Recheck gate #2 (post-code), critic: round4-basalt-parity

Дата: 2026-12-14
Worktree: `/mnt/data/projects/basalt-manager/.claude/worktrees/round4-basalt-parity`
Коммит с исправлениями: `b046bc0` (поверх `1cb8393`)
Проверено адресно: находки 1..12 из `openspec/changes/round4-basalt-parity/reviews/gate2-critic.md`, плюс поиск новых критичных дефектов в изменениях. Код не менялся, записан только этот отчёт.

## Прогоны

- `cargo test --offline --manifest-path src-tauri/Cargo.toml`: 102 passed, 0 failed.
- `node scripts/check_basalt_schema.mjs`: OK 208 names / 370 rows, exit 0.
- `node --experimental-strip-types scripts/check_status_parse.mjs`: status parse OK, exit 0.
- `node --experimental-strip-types scripts/check_config_helpers.mjs`: config helpers OK, exit 0.
- `sha256sum src/data/basalt_config.schema.json`: `918f75c04c4b34e5d9c2306328db52c19a825fdaa6170cdd76a618ae6641863f`, совпал с `scripts/check_basalt_schema.mjs:6`.
- `python3 scripts/lint_hardcodes.py src/`: OK, no hardcoded values.
- `python3 scripts/check_no_emoji.py src/`: OK, no emoji, no em or en dash.
- Браузерный UI-прогон и Windows-сборка не запускались (как и ранее).

## Проверка находок

### Находка 1: Windows первое сохранение config.json
- Gate: review
- Риск: critical (blocker)
- Доказательство: `src-tauri/src/lib.rs:2446` вызывает `commit_config_replacement(&tmp, path, cfg!(windows))?`; `src-tauri/src/lib.rs:2458-2466` при `windows && path.exists()` использует `two_phase_rename`, а при отсутствующем dest делает обычный `std::fs::rename`. Тест `commit_config_replacement_windows_missing_dest` (`src-tauri/src/lib.rs:4554-4574`) проверяет отсутствующий и существующий dest при `windows=true`.
- Статус: resolved

### Находка 2: Гонка supervisor туннеля после Stop + Start
- Gate: review
- Риск: major
- Доказательство: `TunnelState.session_id` (`src-tauri/src/lib.rs:152`) увеличивается в `start_tunnel` (`:780`) и `take_tunnel_for_stop` (`:936`). `start_tunnel` захватывает `my_session` (`:781`), supervisor проверяет `tunnel_session_valid` на каждом пробуждении, перед лимитом, в паузе и перед spawn (`:811`, `:830`, `:857`, `:867`), а также в `tunnel_adopt_child` (`:190-198`, `:876`), который отказывает при чужой сессии или уже занятом `child`. В ветке исчерпания лимита сброс состояния защищён `guard.session_id == my_session` (`:842`). Тест `tunnel_session_race_stop_then_start` (`:4610-4652`) проверяет, что старый supervisor не может принять child в новую сессию и что новый child не перезаписывается.
- Статус: resolved

### Находка 3: local_match и имена с точками
- Gate: review
- Риск: major
- Доказательство: `local_match` (`src-tauri/src/lib.rs:1122-1135`) больше не вызывает `Path::file_stem()`, передаёт `l.name` напрямую в `normalize_model_key` и `family_key`, которые снимают `.basalt` и `-basalt` (`:1066-1092`). Тест `catalog_local_match_dotted_names_and_exact` (`:4576-4608`) покрывает `Qwen3.8-Flash-Next-Q8_0` против `Qwen3.8-Flash-Next-Basalt`, отсутствие ложного бейджа у `Qwen3.8-FN-Q8_0` против Flash-Next и exact `Model.v1` против `org/Model.v1-Basalt`.
- Статус: resolved

### Находка 4: Picker в loading/error/empty
- Gate: review
- Риск: major
- Доказательство: `src/App.tsx:2662-2671` вешает Escape на `document`, пока picker смонтирован; кнопка "Закрыть" вынесена из ветки файлов и рендерится во всех состояниях (`:2770-2774`); `closeFilePicker` (`:902-908`) закрывает picker и возвращает фокус на кнопку Download строки через `downloadButtonRefs`. Спека обновлена: `openspec/changes/round4-basalt-parity/specs/basalt/spec.md:145-147`.
- Статус: resolved

### Находка 5: Stale preview при ошибке
- Gate: review
- Риск: major
- Доказательство: в `.catch` вызывается `setPreview(null)` (`src/App.tsx:550`), в начале эффекта `setPreviewError(null)` (`:540`). Введён `freshPreview = !previewPending && !previewError ? preview : null` (`:643`); от него зависят `effectiveConfigPath` (`:644-646`), отображение команды и предупреждений (`:2206-2231`). Во время pending и при ошибке старый preview не показывается.
- Статус: resolved

### Находка 6: Честность tasks и acceptance
- Gate: review
- Риск: major
- Доказательство: T-7 снят в `[ ]` с пометкой о невыполненных process-тестах (`openspec/changes/round4-basalt-parity/tasks.md:257-261`); T-5/T-6 отмечены `[ ]` с пометкой "(частично: unit-level, без процессного stub)" (`:248-256`); F-12 переписан: перечислены реально запущенные команды и прямо сказано "UI-скриншоты и полный UI-checklist не приложены" (`:222-228`); T-10 оставлен `[ ]` (`:276-277`).
- Остаток: process-level тесты cleanup/secret lifecycle и supervisor (T-5, T-6, T-7) и UI-прогон (T-10) всё ещё не выполнены; теперь они честно не заявлены закрытыми.
- Статус: resolved (завышение заявлений устранено; открытые задачи учтены)

### Находка 7: Toast tunnel-restart-failed
- Gate: review
- Риск: minor
- Доказательство: `src/lib/status.ts:24-39` добавил `formatTunnelRestarting`/`formatTunnelRestartFailed` с разбором объекта payload и fallback; `src/App.tsx:476-484` использует их вместо интерполяции `event.payload`. Тесты форматирования в `scripts/check_status_parse.mjs:21-33`, включая проверку отсутствия `[object Object]`. README:99 описывает payload `{attempts, delay_secs}`.
- Статус: resolved

### Находка 8: README и feature-map
- Gate: review
- Риск: minor
- Доказательство: `README.md:64` добавлен `restarting`; `README.md:79` исправлено описание прав `write_basalt_config` против менеджерских файлов; `README.md:100` добавлен `file_name`; `README.md:140` честно описывает отсутствие Windows job и некомпилируемые `cfg(windows)` ветки. `openspec/feature-map.md:75` T-10 переписан на захваченный `TunnelLaunch` и payload `{attempts, delay_secs}`; `:72-74` T-07/T-09 обновлены на фактическое поведение и REQ-tunnel-004/005; у строк S-07, M-04, ST-13, ST-14, T-11, T-12 проставлены REQ (`:23`, `:34`, `:57-58`, `:76-77`).
- Статус: resolved

### Находка 9: cleanup write_api_key_file и Windows rename
- Gate: review
- Риск: minor
- Доказательство: `src-tauri/src/lib.rs:1847-1905` вынес `write_api_key_file_with` с инъекцией установки прав; при ошибке `set_perms` файл ключа удаляется (`:1895-1898`); на Windows существующий path удаляется перед rename (`:1885-1887`); в setup удаляется собственный `api-key.<pid>` (`:54`). Тест `write_api_key_file_permission_error_removes_file_and_rewrite` (`:4696-4721`) проверяет перезапись, удаление файла при ошибке chmod и отсутствие tmp-хвостов.
- Статус: resolved

### Находка 10: Маскировка --api-key со значением на дефис
- Gate: review
- Риск: minor
- Доказательство: `is_known_flag` (`src-tauri/src/lib.rs:2118-2120`) используется и в `manual_api_key_value` (`:2128`), и в `mask_api_key_args` (`:2169`); значение `-secret123` теперь маскируется и попадает в redaction. Тест `preview_masks_api_key_starting_with_dash` (`:4723-4739`) проверяет args, display, redacted и `secrets_from_config` для `--api-key -secret123`, а также что `--port` после `--api-key` не считается значением.
- Остаток (minor, не блокирует): `is_known_flag` считает известным флагом любой токен, начинающийся с `--`, поэтому значение вида `--secret123` после `--api-key` (два дефиса) всё ещё не маскируется и не попадает в `secrets_from_config`. Комментарий к функции обещает "known flag", а код шире. Для полного закрытия класса нужно сравнивать с явным набором флагов, а не с префиксом `--`.
- Статус: resolved частично (единичный дефис закрыт; остаточный edge case отмечен как minor)

### Находка 11: Отмена скачивания сужена
- Gate: review
- Риск: minor
- Доказательство: формулировки явно сужены и согласованы: `proposal.md:66`, `proposal.md:97-99`, `proposal.md:227-228`, `specs/basalt/spec.md:162-165`, `specs/basalt/spec.md:443`, `tasks.md:65-67`, `tasks.md:273-274`, `README.md:71`, `feature-map.md:35`. QA-13 больше не заявляет отмену; `.part` удаляется при ошибке потока, при убийстве процесса может остаться.
- Статус: resolved

### Находка 12: Скрипт схемы без sha256 и сырых проверок
- Gate: review
- Риск: minor
- Доказательство: `scripts/check_basalt_schema.mjs:6-8` сверяет sha256 файла с константой; `:19-60` независимо обходит сырой JSON (без `schemaFields`) и проверяет блоки 1/43/162/164 и ровно 7 строк без description; затем прежние проверки резолвера. Фактический sha256 совпал.
- Статус: resolved

## Новые дефекты в исправлениях

Критичных или major новых дефектов не найдено. Проверены: порядок блокировок в `start_tunnel`/supervisor, очистка child при отказе adopt, отсутствие перезаписи новой сессии старой веткой лимита, удаление ключа только своего pid при setup, отсутствие влияния `freshPreview` на дефолтный config path (поведение во время pending не изменилось), фокус возвращается на существующую кнопку Download.

## Остаток

- Blockers: нет.
- Major: нет.
- Minor: `is_known_flag` в `src-tauri/src/lib.rs:2118-2120` маскирует не всё после `--api-key` (значение с `--` в начале); process/UI-проверки T-5, T-6, T-7, T-10 остаются открытыми и сейчас честно отмечены `[ ]`; Windows-ветки по-прежнему не компилируются и не исполняются в CI.

## Итого: approve (PASS)
