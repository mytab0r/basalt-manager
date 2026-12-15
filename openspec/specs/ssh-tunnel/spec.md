# Spec: ssh-tunnel

Область: universal reverse SSH туннель. Архивировано из changes: ui-ux-overhaul (2026-12-14), round4-basalt-parity (2026-12-15).

## Requirements

- REQ-tunnel-001: Список SSH-хостов из ~/.ssh/config загружается автоматически.
  Триггер единственный: открытие вкладки Settings (mount секции Settings).
  Успех кэшируется на сессию: повторное открытие не перезагружает. Ошибка
  НЕ кэшируется: в попапе retry-кнопка перезагружает список, успех после
  retry кэшируется. Отдельной кнопки поиска в UI нет (существующая реализация
  грузит только по кнопке Search в src/App.tsx:266-276, подлежит замене).
  Состояния: loading, empty (нет хостов), error (не удалось прочитать);
  каждое показывается внутри списка.

- REQ-tunnel-002: Выбор хоста в списке заполняет поля туннеля: ssh_host =
  `user@host` если user задан, иначе host, иначе имя хоста; ssh_port = port
  из конфига если задан и больше 0, иначе текущее значение поля. Ручное
  редактирование полей после выбора не блокируется.

- REQ-tunnel-003: keepalive_secs настраивается в Settings числовым полем,
  сохраняется в config.tunnel.keepalive_secs и применяется при старте туннеля
  и в supervisor при перезапуске (ServerAliveInterval). Значение по умолчанию
  30, диапазон 0..=3600, валидация на бэкенде в save_settings. 0 = отключён
  (ServerAliveInterval=0), 0 не подменяется дефолтом 30. Нечисловое или вне
  диапазона значение отклоняется при сохранении ошибкой на русском; поле
  нельзя молча подменить дефолтом при очистке.

- REQ-tunnel-004: argv ssh 1:1 со скриптом `tunnel-to-vps.ps1`:
  `ssh -N -T -p <port> -o BatchMode=yes -o ServerAliveInterval=<keepalive>
  -o ServerAliveCountMax=3 -o ExitOnForwardFailure=yes
  -o StrictHostKeyChecking=accept-new -R <remote_spec> <ssh_host>`.
  Флаги и порядок фиксированы; `ssh_args` - чистая функция для теста.
  `--` не добавляется; `ssh_host`, начинающийся с `-`, отклоняется до spawn.
  `ssh` stdin null (`Stdio::null()`), stdout и stderr piped
  (REQ-basalt-020). Настройки воспроизводят скрипт: `ssh_host` (`user@host`),
  `ssh_port` (пример 2222; дефолт бэкенда при отсутствии поля 22),
  `remote_spec` (пример `172.19.0.1:8090:127.0.0.1:8080`), `keepalive_secs`
  30. Уже совпадающие элементы: `-N -T -p`, `BatchMode=yes`,
  `ServerAliveCountMax=3`, `ExitOnForwardFailure=yes`,
  `StrictHostKeyChecking=accept-new`, `-R <spec> <host>`,
  `ServerAliveInterval=<keepalive>`. Отличавшиеся: лишний `--`, stdin,
  задержка/лимит перезапуска.

- REQ-tunnel-005: перезапуск supervisor:
  (а) `tunnel.restart_delay_secs` (u64, default 10, диапазон 1..=3600;
  0 и любое вне диапазона -> русская ошибка "минимум 1 с" для 0) -
  фиксированная пауза, как `sleep 10` в скрипте;
  (б) `tunnel.restart_max_attempts` (u64, default 0 = без лимита, диапазон
  0..=1000): `>0` - предел последовательных коротких сессий и ошибок spawn;
  при `failures >= max` эмитится `tunnel-restart-failed` с payload,
  active=false, cleanup, новых spawn нет; `0` - бесконечный повтор, failed не
  эмитится;
  (в) `TUNNEL_HEALTHY_SESSION=60s`; `tunnel_next_attempt(attempts, session)`:
  session >= 60s -> 0 (серия сброшена); иначе attempts + 1. Успешный spawn
  сам по себе счётчик НЕ сбрасывает (ssh спавнится и против недоступного
  хоста). Supervisor: `failures = tunnel_next_attempt(failures, session)`;
  если `restart_max_attempts > 0 && failures >= max` -> failed, иначе
  респавн. Ошибка spawn: `failures = tunnel_next_attempt(failures, 0)` (то
  есть +1), затем проверка лимита. Существующий unit-тест
  `tunnel_attempts_count_consecutive_short_sessions` (`lib.rs:2774-2786`)
  сохраняется/переименовывается с явной ссылкой и обновляется под 0-based
  семантику (long -> 0, short -> attempts+1);
  (г) supervisor берёт `TunnelLaunch`, захваченный в `start_tunnel`, включая
  delay/max; пауза прерывается Stop (проверка `active` по секундам), после
  Stop новых spawn нет; keepalive применяется к каждому перезапуску;
  (д) валидация в `save_settings` И в `parse_tunnel_launch`: отсутствующий
  ключ -> дефолт (10/0); присутствующий нечисловой/строковый/отрицательный/
  дробный/null или вне диапазона -> Err на русском (не молчаливый дефолт).
  Acceptance: max=3, spawn ok, ssh exit через 1с, три короткие сессии ->
  failed; после здоровой сессии (>=60с) счётчик 0 и снова нужны max коротких.

- REQ-tunnel-006: UI настроек туннеля: "Задержка перезапуска (с)" (number,
  default 10, 1..3600) и "Максимум попыток (0 = без лимита)" (number,
  default 0, 0..1000). Ошибки inline и блокируют Save с тостом на русском,
  как `keepalive_secs`. `DEFAULT_TUNNEL` содержит
  `restart_delay_secs: 10`, `restart_max_attempts: 0`; старые настройки без
  полей получают дефолты; Save отправляет оба поля в `tunnel`. Событие
  `tunnel-restarting` несёт фактическую задержку в payload `{ delay_secs }`;
  toast не хардкодит "10 секунд" и берёт задержку из события (fallback 10).

## Acceptance examples

- Given в ~/.ssh/config есть хосты, пользователь открывает Settings и список хостов.
  When список открывается первый раз.
  Then хосты загружены без нажатия отдельной кнопки; в UI кнопки Search нет.

- Given ~/.ssh/config не существует или пуст.
  When открывается список хостов.
  Then показано empty состояние "В ~/.ssh/config нет хостов, заполните вручную".

- Given хост `myserver` с HostName 10.0.0.5, Port 2222, User root.
  When пользователь выбирает его в списке.
  Then ssh_host = `root@10.0.0.5`, ssh_port = 2222; поля можно отредактировать.

- Given keepalive_secs = 60 сохранён в Settings, приложение перезапущено.
  When туннель запущен.
  Then ssh процесс содержит `-o ServerAliveInterval=60`; после падения туннеля
  supervisor перезапускает ssh с тем же интервалом.

- Given keepalive_secs = 0 сохранён в Settings.
  When туннель запущен.
  Then ssh процесс содержит `-o ServerAliveInterval=0` (отключён), 0 в
  config не подменён дефолтом 30.

- Given поле ssh_port очищено пользователем.
  When пользователь сохраняет настройки.
  Then сохранение отклоняется с ошибкой на русском; значение 22 молча не подставляется.

- Given `tunnel = { ssh_host: "root@167.99.134.201", ssh_port: 2222,
  remote_spec: "172.19.0.1:8090:127.0.0.1:8080", keepalive_secs: 30 }`.
  When `ssh_args`.
  Then ровно `["-N", "-T", "-p", "2222", "-o", "BatchMode=yes", "-o",
  "ServerAliveInterval=30", "-o", "ServerAliveCountMax=3", "-o",
  "ExitOnForwardFailure=yes", "-o", "StrictHostKeyChecking=accept-new",
  "-R", "172.19.0.1:8090:127.0.0.1:8080", "root@167.99.134.201"]`; stdin
  null, stdout/stderr piped.

- Given `ssh_host = "-oProxyCommand=evil"`.
  When `start_tunnel`/`parse_tunnel_launch`.
  Then Err до spawn, ssh не запущен.

- Given `restart_delay_secs=10`, `restart_max_attempts=0`, ssh падает через
  1с много раз.
  When supervisor.
  Then пауза ровно 10с каждый раз, повтор бесконечный, failed не эмитится.

- Given `restart_max_attempts=3`, spawn ok, ssh exit через 1с.
  When supervisor.
  Then 1-я короткая: failures=1 (<3) relaunch; 2-я=2 relaunch; 3-я=3
  (>=3) -> `tunnel-restart-failed`, 4-го spawn нет.

- Given сессия длилась 61с, затем короткие при max=3.
  When `tunnel_next_attempt`.
  Then длинная сбрасывает серию в 0; после неё снова нужны три короткие
  сессии (failures 1,2,3) до failed.

- Given ошибка spawn при failures=2 и max=3.
  When `tunnel_next_attempt(failures, 0)`.
  Then failures=3 >=3 -> failed, без бесконечного цикла.

- Given supervisor в паузе 10с.
  When Stop.
  Then пауза прерывается в течение 1с, новых spawn нет.

- Given `restart_delay_secs=0` или 4000, или `restart_max_attempts=1001`,
  или hand-edited `restart_delay_secs: "abc"`, `-1`, `1.5`, `null`.
  When Save или `parse_tunnel_launch`.
  Then русская ошибка; 0 -> "минимум 1 с"; нечисловое/вне диапазона не
  подменяется дефолтом, ssh не запускается.

- Given отсутствуют `restart_delay_secs`/`restart_max_attempts`.
  When `parse_tunnel_launch`.
  Then дефолты 10 и 0.

- Given `tunnel-restarting` с payload `{ delay_secs: 15 }`.
  When тост.
  Then текст говорит 15с, не 10.

## History

- 2026-12-14: создано слиянием из changes/ui-ux-overhaul.
- 2026-12-15: слито из changes/round4-basalt-parity (ADDED REQ-tunnel-004..006,
  acceptance-примеры).