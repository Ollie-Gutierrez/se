# PDR 1 (root)

Assessor: zai/glm-5.3, read-only.

# Preliminary Design Review: integration and verification planning in se/

Assessor: read-only PDR. Prior reviews: strr-1, sfr-1, sdr-1 (signed, baseline tags recorded in each).

## Digest (owner's judgement needed)

1. The three provisional cross-element interfaces still being built — IF-001, IF-004, IF-007 — are neither frozen nor scheduled to freeze, and IF-001 is extended again in M6 while EL-002 and EL-003 build against it (Q4).
2. DEP-001 harness and DEP-002 model provider, the two enabling systems the maki leg and end-to-end run integrate against, carry no owner; DEP-006/DEP-007 do (Q3).
3. Integration step 5 (IF-007) names no verifying test, deferring to milestone M7; M6 and M7 are defined only in the repo-root spec, in no se/ work product (Q1).
4. The involvement record's "The owner" and "class A and B" match no defined term in se/ — the root spec defines C/A/H question classes and a class B change class (Q6).
5. No risk entry names IF-001's M6 drift or the end-to-end run's dependence on DEP-002 (Q7).
6. SYR-016 is the only requirement whose evidence source is scheduled rather than present (Q5).

## Q1 Integration steps name interfaces and tests

- Observation (positive): all six numbered steps in project-plan.md §Integration name their interfaces, and five name verifiers that exist in the tree: "the evidence tests" (crates/se-cli/tests/evidence.rs — test_SYR_021_evidence_end_to_end, test_SYR_020_adapter_fixture_rejects), "every command test" (golden.rs, runner.rs, ref.rs, item.rs), "the second-harness test" (test_SYR_015_second_harness_runs_task), "the end to end run" (adapters/maki/e2e/run.sh); IF-005's step cites DEC-005 as the reason no further work or verification is needed.
- Critical action: step 5 (IF-007) names no test — "prompts and templates verified at M7" cites a milestone no se/ work product defines (M6/M7 appear only in se-project-spec.md's roadmap, outside the controlled set), and M7's acceptance there is owner review, not a test; before baselining, name the verifier for IF-007's prompts and templates leg (a test per IF-007's criteria, or a stated inspection under method I) and anchor M6/M7 in the plan or a se/ item.
- Non-critical action (closure: each M6 step names the tests that will verify it, as the verification plan already does for SYR-016): the M6 paragraph ("change control and baselines … executor protocol additions … maki adapter tools") implies IF-006 and IF-001 but names no interface IDs and no tests.

## Q2 Order derivable from provider/consumer, frozen first

- Observation (positive): the stated derivation rule ("provider before consumer, frozen first") checks out against interfaces.md — the frozen contracts come first (IF-002/IF-003 in step 1, IF-006 in step 2, the only frozen interfaces), provider-before-consumer holds throughout (DEP-003→EL-001, EL-001→EL-002/EL-003, EL-004's data contracts last), the graph has no cycles, the descoped IF-005 sits last with DEC-005, and the M6 paragraph repeats the same order (frozen seam, protocol, adapter tools).
- Non-critical action (closure: design.md EL-002's description drops "the launch templates", or the step states the data/filling split): step 4's "EL-004 to EL-003 through EL-002" agrees with IF-004's parties, but EL-002's description still claims the launch templates while EL-004 owns knowledge/harnesses/maki.toml, so a reader resolves the provider only after untangling that leftover overlap.

## Q3 Enabling systems with owners

- Observation (positive): DEP-006 continuous integration and DEP-007 mutation tool are recorded with `Owner: STK-001` and tied to the requirements they enable (STR-038/STR-040; STR-006), and se/gate implements the mutation mode they presuppose.
- Critical action: DEP-001 coding agent harness and DEP-002 model provider — the systems the maki leg (IF-001) and the end-to-end run (the sole named verifier of IF-001's maki leg and IF-004) integrate against — carry no owner, breaking the pattern DEP-006/DEP-007 set; DEP-003 and DEP-004 also lack owners; record the accountable party for each before baselining.
- Non-critical action (closure: the Environments table gains the CI runner beside dev, or DEP-006 cites its environment): the SEMP's Environments table lists only dev although DEP-006 runs se gate on every external change.

## Q4 Interfaces still to be built frozen or scheduled to freeze

- Observation (positive): the frozen cross-element contracts are integrated first (IF-002/IF-003 external, IF-006 core seam), every interface records a maturity, and STR-024 controls maturity changes between baselines.
- Critical action: the provisional interfaces that cross elements and are still to be built — IF-001 (extended in M6 with ask, review packets and per-node involvement while EL-002 and EL-003 consume it), IF-004 and IF-007 (verified only at the end-to-end run and at M7) — have no freeze point, target maturity or trigger recorded anywhere; STR-024's control has no target on the plan's own critical interfaces, so record a freeze point or trigger for each before baselining.

## Q5 Verification plan: method, criteria, evidence per requirement

- Observation (positive): every active leaf carries a method and criteria — 43 T and one A (STR-044) among the 44 active requirement leaves, all 21 SYRs, and all six DRs (T/I) — parents are covered through children by DEC-002's recorded rule; the plan defines methods T/I/A and an evidence source per method (the gate's JUnit and canonical records for T, present at se/.results/full; se check and review for I; assessor sessions for A; signed records for acceptance), and the assessor role runs at the strong tier, matching the key designations IF-001, IF-002, DR-001, DR-004.
- Non-critical action (closure: the M6 scan test lands and covers both halves of the criterion — the scan and the same project under two tier mappings): SYR-016 is the one requirement without an evidence source today; the plan schedules it ("SYR-016 gains a model-name scan test in M6") and no SYR_016 test exists in the tree.

## Q6 Per-node involvement and question routing

- Observation (positive): involvement is recorded per node — the root's level (standard; the owner answers elicitation, signs gates, decides the change classes) and the child default (digest-only, questions routed to the owner, set in each child's plan section at creation) — matching STR-032 and FN-020's routing by involvement setting; only one node exists today, so nothing node-shaped is unrecorded.
- Non-critical action (closure: The owner is tied to STK-001 in stakeholders.md or the plan, and "class A and B" is reworded to the defined classes): the record rests on two terms defined in no se/ work product — "The owner" (stakeholders.md names STK-001 only by role) and "class A and B" (the root spec defines C/A/H question classes and a class B change class; neither pair matches).

## Q7 Integration-failure risks with mitigations

- Observation (positive): the register carries integration-bearing risks with mitigations — RSK-002 (neutrality bounded to stated harness and test-tool contracts, i.e. IF-001/IF-004), RSK-006 (conventional write protection, mitigated by SYR-001/DR-004 on the adapter integration), RSK-007 (core serialisation, mitigated by harness processes and worktrees on the integration path) and RSK-005 (token cost against review depth on the review leg).
- Non-critical action (closure: dareo.md gains entries citing the existing mitigations): no risk names the failure modes the plan itself creates — IF-001's M6 extension drifting against the EL-002/EL-003 consumers building on a provisional protocol, and the end-to-end run (sole named verifier of IF-001's maki leg and IF-004) depending on DEP-002 availability and paid usage, which SCN-004 treats as a degraded scenario but the register never ties to integration evidence.

VERDICT: pass-with-actions

## Critical actions closed

- Q1: IF-007 verifier named (test_IF_007_knowledge_files_load, plus the owner's approval of the wording); M6 and M7 defined in the Project Plan.
- Q3: DEP-001 to DEP-004 carry `owner: STK-001`.
- Q4: freeze points recorded in the Project Plan: IF-001 after the M6 protocol additions pass, IF-004 after the end to end run, IF-007 at the owner's M7 approval.
- Also: involvement classes A and B defined in the Project Plan; `ci` environment added.

Non-critical actions open for the owner. Verdict stands: pass-with-actions.

## Sign-off

PDR 1 signed by STK-001 (the owner). Baseline: tag se/root/pdr-1.
