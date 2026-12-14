# Use-case audit: Tunnel + Theme + System + Flows

Дата: 2026-12-14. Ветка: feat/ux-fixes-round3 (worktree). Роль: tester.
Поверхность: Reverse SSH туннель (T-01..T-10), тема (TH-01), системные
(A-01, TR-01/02, SYS-01/02), сквозные Flows 1, 2, 5, 6, 7, 8 и регрессии
Settings/Models на соседние поверхности. Источники: `openspec/feature-map.md`,
`openspec/specs/{basalt,ssh-tunnel}/spec.md`,
`openspec/changes/ux-fixes-round3/{proposal,design,specs}`,
`git diff main...HEAD`, `src/App.tsx`, `src-tauri/src/lib.rs`.

## Прогон (реальные результаты)

- `cargo test --offline` (src-tauri): `test result: ok. 57 passed; 0 failed`.
  Покрыты parse_ssh_config_basic/empty, validate_remote_spec_*,
  validate_port_range, validate_keepalive_*, redact_*. Тестов на
  start_tunnel/stop_tunnel/get_tunnel_status/supervisor и на авто-рестарт
  Basalt НЕТ.
- `tsc --noEmit`: exit 0.
- `vite build`: exit 0 (dist удалён после прогона).
- `validate_contrast.py tokens/colors.json`: `OK: all required contrast pairs
  pass WCAG 2.2 minimums` (light + dark). TH-01 проходит.
- `validate_theme_refs.py --theme src/tokens.css --theme src/index.css src`:
  `OK: every token reference resolves`.
- `check_no_emoji.py .`: exit 1, `FAIL: 409`. Базовая линия на main checkout
  уже красная (553), но этот change добавляет 7 новых нарушений (см. DOC-01).
- Живого Tauri-прогона нет (нет дисплея/сборки UI в сессии). Для жизненного
  цикла туннеля и авто-рестарта это code-evidence, не runtime. Авто-регрессии
  фронта нет: `package.json` без test-скрипта, `src/**/*.test.*` отсутствуют.

## Юзкейсы

Сгенерировано и сверено по коду/тестам: 72.
Туннель 46 (hosts 10, выбор 4, поля 12, start/stop/status 14, crash/backoff 6),
тема 7, системные 11, flows 8. PASS не перечисляю, ниже только расхождения.

## Findings

| # | Severity | Surface | Use case | Expected | Actual (file:line) | Fix |
|---|----------|---------|----------|----------|--------------------|-----|
| TUN-01 | blocker | Tunnel status | Запустить туннель, увидеть "Активен" и кнопку "Остановить" | `get_tunnel_status` даёт `running:Ns`, badge "Активен", Stop доступен | Backend возвращает `"running:{s}"` (`src-tauri/src/lib.rs:573-577`), но `parseStatus` мапит `running:` в `{status:"online"}` (`src/App.tsx:109`), а потребители сравнивают `=== "running"` (`src/App.tsx:852`, `862-866`) -> всегда false: badge "Не запущен", Start остаётся, Stop недостижим; повторный Start -> Err "Туннель уже запущен" (`lib.rs:410`). Совпадает с server-audit F1, предсуществовало | Отдельный маппинг для туннеля: `running:` -> `{status:"running"}` (не переиспользовать basalt-парсер) |
| SYS-03 | blocker | Flow 5 / S-02,S-03 / TR-02 | Остановить запущенный Basalt из UI; увидеть статус "онлайн"; трей quit убивает детей | `stop_basalt` убивает child; `get_basalt_status` даёт `online:Ns`; quit гасит процесс | Монитор забирает child из общего state (`lib.rs:219-227`, `guard.child.take()`), поэтому `state.basalt.child` почти сразу None: `stop_basalt` не находит child и возвращает Err "Basalt не запущен" (`lib.rs:311-321`), процесс живёт; `get_basalt_status` считает `spawned=false` (`lib.rs:384`) -> "external"/"stopped"; guard двойного старта не работает (`lib.rs:183`); quit в трее тоже не убивает (`lib.rs:70-74`). Предсуществовало (server-audit пометил Stop как PASS, это ошибка) | Не забирать child из state: мониторить `try_wait` по `state.basalt.child` под мьютексом, либо хранить отдельный флаг `running`/PID и `Child` для kill; добавить unit-тест на stop после start с fake-exe |
| TUN-02 | major | Tunnel supervisor (T-10) | Crash -> авто-рестарт -> второй crash -> авто-рестарт | До 10 попыток, событие `tunnel-restart-failed` при исчерпании, туннель снова под наблюдением | После успешного spawn супервизор делает `break` (`lib.rs:532-537`), задача завершается: второй crash никем не наблюдается, 10 попыток и failed-событие недостижимы. Host down даёт ровно 1 перезапуск | Не выходить из loop после spawn: сбросить `attempts=0` и вернуться к polling (нужен внешний `loop` вокруг `wait`), либо перезапускать монитор на каждый новый child |
| TUN-03 | major | Tunnel status | Процесс ssh умер, супервизор уже завершился (host down) | Статус "не запущен"/"перезапуск", Stop не висит | `get_tunnel_status` смотрит только `child.is_some()` (`lib.rs:571-577`) и не делает `try_wait`; мёртвый child остаётся Some -> вечный "running", UI (после фикса TUN-01) показывал бы "Активен" для мёртвого ssh | Делать `try_wait` в `get_tunnel_status` (или в общем reconcile) и очищать child при выходе |
| TUN-04 | major | Tunnel restart + start | Crash, в 10-секундной паузе нажать Start | Старт заблокирован до конца backoff, один супервизор и один ssh | Пауза ставит `child=None, started_at=Some` (`lib.rs:479-508`), UI видит "stopped" и показывает Start; `start_tunnel` проверяет только `child.is_some()` (`lib.rs:409`), поэтому создаёт второй ssh и второй супервизор; старый супервизор после паузы перезаписывает `guard.child` (`lib.rs:534-537`), ssh от нового старта теряется (orphan, двойной проброс) | Ввести состояние `restarting` (флаг/`attempts>0` в state) и отклонять `start_tunnel`, пока жив супервизор; Start disabled на фронте по этому статусу |
| TUN-05 | major | Tunnel start vs Settings | Изменить ssh_host в Settings, не сохранять, нажать Start на Server | Запускается то, что в форме (как Start Basalt после R4), либо кнопка отражает сохранённое | Enablement читает несохранённый `tunnel.ssh_host` (`src/App.tsx:1071`), а `start_tunnel` читает `load_config()` с диска (`lib.rs:406`, host `415-420`): молчаливый коннект к старому хосту или Err "Укажите SSH-хост". Совпадает с server-audit F2 | Передавать tunnel-объект с фронта (`start_tunnel(config)`), как `start_basalt` |
| FLOW-01 | major | Flow 2 / S-03 | Изменить basalt_url (или --port) без Save, нажать Start | Статус опрашивает тот же URL, который стартовал | Start берёт URL из переданного config (`lib.rs:153-166`, `App.tsx:644`), а poll перечитывает диск (`lib.rs:377-382`): при несохранённом URL сервер на новом порту показывается "не отвечает" (регрессия решения R4; server-audit F3 назвал minor) | Один источник: передавать эффективный URL в `get_basalt_status` или запоминать launch-конфиг в state при старте |
| TUN-06 | minor | Settings / T-04 | Ввести неверный порт SSH | Ошибка у поля, как у keepalive | У Input порта нет `error`/сообщения (`src/App.tsx:1633-1639`); ошибка только тостом при Save (`App.tsx:788-792`); `parseInt` молча режет `22.5` до `22` | Добавить `error` и проверку целого, валидировать на blur |
| TUN-07 | minor | Server / T-07 | Нажать Start при пустом remote_spec | Start disabled, подсказка (как при пустом host) | Кнопка disabled только по `!tunnel.ssh_host` (`App.tsx:1071`); пустой remote_spec пропускается Save (`lib.rs:1675-1677`) и падает тостом в `start_tunnel` (`lib.rs:427-433`) | Включить `!tunnel.remote_spec.trim()` в disable-условие и hint |
| TUN-08 | minor | T-01 hosts | ~/.ssh/config использует `Include`/`Match` или `Host a b` | Все реальные хосты в списке | `parse_ssh_config` берёт только первый алиас из `Host` (`lib.rs:1754-1768`) и игнорирует `Include`/`Match` (`lib.rs:1744-1780`); hostname из `Match`-блока может приклеиться к предыдущему Host | Разбирать все алиасы, recursion для Include с depth-cap, пропускать Match-блоки |
| SYS-01 | minor | A-01 update | Доступно обновление, нажать "Проверить обновления" | Приложение перезапускается в новой версии или текст говорит перезапустить вручную | `download_and_install` ставит пакет (`lib.rs:607-618`), сообщение обещает "приложение перезапустится" (`lib.rs:622`), но `app.restart()` нигде нет: работает старая версия до ручного запуска | Вызвать `app.restart()` после install или заменить копию на "перезапустите приложение" |
| SYS-02 | minor | SYS/config-corrupted | Битый config.json, затем Save | Тост совпадает с действием | Backend копирует битый файл в `.bak` и пишет новый config из `{}` (`lib.rs:1653-1660`), а тост говорит "повреждён, восстановлен из бэкапа" (`App.tsx:445-448`): настройки не восстановлены, они потеряны (только копия) | Тост: "повреждён, создана копия .bak, настройки записаны заново" |
| DOC-01 | minor | gates | `check_no_emoji.py` на ветке | Gate зелёный (acceptance proposal) | exit 1; этот change добавил 7 em/en-dash: `.claude/skills/feature-map-audit/SKILL.md:8,12,22,30,34` и `reviews/recheck-critic-2026-12-14.md:16,18`; репо уже красное на main (553), но новые файлы добавляют нарушения | Заменить dash на двоеточие/запятую/скобки в новых файлах |

## Проверено без находок

- Тема TH-01: первый запуск из `prefers-color-scheme`, ручной toggle, localStorage,
  отсутствие вспышки (`src/main.tsx:6-10`, `App.tsx:269-281`). Обе темы проходят
  validate_contrast. Смена системной темы после загрузки не отслеживается, это
  соответствует канону (следование только при первом запуске).
- Keepalive: 0 не подменяется 30, диапазон 0..3600, отказ на пустое/3601/
  отрицательное/нечисло (`lib.rs:1621-1634`, тесты).
- remote_spec: 4 части, порты 1 и 3 ненулевые u16, отказ на 3 части/порт 0
  (`lib.rs:1690-1710`, тесты).
- Пустой/отсутствующий ~/.ssh/config -> empty state; ошибка чтения не кэшируется,
  retry грузит заново; успех кэшируется (`App.tsx:520-545`, `lib.rs:1727-1740`).
- SYS-02 redact: bearer/password/IP, нет ложного срабатывания на llama-строке
  (`lib.rs:122-146`, тесты).
- Тост: один, auto-hide 5 с, ручное закрытие, tunnel/update события приходят
  (`App.tsx:282-290`, `430-449`, `923-941`).
- Трей: show, close->hide, иконки running/stopped/restarting (kill детей для
  Basalt не работает, это следствие SYS-03).

## Map delta (openspec/feature-map.md)

- T-01: лимит дополнить "Include/Match и второй алиас Host не разбираются" (TUN-08).
- T-04: состояние ERR "(поле при некорректном)" неверно: только тост, поле без ошибки (TUN-06).
- T-07: требует непустые ssh_host И remote_spec, UI блокирует только по host (TUN-07);
  start читает диск, а кнопка - форму (TUN-05).
- T-09: заявленное "видно, активен ли туннель" не работает: parseStatus даёт online,
  потребители ждут running (TUN-01). Внести как известный дефект.
- T-10: "до 10 попыток" неверно: после первого успешного relaunch супервизор
  завершается, failed-событие недостижимо; мёртвый child не reap-ится (TUN-02/03);
  Start в backoff создаёт дубль (TUN-04).
- A-01: добавить "не перезапускает приложение, хотя сообщение обещает перезапуск" (SYS-01).
- SYS-01: тост config-corrupted: копия .bak, а не восстановление (SYS-02).
- S-02/S-03/TR-02/Flow 5: монитор забирает child из state, поэтому Stop и quit не
  убивают процесс, статус врёт, guard двойного старта пуст (SYS-03).
- Flow 2/Flow 6: асимметрия источников конфига: Basalt стартует из формы, tunnel и
  статус - с диска (TUN-05, FLOW-01).
- TH-01: без изменений, проходит.

## Итог

Проверено 72 юзкейса. Находки: 2 blocker (TUN-01, SYS-03), 5 major
(TUN-02, TUN-03, TUN-04, TUN-05, FLOW-01), 6 minor (TUN-06..08, SYS-01, SYS-02,
DOC-01). `cargo test` 57/57 PASS, tsc/build/contrast/theme-refs PASS.
`archive-ready: no` по туннелю и flow stop/status; тема готова. Код не менялся.
