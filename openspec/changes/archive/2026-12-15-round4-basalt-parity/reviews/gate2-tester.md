# Gate #2 (post-code), tester: round4-basalt-parity

Дата: 2026-12-14
Worktree: `/mnt/data/projects/basalt-manager/.claude/worktrees/round4-basalt-parity`
Ветка: `feat/round4-basalt-parity`, коммит `1cb8393`
Область: acceptance QA-1..QA-15 из `proposal.md`, дельта-спеки
`openspec/changes/round4-basalt-parity/specs/{basalt,ssh-tunnel}/spec.md`,
фактический код `src/App.tsx`, `src-tauri/src/lib.rs`, `src/lib/*`,
скрипты, `tasks.md`, `README.md`, `openspec/feature-map.md`, CI.
Код не менялся.

## Вердикт

GATE #1: PASS (проектные артефакты заморожены, gate1 recheck/final PASS,
D-1..D-4 отражены).
GATE #2: PASS с оговорками - все исполнимые гейты зелёные, 13 из 15 QA
подтверждены прогонами/тестами/кодом, 2 QA (QA-3 UI-часть, QA-15)
статически реализованы, но UI-прогона и авто-тестов на них нет.
Итог: 13 PASS / 0 FAIL / 2 не подтверждено · archive-ready: yes (остаточные
разрывы зафиксированы ниже).

## Прогоны команд (фактический вывод)

- `node scripts/check_basalt_schema.mjs` -> `OK 208 names / 370 rows`, rc=0.
- `node --experimental-strip-types scripts/check_config_helpers.mjs` ->
  `config helpers OK`, rc=0.
- `node scripts/check_status_parse.mjs` -> `status parse OK`, rc=0.
- `python3 scripts/check_no_emoji.py src/` -> `Scanned 17 file(s). OK: no
  emoji in UI output or taste files, and no em or en dash.`, rc=0.
- `python3 scripts/lint_hardcodes.py src/` -> `Scanned 16 of 16 candidate
  file(s). OK: no hardcoded values found.`, rc=0.
- `python3 scripts/lint_native_select.py src/` -> `Scanned 9 of 9 candidate
  file(s). OK: no native <select> in generated UI.`, rc=0.
- `npm run build` -> `tsc && vite build`, `built in 6.66s`, rc=0.
- `cargo test --manifest-path src-tauri/Cargo.toml --offline` ->
  `test result: ok. 95 passed; 0 failed; 0 ignored` (unit 95, main 0,
  doc-tests 0), rc=0.
- `sha256sum src/data/basalt_config.schema.json` ->
  `918f75c04c4b34e5d9c2306328db52c19a825fdaa6170cdd76a618ae6641863f`,
  совпадает с proposal/REQ-basalt-021.
- `grep -rni "gguf" src/ src-tauri/src/lib.rs` -> ровно 3 строки:
  `src/App.tsx:1730` (единственная UI-строка уведомления) и
  `src-tauri/src/lib.rs:3352-3353` (тест, что `.gguf` игнорируется).
- Поиск секретов (`sk-basalt`, `sk-<20+>`, API-ключи в репо) -> пусто.
  Фикстуры `sk-secret123`/`sk-fieldsecret` только в тестах и спеках.
  `.ps1` в репо отсутствуют; `reference/README.md` лежит в
  `openspec/changes/round4-basalt-parity/reference/README.md`, ключ
  `<REDACTED>`.

## Таблица QA-1..QA-15

| QA | Статус | Evidence |
|----|--------|----------|
| QA-1 | PASS | `grep gguf` даёт только разрешённые строки (`App.tsx:1730`, `lib.rs:3352-3353`). Cargo tests ok: `model_ext_case_insensitive`, `scan_is_case_insensitive`, `scan_skips_dirs_and_non_model`, `scan_models_in_roundtrip`, `merge_settings_form_keeps_selected_model`. Empty state с текстом про `.gguf` в `App.tsx:1730`. |
| QA-2 | PASS | `catalog_url`/`search_url` содержат `filter=basalt`; `has_basalt_tag` фильтрует записи; tests ok: `catalog_and_search_urls_use_basalt_filter`, `parse_hf_models_response_fixtures` (200/404/500/invalid JSON), `parse_model_files_response_fixtures`, `model_files_url_and_list_validation` (size-less 0 в конце). |
| QA-3 | не подтверждено | UI-часть статически есть: `requestSeq`/stale guard `App.tsx:870-898`, picker `App.tsx:2627-2755` (`role="radiogroup"`, `aria-label="Файл модели"`, roving tabindex, стрелки/Home/End/Enter/Escape, focus return `App.tsx:893-899`, Download disabled без выбора, пустой список "В репозитории нет .basalt файлов", размеры). Backend `list_model_files` покрыт тестом. Браузерного/клавиатурного прогона и скриншотов в репо нет; авто-теста на UI нет. |
| QA-4 | PASS | Tests ok: `validate_model_id_allowlist`, `validate_rfilename_syntax_cases`, `model_files_url_and_list_validation`, `download_repeat_requires_confirmation`, `finalize_download_with_branches`. Код: `validate_model_id` + `validate_rfilename_syntax` до сети (`lib.rs:1567+`), `validate_rfilename(rfilename, siblings)` после siblings до скачивания, коллизия basename без overwrite -> Err. |
| QA-5 | PASS | Tests ok: `effective_config_file_sources`, `launch_config_default_and_manual_config`, `legacy_serve_preserved`, `launch_config_strips_manual_flags_and_serve` (8 форм, quoted spaces, next token `-`, trailing `--config`), `preview_rejects_model_alias_with_effective_config`; `check_config_helpers` проверяет `deriveExplicitManualConfig`/`manualConfigPath`. UI hint `App.tsx:1519`, ignored flags warnings `App.tsx:2201-2212`, preview error `App.tsx:1579`. |
| QA-6 | PASS | Tests ok: `api_key_file_private_permissions_and_content` (0600/0700), `cleanup_stale_key_files_dead_live_current`, `save_config_writes_0600_always_and_dirs_0700` (с ключом и без), `config_preserves_0600`, `launch_config_strips_manual_key_flags`, `preview_masks_api_key`, `merge_env_path_separators`, `launch_config_manual_key_stays_when_field_empty`. Cleanup файла по коду: Stop `lib.rs:574`, spawn error `lib.rs:415`, Basalt supervisor exhaustion `lib.rs:547`, tray quit `lib.rs:88` (отдельного теста на эти ветки нет). PATH применяется к start `lib.rs:406` и restart `lib.rs:510`. |
| QA-7 | PASS (unit; процессный stub T-6 не выполнен) | Tests ok: `ssh_args_matches_script` (точный argv, без `--`), `parse_tunnel_launch_ranges_and_defaults` (0 -> "минимум 1 с", 4000/1001/"abc"/-1/1.5/null -> Err, дефолты 10/0, host `-` -> Err), `tunnel_attempts_count_consecutive_short_sessions` (short +1, >=60с -> 0, 3 коротких -> limit, снова 3), `tunnel_backoff_reads_restarting_and_stop_ends_it`, `parse_tunnel_launch_reads_config_not_disk`. Код supervisor `lib.rs:783-857`: фиксированная пауза по 1с с прерыванием Stop, лимит `max>0 && failures >= max` -> `tunnel-restart-failed`, spawn error `tunnel_next_attempt(failures, 0)`. Toast delay из payload `App.tsx:476-477` (без теста). |
| QA-8 | PASS (backend; UI не прогонялся) | Tests ok: `logs_ring_cap_overflow_clear` (2000, вытеснение seq 1 -> 2, clear сохраняет seq 2001 -> 2002), `get_logs_since_and_clear_helpers`, `status_lines_and_source`; `get_logs`/`clear_logs` зарегистрированы `lib.rs:47-48`. UI: polling 1с `App.tsx:569-601`, накопление по seq, копировать/очистить `App.tsx:943-960`, автоскролл только внизу `App.tsx:602-606`, `role="region" aria-label="Лог процессов" aria-live="off"` `App.tsx:1651-1653`, empty "Логов пока нет" `App.tsx:1685`. |
| QA-9 | PASS | Tests ok: `redact_log_line_secrets` (raw, urlencoded `%20`, `+`, короткий <6, `--api-key*`/`--api-key-file*`), `launch_config_secrets_field_and_manual`, `current_secret_updated_on_save_settings`. Код: `redact_log_line` `lib.rs:251-276`, drain применяет redaction до буфера и `eprintln` `lib.rs:279-290`; secrets обновляются в `save_settings` `lib.rs:2747`, spawn `lib.rs:392`, restart `lib.rs:501`, очищаются Stop `lib.rs:574`; preview маскирует `lib.rs:2097-2120`. |
| QA-10 | PASS | `node scripts/check_basalt_schema.mjs` -> `OK 208 names / 370 rows`; скрипт проверяет 208 имён, 370 путей, 1/43/162/164, 7 no-description, 15 enum/9 имён, 11 anyOf/8 имён, 259/(245,10,2,2), 2 array, 30 RU_HINTS. `sha256` схемы совпадает. |
| QA-11 | PASS (скрипты/backend/код; UI-сценарий не прогнан) | `check_config_helpers` OK (пустой `models` -> `[{}]`, `models: []` -> `[{...}]`, nested paths, isSecretKey exact set, parse/validate rules, array append rules); `check_types_append_rules` ok (`models: []` -> `[{model:...}]`, строка в models -> Err, смена типа -> Err, append в прочий массив); `config_preserves_0600`, `config_write_readonly_target`, `config_writes_through_symlink`, `config_backup_per_path`, `config_existing_bak_not_overwritten`, `config_write_aborts_on_mtime_change` ok. UI: effective config по умолчанию `App.tsx:636-643`, версия != 2 warning + confirm `App.tsx:650-651, 760-766`, CLI-only `App.tsx:1288, 1397-1415`, блокировка Save при ошибках `App.tsx:2347-2357`. UI-прогон/скриншоты отсутствуют. |
| QA-12 | PASS | `family_key_keeps_size_strips_quant` ok: `Qwen4-35B-A3B-Basalt`/`Qwen4-35B-A3B-Q8_0.basalt` -> `qwen4-35b-a3b`; `Qwen3.8-FN-Q8_0.basalt`/`UD-IQ1_M`/`UD-Q4_K_XL`/`Q4_0`/`Q6_K`/`NVFP4`/`NVFP4-DQ6_K`/`DQ8`/`NVFP4-DQ8` -> `qwen3.8-fn`; no-badge `Flash-Next` vs `FN`; exact не снимает quant. |
| QA-13 | PASS | Tests ok: `finalize_download_with_branches` (успех, существующий dest, сбой 1-го rename, сбой 2-го с восстановлением old), `recover_old_downloads_sweep` (newest restore, delete, nested, multiple old), `download_finalize_error_removes_part`. Код: `.part`, без resume `lib.rs:1567+`, `recover_old_downloads` перед сканом `lib.rs:1697` и download `lib.rs:1576`. Отсутствие resume зафиксировано в proposal/spec/README. |
| QA-14 | PASS | Tests ok: `merge_env_path_separators` (оба разделителя `;` и `:`, пусто -> None, inherited сохранён), `ssh_args_matches_script`, `api_key_file_private_permissions_and_content` (`api-key_file_name`). `#[cfg(windows)]` только `lib.rs:1871`, `cfg(windows)`-тестов нет; `.github/workflows/ci.yml` содержит только `ubuntu-latest`, Windows job отсутствует. |
| QA-15 | не подтверждено | Статически: `appliedModelsDir` `App.tsx:352`, загрузка `App.tsx:416`, effect на applied dir `App.tsx:521-529`, обновление после Save `App.tsx:1100`; до Save не влияет. UI-прогона нет, T-10 оставлено `[ ]`. |

## tasks.md: соответствие чекбоксов факту

- Отмеченные `[x]` B-1..B-16, F-1..F-12, T-1..T-4, T-7..T-9, D-1..D-4
  соответствуют факту: тесты и скрипты существуют и зелёные.
- Неотмеченные `[ ]` соответствуют факту:
  - T-5: процессного stub Basalt (argv/env в файл) нет; покрыто unit-тестами
    `launch_config*`, `merge_env_path*`, `cleanup_stale_key_files*`.
  - T-6: процессного stub ssh/supervisor нет; покрыто unit-тестами
    `ssh_args_matches_script`, `tunnel_next_attempt*`,
    `parse_tunnel_launch_ranges_and_defaults`, `tunnel_backoff_*`.
  - T-10: UI-прогона `models_dir` нет; есть только code-level guard
    `appliedModelsDir`.
- F-12/T-10 упоминают UI verification (скриншоты 375/768/1280, клавиатурный
  проход), но артефактов прогона в репо нет; это честно отражено `[ ]` T-10,
  но не отражено в F-12 (`[x]`).

## Остаточные разрывы

1. Нет UI/браузерного прогона: QA-3 (picker, keyboard focus, requestSeq),
   QA-15 (`models_dir` после Save), UI-части QA-6 (warnings), QA-8 (панель
   логов), QA-11 (сценарии панели конфига). Авто-тестов на фронте нет,
   `npm run build` проверяет только типы/сборку.
2. Нет процессных stub-тестов T-5/T-6: supervisor-ветки (три коротких сессии
   до `tunnel-restart-failed`, `max=0`, spawn error -> лимит, Stop в паузе,
   toast `delay_secs`) подтверждены unit-уровнем и чтением кода, но не
   полным прогоном процесса. Ветки cleanup `api-key.<pid>` при Stop, spawn
   error, exhaustion, tray quit также без прямого теста.
3. `openspec/feature-map.md` содержит устаревшие/неточные утверждения:
   - T-10: "config, перечитанный на рестарте" и "keepalive берётся заново из
     config" - в коде `start_tunnel` один раз парсит конфиг в `TunnelLaunch`
     и supervisor переиспользует захваченный `launch` (`lib.rs:754-783`),
     keepalive/delay/max фиксируются на старте (повторного чтения диска нет).
   - T-07: "start читает диск (TUN-05)" - в коде `start_tunnel(config)`
     использует переданный объект, есть тест
     `parse_tunnel_launch_reads_config_not_disk`.
   - Строки S-07, ST-13, ST-14, T-11, T-12, M-04 помечены "нет spec",
     хотя дельта добавляет REQ-basalt-019/020 и REQ-tunnel-005/006;
     T-10 ссылается на REQ-tunnel-003 вместо REQ-tunnel-005/006.
4. CI (`ci.yml`) запускает `check_status_parse.mjs`, `check_basalt_schema.mjs`,
   `check_config_helpers.mjs`, `cargo test --locked`, но не
   `lint_native_select.py`; Windows job отсутствует (соответствует QA-14,
   задокументировано).
5. `README.md` и `proposal.md` честно фиксируют strict JSON без `//`,
   no-resume, Windows CI limit, живой Windows-прогон не выполнен. Фактических
   расхождений кода с README не найдено.
