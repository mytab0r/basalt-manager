# Tasks: round9-bugreport-dll-check

## T1: Сбор и редакция багрепорта (lib.rs)
- [x] `submit_bug_report(comment)` собирает версию/ОС/архитектуру, настройки, статус Basalt, туннель, логи.
- [x] Редакция секретов: `state.secrets` + effective config + сохранённый api_key, `redact_json`, markdown.
- [x] Сохранение JSON в `<config>/basalt-manager/bugreports/bugreport-<ts>.json` (0700/0600 Unix).

## T2: Отправка в GitHub Issues (lib.rs)
- [x] Relay без кредов пользователя: `relay/report-worker.js` (Cloudflare Worker, секреты `GITHUB_TOKEN`/`REPORT_KEY`, `node --test relay/report-worker.test.mjs`), клиент `post_issue_to_relay` через build-time `BASALT_REPORT_URL`/`BASALT_REPORT_KEY`, env проброшены в `release.yml`.
- [x] `create_issue_remote`: `gh issue create` через stdin (`--body-file -`), скрытое окно, таймауты, без интерактива; иначе GitHub REST API с токеном из env / `gh auth token` / `git credential fill`.
- [x] Автоотчёт в фоне на триггерах: ошибка Start Basalt/туннеля, `basalt-crashed`, `basalt-restart-failed`, `tunnel-restart-failed`; gate (in-flight, cooldown 1ч на ключ, 120с глобально); без браузера/диалогов, при неудаче тихое локальное сохранение JSON.
- [x] Ручной fallback: prefilled `issues/new` URL (усечение тела до 7000 байт) + открытие браузера; ошибки в результате.

## T3: UI (App.tsx)
- [x] Кнопка «Багрепорт» в нижнем статус-баре; drawer с textarea, loading/error/success, копированием полного отчёта и ссылки.
- [x] Focus trap/Escape вынесен в `useModalFocusTrap`, используется и логами.

## T4: Проверка DLL при Start (lib.rs)
- [x] На Windows при непустом `basalt_env_path` без `cublas64_13.dll` и/или `cublasLt64_13.dll` Start отклоняется до spawn.

## T5: Гейты
- [x] `cargo test --lib` (151 passed); тест `parse_git_credential_password`
- [x] `tsc --noEmit`, `vite build`, node-чеки, `check_no_emoji src/`
- [ ] Живой прогон на Windows: отправка issue с ПК и реальный путь к DLL.
