# Tasks: round6-robust-ui

## T0. База (до apply round6)
- [ ] Применить ВСЮ дельту round4-basalt-parity в канон: basalt MODIFIED
      REQ-basalt-002, 003, 004, 008, 010, 011, 012, 016; ADDED 017..021;
      Replaced acceptance examples; ssh-tunnel ADDED REQ-tunnel-004..006 и
      acceptance; обновить History обеих спеку.
- [ ] `git mv openspec/changes/round4-basalt-parity
      openspec/changes/archive/2026-12-15-round4-basalt-parity`.
- [ ] Проверить: круг MODIFIED round6 (basalt 005, 020; tunnel 005) существует
      в каноне.

## Backend (src-tauri/src/lib.rs)
- [ ] T1 Logs/Logger: LogLine id/seq/count, агрегация подряд идущих
      одинаковых после redaction, cap 2000 уникальных, since. Logger { logs,
      secrets }: app() + line(); заменить eprintln 478, 489, 545, 551, 559,
      889, 2398, 2415, 2792; drain_stream через Logger (306 echo остаётся).
      State<AppState> в select_model, get_selected_model, get_settings.
      Тесты: агрегация, since роста count, cap, redaction до сравнения,
      log_app; обновить ожидания logs_ring_cap_overflow_clear,
      get_logs_since_and_clear_helpers, redact_log_line_secrets.
- [ ] T2 SettingsStore: Arc<Mutex<SettingsStore>> в AppState, init в run():
      load config+secret+secrets snapshot; битый config -> backup .bak,
      config={}, corrupted_backup; setup эмитит config-corrupted и logger.app.
      Методы config/selected_model/set_selected_model/persist_config/
      save_form/effective_config. Удалить load_config/save_config; перевести
      get_settings, save_settings, select_model, get_selected_model,
      get_basalt_status (уже State), start/preview на store. Тесты:
      select_model -> save_settings сохраняет; битый config backup/event;
      параллельные вызовы; обновить current_secret_updated_on_save_settings
      (4483), save_settings_secrets_update_and_stop_clear (4681),
      secrets_from_config/set_secrets_from_config тесты (4158-4198),
      select/get_selected_model тесты; сохранить write_api_key_file_with
      (4269, 4697), take_and_cleanup_key_file (4669), save_config 0600 (4317).
- [ ] T3 Секрет/фазы: общий write_tmp_secret; replace_secret_file_with(ops)
      двухфазно (tmp+perms, active->.old, tmp->active, config; rollback и
      первый ключ; Windows-ветка; ошибка удаления .old = warning app).
      Clear: config без ключа -> delete active; ошибка delete -> Err,
      has_api_key=true; ошибка config -> секрет не тронут. Recovery на
      старте (active пуст + .old -> restore; stale .old чистить только при
      непустом active). Валидация типов payload до записи; strip
      служебных полей до merge; save_settings -> {has_api_key,
      basalt_extra_args}. Тесты инъекции rename/perms/config/delete, краш
      recovery, типы, конфликты, параллельные.
- [ ] T4 Миграция: parse_extra_spans (позиции, повтор parse_extra_args) +
      strip_manual_api_key без пересборки строки; кавычки/пробелы/незакрытые
      -> Err без записи; конфликты поле/manual/новый/clear. migrate_candidate
      на load и в save_form; migration_error в store; get_settings Ok с
      config+has_api_key+migration_error; save_form чистит ошибку. Тесты
      кейсов из REQ-settings-003 и migration_error/retry.
- [ ] T5 Effective config: effective_config(store, incoming) + shared
      merge/clean; preview_basalt_launch получает State, чистое ядро
      preview_basalt_effective; start_basalt, restart_secret_values,
      secrets_from_effective. Перевести 9 preview-тестов (3346, 3383, 4106,
      4201, 4209, 4223, 4228, 4726, 4735). Тесты: config без поля + файл
      секрета -> preview --api-key-file, start per-PID 0600 + маскирование;
      payload с введённым ключом.
- [ ] T6 Валидация: parse_u64_field/диапазоны (ssh_port 22 1..65535 "порт
      SSH"; keepalive 30 0..3600; restart_delay 10 1..3600; restart_max 0
      0..1000) в parse_tunnel_launch и save_form. Тесты null/строка/дробное/
      отрицательное/границы/отсутствие; start_tunnel до spawn; обновить
      ожидание текста в тесте lib.rs:3912 под новый generic-формат.
- [ ] T7 Tunnel старт: TUNNEL_START_PROBE 2s, seam start_tunnel_with; starting
      в state; get_tunnel_status read-only в starting; DrainHandles (stderr
      join + shared last); ожидание stderr, cleanup spawn err, Stop в окне ->
      Ok("Туннель остановлен"); spawned_at/spawn_instant передаётся в
      supervisor. tunnel_status_line(running, active, starting, uptime):
      обновить вызов 944 и тесты 3100-3102, 3972, 3980. Тесты нормального
      старта, раннего exit с текстом, spawn-fail, stop-during-window.
- [ ] T8 Supervisor in_streak: tunnel-restarting один раз на серию с payload
      {delay_secs, attempts}; сброс после healthy; failures/max не менять.
      Обновить/добавить тесты 3845-3870, 3896-3935: 120с+3 spawn fail при
      max=3 -> failed; короткие -> failed; max=0 -> без failed; одно событие
      на серию, снова после здоровой.
- [ ] T9 Паритет: tests/fixtures/script_parity.json без ключа; Rust-тест
      launch/preview/ssh_args; ссылка в reference/scripts.md.

## Frontend
- [ ] T10 API/UI ключа: AppSettings has_api_key/migration_error; write-only
      поле, placeholder, Очистить, clear в dirty, payload preview/start с
      apiKeyInput, save payload внутри settings, после Save очистка ввода,
      has_api_key и basalt_extra_args из ответа; баннер migration_error с
      Повторить. settingsGroups.ts mapping/dirty/errors + клиентская
      валидация до invoke, переход/фокус, backend Err общим тостом.
- [ ] T11 Логи UI + status: src/lib/logs.ts (merge id, sort/trim seq, format
      copy с repeat xN); всегда активный poll, logsError+Повторить без
      console.error; drawer dialog focus trap/Escape/focus return, состояния
      loading/empty(2)/error; статус-строка внизу с кнопкой Логи.
- [ ] T12 Settings под-вкладки + статус/тосты: subtab/subpanel уникальные id,
      roving/стрелки/Home/End, flex-wrap 280px; draft; parseTunnelStatus
      starting, deriveTunnelUi, optimistic tunnelStarting, Stop доступен,
      cancel без тоста; showEvent key/count/таймер; health: один тост
      health-offline на переход, бейдж, без лога/console.error, сброс online.

- [ ] T15 Backend детальный статус/логи/окно (lib.rs): helper
      hide_console (CREATE_NO_WINDOW 0x08000000 на Windows, no-op Unix) в
      spawn_ssh, start_basalt spawn, restart_cmd. TunnelState поля
      attempts/next_retry_at/last_error/failed/pid; pure state builder +
      get_tunnel_state JSON (state, pid, uptime_secs, attempts, delay_secs,
      next_retry_in_secs, last_error), read-only в starting;
      get_tunnel_status совместим. BasaltState.last_error; get_server_info
      JSON (state running/external/offline/stopped, spawned, external,
      health_ok, pid, uptime_secs, url, selected_model, logs_available,
      last_error). Logger.app в start/supervisor туннеля: запущен PID,
      потеря соединения (count через LogBuffer), восстановлен PID, ошибка
      spawn ssh, исчерпаны попытки; last_error обновление/очистка.
      Зарегистрировать команды в invoke_handler. Тесты: JSON-поля и
      переходы состояний, next_retry_in_secs, app-логи/агрегация,
      read-only starting, cfg(windows) тест применения helper.

- [ ] T16 Frontend статусы/live-логи (App.tsx, src/lib/status.ts):
      типы TunnelStateInfo/ServerInfo, invoke get_tunnel_state/
      get_server_info, adaptive poll 1 с в переходных (starting/restarting/
      busy) и 3 с иначе, logs poll всегда 1 с. Server-карточка и статус-строка
      показывают все состояния, PID/uptime, модель, URL, last_error;
      туннель Подключение/Запущен/Перезапуск через N с (попытка X)/Ошибка/
      Остановлен; состояние restarting и таймер из get_tunnel_state,
      toast tunnel-restarting одно на серию. Маппинг source basalt/ssh/app ->
      Basalt/SSH/Приложение в формате строки и copy; empty внешнего
      Basalt поясняет stdout/stderr. Расширить check_status_parse.mjs на
      новые типы/переходы/deriveTunnelUi; CDP/ручные сценарии в T14.

## T13. Токены, тема, компоненты
- [ ] build_tokens.mjs: GROUPS spacing.semantic -> --space-*; shadows.dark.
      elevation (sm..2xl none) -> те же --shadow-* в :root[data-theme=dark];
      имена --size-control-md/sm подтверждены. tokens/spacing.json (card.padding 12,
      padding-sm 8, padding-lg 16, gap 8, section.gap 12, page.inline-padding
      12, inline-padding-lg 24), sizing.json (control md 32, sm 28),
      shadows.json (dark), colors.json dark (surface/text/border.strong
      #78716c/tertiary #8b8b94/feedback overrides).
- [ ] index.css: @theme inline --color-error/warning/success/info на
      feedback-*-text, --color-strong (даёт border-strong; отдельный
      @utility не дублировать), 12 алиасов --color-fb-{success,warning,
      error,info}-{bg,text,border} на var(--color-feedback-*);
      @utility h-control-md, h-control-sm, w-control-md, p-card, p-card-lg,
      p-card-sm, gap-card, gap-section, px-page, px-page-lg, rounded-card.
      Тени только shadow-[var(--shadow-*)].
- [ ] Компоненты: button.tsx (h-10/h-9/icon/px-4/border-strong), input.tsx
      (py-2 -> h-control-md px-3 border-strong), card.tsx (p-6/shadow-sm/
      rounded-lg), badge.tsx (bg/text/border-feedback-* -> *-fb-*),
      App.tsx:1472,1507 и секции (p-card, p-card-lg, gap-section, px-page
      md:px-page-lg, rounded-card, shadow-[var(--shadow-*)]). Grep
      rounded-lg/shadow-/p-6/p-4/h-10/h-9 до и после.
- [ ] validate_contrast.py: PAIRS + feedback text на bg и page,
      border.strong на page и card, primary/secondary/link на page и card;
      DARK_PAIRS tertiary на page и card; light tertiary остаётся ADVISORY.

## T14. Verify
- [ ] `npx tsc --noEmit`
- [ ] `npm run build`
- [ ] `node --experimental-strip-types scripts/check_status_parse.mjs`
- [ ] `node --experimental-strip-types scripts/check_logs_merge.mjs`
- [ ] `node --experimental-strip-types scripts/check_settings_groups.mjs`
- [ ] `node --experimental-strip-types scripts/check_basalt_schema.mjs`
- [ ] `node --experimental-strip-types scripts/check_config_helpers.mjs`
- [ ] `python3 scripts/lint_hardcodes.py src/`
- [ ] `python3 scripts/check_no_emoji.py src/`
- [ ] `python3 scripts/validate_tokens.py tokens/`
- [ ] `node scripts/build_tokens.mjs --out src/tokens.css`
- [ ] `git diff --exit-code src/tokens.css`
- [ ] `python3 scripts/validate_contrast.py` (вывод PASS строк приложить)
- [ ] `cargo test --locked`
- [ ] Новые node-скрипты добавить в .github/workflows/ci.yml.
- [ ] UI на Windows ПК через CDP: computed height 32/28, padding 12/16,
      gap 12, box-shadow none в dark, contrast реальных классов
      text-error/warning/success/info, overflow 280..951, клавиатура
      (tabs/roving, drawer focus trap/Escape, optimistic starting и Stop),
      скриншоты состояний light/dark и repeat x N; новые статусы Server/
      туннеля (онлайн/внешний/не отвечает/остановлен, PID/uptime, модель,
      Перезапуск через N с попытка X, Ошибка last_error), source-подписи
      Basalt/SSH/Приложение и live-лог переподключения без смены вкладки;
      poll 1 с в переходных состояниях наблюдается в Network/CDP.
- [ ] Ручная Windows-проверка: миграция ключа/extra args, права файла,
      Stop в окне, preview/start с сохранённым ключом, recovery .old;
      при Start Basalt, запуске и рестарте туннеля системное окно консоли
      не появляется (визуально + скриншот).
