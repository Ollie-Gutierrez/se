# Tasks

## TSK-001 Change control on baselined items
see: STR-019, STR-049
status: done
owns: crates/se-core/src/change.rs, crates/se-core/src/lib.rs, crates/se-core/src/check.rs, crates/se-core/src/runner.rs, crates/se-cli/src/main.rs

## TSK-002 Baselines and volatility between them
see: STR-047, STR-048, STR-024
after: TSK-001
status: done
owns: crates/se-core/src/baseline.rs, crates/se-core/src/lib.rs, crates/se-core/src/git.rs, crates/se-cli/src/main.rs

## TSK-003 Locked tests change only with an approved record
see: STR-002
after: TSK-001
status: done
owns: crates/se-core/src/runner.rs, crates/se-core/src/change.rs

## TSK-004 Questions routed by involvement per node
see: STR-032, STR-011, STR-012
after: TSK-002
status: done
owns: crates/se-core/src/question.rs, crates/se-core/src/lib.rs, crates/se-core/src/runner.rs, crates/se-cli/src/main.rs, docs/protocol.md

## TSK-005 Review packets and owner sign-off at planned gates
see: STR-027, STR-028
after: TSK-004
status: done
owns: crates/se-core/src/review.rs, crates/se-core/src/lib.rs, crates/se-core/src/plan.rs, crates/se-core/src/runner.rs, crates/se-cli/src/main.rs, docs/protocol.md

## TSK-006 Adapter tools for questions and review packets
see: STR-032, STR-027
after: TSK-005
status: done
owns: adapters/maki/**

## TSK-007 Questions and elicitation through the command line
see: STR-032, STR-011, STR-012
after: TSK-006
status: done
owns: crates/se-core/src/question.rs, crates/se-core/src/lib.rs, crates/se-core/src/check.rs, crates/se-cli/src/main.rs, adapters/maki/lua/**, docs/protocol.md

The Router and Elicitation types in crates/se-core/src/question.rs live only in memory and no command reaches them, so the owner cannot use them and the adapter tool se_question calls a command that does not exist. Make the behaviour reachable and persistent as plain text work products. Every test must run the se binary, not the Rust types. Commands: `se involvement set NODE owner|agents` (default owner) and `se question add --node NODE TEXT`, `se question list [--waiting]`, `se question answer QST-n TEXT`; a question raised in a node routed to the owner is waiting and other nodes keep working. `se elicit need --question QST-n --text TEXT` records a need that cites an answered question and fails for an unanswered one; `se need playback NEED-n` marks it played back, and marking a need validated fails until it was played back. `se check` rejects a need that cites an unanswered question.

## TSK-008 Gate review records from the Project Plan
see: STR-027, STR-028
after: TSK-007
status: done
owns: crates/se-core/src/review.rs, crates/se-core/src/plan.rs, crates/se-cli/src/main.rs, docs/protocol.md

`se review check GATE` must work on se's own Project Plan: it reads the Gates table (Gate, Owner sign-off), finds the newest record se/reviews/<gate lower case>-<n>.md, fails when none exists, and where the table says yes fails unless the record has the line `<GATE> <n> signed by STK-001`. Tests run the se binary on fixture projects, and one runs it on this repository for the PDR gate.

## TSK-009 Give each requirement its own named test
see: SYR-009, SYR-012, SYR-013, SYR-014
after: TSK-008
status: done
owns: crates/se-cli/tests/golden.rs, tests/fixtures/**

The golden test is named test_SYR_017_golden_outputs_covering_SYR_008_009_012_013_014, and the evidence matcher reads only IDs written with their prefix, so SYR-009, SYR-012, SYR-013 and SYR-014 get no evidence although the behaviour exists. Give each of the four its own test, named test_SYR_0nn_..., that runs the se binary on the fixture projects and checks that requirement's criteria (the listing of tests for a requirement, the impact listing, the gap report, the rejection of a need missing a part with the part named). Keep every existing golden check and output; do not weaken a test or edit a golden output to make it pass.

## TSK-010 Name the tests that verify the interfaces
see: IF-001, IF-002, IF-003, IF-004, IF-005, IF-006
after: TSK-009
status: doing
owns: crates/se-cli/tests/**, crates/se-core/tests/**

IF-001 to IF-006 are built and tested, but no test name carries their IDs, so the evidence is missing. For each interface add a test, named test_IF_00n_..., that checks the interface's own criteria through the se binary or the library API as the criteria say: a fake executor driving a task to done through step and report (IF-001), se/gate under SE_RESULTS (IF-002), evidence adapters with a fixture and a broken record (IF-003), a launch template filling from an action and running a session (IF-004), the corpus map lookup (IF-005), and the command line reaching core behaviour through the library API (IF-006). Reuse the existing helpers; do not delete or weaken a test.

## TSK-011 Name the tests for the JSON and allowlist constraints
see: DR-003, DR-004
after: TSK-010
status: todo
owns: crates/se-cli/tests/**, crates/se-core/tests/**

DR-003 says every command emits schema-versioned JSON with the json flag, and DR-004 says the adapter asks the core whether a path is writable and changes no rule itself. Add test_DR_003_... that runs each se command with the json flag on a fixture project and checks the output parses and carries a schema field (list the commands from the binary's help so a new command cannot be missed), and test_DR_004_... that checks the allowed command answers for a path in and out of a write allowlist and that adapters/maki/lua holds no allowlist rule of its own. Do not weaken a test.
