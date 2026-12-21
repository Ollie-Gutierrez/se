# SEMP: se

## Test paths

- crates/*/tests/**, tests/**, adapters/maki/spec/**

## Toolchain files

- rustfmt.toml, .config/nextest.toml, flake.nix, flake.lock, se/gate

## Roles

| Role | Tier | Thinking | Iterations |
|---|---|---|---|
| test-engineer | medium | high | 6 |
| implementer | medium | high | 8 |
| assessor | strong | high | 4 |

## Environments

| Name | Description |
|---|---|
| dev | Owner's NixOS machine, inside `nix develop` |
| ci | Repository runner executing se gate on every external change (DEP-006) |

## Solution terms

from: EL, IF, DR

- maki, Claude Code, Rust, Lua, cargo, nextest, JUnit, JSON, TOML, git, GitHub

## Leaf criteria

The core element (EL-001) is a leaf under an overridden limit: its requirement
set is cohesive and its brief stays under 20000 tokens. Split the element when
its brief passes that size. Other elements follow the default leaf criteria.

## Budgets

se sets no quantitative element budgets, deliberately: no performance quantity
is allocated downward today. Gate runtime and brief size are watched through
reviews; revisit at PDR if either becomes a driver.

## Functions

Functions with source: domain are permitted when no requirement governs the
behaviour; each carries its derivation.

## Integration

Order derived from the interfaces (provider before consumer, frozen first):

1. IF-002 project gate contract and IF-003 evidence records (DEP-003 to EL-001, frozen): integrated, verified by the evidence tests.
2. IF-006 core library seam (EL-001 to EL-002, frozen): integrated, verified by every command test.
3. IF-001 executor protocol (EL-001 to EL-002 and EL-003): headless leg integrated and verified by the second-harness test; the maki leg by the end to end run.
4. IF-004 launch templates (EL-004 to EL-003 through EL-002): integrated, verified by the end to end run.
5. IF-007 knowledge contracts (EL-004 to EL-001 and EL-002): word lists integrated; prompts and templates verified at M7 by test_IF_007_knowledge_files_load (every file under knowledge/prompts is read by the brief compiler and every template fills from an action), plus the owner's approval of the wording.
6. IF-005 corpus map (DEP-005 to EL-001): integrated, descoped by DEC-005, no further work.

Milestones: M6 is change control, baselines, executor protocol additions and the
maki adapter tools that expose them; M7 is knowledge (prompts, templates, word
lists) reviewed and approved by the owner.

M6 integration steps, in the same order: change control and baselines on the
core library seam first, then the executor protocol additions (ask, review
packets, per-node involvement), then the maki adapter tools that expose them.
M6 steps and their verifiers:

1. Change control and baselines on IF-006: the command tests, with a new test
   per command added (baseline, diff, change checks).
2. Executor protocol additions on IF-001 (ask, review packets, per-node
   involvement): the fake-executor round trip and test_SYR_015_second_harness_runs_task.
3. Maki adapter tools exposing them on IF-001 and IF-004: the Lua specs and
   the end to end run.

Interface freeze points: IF-001 freezes when the M6 protocol additions pass the
fake-executor and second-harness tests; IF-004 freezes after the end to end run
passes; IF-007 freezes at the owner's M7 approval. STR-024 controls changes
from each freeze.

## Gates

| Gate | Owner sign-off |
|---|---|
| StRR | yes |
| SFR | yes |
| SDR | yes |
| PDR | yes |
| CDR | yes |
| TRR | yes |

TRR entry criteria: adapters/maki/e2e/run.sh has passed on the current knowledge and adapter, IF-004 is frozen, `se check --strict` reports no gaps, and `se vcrm --strict` passes.

A gate's review record is `se/reviews/<gate in lower case>-<n>.md`; an owner
sign-off is a line `<GATE> <n> signed by STK-001`.

## Review scope

all

Every task that wrote tests gets an independent review (STR-007), not only
tasks with key requirements.

## Involvement

Root node: standard. The owner answers elicitation, signs gates, decides customer
questions (class A) and design-authority questions (class B). Child nodes, when created, set their own involvement in their plan
section at creation; the default for a child is digest-only with questions
routed to the owner.

## Verification plan

Methods: T for behaviour, I for structure and content constraints, A for the
design-intent review question. All leaf requirements carry criteria already.
Evidence sources: the gate (JUnit and canonical records) for T, se check and
review for I, the assessor sessions for A. Signed records cover demonstration
and validation at acceptance. SYR-016 gains a model-name scan test in M6.

Assumptions in se/dareo.md that a gate depends on carry `relied-on-after:
<gate>`. Once that gate passes, se check reports the assumption until it is
confirmed by its method and marked `status: confirmed`, or the reliance is
retired.

## Tailoring

| Process | How | Reason |
|---|---|---|
| Stakeholder needs and requirements | Full (`se/needs.md`, `se/requirements.md`) | |
| Architecture and design decisions | Full (`se/decisions.md`, `se/design.md`, `se/interfaces.md`) | |
| Verification and gate checks | Full (`se/gate`, `se check`, `se vcrm`) | |
| Technical reviews | Full (`se/reviews/`, independent assessor sessions) | |
| Configuration management and change control | Full (git baselines, `se/changes.md`, CHG-gated edits) | |
| Risk and assumption management | Full (`se/dareo.md`) | |
| Tailoring | Full (this table, changed only by approved CHG) | |
| Corpus as a requirements source | N/A | Descoped per DEC-005; reference material is conversation context only |

