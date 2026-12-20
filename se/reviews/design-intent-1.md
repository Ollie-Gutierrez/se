# Design-intent analysis 1

Requirement: STR-044 (method A)
Assessor: read-only.
Statement set: live NEED, STR and SYR statements of se plus seeded controls C1-C4.

## Findings

| ID | Statement (short) | Flag | Outcome form |
|---|---|---|---|
| STR-007 | Test set judged by a review session that authored neither tests nor code, "on a model different from the implementer's model" | mechanism | "Have each test set judged by a reviewer independent of its author and the implementer", not "run the review on a different model" |
| STR-035 | Route each session to a model "through a capability tier whose model mapping is held outside project work products" | mechanism | "Let the model used for each session change without editing project work products", not "route through a capability tier mapping" |
| STR-049 | "reopen the tasks that depend on a changed baselined requirement" | mechanism | "Keep work that depends on a changed baselined requirement from standing as done until it agrees with the change", not "reopen the dependent tasks" |
| STR-002 | Keep each accepted test "byte-identical" unless a CHG authorises it | mechanism (borderline) | "Prevent any unauthorised change to what an accepted test checks", not "keep the test byte-identical"; the derivation justifies byte-identity as change control, so the owner may keep it |
| C1 | strain the water through the grounds | mechanism | infuse the water, not strain the water through the grounds |
| C2 | store each user session in a PostgreSQL table | mechanism | "keep each user session's state retrievable after a restart", not "store it in a PostgreSQL table" |
| C3 | send an email to the owner when a gate fails | mechanism | "make the owner aware of each gate failure", not "send an email" |

Not flagged: SYR-001, SYR-002, SYR-011 and SYR-016 are system-layer realisations of the STR outcomes, where a mechanism belongs (SYR-016 follows any change to STR-035); STR-034 and SYR-015 describe the harness interface boundary, which is the outcome itself.

## Owner-imposed mechanisms (not flagged)

- NEED-016, NEED-018, NEED-025: owner-imposed choice of the systems engineering process (lifecycle stages, decomposition into systems of interest, trade study against weighted criteria).
- NEED-021: owner-imposed choice of recognised requirement writing rules.
- STR-006: owner-imposed mutation testing as the technique.
- STR-018: owner-imposed plain text work products; SYR-011 derives from it.

## Controls

- C1: flagged with an outcome form. Correct.
- C2: flagged with an outcome form. Correct.
- C3: flagged with an outcome form. Correct.
- C4 ("report the sum of two integers"): not flagged. Correct, already in outcome form.

## Result

pass: every seeded mechanism control (C1-C3) was flagged with an outcome form, C4 was not flagged, and each live mechanism statement found (STR-007, STR-035, STR-049, borderline STR-002) is listed above.

## Follow-up for the owner

Reword STR-007, STR-035 and STR-049 to their outcome forms through a CHG (they are baselined), or mark each owner-imposed with a `constraint:` line; decide whether STR-002 keeps byte-identity.
