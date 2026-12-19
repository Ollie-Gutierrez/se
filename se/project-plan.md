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
