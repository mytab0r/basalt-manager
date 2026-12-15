# Proposal: round6-robust-ui

## Summary
Надёжность и компактность поверх v0.2.7: логи с агрегацией повторов в ящике
доступном с любой вкладки, секрет вне config.json с атомарной заменой и
миграцией, честный старт туннеля, под-вкладки настроек, компактная тёмная
тема 9Router-стиля, паритет скриптов fixture-тестом.

## Problem / motivation
1. Логи (lib.rs:240-310): каждая строка пишется как есть; обрыв ssh раз в
   ~10 с вытесняет полезные строки за ~5.5 ч. Диагностика приложения только
   в eprintln (lib.rs:478, 489, 545, 551, 559, 889, 2398, 2415, 2792) и в UI
   не видна. Панель только на Server (App.tsx:1659), polling только при
   `tab === "server"` (App.tsx:570).
2. Тосты/health: `tunnel-restarting` на каждой попытке (lib.rs:850,
   App.tsx:482-484); health poll 3 с пишет console.error (App.tsx:389-398).
3. Секрет: `basalt_api_key` в config.json открытым текстом (App.tsx:1072,
   lib.rs:2780-2823), ручной `--api-key` в extra args тоже остаётся в файле.
   `write_api_key_file_with` на Windows удаляет старый файл до rename
   (lib.rs:1885-1890), при ошибке chmod удаляет файл (lib.rs:1892-1894).
4. Туннель: `start_tunnel` рапортует "запущен" сразу после spawn
   (lib.rs:781-792), `parse_tunnel_launch` молча подставляет 22/30
   (lib.rs:718-735), save_settings не проверяет тип ssh_port (lib.rs:2814).
   UI не успевает увидеть `starting` за poll 3 с (App.tsx:491).
5. Токены: `build_tokens.mjs` не эмитит spacing.semantic и dark shadows;
   `--color-error/warning/success/info` в index.css:16-19 ссылаются на
   icon-токены, а не на feedback-текст; компоненты на фиксированных
   Tailwind-классах (button.tsx, input.tsx, card.tsx, App.tsx:1472,1507).
6. Settings одним экраном, нет под-вкладок, dirty и ошибок по группам.
7. select_model/get_selected_model читают/пишут config.json мимо единого
   владельца (lib.rs:1780-1793); после введения store save_settings затрёт
   selected_model, сохранятся backup/событие битого конфига (REQ-basalt-005г).

## Scope

### In scope
- T0 до apply: полностью архивировать round4-basalt-parity (8 MODIFIED +
  5 ADDED + acceptance в basalt, 3 ADDED в ssh-tunnel, History), папку
  перенести git mv в openspec/changes/archive/2026-12-15-round4-basalt-parity.
- Логи: `id/seq/count`, агрегация подряд идущих одинаковых после redaction,
  2000 уникальных, source `app` через Logger, всегда активный poll.
- UI логов: drawer-dialog по кнопке «Логи» в нижней статус-строке (любая
  вкладка), состояния loading/empty/error, copy как отрендерено.
- Секрет: SettingsStore под единым Mutex, файл `secrets/api_key`, атомарная
  замена, clear по контракту config -> delete, миграция поля config.json и
  ручного `--api-key` без пересборки строки, migration_error в UI.
- Effective config из store + формы для preview/start/restart/redaction;
  preview/start payload несёт введённый ключ, сохранённый возвращается только
  как has_api_key.
- Туннель: окно 2 с, статус starting, optimistic starting в UI и Stop в окне,
  drain stderr до Err, spawned_at с момента spawn, in_streak-событие,
  валидация.
- Settings: 5 под-вкладок, dirty/ошибки по группам, авто-переход, a11y,
  flex-wrap на 280px; ключ write-only + Очистить.
- Тема: feedback-текст через text-токены, dark overrides, расширенные PAIRS
  validate_contrast.py, spacing.semantic/dark shadows в build_tokens,
  @utility-классы и замена классов в компонентах.
- Паритет: fixture + Rust-тест; node check-скрипты helper'ов.
- Windows no-console-window: все дочерние процессы (basalt spawn/restart,
  ssh и его рестарты) запускаются с CREATE_NO_WINDOW (0x08000000) через
  CommandExt::creation_flags; на Unix no-op. Системное окно консоли не
  открывается при Start и туннеле.
- Детальный статус: команды get_tunnel_state и get_server_info с
  JSON-полями состояний/pid/uptime/attempts/delay/next_retry/last_error/
  selected_model/logs_available; app-логи событий туннеля; UI Server-карточка
  и статус-строка показывают состояния, модель, PID/uptime, таймер
  перезапуска и last_error; adaptive poll 1 с в переходных состояниях, 3 с
  иначе; source логов отображается человекопонятно; логи всегда live.

### Out of scope
- OS keyring, импорт .ps1, парольные ssh-ключи, файловая персистентность логов.
- Монитор Basalt после рестарта (backlog.md:45), авто-`--model`, resumable
  download, отмена скачивания.
- Backoff/jitter туннеля; ConnectTimeout в ssh args (shortcut, паритет).
- Переверстка Models, i18n, density spacious.

## Impacted domains
- `basalt`: логи, validate, SettingsStore, секрет, effective config.
- `ssh-tunnel`: старт, supervisor events, валидация, паритет.
- `settings` (новый): fixture, UI-контракт ключа, migration_error.
- `ui` (новый): ящик логов, под-вкладки, статус-строка, тема/плотность.

## Acceptance criteria
- 100 одинаковых ssh-строк -> одна запись count=100; рост виден в UI без
  дубля; обновлённая запись с новым seq остаётся в окне 2000.
- Drawer логов открывается с любой вкладки, Escape возвращает фокус, copy
  содержит `(повтор x N)`.
- 120 с здоровая сессия -> 3 ошибки spawn при max=3 -> failed (регрессия);
  restarting-событие одно на серию, снова после здоровой; 20 попыток -> один
  тост без x20, ssh-строки в логе с count>1.
- Старт с быстрым отказом -> Err с текстом stderr за <=2.5 с; UI сразу после
  клика показывает "Подключение..." и Stop; Stop в окне -> Ok-отмена без
  error-тоста; статус starting из backend read-only.
- config.json без значения ключа после Save и миграции поля/manual
  extra args; save_settings возвращает очищенный basalt_extra_args; сбой
  rename/perms/config не теряет старый ключ; clear: config -> delete, при
  ошибке delete Err и has_api_key=true, при ошибке config секрет не тронут.
- get_settings: config + has_api_key + migration_error, без ключа; при
  migration_error UI грузится, показывает баннер, Save после исправления
  extra args мигрирует и чистит ошибку.
- preview/start с сохранённым ключом: preview показывает --api-key-file,
  start пишет per-PID 0600 и маскирует; payload с введённым ключом до Save
  использует его.
- `python3 scripts/validate_contrast.py` проходит (новые PAIRS: feedback
  текст на bg и page, border.strong на page/card, dark tertiary); вывод
  приложен. Light tertiary: advisory (честно указано).
- `node scripts/build_tokens.mjs --out src/tokens.css` + `git diff --exit-code src/tokens.css`;
  computed 32/28, gap 12, shadow none в dark подтверждены CDP на Windows;
  overflow 280..951 нет, под-вкладки переносятся без обрезки.
- На Windows при Start Basalt и запуске/рестарте туннеля системное окно
  консоли не появляется; get_tunnel_state/get_server_info возвращают полные
  поля; UI показывает онлайн/внешний/не отвечает/остановлен, модель,
  PID/uptime, Подключение/Запущен/Перезапуск через N с (попытка X)/Ошибка
  last_error/Остановлен; app-логи содержат потерю/восстановление/ошибки;
  при переходных состояниях poll 1 с; логи обновляются live на всех
  вкладках.

## Risks / unknowns
- Меняются контракты LogLine, get_settings, save_settings, preview/start,
  App Settings; список затрагиваемых тестов и seams в design §10.
- Windows ACL недоступны без зависимости; атомарность обеспечивается
  rename-схемой с восстановлением.
- Blackhole хоста без ConnectTimeout: running до выхода ssh (shortcut).
- Живой ssh, отсутствие окна консоли и Windows-поведение проверяются вручную в T14.

## References
- reference/scripts.md, tests/fixtures/script_parity.json.
- lib.rs:163-310, 677-900, 1780-1990, 2022-2057, 2190-2475, 2752-2825.
- App.tsx:320-640, 1039-1110, 1130-1180, 1470-1520, 1650-1725, 1931-2572.
- src/index.css, src/components/ui/*, tokens/*, scripts/build_tokens.mjs,
  scripts/validate_contrast.py; openspec/backlog.md:45; .claude/rules/*.
