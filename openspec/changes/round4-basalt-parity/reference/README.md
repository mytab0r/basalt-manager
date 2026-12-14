# Reference: owner scripts

Сами `.ps1` в репозиторий не кладутся: они содержат секрет и ключи владельца.
Здесь зафиксирован точный argv, с которым change обязан совпасть. Живой
Windows-прогон не выполнен.

## start-basalt.ps1

PATH-префикс перед запуском:

```text
<venv>\nvidia\cu13\bin\x86_64
```

Команда (значение ключа заменено):

```text
basalt.exe serve --config "D:\Claude\basalt\basalt_config.json" --api-key <REDACTED>
```

Приложение воспроизводит это как:

```text
<basalt_path> serve --config <effective config> --api-key-file <run>/api-key.<pid> <extra args>
```

`basalt_env_path` задаёт PATH-префикс. Значение ключа в argv приложения не
попадает.

## tunnel-to-vps.ps1

Команда:

```text
ssh -N -T -p 2222 -o BatchMode=yes -o ServerAliveInterval=30 -o ServerAliveCountMax=3 -o ExitOnForwardFailure=yes -o StrictHostKeyChecking=accept-new -R 172.19.0.1:8090:127.0.0.1:8080 root@167.99.134.201
```

После обрыва скрипт ждёт 10 секунд и повторяет без ограничения числа попыток.
В приложении это `tunnel.restart_delay_secs=10` и
`tunnel.restart_max_attempts=0`; лимит `>0` считает последовательные короткие
сессии (порог 60 секунд), а не успешные spawn.
