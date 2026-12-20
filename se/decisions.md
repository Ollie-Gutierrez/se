# Decisions

## DEC-001 Assess feature requests against existing tools
source: STK-001
class: policy
derivation: Standing project policy decided by the owner in elicitation session 2 to prefer reuse over building duplicate tools.

Before a new feature is added to se, check whether a mature existing tool already does the job; prefer reuse or integration. A guard against feature creep, decided by the owner in elicitation session 2.

## DEC-002 Verification lives on leaf requirements
source: STK-001
from: STR-009
class: policy
derivation: Standing verification policy that parent requirements roll up evidence from their derived leaves rather than duplicating checks.

The owner decided in elicitation that only the final requirements carrying design detail are verified and validated directly. Parent requirements are verified through their children: a parent is satisfied when every derived requirement beneath the parent is satisfied, and any failure, staleness or missing evidence surfaces upward. Stakeholder requirements state what is needed and are validated with the owner; system and design requirements carry the verification methods and criteria. Rationale: children are derived from their parents, so a verified child is evidence for the parent, and duplicating verification at every layer doubles the record for no new information.

## DEC-003 Reference corpus as a requirements source is per-project tailoring
source: STK-001
class: scope
derivation: Scoping choice decided by the owner to exclude corpus ingestion from se's default workflow and keep it per-project tailoring.

Using a reference corpus as a requirements capture source is not a default of se: most projects have no corpus. A project records in the SEMP whether a local corpus is read as a requirements source alongside the stakeholder, and which topics. The owner decided this after the first capture pass on se itself, which does have a corpus.

## DEC-004 Architecture: one core, nodes as data
source: STK-001
from: FN-029
derivation: The element structure of se decided by trade between three candidates.
candidates: A, one core process with child nodes as directories and state files the core owns; B, one engine instance per node communicating through interfaces; C, table-driven node state machines interpreted from the Project Plan
criteria: build cost, token cost, testability, recursion fidelity, parallelism and panes, and structural protection against agent misuse
approved: yes: owner chose directly on the criteria after review
chosen: A, one core process with child nodes as directories and state files the core owns

Candidates considered for how se holds and runs a project's systems of interest: A, one core process with child nodes as directories and state files the core owns; B, one engine instance per node communicating through interfaces; C, table-driven node state machines interpreted from the Project Plan. Criteria: build cost, token cost, testability, recursion fidelity, parallelism and panes, and structural protection against agent misuse. B isolates child state structurally but spends a protocol, tokens and build effort on isolation se already enforces by refusing all agent writes under se/. C buys little beyond the tailoring table, which is data already. Panes and per-node parallelism need nothing from the core: every session is a harness process and the action names its node, so an executor maps sessions to panes itself. Decision: A. Node attribution stays first-class in the action protocol, and parallel work across nodes is git worktree plumbing.

## DEC-005 No further corpus machinery
source: STK-001
class: scope
derivation: Scoping choice decided by the owner to stop building corpus machinery beyond the existing read-only `se ref` lookup.

se ref stays as the read-only topic lookup that exists. No more corpus features are planned: in the rare case a project has reference material, the owner points at the files during the stakeholder conversation and the material is context of that conversation, not machinery. DEC-003 already makes reading a corpus as a requirements source a per-project tailoring choice.
