# Requirements

## STR-001 Export to file
from: NEED-001
derivation: Restates the need as an obligation.
rationale: See NEED-001.
class: functional
verify: T
criteria: An export of the reference project produces one file.
comply: full

When the author requests an export, the system shall write the project to one file.

## SYR-001 Export time
from: STR-001, FN-001
derivation: Bounds how long the export function may take.
rationale: Users abandon long exports.
class: performance
verify: T
criteria: 95th percentile export time <= 2 s for a 10 MB project.
check: p95(export_time) <= 2 s, n >= 100, env = ref
key: yes

When the user requests an export, the exporter shall write the export file within 2 s.
