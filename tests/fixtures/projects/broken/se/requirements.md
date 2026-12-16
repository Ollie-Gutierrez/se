# Requirements

## STR-001 Missing most attributes
from: NEED-404

## SYR-001 Wrong direction
from: STR-001, SYR-002, design-doc.pdf
rationale: x
class: speedy
verify: T, X
criteria: y
enforced: tools/missing-check.sh

## SYR-001 Duplicate
from: STR-001
derivation: d
rationale: x
class: functional
verify: T
criteria: y

## SYR-002 Child of a retired parent
from: STR-002
derivation: d
rationale: x
class: functional
verify: TBD
criteria: y
verify-note: a
verify-note: b

## STR-002 Retired
retired: superseded

## ZZZ-001 Unknown prefix
