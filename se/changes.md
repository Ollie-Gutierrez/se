# Changes

## DEF-001 Item add permits duplicate titles
from: FN-001
cause: se item add allocates the next ID without checking for an existing item with the same title, so a retried script records a duplicate.
origin-stage: requirements
severity: medium
systemic: yes
enforced: crates/se-core/src/check.rs

Eight duplicate functions and five duplicate requirements were recorded before the audit caught them. se check and se item add now reject a live item whose title matches another live item of the same type; check: test_DEF_001_duplicate_titles_rejected.

## DEF-002 Satisfaction does not roll up to parents
from: STR-017
cause: se vcrm judges each item with verify in isolation, so a stakeholder requirement whose system requirements are all satisfied still shows no-evidence.
origin-stage: requirements
severity: medium
systemic: no
enforced: crates/se-cli/tests/evidence.rs

Satisfaction rolls up through the trace chain: a parent without its own verification method takes the worst status of its derived requirements, so verification closes upward. Check: test_SYR_010_status_rolls_up.

## CHG-001 Reopening moves out of the check
from: STR-049
approved: yes: the owner asked for se check to stay read-only

Check: test_STR_049_change_reopens_dependent_tasks. Reopening dependent tasks is the explicit command `se reopen`, no longer a side effect of `se check`. Authorises the edit to crates/se-cli/tests/change_control.rs.

## CHG-002 EL-002 stops claiming the launch templates
from: EL-002
approved: yes: the owner accepted the PDR 1 non-critical action

EL-002 fills launch templates from an action; the templates are EL-004 data (IF-004).

## CHG-003 STR-007 existing flag
from: STR-007
approved: yes: the owner asked that the claim match the build

STR-007 is existing only where the Project Plan sets the review scope to all; the runner reviews every task that wrote tests under that setting.

## CHG-004 Remove the in-memory question types
from: STR-032
approved: yes: the owner asked to resolve the duplicate implementation the TSK-007 review found

Check: crates/se-cli/tests/elicitation.rs. The in-memory Router and Elicitation types and their tests in crates/se-core/tests/question.rs are removed; the stored questions and the command line carry the behaviour.

## CHG-005 Locked-test authorisation reads the records from before the session
from: STR-002
approved: yes: the owner asked for the review findings on TSK-003 to be resolved

Check: crates/se-cli/tests/locked_tests.rs. Authorises two added tests in that file: a session cannot approve its own change, and a longer file name is not the cited test.

## CHG-006 Baseline report tests
from: STR-024
approved: yes: the owner asked for the review findings on TSK-002 to be resolved

Check: crates/se-cli/tests/baseline.rs. Authorises three added tests in that file, for exact interface IDs, clearing by a CHG, and a deleted interface in the report.

## CHG-007 Existing interfaces and mechanical constraints
from: IF-001, IF-002, IF-003, IF-004, IF-005, IF-006, DR-001, DR-002, DR-003, DR-004
approved: yes: the owner asked to bring the satisfaction score up through tasks

IF-001 to IF-006, DR-003 and DR-004 already exist in the build, so they are marked existing and get tests that name them. DR-001 and DR-002 change from inspection to test, since crates/se-core/tests/design_rules.rs now checks them mechanically (test_DR_001_core_has_no_model_client, test_DR_002_git_runs_only_in_the_git_module).

## CHG-008 STR-007 states the independent judge, not the model
from: STR-007
approved: yes: the owner approved the design-intent findings

Design-intent analysis 1 (se/reviews/design-intent-1.md) flags STR-007 as naming a mechanism. Proposed statement: "se shall have the test set of each task judged by a reviewer independent of the authors of both the tests and the implementation." The model-difference rule moves down to SYR level (where SYR-016 and the protocol already carry it); criteria unchanged except "on a model different from the implementer's" becomes "independent of the implementer".

## CHG-009 STR-035 states the portable outcome, not the tier mapping
from: STR-035
approved: yes: the owner approved the design-intent findings

Design-intent analysis 1 flags STR-035 as naming a mechanism. Proposed statement: "se shall let the model used for each session change without any edit to project work products." The capability tier mapping stays as the mechanism in SYR-016 and FN-037. Title becomes "Model choice outside the project".

## CHG-010 STR-049 states the outcome of a change, not reopening
from: STR-049
approved: yes: the owner approved the design-intent findings

Design-intent analysis 1 flags STR-049 as naming a mechanism. Proposed statement: "se shall keep no task that depends on a changed baselined requirement standing as done until the task agrees with the change." Criteria unchanged: after a baselined requirement changes, each dependent task reads todo. Title becomes "Change invalidates dependent work".

## CHG-011 STR-002 byte-identity kept as an owner-imposed constraint
from: STR-002
approved: yes: the owner approved keeping byte-identity as an owner-imposed constraint

Design-intent analysis 1 flags STR-002 as borderline: "byte-identical" names the means. Proposed: keep the statement and add "constraint: owner-imposed: byte-identity is the simplest change control an agent cannot argue around". Alternative if the owner prefers the outcome form: "se shall prevent any unauthorised change to an accepted test."

## CHG-012 Review follow-up tests in locked files
from: STR-030, STR-026, STR-025, STR-022, STR-040, STR-039, STR-006
approved: yes: the owner approved one change record for all review follow-up test additions

Check: crates/se-cli/tests/tailoring.rs, crates/se-cli/tests/decisions.rs, crates/se-cli/tests/budgets.rs, crates/se-cli/tests/child_nodes.rs, crates/se-cli/tests/change_control.rs, crates/se-cli/tests/resume.rs, crates/se-cli/tests/mutation_scope.rs. Authorises added cases in those files for the non-critical actions of the TSK-014 to TSK-021 reviews (TSK-022 to TSK-024). Existing assertions may be tightened, not weakened or removed.

## CHG-013 DR-006 verified by test instead of inspection
from: DR-006
approved: yes: the owner chose to turn mechanical inspections into tests so signatures do not go stale on unrelated code changes

DR-006 changes from inspection to test and is marked existing, since the override already holds. Check: crates/se-cli/tests/leaf_criteria.rs. The test reads se's own Project Plan and fails unless the `## Leaf criteria` section names the core element, its reason and the 20000-token split trigger, and runs `se brief` for every task in se/tasks.md and fails if any compiled brief passes 20000 tokens (four characters per token). DR-005 stays an owner inspection: the corpus it is checked against is deliberately absent from the repository.

## CHG-014 M7 knowledge review fixes
from: IF-007, IF-001
approved: yes: the owner chose to fix the M7 knowledge review findings before approving M7

Owner review of knowledge/ before the M7 approval. knowledge/prompts/test-engineer.md: a test may pass on arrival when the brief marks its item existing. All three role prompts: the working rules describe tool capabilities instead of naming one harness's tools, and tell sessions to stay inside the project directory (a real session searched from the filesystem root). knowledge/prompts/assessor.md: every action cites file:line, and reviews name no models, providers or tiers. adapters/maki/lua/se.lua: the question tool is registered as se_ask, the name the protocol, the core's tool list and the launch template use; it was registered as se_question, so the prompts pointed sessions at a tool that did not exist. Check: crates/se-cli/tests/adapter_packets.rs now asserts the se_ask registration.

## CHG-015 Add the CDR gate
from: STR-027
approved: yes: the owner asked for the next gate review after PDR

The Project Plan's gate table gains CDR (critical design review) with owner sign-off. CDR judges the build delivered since PDR (TSK-012 to TSK-025, CHG-008 to CHG-014, M7) against the baselined requirements and design before the remaining interface freezes.

## CHG-016 Freeze IF-001 and IF-007
from: IF-001, IF-007
approved: yes: the owner approved closing the CDR 1 critical action

CDR 1 critical action (Q3). IF-001 freezes: its freeze condition in the Project Plan is met, since the M6 protocol additions pass test_IF_001_fake_executor_round_trips_step_and_report_to_done and test_SYR_015_second_harness_runs_task. IF-007 freezes at the owner's M7 approval (se/reviews/m7-1.md). Both now change only through an approved CHG (STR-024). IF-004 stays provisional until adapters/maki/e2e/run.sh passes.

## CHG-017 Model names removed from signed gate records
from: STR-035
approved: yes: the owner directed that work products name no model, recorded for CDR 1 Q4

Records the one-line edit made after signature to se/reviews/strr-1.md, sfr-1.md, sdr-1.md and pdr-1.md: each assessor line named a model and now reads `Assessor: read-only.`. The findings, verdicts and sign-off lines are unchanged.

## CHG-018 TRR gate and risk updates after CDR 1
from: STR-027, STR-033
approved: yes: the owner approved the CDR 1 plan and risk follow-ups

CDR 1 Q6 and Q7. The Project Plan's gate table gains TRR (test readiness review) with owner sign-off and entry criteria: the end to end run has passed, IF-004 is frozen, `se check --strict` has no gaps and `se vcrm --strict` passes. RSK-009 is re-rated medium with a contingency, since provider limits did stall the run. RSK-010 records that signed evidence goes stale on any code change.

## CHG-019 Underived functions disposed under DEC-002
from: FN-018, FN-019, FN-020, FN-023, FN-024, FN-026, FN-027, FN-028, FN-029, FN-030, FN-031, FN-032, FN-033, FN-034, FN-035, FN-037, FN-038, FN-039, FN-040, FN-041, FN-042, FN-043, FN-044, FN-045, STR-010
approved: yes: the owner approved disposing the CDR 1 strict-check gaps

CDR 1 Q1. Each live function from FN-018 to FN-045 (FN-021, FN-022, FN-025 and FN-036 are retired) carries an `unallocated:` reason instead of a derived SYR: its parent STR is a leaf verified directly by tests named for it, so a system requirement would repeat the criteria (DEC-002). FN-041 has no requirement parent and is exercised by the runner tests. STR-010 likewise is verified directly by its own tests. `se check --strict` now reports no gaps, one of the TRR entry criteria.

## CHG-020 CDR 1 follow-up tests in locked files
from: DR-006, IF-007, STR-040, STR-025, STR-026, STR-019
approved: yes: the owner approved the CDR 1 follow-up batch

Check: crates/se-cli/tests/leaf_criteria.rs, crates/se-core/tests/knowledge.rs, crates/se-cli/tests/external_changes.rs, crates/se-cli/tests/budgets.rs, crates/se-cli/tests/decisions.rs, crates/se-cli/tests/change_control.rs. Authorises added cases and tightened assertions in those files for the CDR 1 non-critical actions and the open TSK-015, TSK-024 and TSK-025 review actions (TSK-026 to TSK-028). Existing assertions may be tightened, not weakened or removed.

## CHG-021 External-change detection test cases
from: STR-040
approved: yes: the owner approved fixing the TSK-028 review findings

Check: crates/se-cli/tests/external_changes.rs. Authorises added cases for TSK-029: a fresh clone and a fast-forward pull still find external commits, and a commit that only mentions a task id is still external. Existing assertions may be tightened, not weakened or removed.

## CHG-022 External-change detection reports git failures
from: STR-040
approved: yes: the owner approved fixing the TSK-029 review findings

Check: crates/se-cli/tests/external_changes.rs. Authorises added cases for TSK-030: a history walk that fails is reported, and a commit whose changed paths cannot be read gets the unreadable-paths message.

## CHG-023 Freeze IF-004 after the end to end run
from: IF-004
approved: yes: the owner approved freezing IF-004 when the end to end run passes

The end to end run (adapters/maki/e2e/run.sh, 2026-12-21, on the knowledge and adapter after CHG-014) filled the maki template from an action and ran real sessions to completion: tests committed and locked, the implementation committed, TSK-001 done. That meets IF-004's criterion and the plan's freeze point. The run also showed that a question a session raises with se_ask is reverted at report because se/questions.md is under the session deny list; that is a runner defect, not a template one, and TSK-031 fixes it.

## CHG-024 TSK-031 tests run in the gate
from: STR-032
approved: yes: the owner approved fixing the TSK-031 review findings

Check: crates/se-cli/tests/session_questions.rs. The test writer marked test_TSK_031_session_question_survives_report_and_is_listed and test_TSK_031_edited_question_is_reverted_in_a_later_session `#[ignore]`, so the gate skipped the task's main criterion; the markers are removed and both pass. test_TSK_031_added_question_with_answered_existing_is_reverted now asserts the revert message and that the whole file is restored.

## CHG-025 TRR 1 critical actions
from: STR-002, STR-007, IF-004, STR-033
approved: yes: the owner approved closing the TRR 1 critical actions

TRR 1 Q3: se/gate fails the fast check on any `#[ignore]` marker under crates or adapters, and the test step runs nextest with `--run-ignored all`, so a disabled test can neither hide nor drop out of the JUnit evidence. TRR 1 Q1: se/evidence/e2e-1.md records end to end run 1 (date, knowledge and adapter trees, work-project commits, result) and the owner signed it as a demonstration of IF-004. RSK-010 is re-rated medium, and RSK-011 records sessions weakening their own tests.

## CHG-026 TRR 1 follow-up tests in locked files
from: STR-032, STR-019, STR-040
approved: yes: the owner approved queuing the TRR 1 open review actions

Check: crates/se-cli/tests/session_questions.rs, crates/se-cli/tests/design_change_control.rs, crates/se-cli/tests/external_changes.rs, crates/se-cli/tests/knowledge_tools.rs. Authorises added cases and tightened assertions for TSK-032. Existing assertions may be tightened, not weakened or removed.

## CHG-027 Signed evidence scoped to what it inspected
from: SYR-021, SYR-022, STR-041, DR-005, STR-044
approved: yes: the owner approved scoping signed evidence to the files it inspected

A signature is judged against a fingerprint of all code outside se/, so DR-005 and STR-044 went stale on every unrelated code change, while STR-044, an analysis of requirement wording, stayed fresh when se/requirements.md changed. SYR-022 adds an optional `inspects:` attribute: a signed record for such an item is stale exactly when the inspected files change, including files under se/. Items without it keep today's rule, and gate results are never scoped. SYR-021's criteria point signed records to SYR-022. Agents cannot set or edit `inspects:`, since it lives on items under se/, and after a baseline it changes only through an approved CHG. After TSK-033, DR-005 gets `inspects: knowledge/**` and STR-044 gets `inspects: se/requirements.md, se/needs.md`, and both are signed again.

## CHG-028 Tests remove their temporary projects
from: DR-007
approved: yes: the owner approved fixing the test temp-directory leak

Check: crates/se-cli/tests/baseline.rs, crates/se-cli/tests/budgets.rs, crates/se-cli/tests/change_control.rs, crates/se-cli/tests/child_nodes.rs, crates/se-cli/tests/constraints.rs, crates/se-cli/tests/decisions.rs, crates/se-cli/tests/defect_closure.rs, crates/se-cli/tests/design_change_control.rs, crates/se-cli/tests/elicitation.rs, crates/se-cli/tests/evidence.rs, crates/se-cli/tests/external_changes.rs, crates/se-cli/tests/golden.rs, crates/se-cli/tests/item.rs, crates/se-cli/tests/knowledge_tools.rs, crates/se-cli/tests/leaf_criteria.rs, crates/se-cli/tests/lifecycle.rs, crates/se-cli/tests/locked_tests.rs, crates/se-cli/tests/mutation_scope.rs, crates/se-cli/tests/plan_checks.rs, crates/se-cli/tests/record_checks.rs, crates/se-cli/tests/resume.rs, crates/se-cli/tests/review.rs, crates/se-cli/tests/review_signoff.rs, crates/se-cli/tests/risks.rs, crates/se-cli/tests/runner.rs, crates/se-cli/tests/session_questions.rs, crates/se-cli/tests/signed_scope_files.rs, crates/se-cli/tests/signed_scope.rs, crates/se-cli/tests/tailoring.rs, crates/se-core/tests/evidence_records.rs, crates/se-core/tests/knowledge.rs, crates/se-cli/tests/common/mod.rs, crates/se-core/tests/common/mod.rs. The suite left about 25,000 directories (4.6G) in /tmp, which filled during a run. DR-007 adds the rule; TSK-035 routes every temporary project through a shared guard that removes it on drop. Authorises replacing temp-directory setup in those files with the guard; no assertion may be weakened or removed.

## CHG-029 Temp-directory guard everywhere, one copy of its impls
from: DR-007
approved: yes: the owner approved the TSK-035 review follow-ups

Check: crates/se-cli/tests/common/mod.rs, crates/se-core/tests/common/mod.rs, crates/se-cli/tests/temp_cleanup.rs, crates/se-cli/tests/budgets.rs, crates/se-cli/tests/change_control.rs, crates/se-cli/tests/child_nodes.rs, crates/se-cli/tests/constraints.rs, crates/se-cli/tests/decisions.rs, crates/se-cli/tests/defect_closure.rs, crates/se-cli/tests/design_change_control.rs, crates/se-cli/tests/elicitation.rs, crates/se-cli/tests/evidence.rs, crates/se-cli/tests/external_changes.rs, crates/se-cli/tests/golden.rs, crates/se-cli/tests/item.rs, crates/se-cli/tests/knowledge_tools.rs, crates/se-cli/tests/lifecycle.rs, crates/se-cli/tests/locked_tests.rs, crates/se-cli/tests/mutation_scope.rs, crates/se-cli/tests/plan_checks.rs, crates/se-cli/tests/record_checks.rs, crates/se-cli/tests/resume.rs, crates/se-cli/tests/review.rs, crates/se-cli/tests/review_signoff.rs, crates/se-cli/tests/risks.rs, crates/se-cli/tests/runner.rs, crates/se-cli/tests/session_questions.rs, crates/se-cli/tests/signed_scope_files.rs, crates/se-cli/tests/signed_scope.rs, crates/se-cli/tests/tailoring.rs. Authorises moving the Deref and AsRef impls into the shared guard and deleting the per-file copies, reporting a failed removal in Drop, and widening the DR-007 scan to the #[cfg(test)] modules under crates/*/src. No assertion may be weakened or removed.

## CHG-030 Approved locked-test edits allowed in-session; code may not change files at gate time
from: STR-002, STR-003
approved: yes: the owner asked to fix the guardrail gap TSK-035 exposed

The in-session write check refused every edit to a locked test, even one an approved CHG names, while report accepts it. A session that had to complete a CHG-approved locked file therefore had no legal path and wrote a test that rewrote the file when the gate ran it. Fix: the write check applies report's rule, an approved CHG committed before the session that names the path, read from the run's pre-session snapshot, so a session still cannot approve its own change. Backstop: a gate run during a session that sees the code tree change while it runs marks the session as tampering, and the report fails it, because every legitimate edit goes through the write tools.

## CHG-031 Red-team audit 1 fixes
from: SYR-023, SYR-024, DR-008, SYR-021, STR-002, STR-003, STR-007, STR-008
approved: yes: the owner approved the red-team fix plan: bubblewrap required on Linux, a clean-copy verifying gate, mutation testing still for key and critical items only

Red-team audit 1 (se/reviews/redteam-1.md) confirmed that code a session writes can, at gate time, rewrite se/**, se/.runs state and git hooks, and forge evidence in se/.results. SYR-023 contains that code, SYR-024 makes se own gate evidence and count it only as test evidence, and DR-008 runs the gate under bubblewrap on Linux; flake.nix adds bubblewrap to the dev shell. Check: crates/se-cli/tests/evidence.rs, crates/se-cli/tests/golden.rs, crates/se-cli/tests/runner.rs, crates/se-cli/tests/mutation_scope.rs, crates/se-cli/tests/guardrail_gaps.rs, crates/se-core/tests/evidence_records.rs. Authorises changing those tests where the new rules change behaviour they pinned: JSON evidence for methods other than T, results read from disk after the gate, test names carrying several requirement IDs (split them so every item keeps a test of its own), and gate runs outside the sandbox. No criterion may be weakened.

## CHG-032 Gate failures from se check reach the session
from: STR-017, IF-001
approved: yes: the owner approved fixing the end to end run 2 findings

End to end run 2: every gate in the work project was red because its plan has no `## Tailoring` table (required since TSK-014), but `se gate --json` reported only `"check_errors":8` with an empty tail, and the se_gate tool showed "red" with no reason, so the implementer spent its session asking instead of working. The gate's JSON and the tool output carry the check findings; adapters/maki/e2e/run.sh writes a plan that passes se check. The protocol shape of IF-001 is unchanged: a field is added to the gate result.

## CHG-033 Tests and review for TSK-042; record of hand edits on m6
from: SYR-025, STR-007, STR-003, SYR-023, SYR-024
approved: yes: the owner asked to carry the red-team batch through as judged best

TSK-042 delivered RT-8 and RT-9 fixes (82fc83e) with no tests and no review: its items, STR-003 and STR-007, are `existing: yes` and not key, so the runner skipped both the test writer and the assessor. SYR-025 states the criteria with verify T and TSK-044 writes the tests and gets a review. The implementer also allowed a plain harness (no declared output, no tools) to run the assessor, a deviation from the TSK-042 brief that the review must judge. Hand edits outside sessions on m6, committed in 52d09fe: globs_overlap in runner.rs compared literal prefixes, so crates/*/tests/** clashed with every file under crates/; it now matches segment by segment. TSK-041 and TSK-042 `owns:` dropped test files (the test writer gets the plan's test paths). The locked crates/se-cli/tests/clean_verify.rs divergence test was rewritten three times because bubblewrap blocks the in-gate write it relied on; it now changes owned code after the verifying gate passes and expects the commit refused, and TSK-041's run state was reset with the new lock hash each time. The TSK-044 review covers these. Open findings for the owner: (1) a task whose items are all existing and not key runs with no test writer and no review. (2) se has no supported way to test code that already shipped: TSK-044's red check was done by hand against 52d09fe (3 of 5 tests fail there, the other 2 pin behaviour that held before) and recorded in 11c4b0e. (3) se has no command to send a task back a phase or re-lock a corrected test; TSK-041 and TSK-044 run state was edited by hand four times. (4) TSK-044 review actions: state in the harness docs that a plain harness must give the agent no file access of its own; add a symlink case for a path with no existing prefix below the root.

## CHG-034 Close CHG-033 open findings
from: SYR-026, SYR-027, SYR-028, SYR-023, SYR-025, STR-007, IF-006
approved: yes: the owner asked to fix the CHG-033 open findings before end to end run 3

Findings 1 to 3 of CHG-033 become SYR-026 (review every code change), SYR-027 (`red-base:` red check for shipped code) and SYR-028 (`se rewind`, owner only). Finding 4 is the non-critical review actions on TSK-040, TSK-041 and TSK-044, done under SYR-023 and SYR-025. IF-006 gains functions; no existing signature changes. IF-001 is unchanged: `se rewind` is an owner command, not part of the executor protocol, and refuses inside a session. Authorises changing crates/se-cli/tests/clean_verify.rs and crates/se-cli/tests/assessor_and_paths.rs where these rules change behaviour they pinned; no criterion may be weakened.

## CHG-035 Fixture tests follow SYR-026 reviews
from: SYR-026, STR-007
approved: yes: the owner asked to fix the CHG-033 findings; TSK-045 cannot finish while fixtures pin the old no-review path

TSK-045's implementation of SYR-026 is right, but eleven existing tests expect a task that changes code to reach done straight after the implementer, with no review; SYR-026 now sends it to review. The implementer cannot change tests (its writable paths are its owned code), so these files are changed outside a session: where a test checks that the implementation was accepted, it now expects review; where it needs the task done (commits, resume, rounds), it finishes an assessor step with a single `VERDICT: pass`. No assertion about tampering, mutation, locking or evidence is weakened. Files: crates/se-cli/tests/runner.rs, crates/se-cli/tests/resume.rs, crates/se-cli/tests/mutation_scope.rs, crates/se-cli/tests/clean_verify.rs, crates/se-cli/tests/session_questions.rs. Reviewed as EXT in se/reviews/ledger.jsonl.

## CHG-036 Fix the TSK-047 fixture; red check accepts panicking tests
from: SYR-027, STR-008
approved: yes: the owner asked to fix the CHG-033 findings; TSK-047 cannot finish while its locked test panics in setup

The locked crates/se-cli/tests/red_base.rs wrote base files with std::fs::write without creating their directories (line 149), so every test panicked in setup and TSK-047's implementer could never pass. The fix uses the file's own `write` helper, which creates them; with it the tests fail on the pre-TSK-047 code at se's own assertions and pass on the implementation. Open finding: the red check counted those setup panics as the tests failing before implementation; it cannot tell a test that fails because the feature is missing from one that crashes. To be decided by the owner.

## CHG-037 Red check rejects setup crashes
from: SYR-029, STR-008, IF-003
approved: yes: the owner chose option 1 from CHG-036's open finding (reject failures that match setup-error patterns)

Closes CHG-036's open finding. Evidence records gain the failure text from JUnit (IF-003 gains an optional field; no existing field changes) and the writer red check rejects tests that fail in setup. Defaults cover Rust test output; a plan can add patterns for other languages.

## CHG-038 Lock every accepted test
from: SYR-030, STR-002
approved: yes: the owner asked to finish the open findings and run end to end; run 3 exposed this

End to end run 3 passed, but its tests reached the implementer unlocked: a test-engineer session rejected for tampering (it wrote the test and ran two gates in the same turn) left the test in the tree, and the next writer session's accepted report locked and committed only its own changes, which were none. The implementer did not touch the test (its transcript shows writes only to src/add.sh). SYR-030 locks what the task wrote, not what the last session wrote. Run 4 repeats the end to end run after the fix.

## CHG-039 Fix the TSK-050 fixture's tamper simulation
from: SYR-030, SYR-023
approved: yes: the owner asked to finish the open findings and run end to end; TSK-050 cannot finish while its locked test cannot produce the case it tests

The locked crates/se-cli/tests/lock_every_test.rs simulated a tampered writer session by writing the test and then running `se gate fast`, but the write came before the gate, so no tampering was seen and the session was accepted; the test failed on any code. The fix makes the fixture's fast gate take a second and writes the test while it runs, as in end to end run 3. With it the tests fail on the pre-TSK-050 code with "locked 0 test file(s)", the run 3 defect, and pass on the implementation. The red check could not catch this: the test failed at an assertion, but about its own setup. Assertion-level checks cannot tell that apart; the independent review remains the guard.

## CHG-040 Gate exit status and false tampering
from: SYR-031, SYR-023, IF-002
approved: yes: the owner asked to finish the open findings and run end to end; both defects were found on the way

(1) se/gate's `tests` function sets `rc=0`, and POSIX sh has no local variables, so `full` lost the failure `fast` had recorded: `se/gate full` has exited 0 whenever the tests passed, whatever format and lint said, since b7c51ab. master is lint-clean today (`se gate fast` exits 0), so nothing slipped in. The TSK-050 assessor found it. Fix: `tests` uses its own variable; the same fix in the work project gate of adapters/maki/e2e/run.sh and in the fixture gates of crates/se-cli/tests/*.rs that copied the pattern. IF-002 is unchanged. Fixture files changed: crates/se-cli/tests/assessor_and_paths.rs, crates/se-cli/tests/clean_verify.rs, crates/se-cli/tests/guardrail_gaps.rs, crates/se-cli/tests/hardening_followups.rs, crates/se-cli/tests/lock_every_test.rs, crates/se-cli/tests/locked_tests.rs, crates/se-cli/tests/mutation_scope.rs, crates/se-cli/tests/one_id_per_test.rs, crates/se-cli/tests/red_base.rs, crates/se-cli/tests/resume.rs, crates/se-cli/tests/review_every_change.rs, crates/se-cli/tests/rewind.rs, crates/se-cli/tests/runner.rs, crates/se-cli/tests/session_questions.rs. (2) The gate watch compared all of se/, including the running session's transcript.log, which se run appends to while the agent's gate runs, and the results of a second gate started in the same turn: honest sessions were failed as tampering and their transcript rewritten mid-write. SYR-031 narrows the watch and serialises gates; TSK-051 implements it. Open finding: se trusts the script's own `full` composition; running fast and test as separate calls would make (1) impossible, but changes the IF-002 contract.

## CHG-041 Close the open findings before acceptance
from: SYR-032, SYR-033, SYR-025, STR-008, IF-002
approved: yes: the owner asked to close the open items before acceptance

Closes the three open items. (1) CHG-040's finding: se composes mode full itself (SYR-032, TSK-052); IF-002's criterion is amended to say so. (2) The plain-harness exception for assessors is removed: a harness that declares no output format offers no proof about the agent's own tools, so an assessor now requires stream-json output (SYR-025 strengthened, TSK-053). (3) The non-critical review actions of TSK-045..TSK-051: the code changes land in TSK-054 (red-base errors reported first, empty red-base an error, the brief names red-base, adapters do not run for an unstamped red gate, invalid Red-check patterns fail the writer, rewind checks the task before the lock, the redundant red-tree walk is dropped, the stricter all-verdicts-must-fail red-base rule is documented); TSK-052 also takes the gate lock for run_red, shares the lock-exclusion helper and refuses a symlinked declared build output. The test-only coverage actions (a review-skip test, a rewind-with-open-run test, red_base and hardening_followups cases, the red-base setup-crash case, the lock_every_test assertion) pin behaviour that already holds and cannot be red; they are changed outside sessions under CHG-042 with independent reviews, after this run.

## CHG-042 Fixes to the TSK-052 writer's tests and record of hand edits
from: SYR-032, STR-008, DR-007
approved: yes: the owner asked to close the open items; TSK-052 cannot finish while its locked test breaks DR-007

The TSK-052 test-engineer sessions failed the fast gate twice and then broke DR-007 by reading the temporary directory directly in wait_red_export. Authorised changes to crates/se-cli/tests/gate_composition.rs: formatting; one compile error (is_symlink on a Result); one clippy let-chain; wait_red_export takes the fixture root and reads its parent instead of calling the environment's temporary-directory helper. Hand edits to the implementation, disclosed here and covered by the TSK-052 review: create_dir became create_dir_all for the per-part results directories, and the cleanup guard now removes their parent. Run-state edit by hand: TSK-052's first test-engineer session was started while the tier mapping file was missing, so no model was recorded and se refused the review because independence could not be shown. The model its own transcript names was written into that session's model record; a later author session of the task had already used the same model, so the set of models barred from reviewing is unchanged. Correction (CHG-044): this record first said that sessions see only `gate fast exit N`. They do get the last lines of the output; the first writer session failed because cargo could not fetch a dependency offline, not on lint. The real gap is that a composed full run's test output pushes the fast part's error out of those lines.

## CHG-043 Fixture harnesses declare stream-json for assessors
from: SYR-025, STR-007, IF-004
approved: yes: the owner asked to close the open items, which include removing the plain-harness exception

TSK-053 refuses an assessor on any harness that does not declare stream-json output. Twelve existing tests run assessors on fake harnesses that declare no output format, which CHG-041 did not foresee, and the implementer cannot change tests. In crates/se-cli/tests/runner.rs and crates/se-cli/tests/resume.rs the fake harness templates now declare stream-json and the fake agents give their verdict, and the IF-004 test its filled-template text, as a stream-json result message. No assertion changes. Reviewed as EXT in se/reviews/ledger.jsonl. Hand edit to the uncommitted TSK-053 implementation, covered by its review: the leftover sentence in harness.rs about what a plain harness must guarantee is removed, since no plain harness may run an assessor any more.

## CHG-044 A gate never undoes se's own writes; full names its failed part
from: SYR-034, SYR-035, SYR-031, SYR-032
approved: yes: the owner asked to close the open items before acceptance; both were found while doing so

(1) The gate watch restores every difference under se/ outside its short exclusion list, and step, report and rewind write task state without the gate lock. Reproduced on a throwaway project: `se step` run while an owner's `se gate fast` was running lost the new session's state.json, brief and prompt, and se/tasks.md went back from doing to todo. The same race made test_SYR_032_red_base_gate_run_and_session_gate_together_mark_neither_as_tampering fail once under load. (2) A composed full run reports the last lines of both parts' output, so a failed fast part is hidden behind passing tests. TSK-055 fixes both.

## CHG-045 Correct SYR-033's invalid-pattern clause
from: SYR-033, SYR-029
approved: yes: the owner asked to close the open items; TSK-054 cannot meet a clause that describes a state se never reaches

SYR-033 asked that an invalid `## Red check` pattern fail the writer report. Checked on a throwaway project: the plan does not load with one, so step already refuses before any session starts, and report refuses when the pattern breaks during a session, both naming it. The clause now says that; the behaviour is unchanged. The uncommitted TSK-054 test for it, crates/se-cli/tests/red_base_errors.rs, crashed in setup because step returned no run; it was corrected by hand to check both refusals. It passes before implementation, as it pins behaviour that holds. The TSK-054 review covers the edit. Hand edits to the uncommitted TSK-054 implementation, also covered by its review: formatting, and the brief's Done-when line, which for a red-base task still asked for tests that fail against the current code.

## CHG-046 Keep the strict watch on report's own gates
from: SYR-034, SYR-031, SYR-023
approved: yes: the owner asked to close the open items; this corrects the TSK-055 implementation before its review

The uncommitted TSK-055 implementation treated every gate without SE_ACTION as an owner's gate. report runs its verifying and red-check gates without it, so they ignored se/.runs and no longer restored se/. Shown on a throwaway project: another task's state.json, changed while report's gate ran, stayed changed and the report passed; before TSK-055 it was restored. On Linux the sandbox still kept gate code itself from writing there, but the watch behind it was gone, and other platforms have only the watch. All 309 tests passed with the weakness. Hand edits, covered by the TSK-055 review: gates run under se's own lock get the strict watch, only a gate outside any session is lenient; the transcript exemption applies only under se/.runs; block takes the gate lock; formatting. A test that fails on the weakness is to be added in the test-only batch before acceptance. The review should judge the lock re-entrancy and which gates are strict.

## CHG-047 TSK-055 review fixes
from: SYR-034, SYR-035, STR-007
approved: yes: the owner asked to close the open items; the TSK-055 review failed on its tests

The TSK-055 review found that the locked crates/se-cli/tests/gate_keeps_writes.rs proved too little: its report check for SYR-035 never ran a full gate, nothing tested CHG-046's strict watch, and the owner's gate result was discarded. The file now asserts that the owner's gate passes, checks the feedback of a report whose verifying full gate fails in its fast part, and changes another task's state and a requirement while each kind of gate report runs is live; its fixture writes the closing JUnit tag to the results file. Checked by breaking the code: making report's gates lenient fails the two watch tests, and dropping the failed-part summary fails both SYR-035 tests. Hand edits to the uncommitted implementation, covered by the task's review: failed-part output is appended after all other output and uses the lines available; the transcript exemption is removed, since owner gates skip se/.runs and strict gates should see it; a gate that finds both git configuration and se/ changed says so. Left as is: the lock count is per thread, not per project, because one se process works on one project.

## CHG-048 Test-only follow-ups from the TSK-045 to TSK-055 reviews
from: SYR-023, SYR-025, SYR-026, SYR-027, SYR-028, SYR-029, SYR-030, SYR-032, SYR-033, SYR-034, SYR-035
approved: yes: the owner asked to close the reviewers' logged actions before acceptance

Tests for behaviour that already holds, so no red check can apply; each new or strengthened test is instead shown to fail when the code it covers is broken, and the batch is reviewed as EXT. No assertion may be removed or weakened and no product code changes; a test that shows a defect is reported and gets its own task. Files: crates/se-cli/tests/review_every_change.rs, crates/se-cli/tests/rewind.rs, crates/se-cli/tests/red_base.rs, crates/se-cli/tests/red_base_errors.rs, crates/se-cli/tests/red_setup_crash.rs, crates/se-cli/tests/hardening_followups.rs, crates/se-cli/tests/lock_every_test.rs, crates/se-cli/tests/gate_composition.rs, crates/se-cli/tests/gate_keeps_writes.rs, crates/se-cli/tests/assessor_and_paths.rs. docs/protocol.md is corrected to say a review needs exactly one VERDICT line.

## CHG-049 Build output never reaches outside the project or into a red run
from: SYR-023, SYR-027, SYR-032
approved: yes: the owner asked to close the open items before acceptance; the CHG-048 tests exposed both defects

(1) clean_copy checks only the last component of the declared build output, so with build output `build/out` and `build` a symlink kept by git, removing the output from the copy deletes the files behind the link. Reproduced on throwaway projects with this branch and with master: an owner's file outside the project was deleted by an implementer report, which on this branch still passed. The sandbox also creates and binds the resolved directory writable. (2) red_in exports the tree without removing the build output, so a tracked, unignored output steers the red-base check both ways. TSK-056 fixes both. SYR-023's criterion gains the build output rule.

## CHG-050 Correct the TSK-056 tests; setup-crash rule can misfire
from: SYR-023, SYR-027, SYR-029
approved: yes: the owner asked to close the open items before acceptance

Hand edits to the uncommitted crates/se-cli/tests/build_output.rs, covered by the TSK-056 review. The red check rejected a real assertion failure as a setup crash because its message quoted a sandbox error, "No such file or directory", from se's own output; the message no longer quotes it. The single-component target test passed before implementation for the wrong reason: the fixture plan had no tailoring, so every gate failed, and the sandbox's error said "symlink"; the plan is now complete and the refusal must be se's own. The implementer report test made the link during a session, which report rightly reverts; the owner now commits the link between sessions, the case that deletes files. A test that a build output inside the project still works is added. Open finding: SYR-029's patterns match anywhere in the failure text, so a genuine assertion that quotes program output can be refused. It fails safe, costing a writer session; to be decided by the owner.

## CHG-051 The Nix package builds and runs with bubblewrap
from: DR-008, SYR-023
approved: yes: the owner approved this fix by name at acceptance, 2026-12-22

The package runs the test suite when it builds, and since TSK-040 the tests need bubblewrap, which the package did not provide, so it did not build. An installed se would also have refused to run unless bwrap happened to be on PATH. flake.nix now gives the package's checks bubblewrap and wraps the installed binary so it finds bwrap, on Linux. The tests stay on in the build.

## CHG-052 Reopened work is really done again
from: STR-049, NEED-005
approved: yes: the owner chose to fix this before acceptance and approved this record, 2026-12-22

se reopen set a finished task's status to todo but left its saved run state done, so step answered done, se run stopped there and no later task ran. STR-049's criterion asked only that the task read todo, so its test passed. Found by the README review and reproduced on a throwaway project. The criterion now asks that the work be done again. TSK-057 fixes it. The task first said to drop a pending commit and restart change tracking for every task, which could leave finished or unfinished code uncommitted and untracked; it now says to commit or keep tracking it. The uncommitted crates/se-cli/tests/reopen.rs was edited by hand for that: two tests added, one message and the module comment changed, and a helper no longer uses the temporary directory. The TSK-057 review covers it. After the tests were locked, crates/se-cli/tests/reopen.rs was changed by hand twice more. The open-session test expected an owner's change committed during a session to survive in the working files, but report undoes any edit under se/ made while a session is open; the test now shows that and restores the change from the owner's commit. A test was added for a defect found in the uncommitted implementation: reopen read the project before waiting for the gate lock and could write back an old task file. That is fixed by hand by reading it again under the lock. These are covered by an EXT review and the TSK-057 review.

## CHG-053 Test changes made while fixing reopen
from: STR-049
approved: yes: the owner approved fixing reopen (CHG-052); these test edits follow from that fix and were written by the agent, reported to the owner, and reviewed independently

Covers the two edits to crates/se-cli/tests/reopen.rs made after it was locked, described at the end of CHG-052 and committed in 19bfd2c: the open-session test restores the owner's change from the commit, and a test for reopen waiting on a gate is added. No assertion is removed or weakened.
