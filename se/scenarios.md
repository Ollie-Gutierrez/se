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
