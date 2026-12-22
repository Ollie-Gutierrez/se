# Acceptance 1

Prepared by the agent that ran and partly wrote the work, so it is not an independent review. The code accepted is that of e0d7e36; later commits change only the README, docs/protocol.md and records under se/. Verified means built right; this record is about whether it is the right thing, which only the owner can judge.

## Verification

- `se gate full`: 347 of 347 tests. `se check --strict`: clean. `se vcrm --strict`: 141 of 141.
- Live attacks on e0d7e36: 15 of 15 blocked; all 15 succeed on the version before the hardening (se/reviews/redteam-3.md).
- End to end run 6 on e0d7e36, 22:46:52 to 22:47:34 UTC: tests locked (139de92), implemented, reviewed on another model, committed (bbb6b31), nothing retried or flagged.
- The README's change steps were followed as written on a throwaway project: requirement changed, `se reopen`, `se run`, work redone.

## Needs

Use: seen on real work, meaning se building itself or an end to end run. Tests: shown only on fixture projects. Part: some of the need's own validation step has been seen. Owner: only the owner can say.

| Need | Shown by | Basis and gap |
|---|---|---|
| NEED-001 Tests that check requirements | Part | Red check on every task; reviewers broke the code to try recent tests. Several accepted tests still proved too little until a review caught them (CHG-042, CHG-047) |
| NEED-002 Independent judgement of tests | Owner: yes | Every recent task reviewed on another model. The owner accepts tests without reading them |
| NEED-003 Requirements from a conversation | Owner: yes | Needs came from elicitation sessions. The owner confirms se/needs.md follows what is wanted |
| NEED-004 Readable status | Use | se status, se vcrm |
| NEED-005 Alignment through change | Part | 53 change records. Sending finished work back after a change was broken until CHG-052; since then shown on throwaway projects, not yet on real work |
| NEED-006 Token economy | Not shown | No comparison run made |
| NEED-007 Involvement per system | Tests | This project has one system |
| NEED-008 Harness and model neutrality | Part | Three model providers used; one real harness, the second is a script |
| NEED-009 Language neutrality | Part | Rust, Lua and shell; no unfamiliar language or tool |
| NEED-010 Tailoring | Part | This project and the small trial project are tailored differently |
| NEED-013 Outside contributions | Part | Work outside sessions was reviewed and recorded; no real issue or pull request |
| NEED-015 Resume | Use | Runs resumed after rate limits and blocked tasks |
| NEED-016 Recognised lifecycle | Owner: yes | Gates StRR to TRR held. The owner confirms the stages match the lifecycle wanted |
| NEED-017 Problem apart from solution | Use | Design-intent analysis, signed by the owner |
| NEED-018 Decomposition into systems | Tests | Never used for real |
| NEED-019 Controlled interfaces | Part | Interfaces frozen and changed by record; no two systems built in parallel. See Ratification |
| NEED-020 Traceability | Use | se trace, se vcrm |
| NEED-021 Well formed requirements | Use | Writing rules run on every check |
| NEED-022 Verification with evidence | Use | 141 of 141 |
| NEED-023 Controlled change | Part | Every change recorded. See Ratification |
| NEED-024 Reviews at defined points | Use | Six gates reviewed and signed |
| NEED-025 Decisions from alternatives | Part | DEC-004 only |
| NEED-026 Risks and assumptions | Part | 11 risks held; ASM-001 is still open |
| NEED-027 Corrections become checks | Use | For example SYR-029 to SYR-035 |
| NEED-028 Tests protected | Use | Live attack RT-2 |
| NEED-029 Validation against needs | Now | This record |

## Measures of effectiveness

| Measure | State |
|---|---|
| MOE-001 A project with more than one system reaches acceptance | Not met: se itself is one system |
| MOE-002 No escaped test cheats in a post-project audit | Not done |
| MOE-003 Owner accepts 90 % of tasks without reading tests | The owner states tests are accepted without reading them; to be measured on a delivered project |
| MOE-004 Token choices carry a recorded decision | Not checked |

Scenario SCN-005, upgrading se during a project, has not been walked.

## Ratification

CHG-033 to CHG-050 say `approved: yes`. The agent wrote those lines from broad instructions such as "close all those"; the owner did not approve each one. The ones that matter most:

- CHG-041 amends IF-002, a frozen interface: se runs the gate script's fast and test modes itself.
- CHG-041 drops the plain-harness exception for reviewers.
- CHG-049 refuses any build output reached through a symlink.
- CHG-033, CHG-035, CHG-036, CHG-039, CHG-041, CHG-042, CHG-043, CHG-047 and CHG-048 change accepted tests, each reviewed independently; CHG-040 also changes the gate scripts inside 14 test files.
- The DR-005 and STR-044 signatures in c185fa2, and STR-044 in 43d5c44, were entered by the agent on the owner's general instruction.

## Open

- Closed: `se reopen` marked finished work as to do but `se run` never redid it. Found by the README review after the owner's first answers, fixed under CHG-052 (e0d7e36).
- Once an approved change record names a test file, that approval does not expire: later sessions may change the test too, and `se rewind --relock` can refuse it. Every task that changes code is still reviewed.
- An owner's edit made while a session runs is undone in the working files. The README warns of it.
- After a reopen, the first brief can still show the previous attempt's failure text (TSK-057 review).
- Closed: the Nix package did not build. Fixed under CHG-051 (60a1c9b) with owner approval; it builds with all 337 tests, and the installed binary blocks all 15 live attacks with no bwrap on PATH.
- From the CHG-051 review: the installed se prefers its own bwrap to the host's, which could fail on hosts that only allow a setuid bwrap.
- SYR-029's setup-crash rule can refuse a genuine test (CHG-050).
- The build output check does not cover a project root reached through a symlink (TSK-056 review).
- Outside Linux there is no sandbox.

## Recommendation

Accept se for use on a first real project, with the Nix fix as a condition. Do not record the goal as met: MOE-001 needs a project with more than one system, and that project would also show NEED-006, NEED-007 and NEED-018. Audit a sample of accepted tests on it for MOE-002.

## Owner disposition

Given by the owner on 2026-12-22 and entered by the agent:

1. The Nix package fix is approved.
2. CHG-033 to CHG-050 are approved, including the change to the frozen IF-002 in CHG-041, and the signatures listed under Ratification stand.
3. NEED-002, NEED-003 and NEED-016 are confirmed.
4. se is accepted on the terms of the recommendation: for use on a first real project. MOE-001 stays open and the goal is not recorded as met.

5. On the `se reopen` defect, found after the answers above: fix it first, then tag. CHG-052 is approved. CHG-053 records test edits made by the agent during that fix; it was shown to the owner, who did not object.
6. Shown the changed STR-049 criterion and the findings under Open, the owner moved to acceptance.

Verdict: pass-with-actions.

## Actions carried to the first real project

- Deliver a project with more than one system of interest (MOE-001, NEED-007, NEED-018, NEED-019).
- Make a token comparison run (NEED-006) and check that token choices carry decisions (MOE-004).
- Audit at least 10 % of accepted tests with a reviewer on another model (MOE-002).
- Confirm or retire ASM-001, and walk SCN-005 at the first upgrade.

## Sign-off

Acceptance 1 signed by STK-001 (the owner). Baseline: tag se/root/acceptance-1.
