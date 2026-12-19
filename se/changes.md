# Changes

## DEF-001 Item add permits duplicate titles
from: FN-001
cause: se item add allocates the next ID without checking for an existing item with the same title, so a retried script records a duplicate.
origin-stage: requirements
severity: medium
systemic: yes
enforced: crates/se-core/src/check.rs

Eight duplicate functions and five duplicate requirements were recorded before the audit caught them. se check and se item add now reject a live item whose title matches another live item of the same type; check: test_DEF_001_duplicate_titles_rejected.

## DEF-002 Satisfaction does not roll up to parents
from: STR-017
cause: se vcrm judges each item with verify in isolation, so a stakeholder requirement whose system requirements are all satisfied still shows no-evidence.
origin-stage: requirements
severity: medium
systemic: no
enforced: crates/se-cli/tests/evidence.rs

Satisfaction rolls up through the trace chain: a parent without its own verification method takes the worst status of its derived requirements, so verification closes upward. Check: test_SYR_010_status_rolls_up.
