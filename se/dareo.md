# Dareo

## OPP-001 Systems engineering is mature

Systems engineering offers a long-developed process for deriving requirements and verifying them, which addresses both problems.

## EXC-001 Not a learning tool

se exists to deliver projects, not to teach systems engineering.

## EXC-002 Not for quick scripts

Below some project size the process is overkill; se is not used there.

## ASM-001 Threshold for using se
status: open

se is worth using for projects with more than one subsystem or more than a few weeks of agent work. To be confirmed by use.

## DEP-001 Coding agent harness
kind: enabling-system
owner: STK-001

A program that runs agent sessions on behalf of se (actor in SCN-003). se depends on the harness accepting a prompt, running in a directory and exiting; any further enforcement inside the harness is optional.

## DEP-002 Model provider
kind: enabling-system
owner: STK-001

The service that answers model requests (actor in SCN-004). Availability and usage limits are outside se's control.

## DEP-003 Project test tools
kind: enabling-system
owner: STK-001

The project's own build, lint and test tools, reached through the project's gate. se reads their results; se does not replace them.

## DEP-004 Version control
kind: enabling-system
owner: STK-001

git holds work products, baselines and history; se relies on it to detect and undo changes.

## RSK-001 Reviewer shares the author's blind spots
severity: high
mitigation: NEED-002 reviewer on a different model from the author; NEED-027 turns reviewer misses into checks; MOE-002 audits escapes.

The independent reviewer is itself an agent; a reviewer on the same model may miss what the author missed, and the trust chain in NEED-002 rests on it.

## RSK-002 Neutrality may be infeasible in full
severity: medium
mitigation: Requirements bound neutrality to stated harness and test-tool contracts rather than an open 'any'.

NEED-008 and NEED-009 promise neutrality across harnesses, models, languages and test tools; some may not fit any contract se can state.

## RSK-003 Wrong scale threshold
severity: medium
mitigation: Confirm ASM-001 through the first complex project; tailoring (NEED-010) adjusts the process.

If ASM-001 is wrong, se is applied where the process costs more than the process saves, or withheld where needed.

## RSK-004 Needs reflect one stakeholder
severity: low
mitigation: Revisit needs if other developers adopt se; STK-001 acts as proxy for STK-002 and STK-003 until then.

Every need was elicited from STK-001; STK-002 and STK-003 have no needs of their own.

## RSK-005 Token economy competes with review depth
severity: medium
mitigation: Token-frugal defaults: smallest sufficient briefs, minimal tool lists, delta reviews, cheapest tier that passes; design review rejects a widening that does not improve outcomes.

Cutting tokens (NEED-006) pulls against thorough independent review (NEED-002, NEED-024).

## DEP-005 Local reference corpus
kind: input

The per-project corpus directory with its section map, read only by the core (se ref and briefs). Not committed with a project.

## RSK-006 Write protection is conventional, not structural
severity: medium
mitigation: SYR-001 and FN-043 restore out-of-scope writes byte-identically, and DR-004 keeps allowlist computation in the core; a future split to structural isolation stays open through this record.

Architecture A isolates node state by refusing agent writes under se/ rather than by process boundaries; a harness that bypasses the write guard relies on the core's restore step catching the change afterwards.

## RSK-007 One core process serialises heavy work
severity: low
mitigation: Sessions run as harness processes in parallel; the core only schedules. Worktrees per overlapping task are git plumbing on the integration path.

All deterministic work happens in one process, so a long gate run blocks the scheduler until the gate finishes.

## DEP-006 Continuous integration
kind: enabling-system

The repository runner that executes se gate and all checks on every external change (STR-038, STR-040). Owner: STK-001.

## DEP-007 Mutation tool
kind: enabling-system

cargo-mutants, already in the flake, providing the mutation mode of the gate (STR-006). Owner: STK-001.

## RSK-008 Executor protocol drifts during M6
severity: medium
mitigation: IF-001 freezes only after the M6 additions pass the fake-executor and second-harness tests (Project Plan, Integration); STR-024 controls maturity changes; consumers EL-002 and EL-003 change in the same order as the provider.

IF-001 is provisional and extended in M6 (ask, review packets, per-node involvement) while EL-002 and EL-003 build against it.

## RSK-009 End to end run depends on the model provider
severity: medium
mitigation: The end to end run is the sole verifier of IF-001's maki leg and IF-004, so it runs on the owner's machine when DEP-002 is available (SCN-004); the headless second-harness test needs no provider and covers the rest of IF-001. Contingency: the run gives each tier an ordered list of models from different providers so one provider's limit falls through to the next, a stopped run resumes at the interrupted step (STR-039), and TRR cannot be held until the run has passed.

A provider outage or usage limit blocks the only integration evidence for the maki leg.

## RSK-010 Signed evidence goes stale on unrelated code changes
severity: medium
mitigation: Mechanical inspections are converted to tests where the subject is in the repository (CHG-013 moved DR-006); the inspections that remain (DR-005, against a corpus deliberately kept out of the repository, and STR-044's analysis) are re-signed by the owner after each merged batch, with a fresh scan when their subject changed.

Every signature carries the code fingerprint, so any merged change leaves inspection and analysis evidence stale until the owner signs again, and repeated re-signing invites signing without looking.

## RSK-011 Sessions weaken their own tests
severity: medium
mitigation: The gate fails on any ignore marker and runs ignored tests anyway (CHG-025); locked tests change only under an approved CHG; every task that writes tests gets an independent review (Review scope: all), which caught TSK-031's ignored tests.

A test writer can make a requirement look verified by disabling or loosening the tests that would fail, as TSK-031's test writer did with `#[ignore]`.
