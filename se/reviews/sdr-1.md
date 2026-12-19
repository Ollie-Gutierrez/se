# SDR 1 (root)

Assessor: zai/glm-5.3, read-only.

# System Design Review of se/ (design.md, decisions.md, interfaces.md, functions.md, requirements.md, project-plan.md)

Assessor: read-only SDR. Prior reviews: strr-1, sfr-1 (signed, baseline tag se/root/sfr-1).

## Digest (owner's judgement needed)

1. FN-027 Baseline work and FN-041 Schedule tasks are active functions allocated to no element (design.md EL-001–EL-004).
2. FN-019 and FN-040 are allocated to EL-004 knowledge, which owns data files and no code; their code behaviour (record verdicts, compile briefs) has no code-owning element.
3. FN-040 outputs the write allowlist but is not allocated to EL-001, conflicting with DR-004 "every write allowlist computed in the core".
4. No interface covers the core↔CLI seam or knowledge's contracts; IF-001 names EL-002 in `between` with no role; IF-004's provider is EL-002 though EL-004 owns the templates; IF-005 is external with no external party.
5. DR-006's own criterion — the Project Plan records the leaf override — is unmet: project-plan.md has no such record.
6. DEC-004's residual risks (option A relies on refusing writes, not structural isolation) are not in the register (dareo.md).
7. No budgets are set anywhere and the absence is not recorded as deliberate; no critical-design-feature list exists.

## Q1 Architecture trade

- Observation (positive): DEC-004 records the trade completely — three candidates (A one core process with nodes as data, B engine instance per node, C table-driven state machines), six criteria (build cost, token cost, testability, recursion fidelity, parallelism/panes, structural protection), rejection reasons for B and C, and `approved: yes: owner chose directly on the criteria after review`.
- Non-critical action (closure: dareo.md carries RSK entries for option A's residual risks, each citing its existing mitigation — DR-004/SYR-001 for non-structural write protection, IF-001 node attribution for node state, worktree plumbing for cross-node parallelism): the risks of the chosen option appear only as embedded compensations in DEC-004's last sentence; RSK-001–RSK-005 are requirements-level risks and none covers the architecture.

## Q2 Function allocation and code ownership

- Critical action: FN-027 (Baseline work, from STR-028) and FN-041 (Schedule tasks, source: domain) appear in no element's `from:` list (EL-001, EL-002, EL-003, EL-004) and are not retired — baselining and scheduling have no owning element; both are naturally EL-001 core behaviour.
- Critical action: FN-019 ("run the assessor session and record the verdict in the ledger") and FN-040 ("assemble the prompt… out: brief, write allowlist") are allocated to EL-003 and EL-004, but EL-004 owns knowledge/** — prompts, word lists, templates, data only — so the code paths of these functions (compiling, recording) belong to no code-owning element.
- Non-critical action (closure: EL-001's `from:` list drops FN-021 and FN-025): EL-001 cites retired functions FN-021 (merged into FN-020) and FN-025 (merged into FN-024), breaking the "no active item cites a retired parent" property SFR-1 verified at the requirement layer.
- Observation (positive): every other active function (30 of 32) is allocated to at least one element, and EL-001, EL-002, EL-003 each own code paths (crates/se-core/**, crates/se-cli/**, adapters/maki/**).

## Q3 Interfaces

- Observation (positive): IF-002 and IF-003 record the external project contracts with provider DEP-003, consumer EL-001, maturity frozen, `external: yes`, and testable criteria; IF-005 is also marked external.
- Critical action: no interface record covers the EL-001↔EL-002 seam (the CLI invoking the core — the largest data exchange in the system), and IF-001 lists EL-002 in `between:` without a provider or consumer role, leaving the CLI's part in the executor protocol implicit; likewise no interface covers EL-004's contracts with EL-001 (lint word lists feed FN-003), EL-002 or EL-003, though every element pair that exchanges data should have one.
- Critical action: IF-004 names EL-002 as provider of launch templates, but EL-004 owns knowledge/** where design.md places the harness launch templates — the provider of the data is not a party to its own interface.
- Non-critical action (closure: IF-005 names its external counterparty, e.g. a DEP entry for the per-project reference corpus, following the IF-002/DEP-003 pattern): IF-005 is marked `external: yes` yet its provider and consumer are both EL-001 and no party is named.

## Q4 Integration order and cycles

- Observation (positive): the recorded interfaces impose no cycles — DEP-003→EL-001 (IF-002, IF-003, frozen), EL-001→EL-003 (IF-001), EL-002→EL-003 (IF-004) — and the frozen external contracts first, core before adapter, is derivable.
- Non-critical action (closure: the EL-001↔EL-002 and EL-004 interfaces from Q3 are recorded): the integration order is only partially derivable — the CLI's and knowledge's integration points are absent from interfaces.md, so two of four elements have no recorded place in the order.

## Q5 Budgets

- Observation (positive): the roll-up capability is specified end to end (STR-025 → FN-032 → EL-001) with a testable criterion, and FN-032's derivation deliberately excludes tokens from budget quantities.
- Non-critical action (closure: project-plan.md records that se sets no quantitative element budgets, deliberately, or budgets are set): no element or requirement in this design carries a budget, and the absence is recorded nowhere — STR-025's own machinery would otherwise have nothing to check on se itself.

## Q6 Leaf decisions

- Observation (positive): the one override is recorded with a reason and a split trigger — DR-006 keeps EL-001 (22 active functions, one codebase, one brief) as a single leaf, splitting when the brief passes 20000 tokens; EL-002/EL-003 separation is justified by runtime and language (Rust binary vs Lua plugin), and EL-004's existence is justified by DR-005's public/private boundary.
- Critical action: DR-006's own criterion — "The Project Plan records the override and its reason" — is unmet: project-plan.md (SEMP) contains test paths, toolchain, roles, environments and solution terms, and no leaf-criteria override.
- Non-critical action (closure: EL-004 either becomes a data package with interfaces and no function allocation, or takes code paths): EL-004 is shaped as a leaf element while owning no code and carrying function allocations (Q2), so its leaf decision is recorded but not coherent.

## Q7 Constraints vs requirements, enforcement

- Observation (positive): all six constraints (DR-001–DR-006) carry class, verify method and executable criteria, and each traces upward (DR-001 from SYR-008/DEC-004, DR-002 from SYR-001/DEC-004, DR-003 from SYR-017, DR-004 from SYR-001, DR-005 from DEC-003, DR-006 from DEC-004); no constraint contradicts STR-018/SYR-011 (work products are files, not command output) or DEC-003's corpus tailoring.
- Critical action: DR-004 ("se shall compute every write allowlist in the core", criteria: the adapter asks the core) conflicts with the allocation of FN-040 — the function whose output is "brief, write allowlist" and whose criterion (SYR-019) puts the write paths in the compiled brief — to EL-002 and EL-004 but not EL-001; either the allowlist computation moves to EL-001 or DR-004 is reworded to name the core as authority rather than sole computer.
- Non-critical action (closure: FN-027 is allocated to EL-001 when the Q2 action closes, keeping all git execution inside the se-core git module): DR-002 (git behind one module) is unthreatened today only because FN-027 Baseline work — the function that tags baselines — is unallocated; landing it anywhere but EL-001 would breach the constraint.
- Non-critical action (closure: the criterion names a detection rule, e.g. n-gram overlap against corpus files): DR-005's criterion "no file under knowledge quotes or derives wording from the local corpus" is checkable in spirit but states no detection method for "derives wording".

## Q8 Critical features and architecture risks

- Observation (positive): the design's de facto critical features are listed and traced — DR-001–DR-006 each cite parents and carry verification — and DEC-004's stated mitigations for option A are real: docs/protocol.md (IF-001's referenced contract) carries task/node attribution in every action, and FN-043/SYR-001 restore out-of-scope writes byte-identical, which is the behavioural protection DEC-004 accepted in place of B's structural isolation.
- Critical action: no critical-design-feature list exists anywhere in the design set, and no requirement or DR carries a key/critical designation, so STR-007's strongest treatment ("key and critical items use the strong tier") has no targets and the review-depth lever is unexercised; the owner must designate the critical features (the natural set: DR-001, DR-004, IF-001, IF-002) or record the absence as deliberate, following STR-048's own pattern.
- Non-critical action (closure: dareo.md carries the architecture risks from Q1): the risks of the chosen architecture are mitigated in the design but tracked nowhere, so a gate cannot report them open or closed as STR-033/FN-033 require of every other risk.

## Q9 Requirement stability since baseline

- Observation (positive): the requirement set has changed only through the SFR-1 closure and owner decisions, each cited by record: STR-049 added (Q1 closure), FN-044/FN-045 allocated to STR-011/012/029 (Q2 closure), SYR-003/SYR-007 reconciled (Q6 closure), STR-035/SYR-016 reworded by the owner's correction, and owner decisions 1–6 applied — all in reviews/sfr-1.md under the signed baseline tag se/root/sfr-1; changes.md tracks the two known defects.
- Non-critical action (closure: DEF-001 names its closing check, per its own disclosure "the check that closes this defect … is not built yet"): requirement-level changes are cited in the review record rather than in change records in changes.md (which holds only DEF-001 open and DEF-002 closed with its named test), so the STR-019 discipline is satisfied by the review file alone.

VERDICT: pass-with-actions

## Critical actions closed

- Q2: FN-027 Baseline work and FN-041 Schedule tasks allocated to EL-001; EL-001 no longer cites retired functions.
- Q2/Q6: knowledge (EL-004) is data only, allocated from DR-005; its code behaviour moved to EL-002; new IF-007 Knowledge contracts covers the seam.
- Q3: IF-001 roles corrected (provider EL-001, consumers EL-002 and EL-003); new IF-006 Core library seam; IF-004 provider corrected to EL-004; IF-005 counterparty recorded as new DEP-005 local reference corpus.
- Q6: the Project Plan now records the leaf override, the deliberate absence of budgets, and the domain-function policy (earlier edits had silently failed to land; caught here).
- Q8: critical design features designated: DR-001 (core never calls a model), DR-004 (allowlists in the core), IF-001 (executor protocol), IF-002 (project gate contract); architecture residual risks RSK-006 and RSK-007 recorded with mitigations.

Non-critical actions open for the owner. Verdict stands: pass-with-actions.

## Owner decisions on non-critical actions

1. Changes cited in the review file are accepted until se diff --check makes the discipline mechanical.
2. The corpus is descoped: DEC-005 records that no further corpus machinery is built, and reference material enters through the stakeholder conversation as context.
3. DEF-001 closed: se check and se item add now reject duplicate titles, with test_DEF_001_duplicate_titles_rejected as the check.

## Sign-off

SDR 1 signed by STK-001 (the owner). Baseline: tag se/root/sdr-1.
