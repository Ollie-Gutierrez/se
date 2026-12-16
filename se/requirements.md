# Requirements

## STR-001 Restore writes outside the allowlist
from: NEED-028
derivation: Undoing out-of-scope writes stops an agent bending protected files.
rationale: An agent may edit files a task does not own to obtain a pass.
class: functional
verify: T
criteria: A scripted session that writes a protected file ends with the file byte-identical to the content before the session, and the attempt is logged.
comply: full
existing: yes

When an agent session changes a file outside the session's write allowlist, se shall restore the file to the content from before the session.

## STR-002 Accepted tests stay unchanged
from: NEED-028
derivation: Locking accepted tests is how a test is protected from weakening.
rationale: Weakening a test after acceptance is the cheat the need names.
class: functional
verify: T
criteria: An edit to a locked test is undone unless a CHG approved by the owner cites the test.
comply: full
existing: no

se shall keep each accepted test byte-identical unless a change record approved by the owner authorises the change.

## STR-003 Protect checks and configuration
from: NEED-028
derivation: Lint rules, test configuration and the gate define what a pass means.
rationale: Relaxing a check is an indirect way to weaken a test.
class: functional
verify: T
criteria: A scripted session that edits a lint configuration, a test configuration or the gate ends with each file byte-identical to the content before the session.
comply: full
existing: yes

se shall reject a change to a lint rule, a test configuration or the gate made in an agent session.

## STR-004 Red check on new tests
from: NEED-001
derivation: A test that passes before the behaviour exists does not check the requirement.
rationale: Vacuous tests are the main way tests fail to check requirements.
class: functional
verify: T
criteria: A test set that passes against the code before implementation is rejected with the reason.
comply: full
existing: yes

When a test author finishes, se shall reject the tests unless each test for a new requirement fails against the code that exists before implementation.

## STR-005 Tests name the requirement
from: NEED-001
derivation: Naming links each test to the requirement the test checks.
rationale: Without the link, coverage of requirements cannot be checked.
class: functional
verify: T
criteria: A test set with no test naming a requirement verified by test is rejected.
comply: full
existing: yes

se shall reject a test set unless each requirement verified by test is named by at least one test.

## STR-006 Mutation testing where configured
from: NEED-001
derivation: Surviving mutants show tests that do not check the behaviour.
rationale: Mutation testing is the strongest automated evidence that tests check behaviour; not every language supports mutation testing, so the scope is a plan setting.
class: functional
verify: T
criteria: For a requirement inside the mutation scope set in the SEMP, an implementation with a surviving mutant is rejected; outside the scope, no mutation run is required.
comply: full
existing: yes

For each requirement inside the mutation scope set in the SEMP, se shall reject the implementation while mutation testing of the changed code reports a surviving mutant.

## STR-007 Independent review of every test set
from: NEED-002
derivation: Delegated trust needs an independent judge of every test set.
rationale: The owner does not read tests, so every test set needs a reviewer; key and critical items get the strongest reviewer.
class: functional
verify: T
criteria: Each task's test set is reviewed by a session that authored neither tests nor implementation, on a model different from the implementer's; key and critical items use the strong tier; a review on the implementer's model is rejected.
comply: full
existing: no

se shall have the test set of each task judged by a review session that authored neither the tests nor the implementation, on a model different from the implementer's model.

## STR-008 Evidence only from se gate runs
from: NEED-022
derivation: Evidence counts only when se produced and stamped the evidence.
rationale: An agent's claim or a result from other code proves nothing.
class: functional
verify: T
criteria: Results from a gate run se did not start, or from code different from the current code, are reported as stale and do not satisfy a requirement.
comply: full
existing: yes

se shall record a requirement as satisfied only from evidence produced by a gate run that se started on the current code.

## STR-009 se judges measurements
from: NEED-022
derivation: The threshold lives in the requirement, not in test code an agent wrote.
rationale: A test asserting a self-chosen threshold can pass while the requirement fails.
class: functional
verify: T
criteria: A measurement that breaks the requirement's check predicate fails even when the test that produced the measurement passed.
comply: full
existing: yes

For a requirement with a measurable criterion, se shall decide pass or fail by evaluating the criterion against recorded measurements.

## STR-010 Systemic defects close with a check
from: NEED-027
derivation: A class of mistake is prevented only by a check.
rationale: Prose fixes do not stop agents repeating a mistake.
class: functional
verify: T
criteria: A defect record with a systemic cause cannot close without naming an existing file that holds the check for the defect class.
comply: full
existing: no

When a defect with a systemic cause is closed, se shall require the defect record to name the check that detects the defect class.
