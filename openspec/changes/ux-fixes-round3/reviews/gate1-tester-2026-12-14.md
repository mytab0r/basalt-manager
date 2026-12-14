# Gate #1 (pre-code), tester review: ux-fixes-round3

Date: 2026-12-14
Scope reviewed: proposal.md, design.md, tasks.md, specs/basalt/spec.md
Method: read all four artifacts, then verified every sampled file:line claim against
the working tree. No code was changed. Nothing was executed (pre-code change has no
implementation and no UI yet), so all verdicts are document-level evidence.

## Verdict

GATE #1: FAIL
4 blockers, 7 major, 9 minor. The proposal, design options and task streams are
sound and the acceptance set is fully mapped; the failures are in archive baseline,
spec consistency against the existing canonical spec, and data-safety of the
config write path.

GATE #2: not applicable (no implementation yet).

archive-ready: no (this change is not archive-ready either; see G1-01).

## Checklist

| Gate #1 criterion | Result | Evidence |
|---|---|---|
| proposal has problem / scope / acceptance | PASS | proposal.md:9-75, 77-101, 103-123, 125-137 |
| design has chosen and rejected approaches | PASS | design.md:31-129 (A chosen, B and C rejected per item) |
| tasks split by stream when front and back are parallel | PASS with caveat | tasks.md:3 (backend), 43 (frontend), 68 (docs), 79 (QA); caveat G1-13 |
| delta specs are verifiable | FAIL | G1-02, G1-07, G1-08; acceptance examples exist for all 7 reqs but conflict with canonical spec |
| UI states described (loading/empty/error) | FAIL | G1-07 |
| security / data safety | FAIL | G1-03, G1-04, G1-10 |
| dependency claim "shlex, no transitive deps" | PASS | verified offline from registry cache, see Assumptions |

## File:line claim verification (sampled 20)

| # | Claim (source) | Actual | Verdict |
|---|---|---|---|
| 1 | lib.rs:169 args = build_basalt_args (proposal:13) | lib.rs:169 exact | PASS |
| 2 | lib.rs:179-184 Command::new(exe), args, current_dir (proposal:13) | 179 Command::new(&exe), 184 current_dir(dir) | PASS |
| 3 | lib.rs:204-206 restart exe/dir/args captured (proposal:16) | 204-206 exact | PASS |
| 4 | lib.rs:260-265 restart uses same exe/dir/args (proposal:16) | 260 Command::new(&restart_exe), 264-265 current_dir | PASS |
| 5 | lib.rs:1022-1026 resolve_basalt_launch (proposal:142) | 1022-1026 exact | PASS |
| 6 | lib.rs:1028-1034 build_basalt_args + split_whitespace (proposal:71) | doc 1028, fn 1029-1035, split at 1033 | PASS with off-by-one |
| 7 | lib.rs:837-842 download_model + models_dir (proposal:144) | 837 fn, 838-840 dirs::download_dir().join("basalt-models") | PASS |
| 8 | lib.rs:884-885 models_dir (proposal:144) | 884-885 are file_path/part_path, models_dir is 838-840 | FAIL (mislabelled) |
| 9 | lib.rs:970-975 list_local_models + models_dir (proposal:145) | 970 fn, 973 join | PASS |
| 10 | lib.rs:979-996 read_dir scan unsorted (proposal:68) | 979 read_dir, no sort in 979-996 | PASS |
| 11 | lib.rs:689-753 browse_models (proposal:147) | 689 fn, closes 754 | PASS |
| 12 | lib.rs:746, 751 sort by downloads (proposal:66) | 746 groups.sort_by downloads, 751 models.sort_by downloads | PASS |
| 13 | lib.rs:622-643 "ModelInfo/ModelGroup/LocalModelInfo" (proposal:146) | ModelInfo 622-629, ModelGroup 634-639; LocalModelInfo is at 964-967 | FAIL (LocalModelInfo not in range) |
| 14 | lib.rs:1049-1067 save_config, .bak only on broken JSON (proposal:149) | 1049 fn, .bak at 1054-1060, write 1062 | PASS |
| 15 | lib.rs:1016-1020 config_path (proposal:148) | 1016-1020 exact | PASS |
| 16 | App.tsx:999-1007 exe is a plain Input (proposal:22) | 999 value, Input starts 997; 1007 is next field label | PASS with range slop |
| 17 | App.tsx:1029-1031 open({directory:true}) (proposal:23) | dialog call at 1030 | PASS with off-by-one |
| 18 | App.tsx:1056-1071 extra-args field and "без кавычек" hint (proposal:153) | 1057 tooltip, 1070 paragraph | PASS |
| 19 | App.tsx:1195-1229 ModelRow always Download (proposal:154) | 1195 fn, Download icon 1222, no downloaded check | PASS |
| 20 | App.tsx:819-850 local list render; 260-265 loadLocalModels; 446-465 handleDownload (proposal:155-156) | 818 comment, 819 section; 260 loadLocalModels; 446-465 handleDownload | PASS |
| 21 | Cargo.toml:15-29 deps, shlex absent (proposal:75) | deps 15-29, no shlex | PASS |
| 22 | capabilities/default.json:9 dialog:default (proposal:23) | line 9 "dialog:default" | PASS |
| 23 | App.tsx:61-64 AppSettings 4 basalt fields (proposal:150) | 61-64 exact | PASS |
| 24 | design: ModelInfo fields incl. pipeline_tag/description (design:26) | 622-629 matches | PASS |

Substance of every claim holds; the two FAIL rows are reference-list labels, not
design decisions.

## Acceptance coverage (8 criteria in proposal:103-123)

| AC | Covered by | Verdict |
|---|---|---|
| 1 preview line, backend source of truth | B-4, B-5, B-6, F-2 | covered |
| 2 exe file picker, manual input kept | F-1, QA-3 | covered (but G1-05) |
| 3 config panel, .bak before first write | B-13, B-14, F-3 | covered (but G1-03, G1-04, G1-07) |
| 4 one models-dir resolver | B-7, B-8 | covered |
| 5 catalog badge + sort downloaded first | B-11, B-12, F-5, F-6 | covered |
| 6 one comparator both lists | B-9, B-10, F-6 | covered |
| 7 quoted --api-key -> one token | B-1, B-2, B-3 | covered (but G1-06) |
| 8 cargo test + tsc/build green | QA-1, QA-2 | covered |

Tasks without an acceptance criterion (mapping gaps):
- D-1, D-2, D-3 (docs / archive), QA-4 (owner-machine check): no AC row.
- F-4 (hint text) is required by REQ-basalt-003 but has no AC bullet; it is only
  implied by AC 7. Minor.
- B-5 and B-15 (command registration) are implementation steps, implied by AC 1/3.

## Findings

| ID | Sev | Claim | Evidence (file:line) | Fix |
|---|---|---|---|---|
| G1-01 | blocker | Delta and D-2 claim the basalt domain does not exist and deltas are not archived. | openspec/changes/ux-fixes-round3/specs/basalt/spec.md:3-6; tasks.md:72-74; canonical openspec/specs/basalt/spec.md:1-6 and :138-141 ("слито ... (2026-12-14)") | Rewrite the delta header and D-2: canonical spec exists, archive merges into it; MODIFIED 003 must be a diff against the canonical text, not a new merge from ui-ux-overhaul. |
| G1-02 | blocker | MODIFIED REQ-basalt-003 replaces split_whitespace with shlex, but the delta does not retire the canonical requirement and acceptance example that assert the opposite. | canonical spec :15-24 (REQ-002 says the hint contains "без кавычек"), :25-36 (REQ-003 split_whitespace, "shell-words не реализуется"), :121-127 (example: quoting breaks tokens) | In the delta, add MODIFIED REQ-basalt-002 (drop the no-quotes sentence) and state explicitly that the canonical acceptance example at spec.md:121-127 is replaced by the new quoted example at delta spec.md:138-140. |
| G1-03 | blocker | Config write has no atomicity and ignores backup failure. A partial write or failed .bak copy can destroy the user's config. | design.md:62-64 ("пишем pretty-JSON", .bak copy); spec.md:52-56; tasks.md:34-40 (B-13/B-14) | Require: copy must succeed or abort the write; write to `<path>.tmp` then rename over the target; test a read-only target and a failing backup. |
| G1-04 | blocker | One session-wide .bak flag means a second `basalt_config_dir` in the same session is written with no backup. | design.md:63-64 ("флаг сессии в AppState"); spec.md:53-55 | Key the flag by canonical target path (HashSet<PathBuf>), backup per file on its first write; add an acceptance example with two directories. |
| G1-05 | major | OS-conditional exe filter has no OS-detection mechanism; plugin-os is absent, so the natural implementation adds a dependency. | design.md:46-49; tasks.md:45-48 (F-1); package.json dependencies (no plugin-os), src-tauri/Cargo.toml (no tauri-plugin-os) | Decide now: use `navigator.userAgent` in the webview, or add a one-line Rust `os_name` command. Do not add plugin-os. |
| G1-06 | major | shlex is POSIX: outside quotes every backslash is consumed, and a word starting with `#` starts a comment and drops the rest. Windows paths are the documented common case and no test covers them. | shlex-1.3.0 src/bytes.rs:58-70 (unquoted `\x` -> `x`), :110-120 (double-quoted escapes), iterator arm '#' (comment); tasks.md:8-9 (tests: quoted spaces, empty quotes, unbalanced, multiple flags only) | Add tests for `--model C:\Models\q.gguf` and `--model "C:\My Models\q.gguf"`; pin expected tokens; state in the hint that paths must be quoted; reject or document `#`. |
| G1-07 | major | UI states are missing for new elements: preview has no loading/error/empty, config panel has no loading or in-flight Save state, catalog merge has no failure state. | tasks.md:49-57 (F-2, F-3: only "empty/error state" for the panel); spec.md:23-32, 42-56; project CLAUDE.md UI gate | Add to F-2/F-3: preview shows a quiet "вычисляется", an error state when invoke fails, and empty args; Save shows aria-busy and keeps the editor content on error. |
| G1-08 | major | browse_models merge failure semantics unspecified: if `models_dir()` returns Err, does the catalog fail or degrade to downloaded=false? | design.md:95-108; spec.md:68-78; tasks.md:27-33 (B-11/B-12) | State: local scan failure degrades to downloaded=false, catalog still renders; add a test for absent download dir. |
| G1-09 | major | Design ADR says the backend is the only launch source of truth, but F-2 renders shlex-quoted args in TS, duplicating quoting (the exact risk used to reject option B). | design.md:34-43 vs :132-135; tasks.md:49-52 (F-2); proposal.md:104-106 | Return a preformatted `display: String` (or pre-quoted args) from `preview_basalt_launch`; TS only prints it. |
| G1-10 | major | Reported defect 4 (downloaded model not visible) is not reproduced or fixed in scope; only a behavior-preserving refactor, and the user-visible outcome is deferred to an unspecified manual check. | proposal.md:41-53, 172-177; tasks.md:17-21, 86-87 (QA-4) | Accept only if stated in the proposal as a known gap with a concrete next diagnostic step (log the resolved path on the owner machine), otherwise add a path-visibility acceptance. |
| G1-11 | minor | "shlex = 1" adds a second copy: Cargo.lock already pins shlex 2.0.1 (via cc), and 2.x exposes the same `shlex::split` with no deps. | src-tauri/Cargo.lock:405-412, :3730-3734; shlex-2.0.1 src/lib.rs:100; design.md:121; tasks.md:7 | Use `shlex = "2"`: zero new crates in the lock, same API. |
| G1-12 | minor | Config panel will render CLI-only secrets such as `server.api-key` in plain text. | design.md:79-81; spec.md:50-51 | Mask values (show `set`/last 4) for key names matching api-key/token/secret/password; keep raw only for non-secret unknown keys. |
| G1-13 | minor | Frontend tasks F-5/F-6 depend on backend B-11 wire fields and F-2 on B-4; the task list does not gate the stream, so parallel work can start against an unpinned shape. | tasks.md:43-66 vs :10-41 | Add an interface line (exact JSON shape) or order F-5/F-6 after B-11/B-12 and F-2 after B-4. |
| G1-14 | minor | Preview copy-paste string breaks when dir or exe contains a double quote; no escaping rule. | design.md:41-43 | Escape `"` in the display string or render the three fields separately (`exe`, `cwd`, `args[]`). |
| G1-15 | minor | Task B-2 (add dependency) is listed after B-1 (use it); first test run fails. | tasks.md:5-7 | Swap B-1 and B-2. |
| G1-16 | minor | Typo mixes Latin and Cyrillic: "paпки". | tasks.md:40 | "папки". |
| G1-17 | minor | No acceptance example for F-4 hint change; REQ-003 text is the only contract. | tasks.md:58-60; proposal.md:121-122 | Add one line to AC 7: tooltip and paragraph no longer say "без кавычек". |

## Security and data-safety review

- Remote input: none. No HTTP listener in the backend (grep: no axum/TcpListener in
  lib.rs). New commands are Tauri invoke-only from the local webview; `config_dir`
  comes from local settings or the local file dialog, not from the network. PASS.
- Secrets: the only secret surface is `basalt_config.json` content displayed raw
  (finding G1-12). No new logging of values is specified; require that error text
  contains the path, never the file contents. PASS with the masking caveat.
- Data loss: FAIL (G1-03, G1-04). `.bak` semantics as written do not cover a second
  directory and do not survive a failed copy.
- Path from UI to filesystem: `read_basalt_config` / `write_basalt_config` accept an
  arbitrary local path. Acceptable for a local desktop app with no remote surface.
  Note as an assumption, not a blocker; a canonicalize check is optional.

## Assumptions and limits

- shlex claim verified offline, not against crates.io live: cached
  shlex-1.3.0/Cargo.toml has no `[dependencies]` section, shlex-2.0.1 likewise, and
  Cargo.lock already contains 2.0.1. The claim "no transitive dependencies" holds.
- Not checked: `cargo test`, `npm run build`, any rendered UI (nothing to run at
  gate #1); live basalt binary and the owner machine paths (Open Questions 1, 3, 4).
- The canonical spec's REQ-basalt-002 sentence about a "без кавычек" hint on the
  Server tab is already stale (no such string in src/App.tsx:701); it becomes a
  blocker only because this change modifies the neighboring requirement.
