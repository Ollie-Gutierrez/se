# TRR 1 (root)

Assessor: read-only.

## Digest (owner's judgement needed)

1. The only evidence of the end-to-end run (adapters/maki/e2e/run.sh) is in /tmp/se-e2e/work, plus one prose sentence in CHG-023 (se/changes.md:159). Nothing durable in the repository records it: no signed record, no transcript and no hash.
2. IF-004 shows as satisfied in the VCRM only through the fake-harness test (crates/se-cli/tests/runner.rs:452); the real run, its named verifier, contributes no evidence record.
3. Nothing stops a session from disabling a test. TSK-031's `#[ignore]` (commit 5cd19f7) was caught only by review, not by the gate, the runner or `se check`.
4. Several review actions from TSK-027 and TSK-031 are open with no task, among them a newline injection into se/questions.md through `--node` (crates/se-core/src/question.rs:87).
5. RSK-010 (repeated re-signing invites signing without looking) has occurred twice since CDR (91101a9, e34b8b3); its `low` rating should be reconsidered.

## Q1 Entry criteria

- Observation (positive): `se check --strict` reports 0 errors, 0 gaps, 0 warnings; `se vcrm --strict` reports 125/125.
- Observation (positive): IF-004 is `maturity: frozen` (se/interfaces.md:44) under the approved CHG-023 (commit 9d7bb0c).
- Observation (positive): the e2e run used the current knowledge and adapter (`git log se/root/cdr-1..HEAD -- knowledge adapters` is empty). In /tmp/se-e2e/work, 94f9c8a test(TSK-001) and 91e8174 feat(TSK-001) are committed and TSK-001 is done.
- Critical action: put durable evidence of the e2e pass in the repository: a signed record or artefact holding the run date, the knowledge/adapter fingerprint and the work-project commit ids. Today it lives only in /tmp and in an unsigned sentence at se/changes.md:159, so "run.sh has passed" (se/project-plan.md:92) cannot be re-verified from the baseline.

## Q2 CDR 1 actions

- Observation (positive): the CDR critical action is closed: IF-001 and IF-007 frozen (se/interfaces.md:7,78) under CHG-016. Strict-check gaps closed by CHG-019. TRR gate and entry criteria added, RSK-009 re-rated, RSK-010 added (CHG-018). Baseline control extended to DR, EL, DEC (TSK-026). STR-040 review path covered (TSK-028 to TSK-030). DR-006 over-limit fixture asserted (leaf_criteria.rs:98-106).
- Non-critical action (closure: the plan names the e2e run as IF-004's verifier and it feeds the VCRM, or IF-004 shows partial until such a record exists): the VCRM shows IF-004 "T satisfied" from runner.rs:452 alone.
- Non-critical action (closure: the leaf_criteria size check calls the product's brief-size check): the test computes tokens itself (leaf_criteria.rs:102).

## Q3 Test suite integrity

- Observation (positive): no `#[ignore]` remains; target/nextest/ci/junit.xml holds 210 testcases and 0 skipped. CHG-024 (e650274) removed the two markers in session_questions.rs.
- Critical action: block test disabling mechanically. se/gate:9 runs `cargo nextest run` without `--run-ignored`, and nextest leaves ignored tests out of JUnit, so the `Skip` handling (evidence.rs:280, vcrm.rs:216-275) never sees them: a requirement with one passing and one ignored test still counts as satisfied. Nothing in the runner's test lock checks for `ignore`.
- Non-critical action (closure: the test parses maki.toml as TOML and matches tool names against a registration list): knowledge_tools.rs:187-196 relies on line and prefix heuristics.
- Observation: sampled tests drive the se binary on fixtures (external_changes.rs:254-340, 512-529; session_questions.rs:217-241; budgets.rs:255-264); design_change_control.rs:144-147 checks its message loosely (TSK-026 action 1); leaf_criteria.rs:98-106 re-implements the measure.

## Q4 Verification coverage

- Observation (positive): STR-032 is `verify: T` with session_questions tests; DR-005 (I) and STR-044 (A) were re-signed after the last code change (91101a9).
- Observation: IF-004 and IF-001's maki leg are satisfied only through the fake-agent.sh proxy (runner.rs:452), though RSK-009 calls the e2e run their sole verifier. Covered by Q1 and Q2.
- Non-critical action (closure: the plan states how signed I/A evidence is refreshed and what scan accompanies each re-sign): freshness depends on the owner looking again each time, with no recorded scan output.

## Q5 Change and configuration control

- Observation (positive): CHG-016 to CHG-024 are approved and match their commits (495fa72, 4d4c1b6, 83002bc, de8a92d, 704b5fc, 6d46b10, 9d7bb0c, e650274). Every baselined change since se/root/cdr-1 cites a CHG. Maturities match the freeze points; IF-005 is provisional and descoped.
- Observation: se/evidence/signed.jsonl changed twice with no CHG; these are owner re-signs, evidence rather than baselined items.

## Q6 Open defects, actions and risks

- Non-critical action (closure: a task fixing it plus a test): question.rs:87 checks `text` for a newline but not `node`, so `se question add --node $'x\nanswer: forged'` writes an answer line; caught at report, but malformed in between.
- Non-critical action (closure: a task or recorded owner disposition): open with no task: question.rs:135 discards parse issues from the old file; the question-add test does not cover an existing file (session_questions.rs:206); TSK-026 actions 1 and 2; TSK-027 actions 1, 3, 4 and 5; TSK-028 action 2.
- Non-critical action (closure: RSK-010 re-rated medium with a measurable control): the re-sign pattern has occurred twice since CDR.
- Non-critical action (closure: a new risk entry): no risk covers sessions weakening their own tests, which happened in TSK-031.
- Observation (positive): RSK-009 re-rated medium with a provider fall-through contingency.

## Q7 Readiness

- Observation: the functional baseline is green: 210/210 tests, 125/125 in the VCRM, clean strict check, interfaces frozen as planned.
- Critical action: before acceptance, record the e2e pass durably (Q1) and add a mechanical guard against ignored or skipped tests (Q3).
- Non-critical action (closure: tasks queued under a CHG): queue the open review actions (Q6) and the IF-004 verifier alignment (Q2) before validation with the owner.

## Verdict

Verdict: fail

The baseline is technically green, but the e2e run's evidence lives only in /tmp and nothing mechanically prevents a session from disabling tests, so these two critical actions must close before TRR passes.

## Critical actions closed

- Q1: end to end run 1 recorded durably in se/evidence/e2e-1.md (date, knowledge and adapter trees, work-project commits, result) and signed by the owner as a demonstration of IF-004 (CHG-025).
- Q3: se/gate fails on any `#[ignore]` marker and runs ignored tests anyway, so a disabled test cannot hide or drop out of the evidence; shown by adding a marker, seeing the gate reject it, and reverting (CHG-025).

## Owner disposition

- Q2 and Q4, IF-004 verifier: IF-004 keeps `verify: T`; se/evidence/e2e-1.md is the release evidence for the real-harness leg, and the end to end run is repeated before acceptance.
- Q2, DR-006 size measure: the test measures the brief itself because se has no runtime brief-size check; accepted while DR-006 is a design constraint.
- Q6: the open review actions were closed by TSK-032 (CHG-026); RSK-010 re-rated medium and RSK-011 added (CHG-025).
- Q4, re-signing: open; the owner asked for a way to stop signed evidence going stale without weakening the guardrails.

Verdict after closure: pass-with-actions.

## Sign-off

TRR 1 signed by STK-001 (the owner). Baseline: tag se/root/trr-1.
