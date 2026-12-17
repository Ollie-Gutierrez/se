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

## STR-011 Elicit with open questions
from: NEED-003
derivation: Open questions draw out intent without the interviewer putting words in the owner's mouth.
rationale: A vision is hard to explain when probed; closed or leading questions record the interviewer's assumptions instead of the vision.
class: functional
verify: T
criteria: In a scripted elicitation session, each recorded need traces to a question the owner answered.
comply: full
existing: no

se shall elicit needs by asking the owner open questions.

## STR-012 Playback before validation
from: NEED-003
derivation: Playing back each recorded need catches misunderstanding before the need counts as validated.
rationale: A need the owner does not recognise is not a need.
class: functional
verify: T
criteria: Each need is played back to the owner before validated is set.
comply: full
existing: no

se shall play back each recorded need to the owner before the need is marked validated.

## STR-013 Writing rules enforced
from: NEED-021
derivation: Writing rules make requirements unambiguous and testable, and the message must name the fix for an agent to act on.
rationale: Vague or compound requirements make tests meaningless.
class: functional
verify: T
criteria: A requirement statement that breaks an enabled writing rule is rejected with the rule and the fix named in the message.
comply: full
existing: yes

se shall reject a requirement statement that breaks a writing rule enabled in the SEMP, stating the rule and the fix in the rejection.

## STR-014 Solution terms blocked above the design layers
from: NEED-017
derivation: Keeping the problem free of design keeps options open and tests meaningful.
rationale: A design choice in the problem statement is the classic failure the process prevents.
class: functional
verify: T
criteria: A problem-domain item using a solution term listed in the SEMP is rejected unless the item records a constraint naming the owner's reason.
comply: full
existing: yes

se shall reject a problem-domain item that uses a solution term listed in the SEMP, unless the item records a constraint naming the owner's reason.

## STR-015 Derived items state their derivation
from: NEED-020
derivation: A stated derivation is something a reviewer can check; a bare link is cheap to invent.
rationale: Links without reasons let an agent fake traceability.
class: functional
verify: T
criteria: An item with from and no derivation is rejected.
comply: full
existing: yes

se shall require each item derived from other items to state how the item follows from those items.

## STR-016 Requirements linked to tests
from: NEED-020
derivation: The link from requirement to test is what makes satisfaction checkable.
rationale: Coverage cannot be judged without the link.
class: functional
verify: T
criteria: The tests naming a requirement are listed from the requirement.
comply: full
existing: yes

se shall link each requirement verified by test to the tests that name the requirement.

## STR-017 Status visible with evidence
from: NEED-004
derivation: The owner reads requirement status instead of reading tests.
rationale: Visible status with evidence is how trust is delegated without reading test code.
class: functional
verify: T
criteria: Each requirement shows satisfied, failed, stale or no-evidence with the evidence that produced the status.
comply: full
existing: yes

se shall show for each requirement whether the requirement is satisfied, failed, stale or without evidence, together with the evidence.

## STR-018 Plain text work products
from: NEED-004
derivation: Plain text is readable by the owner by hand and processed reliably by agents.
rationale: The owner reads and edits work products by hand, and agents process plain text and Markdown more reliably than any other form.
class: functional
verify: T
criteria: Every work product opens as plain text.
comply: full
existing: yes

se shall keep every work product as a plain text file that can be read and edited without se.

## STR-019 Baselined items change only with a record
from: NEED-023
derivation: Uncontrolled change is how alignment is lost.
rationale: Change is expected, but each change must be visible and justified.
class: functional
verify: T
criteria: A change to a baselined item with no CHG or DEF citing the item fails the check.
comply: full
existing: no

se shall reject a change to a baselined item unless a change record cites the item.

## STR-020 Impact listed for a change
from: NEED-023
derivation: An impact listing shows the full reach of a change before work proceeds.
rationale: Changing one item without seeing what depends on the item breaks alignment.
class: functional
verify: T
criteria: The listing for a changed item contains each derived item, each citing record, each test and each code line naming the item.
comply: full
existing: yes

When a change is raised, se shall list each item, test and code location derived from or naming the changed items.

## STR-021 Trace items and report gaps
from: NEED-020
derivation: Traceability shows nothing is missing and nothing is unjustified.
rationale: Undiscovered gaps are work that will surface later as missing behaviour.
class: functional
verify: T
criteria: A need not derived into requirements is reported as a gap.
comply: full
existing: yes

se shall report each item that is not yet derived into the layer below.
