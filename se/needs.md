# Needs

## NEED-001 Tests that check requirements
source: STK-001
priority: must
group: function
validate: For an agreed requirement, an independent check confirms the accepted tests fail when the behaviour the requirement states is removed.
rationale: Trust in agent output rests mainly on the tests.
from: MGO-002
derivation: Trust requires that tests are honest.
validated: STK-001, elicitation session 2

The stakeholders need the system to ensure that the tests for a requirement check that requirement.

## NEED-002 Independent judgement of tests
source: STK-001
priority: must
group: function
validate: On a real project the owner accepts test sets without reading the test code.
rationale: Reading every test does not scale; trust is delegated to an independent reviewer, with no spot checks by the owner.
from: MGO-002
derivation: Delegated trust replaces reading every test.
validated: STK-001, elicitation session 2

The stakeholders need the system to have tests judged by a reviewer independent of the test author and the implementer.

## NEED-003 Requirements from a design conversation
source: STK-001
priority: must
group: function
validate: After a back and forth conversation the owner reads the recorded requirements and recognises the vision.
rationale: A vision is hard to explain when probed; a guided conversation draws the vision out.
from: MGO-001
derivation: Projects start from the owner's vision.
validated: STK-001, elicitation session 2

The stakeholders need the system to turn a back and forth design conversation into written requirements by asking the questions that draw out the owner's intent.

## NEED-004 Readable requirements with visible status
source: STK-001
priority: must
group: function
validate: At a random moment the owner reads the requirements and sees which requirements are satisfied and by what evidence.
rationale: Readable, verifiably satisfied requirements are how the owner keeps agents aligned and knows progress.
from: MGO-001
derivation: Knowing what is done is needed to ship.
validated: STK-001, elicitation session 2

The stakeholders need the system to keep requirements readable by the owner and to show at any moment which requirements are satisfied and by what evidence.

## NEED-005 Alignment through change
source: STK-001
priority: must
group: function
validate: A requirement changes mid project and the affected work is redone to match.
rationale: Needs grow as the project grows.
from: MGO-001
derivation: Projects change while being built.
validated: STK-001, elicitation session 2

The stakeholders need the system to keep agent work aligned with the requirements as the requirements change.

## NEED-006 Token economy
source: STK-001
priority: must
group: performance
validate: Comparison runs show a configuration that uses fewer tokens at the same pass rate is chosen over a more expensive one.
rationale: Tokens are the scarce resource; usage limits pause work but do not shape the process.
from: MGO-001
derivation: Shipping depends on affordable runs.
validated: STK-001, elicitation session 2
unallocated: the comparison rule and the per-mechanism decision discipline are carried by MOE-004 as inspection at design review, not by a system requirement

The stakeholders need the system to use the fewest tokens that do not make results worse.

## NEED-007 Involvement chosen per system of interest
source: STK-001
priority: must
group: function
validate: The owner chooses to decide the design of one subsystem and leaves another to agents, and se honours both.
rationale: Involvement shifts during a project: the owner may know one subsystem well, or want a say in its design, and not another.
from: MGO-001
derivation: The owner directs the project at the depth chosen.
validated: STK-001, elicitation session 2

The stakeholders need the system to let the owner set and change involvement per system of interest, including taking design decisions where the owner chooses.

## NEED-008 Agent harness and model neutrality
source: STK-001
priority: should
group: fit
validate: The same project is run from two different agent harnesses.
rationale: The owner changed harness recently and expects to change again; other users run other harnesses.
from: MGO-002
derivation: Comfort in an agentic framework must survive tool churn.
validated: STK-001, elicitation session 2

The stakeholders need the system to work with any coding agent harness and model.

## NEED-009 Language and tool neutrality
source: STK-001
priority: should
group: fit
validate: A project in a little-known language is run with a test tool se has never seen.
rationale: The owner wants Rust and C or C++, and to try new languages that agents make accessible.
from: MGO-001
derivation: Projects are not limited to one language.
validated: STK-001, elicitation session 2

The stakeholders need the system to work with any programming language and test tool.

## NEED-010 Process tailored to the project
source: STK-001
priority: should
group: function
validate: Two projects of different scale are tailored differently through the plan, without a separate mode.
rationale: Some projects need a lighter process, defined through se rather than by switching modes.
from: MGO-001
derivation: Each project needs a process that fits the project.
validated: STK-001, elicitation session 2

The stakeholders need the system to scale the process to each project through tailoring.

## NEED-011 Whole lifecycle for complex projects
source: STK-001
priority: must
group: function
validate: One complex project goes from idea to delivery through se.
rationale: se is meant for big, complex projects.
from: MGO-001
derivation: Directly the goal.
validated: STK-001, elicitation session 2
retired: Merged into NEED-016 at StRR 1.

The stakeholders need the system to carry a complex project from first idea to delivery.

## NEED-013 Outside contributions through the same checks
source: STK-001
priority: could
group: function
validate: An issue and a pull request from a person not using se are accepted only after the same checks a task passes.
rationale: Public projects receive issues and pull requests.
from: MGO-001
derivation: Shipped projects receive outside contributions.
validated: STK-001, elicitation session 2

The stakeholders need the system to take issues and pull requests from people not using se through the same checks as agent work.

## NEED-014 Reuse of existing tools
source: STK-001
priority: should
group: form
validate: A comparison with existing tools is recorded and se reuses or defers to a better tool where one exists.
rationale: Solving an already solved problem wastes effort.
from: MGO-001
derivation: Effort should go where nothing exists.
validated: pending
retired: Not a need: a scope rule for assessing future features against existing tools, recorded as DEC-001.

The stakeholders need the system to rely on mature existing tools where those tools already solve a problem well.

## NEED-015 Resume after interruption
source: STK-001
priority: must
group: function
validate: Work stopped mid task by a usage limit resumes later with no loss and no repeated work beyond the interrupted session.
rationale: Usage limits pause work at unpredictable points; progress must survive the pause.
from: MGO-001
derivation: Shipping a long project needs work that survives pauses.
validated: STK-001, elicitation session 2

The stakeholders need the system to resume a project after an interruption at the point the project stopped, with nothing lost.

## NEED-016 Recognised systems engineering lifecycle
source: STK-001
priority: must
group: function
validate: The owner maps each stage of a project run to the lifecycle of a recognised systems engineering standard.
rationale: The owner chose systems engineering for the maturity of the process, and the project must be carried from first idea to delivery; INCOSE, NASA and ISO 15288 define the lifecycle.
from: MGO-001
derivation: Applies the mature process the opportunity names.
validated: STK-001, elicitation session 2
constraint: owner-imposed: the owner chose the systems engineering process for se

The stakeholders need the system to run each project through a recognised systems engineering lifecycle: problem definition, requirements and design, then integration, verification, transition and validation.

## NEED-017 Problem kept apart from solution
source: STK-001
priority: must
group: function
validate: A need or stakeholder requirement that names a design choice is flagged before acceptance.
rationale: Treating stakeholder wishes as the solution, or jumping to design early, are the classic failures the process prevents.
from: MGO-001
derivation: A core rule of the process.
validated: STK-001, elicitation session 2

The stakeholders need the system to keep needs, requirements and design separate, so that no design choice enters the problem description unless the owner imposes the choice.

## NEED-018 Recursive decomposition into systems of interest
source: STK-001
priority: must
group: function
validate: A complex project is split into subsystems, each run through the same process with requirements allocated from the parent.
rationale: Big projects become manageable when decomposed; the process applies at every level.
from: MGO-001
derivation: Complex projects need decomposition.
validated: STK-001, elicitation session 2
constraint: owner-imposed: the owner chose the systems engineering process for se

The stakeholders need the system to decompose a project into systems of interest, each with requirements allocated from the parent and the same process applied.

## NEED-019 Controlled interfaces
source: STK-001
priority: must
group: fit
validate: Two subsystems built in parallel integrate without interface mismatch, and a frozen interface changes only with the owner's approval.
rationale: Parallel work only integrates when interfaces are defined and controlled.
from: MGO-001
derivation: Decomposed work must fit back together.
validated: STK-001, elicitation session 2

The stakeholders need the system to define and control the interfaces between systems of interest, with a maturity level that limits change.

## NEED-020 Traceability from need to evidence
source: STK-001
priority: must
group: function
validate: For a chosen need the owner follows the chain to requirements, design, tests and results, and back.
rationale: Traceability shows nothing is missing and nothing is unjustified.
from: NEED-004
derivation: Makes visible status possible.
validated: STK-001, elicitation session 2

The stakeholders need the system to trace each need through requirements and design to the verification evidence, in both directions.

## NEED-021 Well formed requirements
source: STK-001
priority: must
group: form
validate: Requirements written by agents pass the recognised writing rules, and violations are reported with the fix.
rationale: Vague, compound or unverifiable requirements make tests meaningless.
from: MGO-001
derivation: Writing rules are part of the mature process.
validated: STK-001, elicitation session 2
constraint: owner-imposed: the owner chose the recognised writing rules for se

The stakeholders need the system to hold every requirement to recognised requirement writing rules.

## NEED-022 Verification with evidence
source: STK-001
priority: must
group: function
validate: Each requirement shows a stated method and fresh evidence of the result.
rationale: Verified means built right; validated means the right thing was built. Both are needed for trust.
from: MGO-001, NEED-001
derivation: Closes the lifecycle.
validated: STK-001, elicitation session 2

The stakeholders need the system to verify each requirement by a stated method with evidence.

## NEED-023 Controlled change after agreement
source: STK-001
priority: must
group: function
validate: A change to an agreed requirement is recorded with a reason and an impact analysis before work proceeds.
rationale: Change is expected, but uncontrolled change is how alignment is lost.
from: NEED-005
derivation: Alignment through change needs change control.
validated: STK-001, elicitation session 2

The stakeholders need the system to control changes to agreed work products, with a recorded reason and impact analysis for each change.

## NEED-024 Reviews at defined points
source: STK-001
priority: should
group: function
validate: At each defined point an independent review reports findings, and the owner signs where the owner chose to.
rationale: Reviews are where problems are caught before work builds on them.
from: MGO-001
derivation: Reviews are part of the mature process.
validated: STK-001, elicitation session 2

The stakeholders need the system to review work products at defined points in the lifecycle, with sign-off by the owner where the owner chooses.

## NEED-025 Design decisions from alternatives
source: STK-001
priority: should
group: function
validate: A design decision that crosses subsystems records at least two alternatives, the criteria, the owner's weights and the choice.
rationale: Balanced decisions avoid gold plating and premature choices.
from: MGO-001
derivation: Trade studies are part of the mature process.
validated: STK-001, elicitation session 2
constraint: owner-imposed: the owner chose the systems engineering process for se

The stakeholders need the system to make design decisions that cross subsystem boundaries or are hard to reverse by comparing alternatives against criteria the owner weights.

## NEED-026 Risks and assumptions recorded
source: STK-001
priority: should
group: function
validate: Each open risk has a mitigation and each assumption is confirmed or retired before work depends on the assumption.
rationale: Unrecorded guesses become hidden failures.
from: MGO-001
derivation: Risk management is part of the mature process.
validated: STK-001, elicitation session 2

The stakeholders need the system to record risks, assumptions, dependencies and exclusions and to track each to closure.

## NEED-027 Each correction becomes a check
source: STK-001
priority: should
group: function
validate: After a class of mistake is found, a check exists that would have caught the mistake.
rationale: Prose instructions do not stop agents repeating mistakes; checks do.
from: NEED-001
derivation: Keeps trust from eroding.
validated: STK-001, elicitation session 2

The stakeholders need the system to turn each class of mistake that is found into an automated check.

## NEED-028 Tests protected from weakening
source: STK-001
priority: must
group: function
validate: The owner tries to make a test pass by weakening the test and se refuses the change.
rationale: Trust in agent output rests mainly on the tests; an agent can bend a test to obtain a pass.
from: MGO-002
derivation: Split from NEED-001 at StRR 1.
validated: STK-001, StRR 1

The stakeholders need the system to prevent any agent from weakening an agreed test to obtain a pass.

## NEED-029 Validation against the needs
source: STK-001
priority: must
group: function
validate: At delivery the owner walks the scenarios against the running result and records whether each need is met.
rationale: Verified means built right; validated means the right thing was built.
from: MGO-001
derivation: Split from NEED-022 at StRR 1.
validated: STK-001, StRR 1

The stakeholders need the system to support the owner in validating the delivered result against the needs.
