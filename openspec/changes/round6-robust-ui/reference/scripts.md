# Референс: настройки скриптов владельца (без секретов)

Снято 2026-12-14 из start-basalt.ps1 и tunnel-to-vps.ps1. API-ключ намеренно не сохранён: значение живёт только на Windows-ПК владельца и передаётся через поле «API-ключ» (`--api-key-file`). Машинный эквивалент без секрета: `tests/fixtures/script_parity.json` (сверяется Rust-тестом `script_parity_fixture`).

## start-basalt.ps1

- PATH-префикс: `<root>\.venv\Lib\site-packages\nvidia\cu13\bin\x86_64`
- Команда: `basalt.exe serve --config "D:\Claude\basalt\basalt_config.json" --api-key <secret>`
- Эквивалент в приложении: exe = `basalt.exe`, cwd/serve по умолчанию, `basalt_config_file = D:\Claude\basalt\basalt_config.json`, `basalt_api_key` (маскируется), `basalt_env_path` = путь выше. Запуск: `serve --config <cfg> --api-key-file <0600 файл>`.

## tunnel-to-vps.ps1

- Команда: `ssh -N -T -p 2222 -o BatchMode=yes -o ServerAliveInterval=30 -o ServerAliveCountMax=3 -o ExitOnForwardFailure=yes -o StrictHostKeyChecking=accept-new -R 172.19.0.1:8090:127.0.0.1:8080 root@167.99.134.201`
- Повтор в цикле: пауза 10 секунд после обрыва.
- Эквивалент в приложении: `ssh_host = root@167.99.134.201`, `ssh_port = 2222`, `remote_spec = 172.19.0.1:8090:127.0.0.1:8080`, `keepalive_secs = 30`, `restart_delay_secs = 10`.

## Требования к паритету

- Повторять оба сценария без ручных скриптов.
- Секрет не попадает в argv/логи/UI.
- Обрывы соединения (ssh, health) обрабатываются без спама ошибок в логах и UI.
