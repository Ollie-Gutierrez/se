# se

`se` runs software projects built by coding agents through a systems engineering process. You agree what the software must do; agents write the tests and the code; `se` decides whether the work counts.

The idea is that an agent's word is not evidence. `se` hands each agent a small task, limits what it may change, runs the checks itself in a sandbox, and accepts the work only when tests tied to a requirement pass and a separate reviewer agrees. Everything is plain text in your git repository, under `se/`.

`se` never calls a model itself. It drives a coding agent CLI; [maki](adapters/maki) is supported through an included launch template and plugin, and [docs/protocol.md](docs/protocol.md) describes how to connect another. [adapters/maki/e2e/run.sh](adapters/maki/e2e/run.sh) sets up and runs a complete small project, plugin included, and is the best example to copy.

## Status

Early. It has been used to build itself and on small trial projects, not yet on another large one. On Linux, checks run under [bubblewrap](https://github.com/containers/bubblewrap), which is required. Other platforms have no sandbox, only a check for changes afterwards.

## Build

```sh
nix build            # result/bin/se, with bubblewrap included
```

Or from the development shell, which has the Rust toolchain and test tools:

```sh
nix develop
cargo build --release
```

That binary is `target/release/se`, and it needs `bwrap` on your `PATH`.

## How development works

**1. Say what you want.** Needs and requirements live in `se/` as short text items with an ID, a statement and a way to check it:

```markdown
## STR-001 Add numbers
source: brief
comply: full
rationale: The user needs sums.
class: functional
verify: T
criteria: `add 2 3` prints 5.

The calculator shall print the sum of two integers.
```

`verify: T` means by test. Other methods are inspection, analysis and demonstration, which you sign yourself.

**2. Plan the work.** Three more files set up the project. There is no `init` command yet, so you or your agent write them:

- `se/project-plan.md`: where tests live, and a `## Tailoring` table saying how much of each process this project uses.
- `se/gate`: a script that runs your checks as `fast`, `test` and `full`, and writes JUnit results to `$SE_RESULTS`. This is what lets `se` work with any language.
- `se/tasks.md`: tasks that name the requirements they deliver and the files they own:

```markdown
## TSK-001 Add
see: STR-001
status: todo
owns: src/add.sh
```

`se check` reports missing or inconsistent items, and `se gate` tries out your checks.

**3. Let the agents work.** Say which models to use for each tier in `~/.config/se/tiers.toml`, listing fallbacks in order. The reviewer always gets a model that did not write the task, so give `strong` one that `medium` does not have:

```toml
[tiers]
medium = ["provider/model-a", "provider/model-b"]
strong = ["provider/model-c", "provider/model-d"]
```

Commit, then run `se run`. A task normally goes through three separate sessions:

| Session | Does | `se` accepts it when |
|---|---|---|
| Test engineer | writes tests for the requirement | they name the requirement and fail, because the code does not exist yet; they are then locked |
| Implementer | writes the code | every check passes on a clean copy of the project |
| Reviewer | reads the result | it gives a passing verdict |

A task that needs no new tests starts at the implementer, and one that changes no code may skip the review. `se` commits finished tasks. Edits outside a task's files are undone, and a task that keeps failing stops with a reason instead of guessing.

**4. See where you are.** `se status` summarises the project. `se vcrm` lists each requirement and the evidence for it. Evidence counts only for the current code, so after a change run `se gate` again.

**5. Change your mind.** Tag a baseline when you agree the requirements, for example `git tag se/root/v1`. From then on:

1. Edit the requirement. `se impact STR-001` shows what depends on it.
2. Add a change record to `se/changes.md`. Name every existing test file that has to change; the others stay locked:

   ```markdown
   ## CHG-001 Support negative numbers
   from: STR-001
   approved: yes: agreed with the user

   Adds negative inputs. Changes tests/test_STR_001_add.sh.
   ```

3. Commit both and run `se reopen`, which sends the affected tasks back to the start. The next `se run` does them again.

Do not edit the project while a session is running. `se` cannot tell your edits from the agent's, and undoes any outside the task's own files. Uncommitted edits are lost; committed ones can be restored from git.

After a baseline, code you commit yourself needs a recorded review too; `se check` tells you which commit and how to record it.

If a task gets stuck, fix the cause and send it back with `se rewind TSK-001 --to implementer`. See `se --help` and `se rewind --help` for the rest.
