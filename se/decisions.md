# Decisions

## DEC-001 Assess feature requests against existing tools
source: STK-001

Before a new feature is added to se, check whether a mature existing tool already does the job; prefer reuse or integration. A guard against feature creep, decided by the owner in elicitation session 2.

## DEC-002 Verification lives on leaf requirements
source: STK-001
from: STR-009

The owner decided in elicitation that only the final requirements carrying design detail are verified and validated directly. Parent requirements are verified through their children: a parent is satisfied when every derived requirement beneath the parent is satisfied, and any failure, staleness or missing evidence surfaces upward. Stakeholder requirements state what is needed and are validated with the owner; system and design requirements carry the verification methods and criteria. Rationale: children are derived from their parents, so a verified child is evidence for the parent, and duplicating verification at every layer doubles the record for no new information.

## DEC-003 Reference corpus as a requirements source is per-project tailoring
source: STK-001

Using a reference corpus as a requirements capture source is not a default of se: most projects have no corpus. A project records in the SEMP whether a local corpus is read as a requirements source alongside the stakeholder, and which topics. The owner decided this after the first capture pass on se itself, which does have a corpus.
