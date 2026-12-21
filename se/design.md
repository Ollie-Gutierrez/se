# Design

## EL-001 se core
from: SYR-001, FN-001, FN-002, FN-003, FN-004, FN-005, FN-006, FN-008, FN-017, FN-018, FN-020, FN-024, FN-026, FN-027, FN-028, FN-029, FN-030, FN-031, FN-032, FN-033, FN-034, FN-039, FN-040, FN-041, FN-043, FN-044, FN-045
derivation: Every check, judgement and state transition is deterministic code.
owns: crates/se-core/**

The Rust library holding the item model, checks, lint, predicates, evidence, verification matrix, trace graph, runner and node state. Never calls a model.

## EL-002 se command line
from: SYR-017, FN-019, FN-023, FN-035, FN-037, FN-038, FN-039, FN-040, FN-042
derivation: The owner and executors reach the core through one command surface.
owns: crates/se-cli/**

The se binary: every command with plain text and JSON output, the headless executor, and the filling of launch templates from an action (the templates are EL-004 data).

## EL-003 maki adapter
from: SYR-015, FN-042
derivation: The first executor; enforcement during sessions to save tokens.
owns: adapters/maki/**

The Lua plugin: tools for agents, write guard, stop rule, and the session launcher. Makes no decisions.

## EL-004 knowledge
from: DR-005
derivation: Prompts, word lists and templates are data the core and executors read.
owns: knowledge/**

Role prompts, lint word lists, harness launch templates. Written in se's own words from public standards; no corpus content.

## DR-001 Core never calls a model
from: SYR-008, DEC-004
derivation: All decision logic must be testable without a model.
rationale: Determinism is the basis of every check.
class: constraint
verify: T
criteria: No model or provider client appears in crates/se-core.
key: yes

se-core shall make no model calls.

## DR-002 Git behind one module
from: SYR-001, DEC-004
derivation: Snapshots, restore, baselines and fingerprints all rely on git.
rationale: One seam to test and to swap.
class: constraint
verify: T
criteria: No module other than the se-core git module runs git.

se-core shall reach version control only through the git module.

## DR-003 Every command speaks JSON
from: SYR-017
derivation: Executors and continuous integration read the same commands the owner does.
rationale: One output contract for humans and machines.
class: constraint
verify: T
criteria: Every command emits schema-versioned JSON with the json flag.
existing: yes

Every se command shall emit schema-versioned JSON.

## DR-004 Allowlist computed by the core
from: SYR-001
derivation: The adapter enforces what the core computes.
rationale: Enforcement duplicated in Lua would drift from the checks.
class: constraint
verify: T
criteria: The adapter asks the core whether a path is writable and changes no rule itself.
key: yes
existing: yes

se shall compute every write allowlist in the core.

## DR-005 Knowledge holds no corpus content
from: DEC-003
derivation: The corpus is local and per-project; knowledge is public.
rationale: No company or corpus text may ship in se.
class: constraint
verify: I
criteria: No file under knowledge quotes or derives wording from the local corpus.
inspects: knowledge/**

Knowledge files shall stay free of corpus content.

## DR-006 Leaf criteria overridden for the core
from: DEC-004
derivation: The core element holds more requirements than the default leaf limit.
rationale: The requirement set is cohesive, one codebase and one brief; splitting adds ceremony without isolation.
class: constraint
verify: T
existing: yes
criteria: The Project Plan records the override and its reason, and the element splits when the brief passes 20000 tokens.

The core element shall stay one leaf under an overridden leaf criterion.

## DR-007 Tests leave no temporary projects
from: SYR-017, DEC-004
derivation: The gate runs headless and often, so whatever a test leaves behind accumulates with every run.
rationale: The suite left one temporary project per test per run; /tmp filled during a run and stopped it.
class: constraint
verify: T
criteria: No test file under crates creates a temporary directory except through the shared guard, which removes the directory when the test ends, pass or fail.

Tests shall remove every temporary project they create.

## DR-008 Gate runs sandboxed on Linux
from: SYR-023, DEC-004
derivation: Detection after the fact cannot be airtight against code running with the user's access; an operating-system sandbox makes the boundary structural.
rationale: Bubblewrap is a small, standard dependency, and user namespaces are available on the target platform.
class: constraint
verify: T
criteria: On Linux, `se gate` and the runner's mutation runs execute se/gate under bubblewrap with the project read-only except the build output, results in an se-owned directory outside the project, no network, and the gate's processes ending with it; `se run` refuses to start on Linux when bubblewrap is unavailable; on other platforms se warns and relies on the SYR-023 detection.

The gate shall run inside an operating-system sandbox on Linux.

