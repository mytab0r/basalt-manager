# Round 8: PATH-префикс виден и проверяется (0.2.10)

Change: round8-env-path-parity

## Why

Владелец на Windows: basalt.exe падает с диалогом про `cublasLt64_13.dll`.
Код запуска PATH из `basalt_env_path` реально склеивает и применяет (start,
restart), но:
1. `display` предпросмотра не показывает PATH-префикс, поэтому команда в
   приложении не совпадает со `start-basalt.ps1` и проверить префикс в UI
   нельзя.
2. placeholder/пример поля `basalt_env_path` в UI: `C:\venv\nvidia\cu13\bin\x86_64`
   без `.venv\Lib\site-packages`; скрипт использует
   `<root>\.venv\Lib\site-packages\nvidia\cu13\bin\x86_64`. Введя пример,
   владелец получает несуществующий каталог и тот же диалог.
3. Несуществующий каталог из `basalt_env_path` не ловится до spawn: процесс
   падает в crash-loop.
4. Кнопка выбора папки вставляла выбранный каталог как есть, хотя DLL лежат
   глубже (`nvidia\cu13\bin\x86_64`): выбор корня basalt/.venv давал
   нерабочее значение, и владелец вручную дописывал хвост.

## What changes

- `render_display`: при непустом `basalt_env_path` префикс идёт перед командой:
  `$env:PATH="<dirs>;$env:PATH"; cd ... && ...` (Windows) /
  `PATH="<dirs>:$PATH" cd ... && ...` (Unix).
- `start_basalt`: до spawn каждый каталог префикса (кроме `%VAR%`) проверяется
  `is_dir`; иначе русская ошибка с примером правильного пути.
- UI: placeholder, пример и подсказка поля показывают
  `<папка basalt>\.venv\Lib\site-packages\nvidia\cu13\bin\x86_64`.
- Резолвер папки: кнопка выбора и `launch_config` находят
  `nvidia\cu13\bin\x86_64` от любой выбранной папки (basalt, .venv,
  site-packages, nvidia, cu13, bin, x86_64), приоритет каталогу с
  `cublasLt64_13.dll`; UI пишет «Найдено: ...» или предупреждение, если
  структура не найдена.

## Out of scope

- Проверка наличия конкретной DLL при Start (кроме выбора в пикере).

## Acceptance

- `cargo test --lib`, `tsc`, `vite build`, node-чеки, `check_no_emoji src/`.
- `merge_env_path_separators` + новые тесты display/env_prefix/валидации.
