# Changes

## DEF-001 Item add permits duplicate titles
from: FN-001
cause: se item add allocates the next ID without checking for an existing item with the same title, so a retried script records a duplicate.
origin-stage: requirements
severity: medium
systemic: yes

Seven duplicate functions and four duplicate requirements were recorded before the audit caught them.

## DEF-002 Satisfaction does not roll up to parents
from: STR-017
cause: se vcrm judges each item with verify in isolation, so a stakeholder requirement whose system requirements are all satisfied still shows no-evidence.
origin-stage: requirements
severity: medium
systemic: no

Verification status should close upward through the trace chain once derived requirements are satisfied.
