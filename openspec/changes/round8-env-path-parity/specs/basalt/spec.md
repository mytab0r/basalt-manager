# Spec delta: basalt / round8-env-path-parity

База: канон openspec/specs/basalt/spec.md (REQ-basalt-001..027).
MODIFIED: REQ-basalt-008, REQ-basalt-019.

## MODIFIED requirements

- REQ-basalt-008: `display` начинается с PATH-префикса, если `basalt_env_path`
  непуст: Windows `$env:PATH="<dirs>;$env:PATH"; ...`, Unix
  `PATH="<dirs>:$PATH" ...`; затем `cd "<dir>" && "<exe>" ...`.

- REQ-basalt-019: пример пути: `<папка basalt>\.venv\Lib\site-packages\nvidia\cu13\bin\x86_64`;
  start до spawn отклоняет несуществующий каталог из `basalt_env_path`
  (кроме записей с `%VAR%`) русской ошибкой с примером пути; preview
  показывает PATH-префикс.
