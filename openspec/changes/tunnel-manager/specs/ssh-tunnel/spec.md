# Delta: ssh-tunnel

## ADDED Requirements

- REQ-tunnel-007: Менеджер туннелей сканирует reverse SSH процессы текущего
  пользователя и показывает управляемые (id 0 и принятые id > 0) и внешние
  процессы. Ответ `list_tunnels`: `{ tunnels: [...], scan_error: string|null }`.
  Внешняя запись имеет `id: null`, `managed: false`, `state: "running"` и
  pid/uptime/host/ssh_port/remote_spec/keepalive_secs. Ошибка сканирования
  возвращается в `scan_error` и показывается в UI, не скрывается.
- REQ-tunnel-008: `start_tunnel` до spawn проверяет активные reverse SSH
  процессы: совпадение `remote_ip:remote_port` с уже запущенным неуправляемым
  процессом даёт русскую ошибку с PID; ssh не запускается. Управляемые
  процессы (собственные PID) конфликтом не считаются.
- REQ-tunnel-009: `adopt_tunnel(pid)` принимает только живой процесс,
  подтверждённый свежим сканом как reverse SSH. Он получает отдельную запись
  реестра, собственный supervisor и параметры из argv (host, port, remote,
  serveralive). Повторный adopt/конфликт управляемых PID отклоняется.
- REQ-tunnel-010: `stop_managed_tunnel(id)` останавливает принятый туннель:
  сессия supervisor инвалидируется до остановки процесса, затем PID заново
  проверяется сканом и завершается (`kill -TERM`/`-KILL` Unix, `taskkill /T /F`
  Windows). PID, не выглядящий reverse SSH, не убивается. Основной туннель
  останавливается существующим `stop_tunnel`.

## Acceptance examples

- Given снаружи запущен `ssh -N -R 127.0.0.1:8090:127.0.0.1:22 host`.
  When пользователь открывает приложение.
  Then карточка «Туннели» показывает внешний процесс с PID и remote spec;
  кнопка «Взять под управление» доступна.
- Given внешний туннель слушает `127.0.0.1:8090`.
  When `start_tunnel` настроен на тот же listen-порт.
  Then возвращается ошибка с PID внешнего процесса, новый ssh не запущен.
- Given внешний туннель принят под управление.
  When пользователь нажимает «Остановить».
  Then supervisor не перезапускает его, проверенный PID завершается, запись
  исчезает из списка.
