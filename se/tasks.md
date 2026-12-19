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
status: blocked
owns: crates/se-core/src/review.rs, crates/se-core/src/plan.rs, crates/se-cli/src/main.rs, docs/protocol.md

`se review check GATE` must work on se's own Project Plan: it reads the Gates table (Gate, Owner sign-off), finds the newest record se/reviews/<gate lower case>-<n>.md, fails when none exists, and where the table says yes fails unless the record has the line `<GATE> <n> signed by STK-001`. Tests run the se binary on fixture projects, and one runs it on this repository for the PDR gate.
