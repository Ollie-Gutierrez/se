# Needs

## NEED-001 Tests that truly check requirements
source: STK-001
priority: must
group: function
validate: The owner tries to make a test pass by weakening the test and se refuses the change.
rationale: Trust in agent output rests mainly on the tests.
from: MGO-002
derivation: Trust requires that tests are honest.
validated: pending

The stakeholders need the system to ensure that tests check the requirements and that no agent weakens a test to obtain a pass.

## NEED-002 Independent judgement of tests
source: STK-001
priority: must
group: function
validate: On a real project the owner accepts test sets without reading the test code.
rationale: Reading every test does not scale; trust is delegated to an independent reviewer, with no spot checks by the owner.
from: MGO-002
derivation: Delegated trust replaces reading every test.
validated: pending

The stakeholders need the system to have tests judged by a reviewer independent of the test author and the implementer.

## NEED-003 Requirements from a design conversation
source: STK-001
priority: must
group: function
validate: After a back and forth conversation the owner reads the recorded requirements and recognises the vision.
rationale: A vision is hard to explain when probed; a guided conversation draws the vision out.
from: MGO-001
derivation: Projects start from the owner's vision.
validated: pending

The stakeholders need the system to turn a back and forth design conversation into written requirements by asking the questions that draw out the owner's intent.

## NEED-004 Readable requirements with visible status
source: STK-001
priority: must
group: function
validate: At a random moment the owner reads the requirements and sees which requirements are satisfied and by what evidence.
rationale: Readable, verifiably satisfied requirements are how the owner keeps agents aligned and knows progress.
from: MGO-001
derivation: Knowing what is done is needed to ship.
validated: pending

The stakeholders need the system to keep requirements readable by the owner and to show at any moment which requirements are satisfied and by what evidence.

## NEED-005 Alignment through change
source: STK-001
priority: must
group: function
validate: A requirement changes mid project and the affected work is redone to match.
rationale: Needs grow as the project grows.
from: MGO-001
derivation: Projects change while being built.
validated: pending

The stakeholders need the system to keep agent work aligned with the requirements as the requirements change.

## NEED-006 Token economy
source: STK-001
priority: must
group: performance
validate: A project run reaches delivery within the owner's usage limits, with results no worse than a more expensive configuration.
rationale: Token limits, not willingness, are what bound the owner's progress; cost is the most likely reason to abandon se.
from: MGO-001
derivation: Shipping depends on affordable runs.
validated: pending

The stakeholders need the system to use the fewest tokens that do not make results worse.

## NEED-007 Involvement chosen per system of interest
source: STK-001
priority: must
group: function
validate: The owner chooses to decide the design of one subsystem and leaves another to agents, and se honours both.
rationale: Involvement shifts during a project: the owner may know one subsystem well, or want a say in its design, and not another.
from: MGO-001
derivation: The owner directs the project at the depth chosen.
validated: pending

The stakeholders need the system to let the owner set and change involvement per system of interest, including taking design decisions where the owner chooses.

## NEED-008 Agent harness and model neutrality
source: STK-001
priority: should
group: fit
validate: The same project is run from two different agent harnesses.
rationale: The owner changed harness recently and expects to change again; other users run other harnesses.
from: MGO-002
derivation: Comfort in an agentic framework must survive tool churn.
validated: pending

The stakeholders need the system to work with any coding agent harness and model.

## NEED-009 Language and tool neutrality
source: STK-001
priority: should
group: fit
validate: A project in a little-known language is run with a test tool se has never seen.
rationale: The owner wants Rust and C or C++, and to try new languages that agents make accessible.
from: MGO-001
derivation: Projects are not limited to one language.
validated: pending

The stakeholders need the system to work with any programming language and test tool.

## NEED-010 Process tailored to the project
source: STK-001
priority: should
group: function
validate: Two projects of different scale are tailored differently through the plan, without a separate mode.
rationale: Some projects need a lighter process, defined through se rather than by switching modes.
from: MGO-001
derivation: Each project needs a process that fits the project.
validated: pending

The stakeholders need the system to scale the process to each project through tailoring.

## NEED-011 Whole lifecycle for complex projects
source: STK-001
priority: must
group: function
validate: One complex project goes from idea to delivery through se.
rationale: se is meant for big, complex projects.
from: MGO-001
derivation: Directly the goal.
validated: pending

The stakeholders need the system to carry a complex project from first idea to delivery.

## NEED-013 Outside contributions through the same checks
source: STK-001
priority: could
group: function
validate: An issue and a pull request from a person not using se are accepted only after the same checks a task passes.
rationale: Public projects receive issues and pull requests.
from: MGO-001
derivation: Shipped projects receive outside contributions.
validated: pending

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

The stakeholders need the system to rely on mature existing tools where those tools already solve a problem well.
