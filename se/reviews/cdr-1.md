# CDR 1 (root)

Assessor: read-only.

## Digest (owner's judgement needed)

1. Two interface freezes the plan calls for have not been recorded. IF-007 still reads `maturity: provisional` (se/interfaces.md:77), even though M7 1 says "IF-007 freezes here". IF-001 met its freeze condition (the fake-executor and second-harness tests pass) and is still provisional (se/interfaces.md:6). Critical action (Q3).
2. The 125/125 figure overstates IF-004. It is T-satisfied by a fake shell harness (crates/se-cli/tests/runner.rs:452), but the plan names the end-to-end run as its verifier (se/project-plan.md, Integration step 4), and that run has not passed (Q2, Q3).
3. `se check --strict`, which `se status` also uses, reports 19 gaps: FN-018 to FN-045 (18 functions) are not derived into any SYR, and STR-010 is underived (se/functions.md:131-324, se/requirements.md:101). The gate runs the non-strict check, so these never fail it (Q1).
4. Baseline control only covers STR/SYR text and IF maturity (crates/se-core/src/baseline.rs:12,74). DR, EL and DEC edits get no mechanical check. DEC-001 to DEC-005 were edited with no CHG (Q4).
5. All four signed gate records (strr-1, sfr-1, sdr-1, pdr-1) were edited after signature with no CHG or record (Q4).
6. Review actions from TSK-024, TSK-025 and the TSK-015 hygiene items are still open with no task or record (Q5).
7. RSK-009 is rated low although it has happened: rate limits stalled the end-to-end run. No risk covers signed evidence going stale (Q6).
8. The gate table ends at CDR. No TRR or acceptance gate is defined to close integration and verification (Q7).

## Q1 Design complete

- Observation (positive): EL-001 to EL-004 each map to code: crates/se-core, crates/se-cli, adapters/maki (lua/se.lua) and knowledge/. EL-002's description leaves the templates to EL-004, closing PDR Q2's non-critical action (se/design.md:10-12, CHG-002).
- Observation (positive): DR-001 to DR-006 have named tests (design_rules.rs:24,36; constraints.rs:156,176; leaf_criteria.rs:24,35); DR-005 rests on a signed inspection.
- Observation: the DR-001 test is a denylist of nine crate names and four API hosts (design_rules.rs:36-47); the DR-002 test only matches the literal `Command::new("git")` (design_rules.rs:30). Both are weak structural proxies.
- Non-critical action (closure: each of FN-018 to FN-045 and STR-010 gets an SYR derivation or an `unallocated:` reason, and `se check --strict` reports 0 gaps): eighteen functions allocated to EL-001/EL-002 have no system requirement. `se check` and `se status` disagree (0 vs 19 gaps) because status runs strict (crates/se-core/src/status.rs:41 vs crates/se-cli/src/main.rs:709).
- Observation: `se status` counts 2 TBD and 2 TBR in item bodies (crates/se-core/src/status.rs:31-36); not located in this review.

## Q2 Verification honest

- Observation (positive): the sampled tests exercise their criteria, each with a counter-check: STR-006 (mutation_scope.rs:171,202), STR-010 (defect_closure.rs:75; record_checks.rs:249,269), STR-022 (child_nodes.rs:157-184), STR-025 (budgets.rs:152), STR-026 (decisions.rs:216-303), STR-029 (lifecycle.rs:129,228), STR-030 (tailoring.rs:217,294; plan_checks.rs:120), STR-033 (risks.rs:122,155), STR-039 (resume.rs:201-225, a real kill with no session or commit repeated).
- Observation (positive): CHG-013 moved DR-006 to a test, so it no longer depends on re-signing.
- Non-critical action (closure: the DR-006 test fails a brief over 20000 tokens on a fixture, or the criterion is reworded to "stays under"): the test only asserts current briefs are under the limit (leaf_criteria.rs:35-57); its reason check relies on the literal "cohesive" (leaf_criteria.rs:28).
- Non-critical action (closure: a test where an external change with a failed review is rejected): STR-040 requires "the same gate, checks and review as a task"; the tests cover citation, check and gate but not review (external_changes.rs:123-200).
- Non-critical action (closure: IF-004 held at partial evidence until the end-to-end run passes, or the plan names the fake-harness test as verifier): IF-004 is satisfied only by fake-agent.sh (runner.rs:452-490).
- Non-critical action (closure: the test iterates knowledge/prompts and compiles a brief per prompt, and ties prompt tool names to adapter registrations): the IF-007 test checks a fixed list of three roles (crates/se-core/tests/knowledge.rs:28); nothing caught the se_ask/se_question mismatch M7 found by hand (m7-1.md finding 4).
- Observation: DR-005 (I) and STR-044 (A) rest on signed evidence, re-signed four or five times at successive fingerprints (se/evidence/signed.jsonl).

## Q3 Interfaces

- Observation (positive): IF-002, IF-003 and IF-006 are frozen; IF-005 is descoped by DEC-005. The freeze points PDR required are in the plan (Integration, "Interface freeze points").
- Critical action: record IF-007 as frozen (M7 1 signed) and IF-001 as frozen (test_IF_001_fake_executor_round_trips_step_and_report_to_done, runner.rs:215, and test_SYR_015 pass). Both still read `maturity: provisional` (se/interfaces.md:6,77); the baseline check reads maturity from that file (baseline.rs:74-80), so until then STR-024 does not mechanically control knowledge/ or the protocol.
- Observation: IF-004 correctly stays provisional until adapters/maki/e2e/run.sh passes.

## Q4 Change control

- Observation (positive): CHG-008 to CHG-015 each carry `approved: yes`, and the changed items match what they say (STR-007, STR-035, STR-049 rewordings; STR-002 constraint line; DR-006 I to T; se_ask registered at adapters/maki/lua/se.lua:95; CDR row in the gate table).
- Non-critical action (closure: a CHG or decision-record entry covering the DEC edits, and baseline control extended to DR, EL and DEC, or the plan states they are uncontrolled): DEC-001 to DEC-005 gained class and derivation fields and DEC-004 gained candidates, criteria and chosen under TSK-015 with no citing CHG (`git diff se/root/pdr-1 -- se/decisions.md`); baseline.rs:12 controls only STR and SYR.
- Non-critical action (closure: an owner note or CHG for the edits): strr-1, sfr-1, sdr-1 and pdr-1 were each altered after signature, one line each in the assessor line, with no record.

## Q5 Review actions

- Observation (positive): the TSK-012 to TSK-021 actions were taken up by TSK-022 to TSK-024 under CHG-012; PDR 1's non-critical actions are closed.
- Non-critical action (closure: a task or a recorded owner disposition): still open with no task or record: TSK-024 (non-numeric child under a non-numeric parent never reported; warning test does not assert the exit code), TSK-025 ("cohesive" literal; `--json` placement), TSK-015 hygiene (findings at the `source` line instead of the heading; temp directories left behind; DEC-004 slice runs to EOF).

## Q6 Risks and assumptions

- Observation (positive): RSK-008 and RSK-009 were added since PDR with mitigations (se/dareo.md).
- Non-critical action (closure: RSK-009 re-rated with a contingency such as retry and back-off, an alternate provider mapping, or a deadline before TRR): RSK-009 is `severity: low` but has occurred; rate limits stalled the end-to-end run, the sole verifier of IF-004 and IF-001's maki leg.
- Non-critical action (closure: an RSK entry citing CHG-013's policy of converting mechanical inspections to tests): no risk covers signed I/A evidence going stale on every fingerprint change.

## Q7 Readiness

- Observation: the design is complete enough to proceed to integration closure, blocked by the IF-001/IF-007 freeze records, the end-to-end run, and the plan-vs-VCRM gap on IF-004.
- Non-critical action (closure: the gate table gains TRR or acceptance with entry criteria): the table ends at CDR (se/project-plan.md:83-89).

## Verdict

Verdict: fail

The work since PDR 1 is substantive and well tested, but IF-001 and IF-007 are still provisional even though IF-001's freeze condition has passed and M7 1 records IF-007 as frozen; the gate cannot pass until those freezes are recorded.

## Critical action closed

- Q3: IF-001 and IF-007 recorded as frozen in se/interfaces.md (CHG-016). IF-004 stays provisional until the end-to-end run passes.

## Owner disposition

- Q4, signed records edited after signature: the edit removed model names from the assessor lines at the owner's direction; recorded in CHG-017.
- Non-critical actions are taken up by TSK-026 to TSK-028 (strict-check gaps, test coverage, baseline control of DR, EL and DEC, open task-review actions) and by Project Plan and risk updates (RSK-009 re-rated, a risk for stale signed evidence, a TRR gate whose entry criteria include the end-to-end run).

Verdict after closure: pass-with-actions.

## Sign-off

CDR 1 signed by STK-001 (the owner). Baseline: tag se/root/cdr-1.
