# Design

## EL-001 se core
from: SYR-001, FN-001, FN-002, FN-003, FN-004, FN-005, FN-006, FN-008, FN-017, FN-018, FN-020, FN-021, FN-024, FN-025, FN-026, FN-028, FN-029, FN-030, FN-031, FN-032, FN-033, FN-034, FN-043, FN-044, FN-045
derivation: Every check, judgement and state transition is deterministic code.
owns: crates/se-core/**

The Rust library holding the item model, checks, lint, predicates, evidence, verification matrix, trace graph, runner and node state. Never calls a model.

## EL-002 se command line
from: SYR-017, FN-023, FN-035, FN-037, FN-038, FN-039, FN-040, FN-042
derivation: The owner and executors reach the core through one command surface.
owns: crates/se-cli/**

The se binary: every command with plain text and JSON output, the headless executor and the launch templates.

## EL-003 maki adapter
from: SYR-015, FN-042, FN-019
derivation: The first executor; enforcement during sessions to save tokens.
owns: adapters/maki/**

The Lua plugin: tools for agents, write guard, stop rule, and the session launcher. Makes no decisions.

## EL-004 knowledge
from: FN-019, FN-040
derivation: Prompts, word lists and templates are data the core and executors read.
owns: knowledge/**

Role prompts, lint word lists, harness launch templates. Written in se's own words from public standards; no corpus content.

## DR-001 Core never calls a model
from: SYR-008, DEC-004
derivation: All decision logic must be testable without a model.
rationale: Determinism is the basis of every check.
class: constraint
verify: I
criteria: No model or provider client appears in crates/se-core.

se-core shall make no model calls.
