# Functions

## FN-001 Parse item files
from: STR-018, STR-019
derivation: Items are the plain text work products every other function reads and writes.
description: Read item files, split headings, attributes and bodies, and render them back in canonical form.
in: item files
out: items with spans

## FN-002 Check item structure
derivation: Structure checks are what make the records complete and traceable.
description: Validate IDs, attributes, links, directions and required fields across the whole project.
in: items
out: findings with fixes
from: STR-015, STR-021, STR-026, STR-045, STR-048

## FN-003 Lint statements
from: STR-013, STR-014
derivation: Writing rules and solution terms keep statements precise and problem-domain.
description: Match statement and criteria text against the enabled writing rules and solution term lists.
in: items, word lists, solution terms
out: findings with fixes

## FN-004 Evaluate predicates
from: STR-009
derivation: se judges measurements instead of trusting test thresholds.
description: Parse check predicates and evaluate them over recorded measurements with unit conversion.
in: predicates, measurement records
out: pass or fail with reasons

## FN-005 Run project gate
from: STR-008
derivation: The gate is the only source of trusted results.
description: Run the project gate script in the mode asked for, capture output and exit code, and stamp the results with the code fingerprint.
in: mode
out: results, exit code, output

## FN-006 Collect evidence
from: STR-008, STR-043
derivation: Evidence must arrive in one canonical form whatever the test tool.
description: Run the declared adapters over result files, validate the records, and turn external formats into canonical records.
in: result files, adapter declarations
out: canonical evidence records

## FN-007 Stamp evidence
from: STR-008
derivation: Evidence counts only against the code it was produced on.
description: Fingerprint the code tree before and after a gate run and stamp the results.
in: code tree, results
out: stamped results
retired: Merged into FN-005: stamping is part of running the gate.

## FN-008 Judge satisfaction
from: STR-009, STR-017
derivation: Satisfaction is decided by se from fresh evidence.
description: Build the verification matrix from evidence and predicates and give each requirement a status.
in: items, evidence records
out: status per requirement

## FN-009 Parse item files
from: STR-018, STR-019
derivation: Items are the plain text work products every other function reads and writes.
description: Read item files, split headings, attributes and bodies, and render them back in canonical form.
in: item files
out: items with spans
retired: Duplicate of the same function recorded when a rejected script was retried.

## FN-010 Check item structure
from: STR-012, STR-015, STR-021
derivation: Structure checks are what make the records complete and traceable.
description: Validate IDs, attributes, links, directions and required fields across the whole project.
in: items
out: findings with fixes
retired: Duplicate of the same function recorded when a rejected script was retried.

## FN-011 Lint statements
from: STR-013, STR-014
derivation: Writing rules and solution terms keep statements precise and problem-domain.
description: Match statement and criteria text against the enabled writing rules and solution term lists.
in: items, word lists, solution terms
out: findings with fixes
retired: Duplicate of the same function recorded when a rejected script was retried.

## FN-012 Evaluate predicates
from: STR-009
derivation: se judges measurements instead of trusting test thresholds.
description: Parse check predicates and evaluate them over recorded measurements with unit conversion.
in: predicates, measurement records
out: pass or fail with reasons
retired: Duplicate of the same function recorded when a rejected script was retried.

## FN-013 Run project gate
from: STR-008
derivation: The gate is the only source of trusted results.
description: Run the project gate script in the mode asked for and capture output and exit code.
in: mode
out: results, exit code, output
retired: Duplicate of the same function recorded when a rejected script was retried.

## FN-014 Collect evidence
from: STR-036
derivation: Evidence must arrive in one canonical form whatever the test tool.
description: Run the declared adapters over result files and validate the records they produce.
in: result files, adapter declarations
out: canonical evidence records
retired: Duplicate of FN-006 from a retried script.

## FN-015 Stamp evidence
from: STR-008
derivation: Evidence counts only against the code it was produced on.
description: Fingerprint the code tree before and after a gate run and stamp the results.
in: code tree, results
out: stamped results
retired: Duplicate of the same function recorded when a rejected script was retried.

## FN-016 Judge satisfaction
from: STR-009, STR-017
derivation: Satisfaction is decided by se from fresh evidence.
description: Build the verification matrix from evidence and predicates and give each requirement a status.
in: items, evidence records
out: status per requirement
retired: Duplicate of the same function recorded when a rejected script was retried.

## FN-017 Record signed evidence
from: STR-041
derivation: Human demonstration and validation are evidence too.
description: Record the owner's signed results for demonstration, inspection and validation.
in: item, result, signer
out: signed evidence record

## FN-018 Lock tests
from: STR-002
derivation: Accepted tests cannot be weakened afterwards.
description: Record accepted test file hashes and restore any later change.
in: accepted test files
out: locked hashes
unallocated: verified directly at STR-002 by tests named for it; a derived SYR would repeat the criteria (DEC-002)

## FN-019 Review work
from: STR-007, STR-044
derivation: An independent reviewer judges every test set.
description: Compile the review brief, run the assessor session and record the verdict in the ledger.
in: task, items, code
out: verdict, ledger entry
unallocated: verified directly at STR-007, STR-044 by tests named for them; a derived SYR would repeat the criteria (DEC-002)

## FN-020 Ask and route questions
from: STR-032
derivation: Questions are the only route to the owner.
description: Record questions with their items and blocking state, route each by the involvement setting of its system, and close them with answers.
in: question, items
out: question records
unallocated: verified directly at STR-032 by tests named for it; a derived SYR would repeat the criteria (DEC-002)

## FN-021 Route questions
from: STR-032
derivation: Involvement is set per system of interest.
description: Apply the involvement setting of a system to its questions and gates.
in: question, involvement settings
out: routed question
retired: Merged into FN-020: routing is part of handling a question.

## FN-022 Assemble review packets
from: STR-027
derivation: The owner judges from a digest, not from the whole record.
description: Compile the digest, human questions, actions and computed results for a gate.
in: gate, findings, questions
out: review packet
retired: Merged into FN-035: the packet is part of running a review.

## FN-023 Report status
from: STR-017
derivation: The owner reads status instead of reading tests.
description: Summarise counts, gaps, task states and check results per node.
in: project state
out: status report
unallocated: verified directly at STR-017 by tests named for it; a derived SYR would repeat the criteria (DEC-002)

## FN-024 Query the trace graph
from: STR-016, STR-021
derivation: Traceability is the backbone of the record.
description: Walk parent and child links to answer trace, gap and impact questions.
in: items
out: trace matrix, gaps
unallocated: verified directly at STR-016, STR-021 by tests named for them; a derived SYR would repeat the criteria (DEC-002)

## FN-025 List impact
from: STR-021
derivation: A change needs its full reach before work proceeds.
description: Collect derived items, citing records and code and test locations naming the changed items.
in: changed items
out: impact listing
retired: Merged into FN-024: impact is a query over the trace graph.

## FN-026 Control changes
from: STR-019, STR-047
derivation: Baselined work changes only through a record.
description: Check that each changed baselined item is cited by a change or defect record.
in: baseline diff, records
out: change check result
unallocated: verified directly at STR-019, STR-047 by tests named for them; a derived SYR would repeat the criteria (DEC-002)

## FN-027 Baseline work
from: STR-028
derivation: Gates end in baselines that later change is measured against.
description: Tag the agreed state of work products after a passed gate.
in: gate verdict, tree
out: baseline tag
unallocated: verified directly at STR-028 by tests named for it; a derived SYR would repeat the criteria (DEC-002)

## FN-028 Reopen dependent work
from: STR-049
derivation: A change invalidates dependent evidence and finished tasks.
description: Mark evidence stale and reopen tasks when a baselined requirement changes.
in: changed requirement, dependants
out: reopened tasks
unallocated: verified directly at STR-049 by tests named for it; a derived SYR would repeat the criteria (DEC-002)

## FN-029 Decompose system
from: STR-022
derivation: Complex projects are directed through their parts.
description: Create child systems of interest with their own directories and plan sections.
in: element, allocated requirements
out: child node
unallocated: verified directly at STR-022 by tests named for it; a derived SYR would repeat the criteria (DEC-002)

## FN-030 Allocate requirements
from: STR-022
derivation: A child's work is exactly what the parent allocated.
description: Write the allocated requirement set as the child's input layer.
in: parent requirements, element
out: child input requirements
unallocated: verified directly at STR-022 by tests named for it; a derived SYR would repeat the criteria (DEC-002)

## FN-031 Track interfaces
from: STR-024
derivation: Interface maturity limits change and gates parallel work.
description: Record interface definitions with maturity and report changes between baselines.
in: interfaces, baselines
out: interface status
unallocated: verified directly at STR-024 by tests named for it; a derived SYR would repeat the criteria (DEC-002)

## FN-032 Roll up budgets
from: STR-025
derivation: Budgets are performance quantities such as time, size or latency allocated to child systems; se never counts tokens as a budget.
description: Sum child budget values and report each that exceeds the parent.
in: budget items
out: roll-up report
unallocated: verified directly at STR-025 by tests named for it; a derived SYR would repeat the criteria (DEC-002)

## FN-033 Track risks
from: STR-033
derivation: Open risks and assumptions surface as failures if untracked.
description: Track risks, assumptions, dependencies and exclusions to closure with severity.
in: register items
out: closure status
unallocated: verified directly at STR-033 by tests named for it; a derived SYR would repeat the criteria (DEC-002)

## FN-034 Tailor process
from: STR-030
derivation: The process fits each project by recorded choice.
description: Read the tailoring table, check coverage and reasons, and apply the chosen shape.
in: plan tailoring table
out: process shape
unallocated: verified directly at STR-030 by tests named for it; a derived SYR would repeat the criteria (DEC-002)

## FN-035 Run reviews
from: STR-027, STR-028
derivation: Reviews at planned gates catch problems before work builds on them.
description: Run the review protocol at a gate: computed checks, assessor session, packet for the owner, sign-off.
in: gate, plan
out: review record, verdict
unallocated: verified directly at STR-027, STR-028 by tests named for them; a derived SYR would repeat the criteria (DEC-002)

## FN-036 Adapt external results
from: STR-043
derivation: Neutrality comes from adapters, not from favoured tools.
description: Turn external result formats into canonical records through declared adapters with fixtures.
in: result file, adapter
out: evidence records
retired: Merged into FN-006: collecting evidence and adapting external results are one function.

## FN-037 Map tiers
from: STR-035
derivation: Model choice stays outside the project.
description: Resolve capability tiers to models from configuration outside the repository.
in: tier, harness config
out: model
unallocated: verified directly at STR-035 by tests named for it; a derived SYR would repeat the criteria (DEC-002)

## FN-038 Resume runs
from: STR-039
derivation: A stopped run continues where it stopped.
description: Reload run state and continue from the interrupted task.
in: run state
out: continued run
unallocated: verified directly at STR-039 by tests named for it; a derived SYR would repeat the criteria (DEC-002)

## FN-039 Check external changes
from: STR-038, STR-040
derivation: Outside work earns the same trust as inside work.
description: Run all checks and review over a change made outside se, with change records cited.
in: external change, repository
out: check results
unallocated: verified directly at STR-038, STR-040 by tests named for them; a derived SYR would repeat the criteria (DEC-002)

## FN-040 Compile briefs
from: STR-007, STR-042
derivation: Each session receives only the content the session needs.
description: Assemble the prompt for a role from the items in scope, plan sections, paths and feedback.
in: task, role, items
out: brief, write allowlist
unallocated: verified directly at STR-007, STR-042 by tests named for them; a derived SYR would repeat the criteria (DEC-002)

## FN-041 Schedule tasks
source: domain
derivation: Ordering and parallelism are domain knowledge of how agent work is run.
description: Choose the next runnable task from status, after links, ownership overlap and provider readiness.
in: tasks, states
out: next task or wait reason
unallocated: domain function with no requirement parent; scheduling is exercised by every runner test and needs no system requirement of its own

## FN-042 Start sessions
from: STR-034
derivation: Any capable harness can execute the work.
description: Render the launch template and run one session through the harness.
in: action, template
out: session transcript, usage
unallocated: verified directly at STR-034 by tests named for it; a derived SYR would repeat the criteria (DEC-002)

## FN-043 Verify sessions
from: STR-001, STR-003, STR-004, STR-005, STR-006, STR-007, STR-008
derivation: A session claim of done counts for nothing; the core verifies.
description: Diff the tree, restore out-of-scope and locked changes, run the gate, judge evidence and advance the task.
in: run state, session result
out: task state, findings, tamper log
unallocated: verified directly at STR-001, STR-003, STR-004, STR-005, STR-006, STR-007, STR-008 by tests named for them; a derived SYR would repeat the criteria (DEC-002)

## FN-044 Elicit needs
from: STR-011, STR-012
derivation: Open questions draw out the owner's intent, and playback confirms the record before validation.
description: Ask the owner open questions, record the needs that answer them, and play each need back before it is marked validated.
in: owner answers
out: recorded, played-back needs
unallocated: verified directly at STR-011, STR-012 by tests named for them; a derived SYR would repeat the criteria (DEC-002)

## FN-045 Advance lifecycle stages
from: STR-029
derivation: The lifecycle is sequential in its baselines: a failed gate blocks the move to the next stage.
description: Move a project between the stages the Project Plan names, blocking the move while a gate fails.
in: stage, gate verdicts
out: project stage
unallocated: verified directly at STR-029 by tests named for it; a derived SYR would repeat the criteria (DEC-002)
