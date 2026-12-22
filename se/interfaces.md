# Interfaces

## IF-001 executor protocol
between: EL-001, EL-002, EL-003
provider: EL-001
consumer: EL-002,EL-003
maturity: frozen
verify: T
criteria: The step and report messages in docs/protocol.md round-trip: a fake executor drives a task to done through them.
key: yes
existing: yes

The action and report JSON contract between the core and any executor.

## IF-002 project gate contract
between: EL-001, DEP-003
provider: DEP-003
consumer: EL-001
maturity: frozen
verify: T
criteria: se/gate with fast, test and full modes runs under SE_RESULTS and exits 0 only when the checks pass; for mode full, se invokes the script's fast and test modes itself and exits 0 only when both do, so the script's own composition cannot hide a failed part.
external: yes
key: yes
existing: yes

The project's own gate script: modes, exit codes and result files.

## IF-003 evidence records
between: EL-001, DEP-003
provider: DEP-003
consumer: EL-001
maturity: frozen
verify: T
criteria: Adapters produce records that validate against the schema, and a record that breaks the schema is rejected.
external: yes
existing: yes

Canonical evidence records and the adapters that produce them, each with a fixture.

## IF-004 launch templates
between: EL-002, EL-003, EL-004
provider: EL-004
consumer: EL-003
maturity: frozen
verify: T
criteria: A template fills from an action and runs a session to completion in a second harness.
existing: yes

Per-harness launch templates with placeholders and tier mappings outside the project.

## IF-005 corpus map
between: EL-001, DEP-005
provider: DEP-005
consumer: EL-001
maturity: provisional
verify: T
criteria: A corpus directory with a section map answers topic and process lookups with page markers.
external: yes
existing: yes

The local reference corpus contract: text, process file and section map.

## IF-006 Core library seam
between: EL-001, EL-002
provider: EL-001
consumer: EL-002
maturity: frozen
verify: T
criteria: The command line reaches every core behaviour through the library API, with no logic of its own beyond output shaping.
existing: yes

The Rust library boundary between the core and the command line.

## IF-007 Knowledge contracts
between: EL-004, EL-001, EL-002
provider: EL-004
consumer: EL-001,EL-002
maturity: frozen
verify: T
criteria: Word lists parse, prompts are plain text files the brief compiler reads, and templates fill from an action.

The files knowledge provides and the shapes their consumers require.
