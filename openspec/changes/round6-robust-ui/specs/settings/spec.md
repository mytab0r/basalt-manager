# Spec delta: settings (новая capability)

## Requirements

- REQ-settings-001: fixture `tests/fixtures/script_parity.json` без ключа
  (start: exe, config_file, env_path; tunnel: ssh_host, ssh_port, remote_spec,
  keepalive, restart_delay). Rust-тест строит argv launch/preview/ssh_args с
  временным secret-файлом и сверяет; reference/scripts.md ссылается на
  fixture. env_path проверяется как строка без нормализации разделителей.

- REQ-settings-002: поле API-ключа write-only. AppSettings: has_api_key,
  migration_error. Placeholder "Ключ сохранён" при has_api_key. Ввод нового
  снимает clear; кнопка "Очистить ключ" видна при has_api_key или вводе,
  ставит clear. В dirty: поля групп, непустой ввод, clear. Preview/start
  payload: `{...settings, ...(apiKeyInput?{basalt_api_key:apiKeyInput}:{})}`,
  clear не передаётся; preview пересчитывается при изменении apiKeyInput.
  Save: payload внутри settings с basalt_api_key и/или
  basalt_api_key_clear; после успеха apiKeyInput="", clear=false,
  has_api_key и basalt_extra_args из ответа. Ошибки клиентской валидации до
  invoke -> errorsByGroup, переход и фокус; backend Err -> общий тост/inline
  активной группы без маппинга по тексту. migration_error -> баннер в
  группе Запуск с кнопкой Повторить (loadSettings).

- REQ-settings-003: ручной `--api-key`/`--api-key=` в extra args при load и
  save мигрирует в secret-файл; из строки удаляются только byte-span
  токенов, остальной текст сохраняется байт-в-байт (без пересборки). Value в
  кавычках/с пробелами, незакрытая кавычка, несколько разных значений,
  конфликт с полем/новым ключом/clear -> Err русский, файлы не меняются,
  migration_error сохраняется. Одинаковые значения -> дедуп+strip; save
  возвращает очищенный basalt_extra_args, UI обновляет поле.

## Acceptance examples
- Given fixture + temp secret. Then launch argv содержит serve, --config,
  --api-key-file; preview равен; ssh argv 1:1.
- Given extra args `--ctx-size 8192 --api-key "sk-test" --threads 8`. Then
  Err (value в кавычках), migration_error, файлы прежние; после исправления
  на `--ctx-size 8192 --api-key sk-test --threads 8` и Save: секрет в файле,
  extra args `--ctx-size 8192 --threads 8`, поле UI обновлено.
- Given conflict manual vs новый ключ в Save. Then Err без записи.
