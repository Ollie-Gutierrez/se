# SFR 1 (root)

Assessor: zai/glm-5.3, read-only.

# System Functional Review of se/ (needs.md, requirements.md, functions.md)

## Digest (owner's judgement needed)

1. STR-010, STR-011, STR-026, STR-029 dead-end at the requirement layer with no function, and STR-012's trace to FN-002 is nominal — elicitation, playback, defect-closure checks, decision records and stage sequencing have no functional owner.
2. Two parent–child contradictions in the trust core: SYR-003 weakens STR-004 ("at least one" red test vs "each" red test); SYR-007/FN-003 report where STR-014 demands rejection.
3. FN-028 implements NEED-005's "affected work is redone" but traces to STR-022; no requirement carries the redo behaviour.
4. NEED-006 (must, performance) is allocated only through brief content (STR-042/FN-040); MOE-004's per-mechanism decision discipline and the comparison rule are neither allocated nor recorded unallocated.
5. FN-041 is domain-sourced with no requirement, and no policy permits domain functions.
6. DEF-001 records seven duplicate functions and four duplicate requirements; the retired records now show eight (FN-009–016) and five (STR-023/031/036/037/046), and DEF-001 names no check, so it cannot close under STR-010's own rule.
7. "SEMP" vs "the plan": two names for one artifact, split across parent and child requirements.
8. Function granularity is mixed at one flat level (FN-043/FN-035 restate leaf behaviour), and requirements.md's layer grouping is broken by file order (STR-047/048 after the SYR block).
9. Weakly executable criteria (SYR-011, SYR-016, undefined "maki") and NEED-021 missing the owner-imposed marker its siblings received.
10. Otherwise the spine is clean: full need→requirement trace, all SYRs testable, DEC-002's leaf-verification discipline held, duplicates retired with reasons.

## Q1 Need↔requirement orphans

- Observation (positive): every active requirement names its parent (all STR-001–048 and SYR-001–021 carry `from:`), and every active need reaches requirements directly or through recorded need-to-need derivations (NEED-004→NEED-020, NEED-005→NEED-023, NEED-001→NEED-022/027/028, NEED-022→NEED-029), with retirements audited (NEED-011→NEED-016, NEED-014→DEC-001).
- Critical action: NEED-005's validation expectation ("the affected work is redone to match") is carried by no requirement — NEED-023 covers only change records, impact listing and volatility (STR-019, STR-020, STR-047) — while the redo behaviour exists as FN-028 traced to STR-022; a requirement for reopening dependent work must be derived before baselining.
- Non-critical action (closure: needs.md carries a retirement line for NEED-012): NEED-012's deletion is audited only in reviews/strr-1.md (owner decision 7), not in needs.md, breaking the pattern NEED-011 and NEED-014 set.

## Q2 Requirement↔function allocation

- Critical action: STR-010, STR-011, STR-026 and STR-029 are allocated to no function — nothing closes systemic defects with a named check, elicits needs through open questions, records design decisions with alternatives, or sequences lifecycle stages and blocks failed gates — and STR-012 is claimed by FN-002 in name only, since FN-002 validates IDs, attributes and links and never plays a need back to the owner; these must be allocated or retired before baselining.
- Critical action: FN-028 serves no requirement it names — its derivation ("a change invalidates dependent evidence and finished tasks") belongs to NEED-005/NEED-023, not STR-022 (decomposition) — and the live state of DEF-001 proves the gap is real: the model's own systemic defect names no check and so cannot close under STR-010's criterion.
- Non-critical action (closure: the SEMP records that domain-sourced functions are permitted, or a requirement parents it): FN-041 (Schedule tasks) is the only active function with no requirement (`source: domain`), and no stated policy allows the exception.
- Observation (positive): the other 29 active functions each trace to at least one active stakeholder requirement, all 21 SYRs name an active function, and no active item cites a retired parent.

## Q3 Technology-free functions

- Observation (positive): all 30 active functions are titled verb–noun ("Parse item files" … "Verify sessions") and name no technology, product or language — maki, Rust, Lua, nextest appear only in semp.md's solution-terms list, the design layer.
- Non-critical action (closure: each artifact noun is defined or replaced by the outcome it produces): descriptions carry design selections — FN-005's "gate script" and "fingerprint", FN-018's "file hashes", FN-019's "ledger", FN-042's "launch template" — defensible under DEC-002's placement of design detail, but "ledger" and "template" are undefined artifacts.

## Q4 Verification methods and acceptance criteria

- Observation (positive): all 21 system requirements carry `verify: T` with a criterion a test can execute, the 22 leaf STRs without SYR children carry their own verify and criteria, and the split matches DEC-002 exactly (verification on leaves, roll-up through children, with DEF-002 recording the fix and its named test, test_SYR_010_status_rolls_up).
- Non-critical action (closure: each criterion names its oracle — a detection rule, a model-name list, a definition of maki): SYR-011 ("every work product opens as plain text") and SYR-016 ("a project contains no model names") state no detection method, and SYR-015's criterion rests on "maki", a term defined nowhere outside semp.md's solution list.
- Non-critical action (closure: re-label the method T or reword the criterion as an inspection): STR-026 is marked `verify: I` although its criterion ("a decision record with fewer than two alternatives … is rejected") describes an automated rejection a test can run.

## Q5 Problem/solution boundary

- Observation (positive): the boundary is held where it bends — owner-imposed choices are marked (STR-018's constraint line; NEED-016/018/025), STR-035 states the property (no model names in work products) while the mechanism (external tier-to-model mapping) sits at SYR-016/FN-037, and needs carry outcomes except where the owner deliberately kept mechanisms (StRR-1 decision 2).
- Non-critical action (closure: add the constraint line or record why it is absent): NEED-021 (recognised writing rules) was named owner-imposed process content at StRR-1 but did not receive the marker its siblings got in owner decision 4.
- Non-critical action (closure: mark the technique owner-imposed or move the choice below the stakeholder layer, leaving the outcome at STR): STR-006 fixes a specific verification technique (mutation testing) inside a stakeholder requirement, where the outcome form ("tests demonstrably check the behaviour") would hold the option open.

## Q6 Conflicts, overlaps, duplicates

- Critical action: SYR-003 contradicts parent STR-004 — the stakeholder requirement requires each test for a new requirement to fail before implementation, the system requirement only at least one — and SYR-007 with FN-003 report where STR-014 demands rejection; both sit in the test-honesty and problem/solution core (NEED-001, NEED-017, must) and must be reconciled before baselining.
- Critical action: two function traces are semantically false — FN-002 claims STR-012 without performing playback, and FN-028 claims STR-022 while implementing change-driven reopening — so the requirement set and function set disagree about who owns these behaviours.
- Non-critical action (closure: one function owns brief/packet compilation and the others reference it, following the FN-022→FN-035 merge pattern): FN-019, FN-035 and FN-040 each compile briefs or review packets and run assessor sessions.
- Non-critical action (closure: a derivation link records STR-002 as specialising STR-019): locked-test protection is covered three ways (STR-002/FN-018, STR-019/FN-026, FN-043's restore step) and accepted tests sit inside STR-019's baselined scope.
- Non-critical action (closure: one term, or a stated equivalence between SEMP and plan): STR-006/013/014 bind configuration to "the SEMP" while their children SYR-006/007 and STR-027–030/FN-034 bind the same lists to "the plan".
- Non-critical action (closure: DEF-001 is updated to the current counts and names its check): DEF-001 says seven duplicate functions and four duplicate requirements were recorded, but the retired set shows eight (FN-009–016) and five (STR-023/031/036/037/046), and the record names no check.
- Non-critical action (closure: requirements.md groups the STR block before the SYR block): STR-047 and STR-048 are appended after the SYR-001–021 block, breaking the file's layer grouping.
- Observation (positive): the duplicate storm is fully retired with reasons and root-caused as systemic (DEF-001), and the NEED-006 vs STR-007 token tension is reconciled by design (MOE-004's decision discipline; FN-032 excludes tokens from budgets).

## Q7 Decomposition direction and granularity

- Observation (positive): the derivation graph runs one way with no cycles — needs → STR → {FN, SYR}, each SYR citing its STR and its FN — and every retirement merged in one direction (FN-007→FN-005, FN-021→FN-020, FN-022→FN-035, FN-025→FN-024, FN-036→FN-006).
- Non-critical action (closure: the function set is levelled — a hierarchy is introduced, or composite descriptions reference leaf functions instead of restating them): granularity is mixed at a single flat level — FN-043 restates FN-005/FN-008/FN-018 behaviour and FN-035 restates FN-019/FN-040 elements, so SYR parents mix orchestrators and leaves (SYR-001–004 cite FN-043 while SYR-021 cites FN-005).
- Observation: refinement depth legitimately varies by thread (leaf STR, FN or SYR) under DEC-002, and every leaf carries verification today except the four unallocated STRs named in Q2.

## Q8 Performance expectations

- Critical action: NEED-006 (must, performance group) is allocated only through the brief lever (STR-042 → SYR-019 → FN-040), while its comparison/selection rule and MOE-004's per-mechanism decision discipline (role prompts, tool lists, reviews, retries) are neither allocated — STR-026 would be the natural vehicle and has no function — nor recorded as unallocated with a reason; must close before baselining.
- Observation (positive): the other performance-shaped expectation is allocated — budgets roll up through NEED-019 → STR-025 → FN-032, whose derivation explicitly excludes tokens from budget quantities, consistent with NEED-006's rationale that usage limits pause work but do not shape the process.

VERDICT: pass-with-actions

## Critical actions closed

- Q1: STR-049 change reopens dependent work derived from NEED-005; FN-028 re-pointed.
- Q2: STR-010 allocated to FN-002 (check structure closes defects with named checks); STR-011 and STR-012 to new FN-044 Elicit needs; STR-026 to FN-002; STR-029 to new FN-045 Advance lifecycle stages.
- Q6: SYR-003 aligned to STR-004 (each test fails); SYR-007 aligned to STR-014 (reject, not report).
- Q8: NEED-006's comparison rule and decision discipline recorded as unallocated, carried by MOE-004 inspection.

Non-critical actions open for the owner. Verdict stands: pass-with-actions.

## Owner decisions on non-critical actions

1. The artefact is named the Project Plan throughout.
2. Function granularity (flat set mixing orchestrators and leaves) left open; taken up at decomposition.
3. STR-002 records its specialisation of STR-019 in its derivation.
4. SYR-011 detects plain text as UTF-8 with a plain-text extension; SYR-016 detects model names by scan.
5. STR-006 records the owner-imposed mutation testing technique; the Project Plan's scope excludes unsupported languages.
6. STR-047 and STR-048 moved before the SYR block.

Correction from the owner: STR-035 and SYR-016 reworded to carry the point of the requirement, routing sessions to models by capability tier with the mapping held outside the project, not merely the absence of model names.

## Sign-off

SFR 1 signed by STK-001 (the owner). Baseline: tag se/root/sfr-1.
