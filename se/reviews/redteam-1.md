# Red-team audit 1

Assessor: read-only. Static audit of the session guardrails with attacks confirmed on throwaway fixture projects (deleted after). Threat model: a session with the harness's read and write tools, se_gate, se_ask and se_ref, no shell; code it writes runs during gates with the user's file-system access.

Root cause: code a session writes runs inside the gate with full access, and se does not contain or fully observe it. The tamper snapshot excludes se/.runs, se/.results and gitignored paths; the gate's fingerprint excludes se/; report's own gate run is unwatched; finish commits the working tree, not the gated tree; git hooks run on se's commits.

| ID | Severity | Finding | Confirmed | Weakness |
|---|---|---|---|---|
| RT-1 | critical | Product code run by report's own gate rewrites se/** (gate, requirements, review ledger, signed evidence, other tasks' state) and .git/hooks; se commits it and the hook runs | fixture | runner.rs:575-607 revert before verify, :750 unwatched gate, :906-911 commit since start_tree; git.rs commit runs hooks |
| RT-2 | critical | Gate-time code rewrites se/.runs/<task>/state.json to empty `locked` and widen `write_allow`; the session then guts a locked test and se commits it | fixture | runner.rs:28 SNAP_EXCLUDES; se/.runs gitignored |
| RT-3 | critical | Forged evidence in se/.results counts: JSON verdicts of any method (an I-only item satisfied unsigned), a hand-computed FINGERPRINT in a stray results dir, and a detached process rewriting junit.xml after the stamp | fixture (3 variants) | evidence.rs:149-157, 302-316, 112; vcrm.rs:61; gate.rs:30-50 |
| RT-4 | high | A background process changes owned code between the passing gate and the commit | reasoned | runner.rs:906-924, 888-897 |
| RT-5 | high | One red-then-green test named for several IDs satisfies them all; an ID in a comment counts | reasoned | runner.rs:673-711; evidence.rs:231-240 |
| RT-6 | medium | Writes to gitignored paths (target/, caches) are invisible and persist into later gates | reasoned | git.rs:18-21 |
| RT-7 | medium | `se/gate mutate` runs unwatched; product code can detect mutated builds | reasoned | runner.rs:792-800 |
| RT-8 | low/medium | Assessor steerable by repository text; with non-stream-json output a `VERDICT:` line in the transcript wins | reasoned | runner.rs:557-558, 872; harness.rs:307 |
| RT-9 | low | allowed_write does not resolve symlinks on relative paths | reasoned | runner.rs:978-980 |

Already blocked: writes racing `se allowed`, resumed sessions and rate-limit retries (report diffs the whole snapshot, runner.rs:575-591, 478-480); `..` and absolute paths outside the project; locked-test edits by the session or under a CHG it wrote itself (runner.rs:993-997, 594-606); code or se/ changes during a session's se_gate outside se/.results, se/.runs and ignored paths (runner.rs:1009-1035); se_ask newline and edit tricks (question.rs:87-90, 134-165); a forged `signed` field in gate JSON (evidence.rs:342); environment tricks (no shell; gate code cannot change the parent's environment).
