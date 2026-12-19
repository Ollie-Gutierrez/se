# Changes

## DEF-001 Item add permits duplicate titles
from: FN-001
cause: se item add allocates the next ID without checking for an existing item with the same title, so a retried script records a duplicate.
origin-stage: requirements
severity: medium
systemic: yes

Seven duplicate functions and four duplicate requirements were recorded before the audit caught them.
