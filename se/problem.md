# Problem

## PTO-001 Agent output cannot be trusted

Coding agents can change tests or code so that tests pass when they should not. Reading every test to check scales badly for a solo developer on a big project.

## PTO-002 Hard to organise a project and communicate intent

A developer often has a vision but finds the vision hard to explain when probed, and hard to keep agents aligned with as work proceeds, especially when progress is hard to see.

Boundary: se is the system of interest. se runs a project's own systems engineering process; the project's product and the project's nested systems of interest are outside se. se's enabling systems are the agent harness (DEP-001), the model provider (DEP-002), the project's test tools (DEP-003) and version control (DEP-004).

## MGO-001 Ship complex projects end to end
from: PTO-001, PTO-002
derivation: Delivering whole projects is the outcome that trustworthy, well-organised agent work enables.

The project owner ships complex projects from first idea to delivery using se.

## MGO-002 Work confidently in an agentic framework
from: PTO-001
derivation: Confidence follows from being able to trust agent output.

The project owner works comfortably with coding agents as software engineering practice shifts.

## MOE-001 Complex project delivered
from: MGO-001
derivation: Delivery is the goal itself.
criteria: At least 1 project with more than 1 system of interest reaches acceptance with every requirement satisfied by fresh evidence and owner validation recorded.

Counts projects shipped end to end through se.

## MOE-002 No escaped test cheats
from: MGO-002
derivation: Confidence rests on tests that were not gamed.
criteria: 0 cases per project where a post-project audit finds an accepted test that did not check the requirement the test named; the audit uses a reviewer on a different model from the authors and samples at least 10 % of accepted tests.

Measures whether delegated trust in tests holds.

## MOE-003 Owner accepts work without reading tests
from: MGO-002
derivation: Working comfortably means not re-checking everything.
criteria: On the delivered project the owner accepts each task from the requirement status and the review verdict, without reading test code, for at least 90 % of tasks.

Measures how far trust is delegated in practice.

## MOE-004 Token frugal by design
from: MGO-001
derivation: Token economy is a property of how se is built, not a number to track.
criteria: Each mechanism that spends tokens on every session (role prompts, briefs, tool lists, reviews, retries) carries a recorded decision naming the cheaper alternative considered, and the smallest sufficient form is the default.

Measures whether the design keeps token use to what the work needs, without tracking usage.
