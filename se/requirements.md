# Requirements

## STR-001 Out-of-scope writes have no effect
from: NEED-028
derivation: Undoing out-of-scope writes stops an agent bending protected files.
rationale: An agent may edit files a task does not own to obtain a pass.
class: functional
comply: full
existing: yes

se shall ensure that a file change made outside a session's write allowlist has no effect on the project.

## STR-002 Accepted tests stay unchanged
from: NEED-028
derivation: Specialises STR-019: accepted tests are agreed items, and their change control is byte-identity until a change record authorises more.
rationale: Weakening a test after acceptance is the cheat the need names.
class: functional
verify: T
criteria: An edit to a locked test is undone unless a CHG approved by the owner cites the test.
comply: full
existing: no
constraint: owner-imposed: byte-identity is the simplest change control an agent cannot argue around

se shall keep each accepted test byte-identical unless a change record approved by the owner authorises the change.

## STR-003 Protect checks and configuration
from: NEED-028
derivation: Lint rules, test configuration and the gate define what a pass means.
rationale: Relaxing a check is an indirect way to weaken a test.
class: functional
comply: full
existing: yes

se shall reject a change to a lint rule, a test configuration or the gate made in an agent session.

## STR-004 Red check on new tests
from: NEED-001
derivation: A test that passes before the behaviour exists does not check the requirement.
rationale: Vacuous tests are the main way tests fail to check requirements.
class: functional
comply: full
existing: yes

When a test author finishes, se shall reject the tests unless each test for a new requirement fails against the code that exists before implementation.

## STR-005 Tests name the requirement
from: NEED-001
derivation: Naming links each test to the requirement the test checks.
rationale: Without the link, coverage of requirements cannot be checked.
class: functional
comply: full
existing: yes

se shall reject a test set unless each requirement verified by test is named by at least one test.

## STR-006 Mutation testing where configured
from: NEED-001
derivation: Surviving mutants show tests that do not check the behaviour.
rationale: Mutation testing is the strongest automated evidence that tests check behaviour; not every language supports mutation testing, so the scope is a plan setting.
class: functional
verify: T
criteria: For a requirement inside the mutation scope set in the Project Plan, an implementation with a surviving mutant is rejected; outside the scope, no mutation run is required.
comply: full
existing: yes
constraint: owner-imposed: the owner chose mutation testing as the technique where the language supports it; the plan's mutation scope excludes the rest

For each requirement inside the mutation scope set in the Project Plan, se shall reject the implementation while mutation testing of the changed code reports a surviving mutant.

## STR-007 Independent review of every test set
from: NEED-002
derivation: Delegated trust needs an independent judge of every test set.
rationale: The owner does not read tests, so every test set needs a reviewer; key and critical items get the strongest reviewer.
class: functional
verify: T
criteria: Each task's test set is reviewed by a session that authored neither tests nor implementation and is independent of the implementer; key and critical items use the strong tier; a review that is not independent of the implementer is rejected.
comply: full
existing: yes

se shall have the test set of each task judged by a reviewer independent of the authors of both the tests and the implementation.

## STR-008 Evidence only from se and the current code
from: NEED-022
derivation: Evidence counts only when se produced and stamped the evidence.
rationale: An agent's claim or a result from other code proves nothing.
class: functional
comply: full
existing: yes

se shall record a requirement as satisfied only from evidence se produced against the current code.

## STR-009 se judges measurements
from: NEED-022
derivation: The threshold lives in the requirement, not in test code an agent wrote.
rationale: A test asserting a self-chosen threshold can pass while the requirement fails.
class: functional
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
unallocated: verified directly by its own tests (defect_closure.rs, record_checks.rs); the check lives in se check and needs no separate function or SYR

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
comply: full
existing: yes

se shall reject a requirement statement that breaks a writing rule enabled in the Project Plan, stating the rule and the fix in the rejection.

## STR-014 Solution terms blocked above the design layers
from: NEED-017
derivation: Keeping the problem free of design keeps options open and tests meaningful.
rationale: A design choice in the problem statement is the classic failure the process prevents.
class: functional
comply: full
existing: yes

se shall reject a problem-domain item that uses a solution term listed in the Project Plan, unless the item records a constraint naming the owner's reason.

## STR-015 Derived items state their derivation
from: NEED-020
derivation: A stated derivation is something a reviewer can check; a bare link is cheap to invent.
rationale: Links without reasons let an agent fake traceability.
class: functional
comply: full
existing: yes

se shall require each item derived from other items to state how the item follows from those items.

## STR-016 Requirements linked to tests
from: NEED-020
derivation: The link from requirement to test is what makes satisfaction checkable.
rationale: Coverage cannot be judged without the link.
class: functional
comply: full
existing: yes

se shall link each requirement verified by test to the tests that name the requirement.

## STR-017 Status visible with evidence
from: NEED-004
derivation: The owner reads requirement status instead of reading tests.
rationale: Visible status with evidence is how trust is delegated without reading test code.
class: functional
comply: full
existing: yes

se shall show for each requirement whether the requirement is satisfied, failed, stale or without evidence, together with the evidence.

## STR-018 Plain text work products
from: NEED-004
derivation: Plain text is readable by the owner by hand and processed reliably by agents.
rationale: The owner reads and edits work products by hand, and agents process plain text and Markdown more reliably than any other form.
class: functional
comply: full
existing: yes
constraint: owner-imposed: the owner reads and edits work products by hand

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
comply: full
existing: yes

When a change is raised, se shall list each item, test and code location derived from or naming the changed items.

## STR-021 Trace items and report gaps
from: NEED-020
derivation: Traceability shows nothing is missing and nothing is unjustified.
rationale: Undiscovered gaps are work that will surface later as missing behaviour.
class: functional
comply: full
existing: yes

se shall report each item that is not yet derived into the layer below.

## STR-022 Decompose into systems of interest
from: NEED-018
derivation: Complex projects become manageable when decomposed and the same process applies at each level.
rationale: Big projects need structure the owner can direct.
class: functional
verify: T
criteria: A two-level fixture project runs, and the input requirements of each child system are exactly the set allocated from the parent.
comply: full

se shall decompose a project into systems of interest, each with requirements allocated from the parent.

## STR-023 Decompose into systems of interest
from: NEED-018
derivation: Complex projects become manageable when decomposed and the same process applies at each level.
rationale: Big projects need structure the owner can direct.
class: functional
verify: T
criteria: A two-level fixture project runs, and the input requirements of each child system are exactly the set allocated from the parent.
comply: full
retired: Duplicate of STR-022 recorded when a rejected edit was retried.

se shall decompose a project into systems of interest, each with requirements allocated from the parent.

## STR-024 Interface maturity recorded and reported
from: NEED-019
derivation: Interface maturity limits change and gates parallel work on proven interfaces.
rationale: Parallel work only integrates when interfaces are defined and controlled.
class: functional
verify: T
criteria: Lowering or changing an maturity of an interface without a CHG fails the check, and the report between baselines names each changed interface and the change.
comply: full

se shall report, between baselines, each interface whose maturity level changed.

## STR-025 Budget roll-up checked
from: NEED-019
derivation: Budgets that do not sum within the parent surface integration failures early.
rationale: Allocation without a roll-up check hides overruns until integration.
class: functional
verify: T
criteria: A child budget that sums above the parent budget is reported with both values.
comply: full

se shall report each budget that the child systems together exceed.

## STR-026 Design decisions from alternatives
from: NEED-025
derivation: Comparing alternatives against owner-weighted criteria avoids premature and unbalanced choices.
rationale: A decision recorded without alternatives cannot be judged balanced.
class: functional
verify: T
criteria: A decision record with fewer than two alternatives, criteria, weights approved by the owner, or a chosen option is rejected.
comply: full

se shall record each design decision with at least two alternatives, the criteria, the weights approved by the owner, and the choice made.

## STR-027 Reviews at the Project Planned gates
from: NEED-024
derivation: Reviews at defined points catch problems before work builds on the problems.
rationale: The gates a project runs and reviews at the gates are project choices recorded in the Project Plan.
class: functional
verify: T
criteria: A gate named in the Project Plan that is reached with no review record fails the check.
comply: full

se shall run an independent review at each gate the Project Plan names, using the Project Plan's own gate names.

## STR-028 Owner sign-off where planned
from: NEED-024
derivation: Sign-off at the points the owner chose keeps decisions with the owner.
rationale: Involvement is the owner's choice, recorded in the Project Plan.
class: functional
verify: T
criteria: A gate the Project Plan marks for owner sign-off passes only with a recorded sign-off by the owner.
comply: full

se shall require the owner's sign-off at the points the Project Plan names.

## STR-029 Full lifecycle stages
from: NEED-016
derivation: The recognised lifecycle carries a project from problem to validated delivery.
rationale: The owner chose the systems engineering process for its whole-lifecycle view.
class: functional
verify: T
criteria: A fixture project moves through each stage the Project Plan names in order, and a failed gate blocks the move to the next stage.
comply: full

se shall run a project through the stages the Project Plan names, drawn from problem definition, requirements and design, integration, verification, transition and validation.

## STR-030 Tailoring approved and recorded
from: NEED-010
derivation: The process must fit each project, and the owner owns the fit.
rationale: Tailoring is how a project scales the process without switching modes; the owner approves the fit.
class: functional
verify: T
criteria: A plan with no row for a process, or an N/A row without a reason, fails the check, and the tailoring table changes only through a CHG approved by the owner.
comply: full

se shall require, in the Project Plan, a reason for each process not applied.

## STR-031 Tailoring approved and recorded
from: NEED-010
derivation: Tailoring is how a project scales the process without switching modes; the owner approves the fit.
rationale: The process must fit each project, and the owner owns the fit.
class: functional
verify: T
criteria: A plan with no row for a process, or an N/A row without a reason, fails the check, and the tailoring table changes only through a CHG approved by the owner.
comply: full
retired: Duplicate of STR-030 recorded when a rejected edit was retried.

se shall require, in the Project Plan, a reason for each process not applied.

## STR-032 Involvement per system of interest
from: NEED-007
derivation: Involvement is a per-system choice, not a project-wide level.
rationale: The owner directs each system at the depth chosen, and involvement shifts during a project.
class: functional
verify: T
criteria: A question raised in a child system waits on the owner while work in other systems continues.
comply: full

se shall let the owner set and change involvement per system of interest, routing the questions of each system to the owner or to agents as set.

## STR-033 Risks and assumptions tracked
from: NEED-026
derivation: Risk management is part of the mature process.
rationale: Unrecorded guesses become hidden failures; each needs closure.
class: functional
verify: T
criteria: An open high risk with no mitigation, and an assumption relied on after the gate that depends on the assumption, are each reported.
comply: full

se shall track each risk, assumption, dependency and exclusion to closure.

## STR-034 Runs on any capable harness
from: NEED-008
derivation: Neutrality is bounded by what the executor contract needs.
rationale: The owner changed harness recently and expects to change again; other users run other harnesses.
class: functional
comply: full

se shall run a task through any harness that can accept a prompt, run in a directory without interaction, and exit with a result.

## STR-035 Model choice outside the project
from: NEED-008
derivation: Model names in a committed project would lock the project to providers.
rationale: Tier to model mapping is a per-machine choice of the owner running the work.
class: functional
comply: full

se shall let the model used for each session change without any edit to project work products.

## STR-036 Runs on any capable harness
from: NEED-008
derivation: Neutrality is bounded by what the executor contract needs.
rationale: The owner changed harness recently and expects to change again; other users run other harnesses.
class: functional
verify: T
criteria: A second harness with no maki-specific features runs a task to done through the documented contract.
comply: full
retired: Duplicate of STR-034 recorded when a rejected edit was retried.

se shall run a task through any harness that can accept a prompt, run in a directory without interaction, and exit with a result.

## STR-037 Model choice outside the project
from: NEED-008
derivation: Model names in a committed project would lock the project to providers.
rationale: Tier to model mapping is a per-machine choice of the owner running the work.
class: functional
verify: T
criteria: A project contains no model names, and the same project runs with two different mappings.
comply: full
retired: Duplicate of STR-035 recorded when a rejected edit was retried.

se shall map capability tiers to models through a configuration outside the project repository.

## STR-038 Checks run without a session
from: NEED-020
derivation: Continuous integration must be able to run the checks headlessly.
rationale: External changes arrive where no agent session exists.
class: functional
comply: full

se shall run every check without an agent session.

## STR-039 Resume after interruption
from: NEED-015
derivation: Work must survive a pause at any point.
rationale: Usage limits stop runs at unpredictable points; progress must not be lost.
class: functional
verify: T
criteria: A run killed mid task continues from the interrupted task on the next run, with no agreed work lost or repeated.
comply: full

se shall resume a run at the task that was interrupted.

## STR-040 External changes through the same checks
from: NEED-013
derivation: Outside work earns trust through the same checks as work done inside.
rationale: Public projects receive issues and changes from people not using se.
class: functional
verify: T
criteria: A change made outside se passes only after the same gate, checks and review as a task, with each changed baselined item cited by a change record.
comply: full

se shall check an external change through the same gate, checks and review as a task.

## STR-041 Signed human evidence
from: NEED-029
derivation: Validation and demonstration results are recorded as evidence like any other.
rationale: A signed record of the owner accepting a result is evidence no agent can produce.
class: functional
comply: full

se shall record the owner signed result for a demonstration, inspection or validation.

## STR-042 Sessions receive only needed content
from: NEED-006
derivation: Briefs carry only the slice of work a session needs, which is the main lever on token use.
rationale: Each session resends its whole context, so the brief is where token use is decided.
class: functional
comply: full

se shall give each agent session only the content the session needs.

## STR-043 Any test tool with an adapter
from: NEED-009
derivation: Adapters with fixtures keep se neutral across languages and test tools.
rationale: The owner wants Rust, C, C++ and new languages; test tools differ per language.
class: functional
comply: full

se shall read test results in any format the Project Plan declares.

## STR-044 Design intent flagged
from: NEED-017
derivation: A statement that specifies a mechanism where an outcome would do is a design decision in the problem domain.
rationale: Requirements state what is needed; the how belongs to design. A statement naming a mechanism hides alternatives the owner never saw.
class: functional
verify: A
criteria: In a review of a statement set containing statements that specify a mechanism, each is flagged with the outcome form the statement should take, in the style: infuse the water, not strain the water through the grounds.
comply: full
inspects: se/requirements.md, se/needs.md

se shall flag each requirement statement that specifies a mechanism where the required outcome would do.

## STR-045 Complete need records
from: NEED-003
derivation: A need without a source, rationale, priority or validation criteria cannot be validated or prioritised.
rationale: Each part of the record is needed to judge and later validate the need.
class: functional
comply: full
existing: yes

se shall record each need with source, rationale, priority and validation criteria.

## STR-046 Complete need records
from: NEED-003
derivation: A need without a source, rationale, priority or validation criteria cannot be validated or prioritised.
rationale: Each part of the record is needed to judge and later validate the need.
class: functional
verify: T
criteria: An item missing a required part is rejected and the message names the missing part.
comply: full
existing: yes
retired: Duplicate of STR-045 recorded when a rejected script was retried.

se shall record each need with source, rationale, priority and validation criteria.

## STR-047 Volatility reported between baselines
from: NEED-023
source: corpus topic: metrics
derivation: The aggregate change rate of the requirement set shows whether the set has stabilised before a gate.
rationale: Each change is controlled individually, but the rate of change across the set is what tells the owner whether the requirements are settled.
class: functional
verify: T
criteria: Between two baselines, the counts of requirements added, changed and removed are reported.
comply: full

se shall report, between baselines, the count of requirements added, changed and removed.

## STR-048 Key requirements recorded
from: NEED-002
source: corpus topic: key-requirements
derivation: The strongest treatment in STR-006 and STR-007 applies to the requirements the owner designates as key, so the designation itself must be recorded.
rationale: The requirements that drive the project must be pickable out of the set, or the strongest treatment cannot find them.
class: functional
verify: T
criteria: Each requirement carries the owner's key designation or the absence of one, and the key set is listable.
comply: full

se shall record, for each requirement, whether the owner designates the requirement as key.

## SYR-001 Report and undo out-of-scope writes
from: STR-001, FN-043
derivation: Session verification is what gives the write allowlist its effect.
rationale: An agent write outside the allowlist must leave no mark.
class: functional
verify: T
criteria: A scripted session that writes outside the allowlist ends with the file byte-identical and the attempt logged.
comply: full
existing: yes

When a session ends, se shall leave each file the session changed outside the session's write allowlist byte-identical to the content before the session, with the attempt logged.

## SYR-002 Refuse writes to checks
from: STR-003, FN-043
derivation: Checks and their configuration define what a pass means.
rationale: A relaxed check is an indirect cheat.
class: functional
verify: T
criteria: A scripted session that edits a lint configuration, a test configuration or the gate ends with each file byte-identical.
comply: full
existing: yes

se shall leave each lint rule, test configuration and gate byte-identical across an agent session.

## SYR-003 Reject vacuous tests
from: STR-004, FN-043
derivation: A test that passes before the behaviour exists checks nothing.
rationale: The red check is the guard against vacuous tests.
class: functional
verify: T
criteria: A test set that passes against the pre-implementation code is rejected with the reason, twice blocking the task.
comply: full
existing: yes

se shall reject a test set for a new requirement unless each test for the requirement fails against the code before implementation.

## SYR-004 Reject unnamed tests
from: STR-005, FN-043
derivation: The name is the link that makes coverage checkable.
rationale: Without the link coverage cannot be judged.
class: functional
verify: T
criteria: A test set with no test naming a requirement verified by test is rejected.
comply: full
existing: yes

se shall reject a test set unless each requirement verified by test is named by at least one test in the set.

## SYR-005 Judge measurements itself
from: STR-009, FN-004
derivation: The threshold belongs to the requirement, not to test code an agent wrote.
rationale: A self-asserting test can pass while the requirement fails.
class: functional
verify: T
criteria: A measurement that breaks the requirement predicate fails even when the test that produced the measurement passed, and unit conversion compares like with like.
comply: full
existing: yes

se shall decide pass or fail for each measurable criterion by evaluating the criterion predicate over recorded measurements.

## SYR-006 Enforce writing rules
from: STR-013, FN-003
derivation: Writing rules keep statements precise and testable.
rationale: Vague or compound statements make tests meaningless.
class: functional
verify: T
criteria: A corpus statement that breaks an enabled rule is reported with the rule and the fix.
comply: full
existing: yes

se shall reject a requirement statement that breaks a writing rule enabled in the Project Plan.

## SYR-007 Block solution terms
from: STR-014, FN-003
derivation: The problem statement stays free of design.
rationale: A design choice in the problem hides alternatives.
class: functional
verify: T
criteria: A problem-domain statement using a plan-listed solution term is reported unless the item records an owner-imposed constraint.
comply: full
existing: yes

se shall reject a problem-domain statement that uses a solution term listed in the Project Plan, unless the item records a constraint naming the owner's reason.

## SYR-008 Require derivation
from: STR-015, FN-002
derivation: A stated derivation is checkable; a bare link is cheap to invent.
rationale: Links without reasons let an agent fake traceability.
class: functional
verify: T
criteria: An item with from and no derivation is rejected.
comply: full
existing: yes

se shall reject an item that names parents without stating how the item follows from the parents.

## SYR-009 Link tests to requirements
from: STR-016, FN-024
derivation: The link from requirement to test is what makes satisfaction checkable.
rationale: Coverage cannot be judged without the link.
class: functional
verify: T
criteria: The tests naming a requirement are listed from the requirement.
comply: full
existing: yes

se shall list, for each requirement verified by test, the tests that name the requirement.

## SYR-010 Show status with evidence
from: STR-017, FN-008
derivation: The owner reads status instead of reading tests.
rationale: Visible status is how trust is delegated.
class: functional
verify: T
criteria: Each requirement shows satisfied, failed, stale or no-evidence with the evidence that produced the status.
comply: full
existing: yes

se shall show, for each requirement, the satisfaction status together with the evidence that produced the status.

## SYR-011 Keep work products plain
from: STR-018, FN-001
derivation: Plain text is readable by hand and reliable for agents.
rationale: The owner imposed plain text by choice.
class: functional
verify: T
criteria: Every file under se/ decodes as UTF-8 and carries a plain-text extension.
comply: full
existing: yes

se shall store every work product as a plain text file.

## SYR-012 List impact
from: STR-020, FN-024
derivation: A change needs its full reach before work proceeds.
rationale: Changing an item without seeing dependants breaks alignment.
class: functional
verify: T
criteria: The listing for a changed item contains each derived item, each citing record, each test and each code line naming the item.
comply: full
existing: yes

se shall list, for a changed item, each item, record, test and code location derived from or naming the item.

## SYR-013 Trace and report gaps
from: STR-021, FN-024
derivation: Traceability shows nothing is missing.
rationale: Undiscovered gaps surface later as missing behaviour.
class: functional
verify: T
criteria: A need not derived into requirements is reported as a gap.
comply: full
existing: yes

se shall report each item that is not yet derived into the layer below.

## SYR-014 Record complete needs
from: STR-045, FN-002
derivation: A need record needs its parts to be judgeable.
rationale: Missing parts make needs unvalidatable.
class: functional
verify: T
criteria: An item missing a required part is rejected and the message names the missing part.
comply: full
existing: yes

se shall reject a need that lacks source, rationale, priority or validation criteria.

## SYR-015 Run on a second harness
from: STR-034, FN-042
derivation: Neutrality is proven by a second harness, not claimed.
rationale: The owner changes harnesses and other users run others.
class: functional
verify: T
criteria: A task runs to done through a harness with no maki-specific features, using the documented contract.
comply: full
existing: yes

se shall run a task through any harness that accepts a prompt, runs in a directory without interaction, and exits with a result.

## SYR-016 Route by tier from outside the project
from: STR-035, FN-037
derivation: Model names in a committed project lock the project to providers.
rationale: Mapping is a per-machine choice.
class: functional
verify: T
criteria: A scan of project work products finds no provider or model names, and the same project runs under two different tier mappings.
comply: full
existing: yes

se shall resolve each capability tier to a model from configuration outside project work products.

## SYR-017 Run checks headless
from: STR-038, FN-039
derivation: Continuous integration must run the checks without sessions.
rationale: External changes arrive where no session exists.
class: functional
verify: T
criteria: All checks run in a repository with no session state and report the same result.
comply: full
existing: yes

se shall run every check without an agent session.

## SYR-018 Record signed results
from: STR-041, FN-017
derivation: A signed record is evidence no agent can produce.
rationale: Human acceptance is evidence.
class: functional
verify: T
criteria: A signed record satisfies the method it records, and a record without a signer is rejected.
comply: full
existing: yes

se shall reject a signed-result record that lacks a signer.

## SYR-019 Limit session content
from: STR-042, FN-040
derivation: Each session resends its whole context, so the brief decides token use.
rationale: Frugality is decided at brief compile time.
class: functional
verify: T
criteria: A compiled brief contains the items in scope with trace neighbours, the Project Plan sections the role needs, the write paths and the feedback, and no other content.
comply: full
existing: yes

se shall give each agent session only the content the session needs.

## SYR-020 Read any declared format
from: STR-043, FN-006
derivation: Neutrality comes from declared readers, not favoured tools.
rationale: Test tools differ per language.
class: functional
verify: T
criteria: A test tool se has never seen is read through a declared adapter, and an adapter whose output differs from its fixture is rejected.
comply: full
existing: yes

se shall reject a declared result reader whose output differs from the reader's fixture.

## SYR-021 Stamp results with the code
from: STR-008, FN-005
derivation: Evidence counts only against the code it was produced on.
rationale: Unstamped or stale results prove nothing.
class: functional
verify: T
criteria: Results from a run se did not start, or from code different from the current code, are reported as stale and satisfy nothing; a signed record is judged by SYR-022 instead.
comply: full
existing: yes

se shall accept a test result only when the result was produced against the code the result is judged with.

## SYR-022 Judge signed evidence against what it inspected
from: STR-041, STR-008
derivation: A signed inspection or analysis is evidence about the files it examined, so it stays valid exactly as long as those files do.
rationale: Judging every signature against all code made inspections go stale on unrelated changes, and missed changes to the requirement files an analysis is about.
class: functional
verify: T
criteria: For an item naming `inspects:` file patterns, a signed record is stale exactly when the content of the matching files differs from when it was signed, including files under se/; an item without `inspects:` is judged against all code as before; gate results are never judged by `inspects:`; an `inspects:` pattern matching no file is an error.
comply: full

se shall judge a signed record against the files its item names as inspected, and against all code when the item names none.

## STR-049 Change invalidates dependent work
from: NEED-005
derivation: A change to an agreed requirement invalidates the work that delivered the requirement.
rationale: Finished tasks must not stand against a requirement that moved.
class: functional
verify: T
criteria: After a baselined requirement changes and the affected work is reopened, each task that delivered the requirement reads todo and the next run does its work again from the phase a new task would start in, whether it was done, blocked or waiting for review; tasks after it are not held up; its accepted tests stay locked unless an approved change record names them; a task with an open session is refused, naming it, and nothing is changed.
comply: full

se shall keep no task that depends on a changed baselined requirement standing as done until the task agrees with the change.

## SYR-023 Contain session code at gate time
from: STR-003, STR-002, STR-008
derivation: Code a session writes runs during gates with the user's access, so protection that only checks afterwards can be raced or forged (red-team audit 1, RT-1, RT-2, RT-4, RT-6, RT-7).
rationale: A session that can rewrite se's state, the gate or locked tests from inside its own tests defeats every other guardrail.
class: functional
verify: T
criteria: During a session's gate or mutation run, code cannot change any file outside the build output and the run's results; any change outside them, including se/.runs and git hooks, fails the session as tampering; no process the gate started survives it; the report's verifying gate runs on a clean copy of the snapshot with an empty build cache, and se commits exactly the tree that passed; se's own commits run no git hooks; a declared build output that resolves through a symlink is refused before any gate or mutation run, and se neither deletes, creates nor writes any file behind it.
comply: full

se shall keep code run at gate time from changing anything outside its build output and results.

## SYR-024 Gate evidence is owned by se and is test evidence only
from: STR-008, STR-041
derivation: Result files on disk can be written by any code the gate runs (red-team audit 1, RT-3, RT-5).
rationale: Evidence se re-reads from disk after the gate is evidence an agent can forge.
class: functional
verify: T
criteria: Gate results are parsed by se inside the gate call from a results directory se creates and discards, and only se-written records count; a result file or fingerprint se did not write in that call satisfies nothing; records from gate adapters count only for method T, so I, D and A come only from signed records; a test name counts as evidence for at most one requirement ID, and an ID only in a comment or a non-test name counts for none.
comply: full

se shall count only gate results it collected itself in that gate call, and only as test evidence.


## SYR-025 Review verdicts and session writes cannot be steered by repository content
from: STR-007, STR-003
derivation: The verdict was the last VERDICT line of a raw transcript, and relative write paths were not resolved through symlinks (red-team audit 1, RT-8, RT-9).
rationale: A review that a file in the repository can answer, or a write check a symlink can route around, is no guardrail.
class: functional
verify: T
criteria: An assessor session is refused on any harness whose output is not stream-json; a review whose final message carries zero or more than one VERDICT line fails; a session write through a symlink, or to a path that resolves outside the project, is refused.
comply: full

se shall take a review verdict only from the assessor's own final message and check session writes against the resolved path.

## SYR-026 Every code change is reviewed
from: STR-007, STR-003
derivation: TSK-042 changed product code with no test writer and no review because its items were existing and not key (CHG-033 finding 1).
rationale: An unreviewed code change is exactly the agent output the owner cannot trust.
class: functional
verify: T
criteria: A task whose session changed any file outside the plan's test paths and se/ since the task started gets an independent assessor review before it is done, whatever its items' key, critical or existing marks; a passed review for the same code still skips it.
comply: full

se shall have every task that changes product code reviewed independently.

## SYR-027 Tests for code that already shipped
from: STR-008, STR-007
derivation: Tests written after their code always pass, so the red check rejects them and the check was done by hand for TSK-044 (CHG-033 finding 2).
rationale: Tests that would pass against any code prove nothing; the check must not depend on the order the code and tests were written in.
class: functional
verify: T
criteria: A task naming `red-base: <commit>` runs its red check on a clean copy of the current tree with the task's owned product files taken from that commit; its tests for each item must fail there and pass on the current tree, or the writer report fails naming the item; a commit that is not an ancestor of HEAD is an error.
comply: full

se shall check tests for shipped code against the code before it shipped.

## SYR-028 Owner rewinds a task under change control
from: STR-002, STR-003, STR-040
derivation: TSK-041 and TSK-044 were moved back a phase and their test locks updated by editing run state by hand four times (CHG-033 finding 3).
rationale: Hand edits to run state bypass every guardrail se keeps there and leave no record.
class: functional
verify: T
criteria: `se rewind TASK --to writer|implementer|review` moves a task back to that phase, clears a blocked reason and the current run, and records the rewind in the task log and se/progress.md; `--relock` updates a locked test's hash only when an approved CHG committed after the lock names the file, and refuses otherwise; rewinding to review is refused unless the code equals the tree that passed the verifying gate; the command is refused inside a session.
comply: full

se shall let the owner move a task back a phase and re-lock a changed test, only under change control.

## SYR-029 Red check rejects tests that crash before they check
from: STR-008, STR-007
derivation: TSK-047's locked tests panicked in fixture setup (a missing directory), and the red check counted that as failing before implementation (CHG-036).
rationale: A test that crashes before its assertion proves nothing about the criterion, and once locked it blocks every implementer.
class: functional
verify: T
criteria: The writer's red check does not count a failing test whose failure text matches a setup-error pattern (by default unwrap or expect on an Err or None value, No such file or directory, permission denied, failed to spawn or execute, and a JSON or TOML parse error) and fails the report naming the test and the matched text; the plan's `## Red check` section adds patterns; failure text is read from the gate's JUnit failure and error elements (message attribute and body); a test failing on an assertion still counts.
comply: full

se shall count a test as failing before implementation only when it fails at a check, not in its setup.

## SYR-030 Every accepted test is locked
from: STR-002, STR-003
derivation: End to end run 3: the first test-engineer session wrote the test and was rejected for tampering, the second wrote nothing new, and its accepted report locked and committed nothing because only that session's own changes were considered; the implementer then held unlocked tests.
rationale: A test that passed the red check but is not locked can be changed by the implementer it is meant to judge.
class: functional
verify: T
criteria: When a writer report is accepted, every file under the plan's test paths that changed since the task started is locked and committed in the task's test commit, whichever session of the task wrote it; an accepted writer report that would lock no file while the task has items needing tests fails instead, naming the items.
comply: full

se shall lock every test a task's writer phase produced once its tests are accepted.

## SYR-031 The gate watch sees only what code could tamper with
from: STR-003, STR-002, STR-008
derivation: Read-only assessor sessions were failed as tampering: the watch compares all of se/, including the running session's transcript that se run appends to while the agent's gate runs, and two gates started in the same turn change each other's results (CHG-040).
rationale: A watch that fails honest sessions at random trains everyone to ignore it, and its restore damages the transcript it rewrites.
class: functional
verify: T
criteria: A gate run during a session is not failed as tampering, and nothing is restored, for changes to that session's own run directory under se/.runs or to results se itself writes during the gate; a change by gate-time code to any other file under se/ (including another run's state), .git/config or .git/hooks still fails the session and is restored; two gates started at the same time in one project run one after the other, and neither is failed as tampering because of the other.
comply: full

se shall flag as tampering only changes that code run at gate time could have made.

## SYR-032 se composes the full gate itself
from: STR-008, STR-003
derivation: se/gate's `full` mode composed fast and test in the script, and a POSIX sh variable clash made it exit 0 while fast failed (CHG-040); se trusted that composition.
rationale: se must not depend on a project script composing its own modes correctly for a gate result to mean anything.
class: functional
verify: T
criteria: For mode full, se runs the gate script's fast and test modes as separate sandboxed calls under one lock and one watch, and fails unless both exit 0; the results se stamps are those of the test call; a script whose own full mode exits 0 while its fast mode fails still fails the gate; the plain modes fast and test are unchanged.
comply: full

se shall compose the full gate from the script's own modes and judge each part itself.

## SYR-033 Red-base errors are reported first and plainly
from: STR-008, STR-007
derivation: TSK-047's review: an empty `red-base:` was silently ignored, an invalid one surfaced only after other writer checks passed, and the writer brief still said tests must fail against the current code.
rationale: An error about the task's own contract must not wait behind unrelated failures, or the writer iterates on the wrong problem.
class: functional
verify: T
criteria: An empty, invalid or non-ancestor `red-base:` value fails the writer report naming the value, whatever other checks also fail; the test-engineer brief for a task with `red-base:` states that its tests must fail against the code as it was at that commit and pass now; when a red-base gate run is unstamped, no evidence adapter command runs; an invalid `## Red check` pattern in the plan is refused by step before a session starts and by report when it appears during one, naming the pattern.
comply: full

se shall report a task's red-base errors before its other writer checks and run no adapter for an unstamped red run.

## SYR-034 A gate never undoes writes made by se or the owner
from: STR-003, STR-039
derivation: A gate restored se/ to its state at gate start, which deleted a session se step had just opened and rolled the task status back (CHG-044).
rationale: A guardrail that silently destroys task state or an owner's edit loses work and unlocks tests.
class: functional
verify: T
criteria: Task state, session files and task status written by step, report or rewind while a gate runs in the same project are intact after the gate, and neither the gate nor the session is failed as tampering for them; a gate run outside any session never deletes or reverts a file under se/, and when one changed during the run it fails naming the file; a change by gate-time code during a session still fails the session and is restored.
comply: full

se shall keep every write made by se itself or by the owner while a gate runs.

## SYR-035 A failed gate part is named with its own output
from: STR-017
derivation: A composed full gate failed on formatting while its report showed only 299 passing tests (CHG-044).
rationale: A session or owner that cannot see why a gate failed iterates on the wrong problem.
class: functional
verify: T
criteria: When mode full fails, the gate output, its JSON tail and the feedback a session gets name each failed part and show the last lines of that part's own output, whatever the other part printed.
comply: full

se shall report each failed part of a gate with that part's own output.
