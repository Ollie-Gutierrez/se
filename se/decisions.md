# Decisions

## DEC-001 Assess feature requests against existing tools
source: STK-001

Before a new feature is added to se, check whether a mature existing tool already does the job; prefer reuse or integration. A guard against feature creep, decided by the owner in elicitation session 2.

## DEC-002 Verification lives on leaf requirements
source: STK-001
from: STR-009

The owner decided in elicitation that only the final requirements carrying design detail are verified and validated directly. Parent requirements are verified through their children: a parent is satisfied when every derived requirement beneath the parent is satisfied, and any failure, staleness or missing evidence surfaces upward. Stakeholder requirements state what is needed and are validated with the owner; system and design requirements carry the verification methods and criteria. Rationale: children are derived from their parents, so a verified child is evidence for the parent, and duplicating verification at every layer doubles the record for no new information.
