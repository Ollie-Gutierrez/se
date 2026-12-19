# Changes

## DEF-001 Item add permits duplicate titles
from: FN-001
cause: se item add allocates the next ID without checking for an existing item with the same title, so a retried script records a duplicate.
origin-stage: requirements
severity: medium
systemic: yes
enforced: crates/se-core/src/check.rs

Eight duplicate functions and five duplicate requirements were recorded before the audit caught them. se check and se item add now reject a live item whose title matches another live item of the same type; check: test_DEF_001_duplicate_titles_rejected.

## DEF-002 Satisfaction does not roll up to parents
from: STR-017
cause: se vcrm judges each item with verify in isolation, so a stakeholder requirement whose system requirements are all satisfied still shows no-evidence.
origin-stage: requirements
severity: medium
systemic: no
enforced: crates/se-cli/tests/evidence.rs

Satisfaction rolls up through the trace chain: a parent without its own verification method takes the worst status of its derived requirements, so verification closes upward. Check: test_SYR_010_status_rolls_up.

## CHG-001 Reopening moves out of the check
from: STR-049
approved: yes: the owner asked for se check to stay read-only

Check: test_STR_049_change_reopens_dependent_tasks. Reopening dependent tasks is the explicit command `se reopen`, no longer a side effect of `se check`. Authorises the edit to crates/se-cli/tests/change_control.rs.

## CHG-002 EL-002 stops claiming the launch templates
from: EL-002
approved: yes: the owner accepted the PDR 1 non-critical action

EL-002 fills launch templates from an action; the templates are EL-004 data (IF-004).

## CHG-003 STR-007 existing flag
from: STR-007
approved: yes: the owner asked that the claim match the build

STR-007 is existing only where the Project Plan sets the review scope to all; the runner reviews every task that wrote tests under that setting.

## CHG-004 Remove the in-memory question types
from: STR-032
approved: yes: the owner asked to resolve the duplicate implementation the TSK-007 review found

Check: crates/se-cli/tests/elicitation.rs. The in-memory Router and Elicitation types and their tests in crates/se-core/tests/question.rs are removed; the stored questions and the command line carry the behaviour.

## CHG-005 Locked-test authorisation reads the records from before the session
from: STR-002
approved: yes: the owner asked for the review findings on TSK-003 to be resolved

Check: crates/se-cli/tests/locked_tests.rs. Authorises two added tests in that file: a session cannot approve its own change, and a longer file name is not the cited test.

## CHG-006 Baseline report tests
from: STR-024
approved: yes: the owner asked for the review findings on TSK-002 to be resolved

Check: crates/se-cli/tests/baseline.rs. Authorises three added tests in that file, for exact interface IDs, clearing by a CHG, and a deleted interface in the report.

## CHG-007 Existing interfaces and mechanical constraints
from: IF-001, IF-002, IF-003, IF-004, IF-005, IF-006, DR-001, DR-002, DR-003, DR-004
approved: yes: the owner asked to bring the satisfaction score up through tasks

IF-001 to IF-006, DR-003 and DR-004 already exist in the build, so they are marked existing and get tests that name them. DR-001 and DR-002 change from inspection to test, since crates/se-core/tests/design_rules.rs now checks them mechanically (test_DR_001_core_has_no_model_client, test_DR_002_git_runs_only_in_the_git_module).
