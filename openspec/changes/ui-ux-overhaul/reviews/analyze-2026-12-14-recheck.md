# Re-check Gate #1: ui-ux-overhaul (2026-12-14, post-fix docs)

VERDICT: PASS

Scope: proposal.md, design.md, tasks.md, specs/basalt/spec.md, specs/ssh-tunnel/spec.md
vs analyze-2026-12-14.md B-1..B-5, MAJOR-6..9, MINOR-10,12 + design-critic C-1..C-7.
Method: grep + line-read. No code run (docs gate).

## Blockers (prior FAIL drivers)

B-1 empty-string guard breaks legit clear: FIXED.
design.md:97-107 guard only frontend settingsLoaded; loaded=true empty writes verbatim, equals default at resolve; dirty-clear MUST write "". spec REQ-basalt-005(в) specs/basalt/spec.md:43-47 same. tasks B-3.1:135-140 + QA-11:185-188 merge unit-test empty-dirty. proposal:194-196 same. No contradiction.

B-2 split_whitespace quoted-arg trap undocumented: FIXED.
Tooltip mandated verbatim "без кавычек; значения с пробелами не поддерживаются": design.md:129-131,173-174; spec REQ-basalt-003:25-26 + edge case :27-29 `--model "C:\My Models\q.gguf"` cut example; REQ-basalt-002:14-15 hint carries same limit, design.md:156-158 (path w/ spaces unsupported). tasks F-6.2:94, F-7.1:97, T-0.1:12-13. Shell-words explicitly rejected design.md:133-134, spec:26. Trap now visible pre-input.

B-3 T-0.1 fat slice / duplication / ps acceptance: FIXED.
T-0.1 now thin: helper+field+tooltip+fake-exe only, sticky/GUARD removed from slice claim tasks.md:7-20. Acceptance unit-test build args + fake-exe argv file; "Живой basalt-server и ps НЕ требуются" :17. Overlapped tasks marked "covered by T-0.1, verify not redo": F-4.3:79, F-6.1:93, F-6.2:94, F-7.1:97, B-1.1:121, B-1.2:122, B-1.3:123, B-3.1:140. Sticky bar belongs only F-4.1:77, not T-0.1.

B-4 external status format unpinned: FIXED.
Pinned everywhere: spawned `online:{secs}s`, external strictly `online-ext:{secs}s`, secs=0, verbatim `online-ext:0s`. design.md:221-224, spec REQ-basalt-007:57-61 + example :109, tasks B-4.1:148-153 + F-2.3:51-56 (same task, parser checks `online-ext:` before `online:`). QA-17:198-201 testable. No "additive признак / или обновить" leftovers (grep clean).

B-5 gate#1 blocking contradiction + unfalsifiable acceptance: FIXED.
One rule everywhere: known-gap, merge НЕ блокирует, follow-up after --help on owner binary. proposal Out:207-210 + :56-60; design.md:138-143; tasks F-7.2:98-102, QA-21:205-208, cross-cutting :211-212. Acceptance extra-args = fake-exe stub (QA-12:189-193, T-0.1:16-20, spec:70-72), explicitly NOT live basalt-server. Proposal acceptance :234-238 unit-test + fake-exe. No "блокирует секцию" residue.

## MAJOR

MAJOR-6 stdio "или inherit" open, ssh untouched: FIXED.
Pinned no-or: stdout Stdio::null(), stderr drain tokio spawn ring buffer 200 lines + eprintln, reader lives to child exit, inherit forbidden. Basalt both spawns + ssh start & supervisor respawn. design.md:229-235, tasks B-6.1:164-169, proposal:197-200. QA-12:192-193 asserts stderr visible in drain.

MAJOR-7 F-1.2 wrong files / no tier plan: FIXED.
tasks F-1.2:33-41 source tokens/colors.json, src/tokens.css generated (script NOT edited), primitives first hex only in primitives, semantic/dark reference primitives; dark/light hex pinned; F-1.3 validate_contrast iterate primitive fix. design.md:19-24 same.

MAJOR-8 ssh lazy-load trigger/cache contradiction: FIXED.
Single trigger mount Settings; success cached session; error NOT cached, popup retry reloads then caches. design.md:67-73, spec REQ-tunnel-001:7-14, tasks F-3.3:65-69. "или" removed.

MAJOR-9 task duplication/vagueness: FIXED.
QA-3/QA-6 duplicate tasks removed (grep none; QA numbering gaps QA-3,QA-6 clean). QA-1 collision resolved: proposal now refs QA-10 manual :37,227; tasks QA-1 = cargo test :174. F-8.2:106-108 measurable criterion (2px focus ring token accent, verify_states + manual Tab). B-5.2:158-161 file_name mandatory, not conditional. B-3.3:142-144 range 0..=3600 pinned, 0=disabled not defaulted. keepalive in spec REQ-tunnel-003:24-27 same. F-2.3 unpinned dep resolved via B-4 (above).

## MINOR

MINOR-10 list_local_models field names: FIXED.
Pinned LocalModelInfo {name,size_bytes} snake_case no rename_all, frontend type verbatim. spec REQ-basalt-004:32-34, design.md:182-185, tasks B-2.1:127-130.

MINOR-12 light hairline equivalence: FIXED (folded into MAJOR-7).
Concrete light hex: surface-page #f5f5f3, card #ffffff, hairline #00000014 tasks F-1.2:38-39, design.md:19-20; validate_contrast F-1.3 gate before claim.

## Design-critic C-1..C-7

C-1 @theme inline / transparent primary: FIXED. tasks F-1.0:25-28 probe computed style + verify_states light/dark; design.md:38-40; proposal:27-30,163.
C-2 data-theme flash: FIXED. main.tsx before first render reads prefers-color-scheme, sets data-theme; toggle+localStorage. design.md:36-42, tasks F-1.1:29-32.
C-3 flat light palette: FIXED. linear-app remap, light sunken #f5f5f3 ≠ card #ffffff (see MAJOR-7).
C-4 no focal point: FIXED. tasks F-2.0:45-48 Basalt lead larger, display >=40px (>=2.5x body 16), taste_audit no HIGH; design.md:28-30.
C-5 no summary/footer: FIXED. tasks F-2.5:58-60 always-visible status line; design.md:31-32.
C-6 raw TypeError toast: FIXED. tasks F-9.2:113-116 prefix map human text, raw/stack/serde log-only; proposal:179.
C-7 no Input component: FIXED. tasks F-4.0:73-76 src/components/ui/input.tsx 8 states; proposal:176-177.

Critic Major-4/5/6 (select empty/native select/models hidden) covered by F-3.*/F-5.1 in tasks (unchanged scope, verified present).
Minor-10..15 (Search icon duel, Square toast, sunken save, joke placeholders, footer, Input): toast F-4.4:80 X+overlay, save F-4.1 sticky, footer C-5, Input C-7 all tasked. Joke placeholders: not re-verified line-level (out of cited fix scope), non-blocking docs note.

## Cross-consistency proposal↔design↔tasks↔specs

PASS: empty-string rule identical 4 docs. online-ext format identical 4 docs. gate#1-blocking rule identical 4 docs. fake-exe acceptance identical. stdio pin identical proposal/design/tasks. SSH cache identical design/tasks/spec. keepalive 0..=3600/0=off identical design/tasks/spec. selected_model/no-auto---model identical (proposal:187-188, design:145-163, spec REQ-basalt-002, tasks B-1.4:124). No leftover "или" alternates on pinned decisions (grep: only legitimate lists).

## Findings (non-blocking)

MINOR (docs, archive-risk low): tasks QA numbering skips QA-3/QA-6: harmless gap, no dangling refs found (proposal refs QA-10/QA-17 exist). No action required for gate.

## Summary

VERDICT: PASS. Blockers open: 0. B-1..B-5, MAJOR-6..9, MINOR-10,12, C-1..C-7 each have explicit rule/format/task in change text, no proposal-design-tasks-specs contradictions found. Archive-ready from docs gate (code gate #2 still required post-implementation).
