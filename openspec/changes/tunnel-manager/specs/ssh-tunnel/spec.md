# Delta: ssh-tunnel

## ADDED Requirements

- REQ-tunnel-007: Менеджер туннелей сканирует reverse SSH процессы текущего
  пользователя и показывает единый список: managed primary (id 0, метка
  `Настроенный туннель`), saved extras (id > 0, метка `Сохранённый туннель`) и
  внешние процессы. Ответ `list_tunnels`: `{ tunnels: [...], scan_error:
  string|null }`. Внешний ssh с `remote_spec`, совпадающим с managed записью
  (primary или saved), не показывается отдельной записью: он сливается в эту
  запись полями `external_pid` и `external_uptime_secs`; у записи одна кнопка
  `Взять под управление`. Внешняя запись без совпадения имеет `id: null`,
  `managed: false`, `state: "running"` и pid/uptime/host/ssh_port/remote_spec/
  keepalive_secs. Ошибка сканирования возвращается в `scan_error` и
  показывается в UI, не скрывается.
- REQ-tunnel-008: `start_tunnel` до spawn проверяет активные reverse SSH
  процессы: совпадение `remote_ip:remote_port` с уже запущенным неуправляемым
  процессом даёт русскую ошибку с PID; ssh не запускается. Управляемые
  процессы (собственные PID) конфликтом не считаются.
- REQ-tunnel-009: `adopt_tunnel(pid)` принимает только живой процесс,
  подтверждённый свежим сканом как reverse SSH. Принятие завершает проверенный
  внешний ssh PID и запускает управляемый ssh скрытым процессом (без
  консольного окна). Если `remote_spec` совпадает с primary или saved записью,
  эта запись переиспользуется без дубля. Иначе создаётся saved extra со
  стабильным уникальным (пока запись существует) id и сохраняется в config `tunnels`. Параметры берутся
  из argv/записи (host, port, remote, keepalive). Повторный adopt и конфликт
  управляемых PID отклоняются. Все управляемые spawns скрытые.
- REQ-tunnel-010: `stop_managed_tunnel(id)` останавливает managed запись (id 0
  primary или id > 0 saved): сессия supervisor инвалидируется до остановки
  процесса, затем PID заново проверяется сканом и завершается (`kill
  -TERM`/`-KILL` Unix, `taskkill /T /F` Windows). PID, не выглядящий reverse
  SSH, не убивается. Для saved записи остановка сохраняет её в config и не
  меняет `id`. Удаление выполняется только `remove_managed_tunnel(id)` и
  только для stopped/failed saved записи; running запись удалить нельзя.
- REQ-tunnel-011: Saved extras хранятся в config в массиве `tunnels`; элемент
  содержит поля `id`, `ssh_host`, `ssh_port`, `remote_spec`, `keepalive_secs`,
  `restart_delay_secs`, `restart_max_attempts`, `autostart`. `id` стабильный и
  уникальный, пока запись существует; после удаления id может быть выдан новой
  записи.
  Primary остаётся id 0 из существующих настроек `tunnel`. Остановка сохраняет
  saved запись; удалить можно только stopped/failed запись.
- REQ-tunnel-012: У каждой managed записи есть per-tunnel autostart toggle
  (`set_tunnel_autostart(id, enabled)`); для saved extra флаг хранится в
  `tunnels[].autostart`, для primary сохраняется в конфиге. При запуске
  приложения managed туннели с включённым autostart восстанавливаются скрыто,
  без консольных окон; выключенные не запускаются. Поддержаны startup flags
  `basalt_autostart` (хранится в config) и `autostart_with_windows` (отражает
  запись HKCU Run); `set_basalt_autostart(enabled)` сохраняет только флаг в
  config, `set_app_autostart(enabled)` добавляет/удаляет запись приложения в
  HKCU Run и синхронно сохраняет `autostart_with_windows`. Все управляемые spawns
  (start, adopt, restart, autostart) скрытые, без консольного окна.
- REQ-tunnel-013: Контракт команд менеджера:
  `start_managed_tunnel`, `stop_managed_tunnel`, `remove_managed_tunnel`,
  `adopt_tunnel`, `set_tunnel_autostart`, `set_basalt_autostart`,
  `set_app_autostart`. `start_managed_tunnel`, `stop_managed_tunnel` и
  `set_tunnel_autostart` адресуют managed запись по `id` (0 primary, > 0
  saved). `remove_managed_tunnel` удаляет только stopped/failed saved запись.
  `adopt_tunnel(pid)` выполняет adopt по REQ-tunnel-009. Ошибки возвращаются
  русским текстом и показываются в UI.

## Acceptance examples

- Given primary id 0 с `remote_spec: "172.19.0.1:8090:127.0.0.1:8080"` и saved
  id 3 с `remote_spec: "172.19.0.1:3774:127.0.0.1:22"`.
  When открыт список и найдены внешние ssh с этими remote_spec.
  Then primary показан одной карточкой `Настроенный туннель`, saved одной
  карточкой `Сохранённый туннель`; у каждой `external_pid`,
  `external_uptime_secs` и одна кнопка `Взять под управление`; отдельных
  внешних дублей нет.
- Given внешний ssh с remote_spec, не совпадающим ни с одной managed записью.
  When открыт список.
  Then показана отдельная внешняя запись с `id: null`, `managed: false`,
  `state: "running"` и кнопкой `Взять под управление`.
- Given внешний туннель слушает `127.0.0.1:8090`.
  When `start_tunnel` настроен на тот же listen-порт.
  Then возвращается ошибка с PID внешнего процесса, новый ssh не запущен.
- Given внешний туннель с remote_spec, совпадающим с saved id 3.
  When `adopt_tunnel(pid)`.
  Then проверенный внешний PID завершён, запущен скрытый managed ssh без
  консольного окна, запись id 3 переиспользована и сохранена в config; дубля
  карточки или процесса нет.
- Given внешний туннель без совпадения с managed записью.
  When `adopt_tunnel(pid)`.
  Then проверенный внешний PID завершён, создан saved extra со стабильным
  уникальным id в config `tunnels` с полями `ssh_host`, `ssh_port`,
  `remote_spec`, `keepalive_secs`, `restart_delay_secs`,
  `restart_max_attempts`, `autostart`, запущен скрытый managed ssh; карточка
  помечена `Сохранённый туннель`.
- Given saved extra запущен.
  When `stop_managed_tunnel(id)`.
  Then supervisor не перезапускает процесс, проверенный PID завершается, запись
  и её id остаются в config со статусом stopped. `remove_managed_tunnel(id)`
  для running записи отклоняется; после остановки или failed запись удаляется
  из config.
- Given у записей 8090 и 3774 autostart включён, у другой записи выключен.
  When приложение запускается или перезапускается.
  Then записи 8090 и 3774 поднимаются скрытыми процессами без консольных окон,
  выключенная запись не запускается.
- Given `set_basalt_autostart(true)` и `set_app_autostart(true)`.
  When команды выполнены.
  Then включены startup flags `basalt_autostart` и `autostart_with_windows`,
  `set_app_autostart` создаёт запись приложения в HKCU Run, `set_basalt_autostart`
  только сохраняет флаг в config; повторный вызов с `false` их выключает и
  `set_app_autostart` убирает запись из HKCU Run.
