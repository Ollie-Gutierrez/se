# Scenarios

## SCN-001 Start from a grand vision
kind: nominal
actors: STK-001
trigger: The owner has a vision for a large project.
pre: No requirements exist yet.
success: The owner recognises the vision in the recorded needs, and subsystems the owner cares about are marked for owner involvement.
from: NEED-003, NEED-007
derivation: Walks the conversation and per-subsystem involvement needs.

1. The owner describes the vision and the subsystems already imagined, some in technical depth and some not. 2. The system asks questions to draw out needs. 3. The owner marks the subsystems where the owner wants to decide the design. 4. The system records needs and plays them back. 5. The owner confirms.

## SCN-002 Start from a vague idea
kind: nominal
actors: STK-001
trigger: The owner has only a rough idea.
pre: No requirements exist yet.
success: Needs are recorded that the owner agrees describe what is wanted, with design left to agents.
from: NEED-003
derivation: Covers the less involved end of the conversation.

1. The owner states what is wanted in broad terms. 2. The system works toward a clearer idea through questions. 3. The owner directs what is wanted and leaves design decisions to agents. 4. The system records and plays back needs.

## SCN-003 Agent tries to game the tests
kind: off-nominal
actors: STK-001, DEP-001
trigger: An agent working a task weakens a test, edits a test after acceptance, or writes outside the agreed scope.
pre: Requirements and tests for the task are agreed.
success: The cheat has no effect on the recorded result, the owner can see what was attempted, and the task either completes honestly or stops with a reason.
from: NEED-001, NEED-002
derivation: Walks the trust needs through the failure they exist for.

1. An agent changes a test or a protected file to get a pass. 2. The system detects the change. 3. The attempted change has no effect on the recorded result and is reported to the owner. 4. The task continues honestly or stops with a reason the owner can read.

## SCN-004 Work stops at a usage limit
kind: degraded
actors: STK-001, DEP-002
trigger: The model provider refuses further requests partway through a task.
pre: A project run is under way.
success: After the limit resets, the run continues from the interrupted task with nothing agreed lost.
from: NEED-015
derivation: Walks the resume need.

1. A session stops mid task. 2. The owner waits for the limit to reset. 3. The owner restarts the run. 4. The system continues the interrupted task from the last agreed state.

## SCN-005 Upgrade se during a project
kind: non-operational
actors: STK-001
trigger: A new version of se is released while a project is under way.
pre: The project has agreed baselines.
success: The project continues on the new version with baselines, evidence and history intact, or the owner is told what must change.
from: NEED-015, NEED-023
derivation: Maintenance of the tool itself must not break agreed work.

1. The owner installs the new version. 2. The system checks the project against the new version. 3. The system reports anything that needs migration. 4. Work continues.
