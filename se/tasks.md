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
status: todo
owns: crates/se-core/src/review.rs, crates/se-core/src/lib.rs, crates/se-core/src/plan.rs, crates/se-core/src/runner.rs, crates/se-cli/src/main.rs, docs/protocol.md

## TSK-006 Adapter tools for questions and review packets
see: STR-032, STR-027
after: TSK-005
status: todo
owns: adapters/maki/**
