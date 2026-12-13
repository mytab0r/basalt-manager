# Spec delta: basalt / basalt-restart-path

При архиве перенести в openspec/specs/basalt/spec.md (домена basalt ещё нет).

## ADDED requirements
- REQ-basalt-001: Авто-перезапуск Basalt использует тот же `basalt_path` и тот же
  `basalt_config_dir` из config, что и первичный запуск (`start_basalt`).
  Значения берутся из config в момент первичного запуска, а не перечитываются
  из файла в момент рестарта. Если `basalt_path` не задан, используется дефолт
  `basalt-server`, как и при первичном запуске. Если `basalt_config_dir`
  не задан, working directory не выставляется.

## Acceptance examples
- Given задан кастомный `basalt_path=/opt/basalt/bin/server` и `basalt_config_dir=/opt/basalt/cfg`,
  первичный запуск успешен, затем процесс Basalt завершается с ошибкой (не ручной стоп).
  When запускается авто-перезапуск.
  Then спавнится `/opt/basalt/bin/server` с working directory `/opt/basalt/cfg`,
  а не `basalt-server` из PATH.

- Given `basalt_path` не задан.
  When первичный запуск и последующий авто-перезапуск происходят.
  Then оба запускают `basalt-server` из PATH (поведение без изменений).

- Given пользователь остановил Basalt вручную (`manually_stopped`).
  When процесс завершается.
  Then авто-перезапуск не происходит независимо от значений пути.
