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
| assessor | strong | high | 1 |

## Environments

| Name | Description |
|---|---|
| dev | Owner's NixOS machine, inside `nix develop` |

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
5. IF-007 knowledge contracts (EL-004 to EL-001 and EL-002): word lists integrated, prompts and templates verified at M7.
6. IF-005 corpus map (DEP-005 to EL-001): integrated, descoped by DEC-005, no further work.

M6 integration steps, in the same order: change control and baselines on the
core library seam first, then the executor protocol additions (ask, review
packets, per-node involvement), then the maki adapter tools that expose them.

## Involvement

Root node: standard. The owner answers elicitation, signs gates, decides class A
and B. Child nodes, when created, set their own involvement in their plan
section at creation; the default for a child is digest-only with questions
routed to the owner.

## Verification plan

Methods: T for behaviour, I for structure and content constraints, A for the
design-intent review question. All leaf requirements carry criteria already.
Evidence sources: the gate (JUnit and canonical records) for T, se check and
review for I, the assessor sessions for A. Signed records cover demonstration
and validation at acceptance. SYR-016 gains a model-name scan test in M6.
