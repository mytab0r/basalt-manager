# Round 7: runtime parity with the owner's scripts (0.2.9)

Change: round7-runtime-parity

## Why

After v0.2.8 the owner reports on Windows:

1. `basalt.exe` started from the app dies immediately with a system dialog:
   missing `cublasLt64_13.dll`. The owner's scripts start the same exe without the error.
2. Starting Basalt through the app falls into a crash loop (restart, crash, restart);
   the Stop button is disabled while it is crash-looping, so the owner cannot stop it.
3. The tunnel logs flap: `Туннель восстановлен (PID X)` followed immediately by
   `соединение потеряно` and `remote port forwarding failed`, over and over. The tunnel
   error line stays in the card even after the connection recovered.
4. The logs have no time, so the order of events relative to the owner's actions is unreadable.
5. The Basalt config editor only surfaces keys already present in the file; the owner has to
   read docs to learn which keys exist.

## What changes

- Launch parity: PATH prefix from `basalt_env_path` is prepended to the inherited PATH and cwd
  is the config dir (already the case). The `cublasLt64_13.dll` dialog is the missing
  `basalt_env_path` setting (`<root>\.venv\Lib\site-packages\nvidia\cu13\bin\x86_64` in the
  reference script); the field hint now names the DLL failure so the owner sees the fix in the app.
  Verified on the owner's PC by the live test; no code change to PATH merging.
- Stop stays available for any app-spawned process, including a crash loop; a crash loop stops
  after the restart budget instead of spinning forever.
- Tunnel: a session shorter than the healthy threshold is a failed launch, not a lost
  connection: no `потеряно` log; the ssh stderr tail stays as `last_error` (crash reason).
  The error clears on the first stable session. `восстановлен` is logged only after a
  `потеряно` in that session.
- Log lines carry a timestamp; the drawer and copy show `[HH:MM:SS]`.
- The config editor shows every schema key by default (searchable, typed controls).

## Out of scope

- Detecting an external (script-started) tunnel and adopting it; remote port probing.
- Dynamic per-model capability checkboxes (vision/max-context) and computed max-context.
- Reading logs of a process started outside the app.

## Acceptance

- `cargo test --lib` green; `tsc`, `vite build`, node checks, `check_no_emoji src/` green.
- A tunnel session that dies in <60s produces no `Туннель: соединение потеряно` line and keeps
  its stderr tail as `last_error`; a stable session that then drops produces exactly one loss
  line and one error.
- `deriveServerUi({spawned: true, health_ok: false}).canStop === true`.
- Every `LogLine` from the backend has a non-zero `timestamp`; the drawer renders `[HH:MM:SS]`.
