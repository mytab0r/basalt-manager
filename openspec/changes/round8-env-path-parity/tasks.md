# Tasks: round8-env-path-parity

## T1: Preview показывает PATH-префикс (lib.rs)
- [x] `LaunchConfig.env_prefix: Vec<String>` via `configured_env_paths`.
- [x] `render_display` prefixes PATH for non-empty env_prefix (PowerShell on Windows, POSIX on Unix).

## T2: Fail loud on missing env dir (lib.rs)
- [x] `validate_env_prefix_dirs` called in `start_basalt` before spawn; `%VAR%` skipped.

## T3: UI example matches script (App.tsx)
- [x] placeholder, пример и tooltip: `<папка basalt>\.venv\Lib\site-packages\nvidia\cu13\bin\x86_64`.

## T3b: Folder picker resolves the DLL dir (lib.rs, App.tsx)
- [x] `find_env_dll_dir`/`normalize_env_dir` from any ancestor; prefer dir with `cublasLt64_13.dll`.
- [x] `resolve_env_path_dir` command used by the picker; note "Найдено: ..." или предупреждение.
- [x] `configured_env_paths` нормализует запись-предка при запуске/предпросмотре.

## T4: Gates
- [x] cargo test --lib
- [x] tsc, vite build, node checks, check_no_emoji src/ (green)
