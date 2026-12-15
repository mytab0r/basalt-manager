# Spec delta: ssh-tunnel / round6-robust-ui

База: канон openspec/specs/ssh-tunnel/spec.md ПОСЛЕ T0 (REQ-tunnel-001..006).
MODIFIED: REQ-tunnel-005. ADDED: REQ-tunnel-007, REQ-tunnel-008, REQ-tunnel-009.

## MODIFIED requirements

- REQ-tunnel-005: пункты (а)-(д) сохраняются; логика failures/max в
  supervisor не меняется (ошибка spawn в backoff-цикле, проверка max сверху).
  Инвариант: failures сбрасывается только после реально прожитой сессии
  spawn >= 60 с; spawned_at супервизора = момент фактического spawn,
  переданный из start_tunnel (не сброс после окна пробы). Добавляется
  in_streak (REQ-tunnel-008). Валидация по REQ-basalt-022. ConnectTimeout не
  добавляется.

## ADDED requirements

- REQ-tunnel-007: start_tunnel наблюдает TUNNEL_START_PROBE (2 с);
  seam start_tunnel_with(spawn_fn, probe). Выход ssh в окне: дождаться stderr
  drain (join timeout 500 мс, shared last redacted), cleanup, Err с текстом/
  кодом, supervisor не стартует. Ошибка spawn: cleanup active/starting/
  session, Err. Жив в конце окна: starting=false, supervisor получает
  spawn_instant, Ok. get_tunnel_status в starting read-only (без try_wait и
  без очистки child), возвращает "starting"; tunnel_status_line(running,
  active, starting, failed, uptime): starting/running:Ns/failed/restarting/
  stopped, обновляется во всех вызовах. stop_tunnel в окне:
  сессия инвалидирована, child забран, starting=false; старт возвращает
  Ok("Туннель остановлен") без error. UI: optimistic tunnelStarting сразу
  после клика Start, статус "Подключение...", Start disabled, Stop доступен
  и вызывает stop_tunnel; finally снимает флаг и обновляет статус; отмена
  без error-тоста. Shortcut: без ConnectTimeout blackhole-хост показывает
  running до выхода ssh (паритет скрипта); upgrade: ConnectTimeout=10.

- REQ-tunnel-008: in_streak в supervisor; tunnel-restarting эмитится один
  раз при входе в серию с payload {delay_secs, attempts}; повторные попытки
  серии событие не эмитят (только ssh-лог с count); после healthy сессии
  in_streak=false и следующий рестарт снова даёт одно событие;
  tunnel-restart-failed один раз. UI показывает одно событие/тост без
  накрутки x20.

- REQ-tunnel-009 (get_tunnel_state и app-логи): команда
  get_tunnel_state возвращает JSON {state: starting|running|restarting|
  failed|stopped, pid, uptime_secs, attempts, delay_secs,
  next_retry_in_secs, last_error}. Read-only в starting (без try_wait/
  очистки child). next_retry_in_secs = ceil((next_retry_at-now).max(0)).
  attempts = число коротких сессий/ошибок spawn текущей серии: после
  успешного spawn сохраняется failures этой серии (1 после первого короткого
  обрыва при max=0 и т.п.), сбрасывается в 0 только после здоровой сессии
  >= 60 с (REQ-tunnel-005). next_retry_at и last_error сбрасываются при
  успешном spawn/восстановлении; failed остаётся до Start/Stop.
  get_tunnel_status остаётся совместимой строкой.
  События в Logger.app (source app, stream всегда stderr): "Туннель:
  соединение потеряно" (подряд идущие одинаковые строки агрегируются
  LogBuffer в count), "Туннель: попытки исчерпаны (N)", "Туннель восстановлен
  (PID N)", "Туннель: ошибка запуска ssh: <err>", "Туннель запущен (PID N)".
  last_error обновляется соответственно и очищается при восстановлении. Событие tunnel-restarting по-прежнему одно
  на серию; UI постоянный статус restarting/таймер/попытку берёт из
  get_tunnel_state.

- REQ-tunnel-010 (Windows no-console-window ssh): spawn_ssh и рестарты
  supervisor применяют CREATE_NO_WINDOW 0x08000000 на Windows (Unix no-op);
  системное окно консоли не появляется при запуске/рестарте туннеля.

## Acceptance examples
- Given 120 с здоровая сессия, затем 3 ошибки spawn при max=3. Then failed
  (регрессия); одно restarting на новую серию.
- Given 20 коротких попыток при max=0. Then одно restarting-событие, один
  тост, ssh-строки в логе с count>1.
- Given ssh печатает ошибку и выходит через 100 мс. Then Err содержит текст
  за <=2.5 с, статус stopped.
- Given в окне пробы вызван Stop. Then Ok-отмена, статус stopped, error-тоста
  нет; UI показывал Подключение... и Stop с первого клика.
- Given ssh оборвался, delay 10, max 0. When get_tunnel_state после обрыва.
  Then state restarting, attempts=1, next_retry_in_secs <=10, last_error
  заполнен; в app-логе (source app, stream stderr) "Туннель: соединение
  потеряно" (count растёт при повторах). После успешного spawn: state
  running, attempts=1 (число коротких сессий серии, не сброшено),
  next_retry_in_secs=null, app-лог "Туннель восстановлен (PID N)" (stderr).
  Попытка исчерпана: app-лог "Туннель: попытки исчерпаны (N)" (stderr),
  state failed.
  После здоровой сессии >= 60 с attempts=0, и только затем считаются новые
  короткие.
