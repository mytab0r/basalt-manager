# Gate #1 (pre-code), tester review: round4-basalt-parity

Date: 2026-12-14
Scope reviewed: proposal.md, design.md, tasks.md, specs/basalt/spec.md, specs/ssh-tunnel/spec.md
against canonical openspec/specs/basalt/spec.md and openspec/specs/ssh-tunnel/spec.md,
the working tree, the Basalt public docs and the vendored schema source.
Method: all five artifacts read; every material file:line claim sampled against the tree;
fetched https://raw.githubusercontent.com/jesdga95/basalt/main/docs/configuration/index.md,
models.md and basalt_config.schema.json (schema sha256 918f75c04c4b34e5d9c2306328db52c19a825fdaa6170cdd76a618ae6641863f);
queried HF API with filter=basalt and ?blobs=true. No product code changed.

## Verdict

GATE #1: FAIL
3 blockers, 10 major, 12 minor.

The proposal, design and task streams are well structured, the two PowerShell scripts are
identifiable in the requirements, and the schema/HF facts I re-checked are mostly true.
The blocking problems are: a self-contradictory restart-attempt contract for the tunnel,
a canonical baseline that is not archived and still forbids the structured launch flags,
and a schema panel contract whose key count, type coverage and description check cannot be
implemented or tested as written.

GATE #2: not applicable (no implementation for this change yet).

archive-ready: no.

## Checklist

| Gate #1 criterion | Result | Evidence |
|---|---|---|
| proposal has problem / scope / acceptance | PASS | proposal.md:13-41, 42-85, 87-93, 95-148 |
| design has chosen and rejected approaches | PASS with caveat | design.md:3-22, 130-455; open placeholders in M-10 |
| tasks split by stream when front and back are parallel | PASS | tasks.md:20-94 backend, 96-146 frontend, 148-166 tests, 168-178 docs; interfaces frozen at 3-18 |
| delta specs are verifiable | FAIL | B-1, B-2, B-3; acceptance examples exist for all REQs but two contracts are untestable as written |
| no conflicts MODIFIED vs canonical / ADDED numbering | FAIL | B-2, M-3, M-4; REQ-basalt-017..021 and REQ-tunnel-004..006 are free numbers |
| all six owner requirements covered | PASS with gaps | coverage table below |
| no invented Basalt/HF facts | PASS | docs and HF re-measured; two citation errors only, N-1 |
| security / data safety | FAIL | M-5, M-6, M-9; M-7 blocks proof of PATH and key-file behaviour |
| testability: every task has a check, unit tests possible | FAIL | M-2, M-7, M-8; manual-only wording in N-12 |

## Canonical baseline check

| Item | Result |
|---|---|
| canonical basalt REQ-basalt-001..007 exists | PASS, openspec/specs/basalt/spec.md:6-70 |
| canonical ssh-tunnel REQ-tunnel-001..003 exists | PASS, openspec/specs/ssh-tunnel/spec.md:6-27 |
| round3 delta REQ-basalt-008..016 exists and is referenced | PASS, openspec/changes/ux-fixes-round3/specs/basalt/spec.md:10-231 |
| round3 delta archived into canonical | FAIL, still under openspec/changes; canonical stops at 007 |
| MODIFIED list matches existing REQs | PASS on numbers: 004,008,010,011,012,016 exist in round3 delta |
| ADDED numbers unused | PASS: basalt 017..021 and tunnel 004..006 are free |
| canonical 003 conflict with REQ-basalt-019 | FAIL, see B-2 |
| `--gguf` acceptance examples retired | PASS with wrong citation, N-1 |

## Owner requirement coverage

| Owner requirement | REQ / tasks | Verdict |
|---|---|---|
| `.basalt` in scan, catalog, search, download, badges, copy | REQ-017, B-1..B-5, F-7, F-9, D-1/D-2 | covered; badge proof gap M-8 |
| choose the exact quant file | REQ-016, B-4/B-5, F-7 | covered; offline test seam M-7 |
| launch parity (serve, config, api key, PATH, cwd, dedupe) | REQ-019, B-6..B-9 | covered with B-2, M-1, M-4, M-7 |
| tunnel 1:1 plus infinite retry/fixed delay | REQ-tunnel-004..006, B-10/B-11, F-6 | argv covered; retry contract B-1 |
| log panel (stdout+stderr, source, seq, clear, key redaction) | REQ-020, B-12..B-14, F-8 | covered; placeholders M-10, minor N-3..N-6 |
| full config schema (all keys, absent, add, raw, safe write) | REQ-021, F-1..F-3, F-10 | covered structurally; implementability B-3, M-2, M-3 |

## Verified facts (sampled)

| Claim | Actual | Verdict |
|---|---|---|
| HF `filter=basalt` returns Basalt repos without pipeline_tag | jesdga/Qwen3.8-Flash-Next-Basalt and jesdga/Qwen4-35B-A3B-Basalt, pipeline_tag None, tag basalt | PASS |
| repo has 11 `.basalt` siblings, 70..192 GB | 11 files, 70,405,386,113 .. 192,197,543,485 bytes | PASS |
| schema has 208 unique key names | 208 unique names (version 1, server 43, engine flags+model settings 162, models entry 164) | PASS |
| design schema block counts | server 43, modelSettings 28, engineFlags 134, models own keys 2, engine 162, models entry 164 | PASS |
| docs: api-key/api-key-file are CLI only, file keeps key out of process list | docs/configuration/index.md, server table and "How settings are given" | PASS |
| docs: `--model`/`--alias` do not go with `--config` | docs/configuration/index.md, "Precedence" paragraph | PASS, ignored by the change (M-4) |
| docs: model paths are relative to the config file | docs/configuration/index.md and models.md | PASS |
| code claims from proposal | lib.rs:135-147, 1441-1457, 1518-1539, 1615-1637, 172-202, 552-568, 634-661, 830-901, 921-928, 1128-1204, 1292-1330, 1794-1851; App.tsx:88-96, 182-217, 209-218, 291-296, 491-511, 722-760, 787-850, 983+, 1004-1007, 1151, 1404, 1745-1813 | PASS, with off-by-one citation errors N-1 |
| `.gguf` occurrences: 3 src, 63 lib.rs, 9 docs | measured 3 / 63 / 9 | PASS |

## Findings

### Blockers

| ID | Finding | Evidence | Fix |
|---|---|---|---|
| B-1 | Tunnel retry contract contradicts itself and removes the only mechanism that makes `restart_max_attempts` meaningful. The spec says a successful spawn resets the counter, yet the acceptance example says short-lived sessions exhaust 3 attempts. `ssh` spawns successfully against an unreachable host, so a spawn-reset counter never fires `tunnel-restart-failed`. Design also deletes `TUNNEL_HEALTHY_SESSION`/`tunnel_next_attempt`, and the existing test `tunnel_attempts_count_consecutive_short_sessions` is not in T-2, so cargo test breaks while the intended limit becomes untested. | specs/ssh-tunnel/spec.md:35-37 (spawn resets) vs :71-74 (3 short sessions fail); design.md:269-275; src-tauri/src/lib.rs:135-147, 621, 625, 2773-2786; tasks.md:72-81, 150-166 | Rewrite REQ-tunnel-005: a session alive at least the healthy threshold (60 s, keep the existing constant) resets the counter; a short session is a consecutive failure. Pin whether the limit counts relaunches or failures. Keep `tunnel_next_attempt` or an equivalent pure helper, update the existing test instead of deleting it, and add a supervisor test for fixed delay, Stop during the pause, and exhaustion for `>0`. |
| B-2 | The canonical baseline is still unarchived and contradicts the change. Canonical REQ-basalt-003 says structured flag fields are not added before a live `--help`, while REQ-basalt-019 adds serve/config/api-key-file; canonical REQ-basalt-004 still requires `.gguf`. The delta header claims all of 001..007 are unchanged except 004 and builds on the round3 delta that is still in changes/, so applying round4 against the current canonical specs is inconsistent and archive order is undefined. | openspec/specs/basalt/spec.md:25-36 (003), 38-44 (004); openspec/changes/round4-basalt-parity/specs/basalt/spec.md:3-8; openspec/changes/ux-fixes-round3/specs/basalt/spec.md:1-8; tasks.md:177-178 | Archive ux-fixes-round3 into canonical first, or add an explicit MODIFIED REQ-basalt-003 to this delta stating the docs-based structured launch flags (docs/configuration/index.md, not a live --help) and keeping the extra-args parser unchanged. Record archive order in D-3 and in the proposal baseline. |
| B-3 | The schema panel contract is not implementable or testable as written. (a) "208 keys" is a count of unique key names, but the panel renders paths per block: version 1 + server 43 + engine 162 + models entry 164 = 370 rows, more when several models exist. (b) The resolver and SchemaField type only mention `$ref`/`allOf` and boolean/number/string/enum, but the real schema has 15 enum keys with no `type`, 5 server keys as `anyOf` string|number or array, 245 keys typed string|number, 10 typed boolean|string|number, 2 string|integer, 2 string|integer|null, and const keys; the control mapping covers only some of them. (c) 7 rows have no description (version plus diag-gpu-ref, diag-gpu-trace, diag-sleep-refuse in engine and models), while F-10 says "non-empty description" without defining the expected count or the fallback. | specs/basalt/spec.md:172-184; design.md:331-353, 374-397; tasks.md:101-106, 141-144; measured schema (see facts) | Pin the count contract: 208 unique names, 370 schema rows (before real models expansion), script asserts both plus exact per-block counts. Require resolveSchemaNode to handle enum without type, `anyOf`, `const`, and `$ref` in items, with an explicit control table for every union found (fallback text Input, enum/const Listbox or readonly, multi-type number+string text). Accept the 7 description-less rows through the design fallback "Описание отсутствует в схеме" and make the script assert the exact allowed list, not "all non-empty". |

### Major

| ID | Finding | Evidence | Fix |
|---|---|---|---|
| M-1 | Design gives two different argv assembly algorithms. Steps 1-4 leave the user's leading `serve` inside extra args after the structural flags, while the following "Решение" moves serve first and strips the leading serve. It also never states precedence when extra args already contain `--api-key`/`--api-key-file` while `basalt_api_key` is set (`needs_api_key_file` must be false); dedupe tests for `--config=`, `--api-key=`, `--api-key-file=`, and a trailing `--config` are not listed. | design.md:202-215; specs/basalt/spec.md:138-145; tasks.md:48-53 | Replace both paragraphs with the single spec algorithm: `[serve]? + [--config, file]? + [--api-key-file, path]? + extra_without_leading_serve`; define `needs_api_key_file = want_key && !has_key`; add the four dedupe variants to `launch_config_dedupes_manual_flags`. |
| M-2 | Creating an absent `models[0]` fails when the file already has `"models": []`. `check_types` rejects any array length change, and design assumes new paths are accepted by type. A schema valid config with an empty models array cannot be extended from the panel, although REQ-021 promises absent keys can be set. | src-tauri/src/lib.rs:1615-1637 (array arm at 1625-1634); design.md:385-394; specs/basalt/spec.md:267-272 | Decide and write: allow appending elements to an existing array in `check_types` (existing indices keep strict type checks, appended elements are validated by the new control type) or explicitly scope absent `models[0]` to "array absent only". Add a `write_basalt_config_core` test for `models: []` -> one entry, and a negative test for changing an existing element type. |
| M-3 | The config panel still defaults to `<basalt_config_dir>/basalt_config.json` and ignores the new launch setting `basalt_config_file`. The owner sets the config file once in Settings, then the panel opens and edits a different file. | specs/basalt/spec.md:43-45; design.md:416-421; src/App.tsx:538-541 | Change REQ-basalt-010: initial file = `basalt_config_file` when set, else `<basalt_config_dir>/basalt_config.json`; label the session picker as an override for this panel; add an acceptance example showing both fields diverge and the panel follows Settings. |
| M-4 | The Server hint tells the user to add `--model` to extra args; with `--config` set Basalt refuses `--model`/`--alias`, so following the product's own advice breaks the launch. Dedupe covers only serve/config/api-key. | src/App.tsx:1004-1007; docs/configuration/index.md, "Precedence"; specs/basalt/spec.md:138-145; tasks.md:48-53 | When `basalt_config_file` is set, replace the hint with "models come from the config file"; either warn on `--model`/`--alias` in extra args or let the backend reject the combination with a Russian message. Add an acceptance example. |
| M-5 | The new secret is stored plaintext in config.json, but `save_config` writes with default permissions (`std::fs::write`), typically 0644 on Unix. The proposal only notes "depends on OS permissions". The key file is 0600, the config holding the same key is not. | src-tauri/src/lib.rs:1518-1539; proposal.md:160-164; design.md:438-442; tasks.md:54-61 | Set config.json to 0600 on Unix in save_config (at least when `basalt_api_key` is non-empty) and set the app config/run directories to 0700; document Windows ACL handling and the remaining risk. Add a Unix permissions test for both config.json and run/api-key. |
| M-6 | New network commands build URLs from the raw `model_id`. `list_model_files` and `download_model` accept any string, including `..`, `?`, `#`, scheme-like text, so the HF path or query can be redirected, while `rfilename` is validated. | design.md:160-177; src-tauri/src/lib.rs:1128-1131, 1162-1177; tasks.md:36-47 | Validate `model_id` as `owner/name` (no leading `-` or slash, no `..`, no control chars, no `?`/`#`, exactly one slash) before any URL; reuse in list_model_files, download_model and get_model_info. Add tests for `../x`, `a?b/c`, `a#b/c`, `a/b/c`. |
| M-7 | Several promised tests cannot run offline or on CI as designed. (a) `download_model` performs the sibling fetch inside the command, so "accepts repo file" needs network; pure helpers `basalt_files_from_siblings(&Value)` and `validate_rfilename(rfilename, &[ModelFile])` are not specified. (b) The 0600/cleanup test uses `run_api_key_path()` based on `dirs::config_dir`, so it touches the real user config; a path-taking helper is needed (`run_api_key_path_in(base)`, `write_api_key_file(path, key)`). (c) `build_env_path` has one argument in the interface and two in the verification, and `std::env::split_paths` on Linux cannot test the Windows `;` separator; a separator-parameterized pure splitter or an explicit Windows-only test is required. (d) No test covers the supervisor delay, Stop during pause, or the `>0` limit. | design.md:60-128, 457-484; tasks.md:36-47, 54-68, 150-166; src-tauri/src/lib.rs:1615, 2210 (test_dir) | Name the pure helpers and test them with fixtures; split key-file path from base dir and test under `test_dir`; make the PATH splitter pure with an explicit separator (or document a Windows-only CI job) and add a spawn-stub env test; add one supervisor test using a short delay and a fake ssh. |
| M-8 | Modified REQ-basalt-012 has no acceptance example and the normalization does not cover the canonical real files. `Qwen3.8-FN-Q8_0.basalt` from `jesdga/Qwen3.8-Flash-Next-Basalt` yields no exact and no family badge because FN != Flash-Next; quant suffixes `UD-IQ1_M`, `UD-IQ2_XS`, `UD-Q4_K_XL` are only partly covered by the listed patterns, leaving `-UD` in the family key. B-2 has one function test only. | specs/basalt/spec.md:73-85; design.md:139-143; tasks.md:29-31; measured siblings | Add acceptance examples: repo `Qwen4-35B-A3B-Basalt` + local `Qwen4-35B-A3B-Q8_0.basalt` -> family; repo `jesdga/Qwen3.8-Flash-Next-Basalt` + local `Qwen3.8-FN-Q8_0.basalt` -> documented no badge; extend the quant regex for `UD-(?:IQ|Q)...`, `NVFP4(?:-DQ\d+_K)?`, `DQ\d+(_K)?`, `Q8_0`; add these names to B-2. |
| M-9 | Key-file lifecycle is inconsistent across artifacts and unsafe with two app instances. Design cleans up on spawn failure and supervisor exhaustion; tasks list only Stop, tray quit and setup; the spec omits failure/exhaustion. The startup cleanup deletes the shared `run/api-key`, which a second running manager instance may still need (`ssh_host`-style singleton guard is absent). | design.md:216-228, 244-248; tasks.md:54-61; specs/basalt/spec.md:128-135; src-tauri/src/lib.rs:50-60 (quit) | Add cleanup on spawn error and on basalt supervisor exhaustion to spec and tasks with a test. Either add the single-instance plugin, or use `<config>/basalt-manager/run/api-key.<pid>` and delete only this process's file; keep setup cleanup for stale files older than a threshold. |
| M-10 | Design still contains open questions instead of decisions: whether stdout is echoed to stderr logs, `role="log"` vs `region`, ordering of absent rows, and a "~30 keys" list that is never enumerated. These decide user visible output and test expectations. | design.md:300-306, 314-317, 349-353, 356-363 | Resolve in design: buffer only (no eprintln for stdout; keep stderr echo), `role="region" aria-label="Лог процессов" aria-live="off"`, schema order with "не задано" badge, and the exact RU_HINTS key list in tasks. |

### Minor

| ID | Finding | Evidence | Fix |
|---|---|---|---|
| N-1 | Wrong citations: `resolveJsonModule` is tsconfig line 10, not 17; canonical spec 104-118 mixes model examples with config-corrupt and Save examples, while the `.gguf` examples are 104-110. | design.md:57-58; specs/basalt/spec.md:188-190; tsconfig.json:10; openspec/specs/basalt/spec.md:104-122 | Correct the line ranges; cite 104-110 for the model examples. |
| N-2 | Tasks F-2 references a non-existent "F-12" for the schema script. | tasks.md:106 | Reference F-10. |
| N-3 | The tunnel restart toast hardcodes "через 10 секунд" and will lie for any other `restart_delay_secs`. | src/App.tsx:433; tasks.md:122-125 | Use the saved delay in the event/toast or pass it in the event payload. |
| N-4 | `restart_delay_secs=0` is accepted and means an immediate relaunch loop, which can hammer CPU and the host. | specs/ssh-tunnel/spec.md:27-40; design.md:269-274 | Add a minimum 1 s floor or an explicit UI warning that 0 disables the pause; test the floor. |
| N-5 | Basalt docs allow `//` comments in a config file; `read_basalt_config` uses serde_json and rejects them, so a valid owner file cannot be opened in the panel. | docs/configuration/index.md, "A config file ... // starts a comment"; src-tauri/src/lib.rs:1735-1742 | State it as an out-of-scope limit, or strip comments before parse and document that Save drops them. Do not silently claim "full schema support" for commented files. |
| N-6 | Literal-secret replacement mangles logs for very short keys (a 1-3 character key replaces every occurrence). | design.md:288-299; specs/basalt/spec.md:158-162 | Mask literal values only above a minimum length or on token boundaries; add a short-key test and a stated limit. |
| N-7 | QA-4 wording "api-key не попадает в argv, display" is ambiguous: the `--api-key-file` path is in argv and display by design. | proposal.md:109-115; specs/basalt/spec.md:128-135 | State explicitly "the key value never appears; the key file path may". |
| N-8 | Hand-edited config with `restart_delay_secs` > 3600 or non-numeric is silently replaced by defaults at start; validation only runs in save_settings. | design.md:264-268; src-tauri/src/lib.rs:525-547 | Validate ranges in `parse_tunnel_launch` too (like validate_port), or document the read fallback. |
| N-9 | Sibling handling is not pinned: size-less .basalt entries "skip or 0?" and non-2xx/network errors for list_model_files/browse/search. | design.md:163-166; tasks.md:36-40; specs/basalt/spec.md:119-122 | Decide: keep entries with `size_bytes=0`, sort 0 last; return Err on non-2xx, network and parse errors for all three commands; add a test fixture. |
| N-10 | `current_secret` is refreshed before spawn/restart only; changing the key in Settings while Basalt runs leaves new-key redaction stale. | design.md:295-299; tasks.md:92-94 | Refresh `current_secret` in save_settings as well, or document that the new key is not live until restart; add a test. |
| N-11 | The model file picker panel has no explicit widget semantics: radio group, roving focus, Escape/Enter, announcement of the chosen file. UI gate alone does not pin it. | tasks.md:126-131; design.md:178-184, 429-432 | Specify `role="radiogroup"` + arrow keys + focus return to the Download button; add it to F-7 and F-11. |
| N-12 | Two tasks are "manual check" without a runnable artifact: F-3 "ручной сценарий", F-11 "ручная проверка UI-гейта". F-11 names viewports and states but not the harness or commands. | tasks.md:107-113, 145-146 | Point to the project UI checklist and concrete commands (build, screenshots at 375/768/1280, keyboard pass), or make them scriptable; map each to QA-10/QA-11. |

## Security and data-safety review

- Secret storage: FAIL until M-5. The key moves from a 0600 run file into config.json written with default permissions; the proposal documents the risk but sets no mitigation. Masking in UI/preview/logs is specified well otherwise (design.md:234-240, 288-299).
- Secret propagation: the key value never enters argv by design; `--api-key-file` is the documented mechanism (docs/configuration/index.md). Path visibility in the preview is acceptable but the QA wording must say so (N-7).
- Key file: 0600 on Unix specified; Windows ACL is untested and should be stated as an assumption. Startup cleanup race and missing failure-path cleanup are M-9.
- Network surface: download host is fixed to huggingface.co, redirects follow the HF CDN; rfilename is validated by basename, no `..`/`\`, extension and sibling membership, which is sound. The missing `model_id` validation is M-6. No new listener, no new dependency.
- PATH prefix: prepending configured directories and appending the inherited PATH is correct; empty segments skipped. Proof is blocked by M-7 (Windows separator) and should include the inherited value unchanged when empty (test already named in B-8).
- Logs: redaction covers the existing regex, the literal current key, and `--api-key`/`--api-key-file` forms. Limits: short-key over-redaction (N-6), stale secret after a Settings change (N-10), and the stdout echo policy left open (M-10). No log file is written, so nothing is committed.
- Data files: the write path (stamp, .bak, atomic, readonly, symlink, permissions, .old recovery) is untouched, which is correct. The one interaction with the new feature is the array-growth guard (M-2).

## Assumptions and limits

- The schema hash is a snapshot of `main` on 2026-12-14; updating the vendored file requires re-running the counts in B-3.
- HF measurements used the public API without authentication; counts can change.
- I did not execute cargo test, npm build or any UI: this is a pre-code review, so GATE #2 is not applicable and no runtime evidence exists yet.
- I did not verify the two PowerShell scripts themselves (not in the repo); parity is judged against the argv in the task statement and the public docs.
