# Executor protocol (schema 1)

An executor is anything that runs agent sessions for `se`: the maki plugin, `se run --harness`, or a test's fake executor. The core decides everything; the executor only runs what it is told and reports back. Every message carries `"schema": 1`.

## Loop

```
loop:
  action = se step [--task TSK-n] [--fresh] --json
  case action.action:
    spawn   -> run one agent session as described, then
               se report <run_id> [--output-file FILE] --json
    done    -> stop (no open tasks, or the given task is done)
    blocked -> stop; action.reason says why
    wait    -> stop; open tasks are waiting on other tasks or blocked
```

`se step` is idempotent: while a run is open it returns the same `spawn` action, so a crashed executor can resume. `--fresh` skips tasks that already have a session running, for executors that run tasks in parallel. `se next [--fresh]` names the next task without starting it (exit 4: no open tasks, 5: only waiting or blocked work).

## `spawn`

| Field | Meaning |
|---|---|
| `run_id` | `TSK-n/NNN-role`; pass it to `se report` |
| `role` | `test-engineer`, `implementer` or `assessor` |
| `task`, `node` | What the session works on |
| `prompt_path` | System prompt for the role (file, relative to the project root) |
| `brief_path` | The first user message: the compiled brief |
| `brief_tokens` | Rough size of the brief |
| `tier` | `fast`, `medium` or `strong`. `se run` maps tiers to models from, in increasing priority: the harness template's `[tiers]`, the global `$XDG_CONFIG_HOME/se/tiers.toml`, the project's untracked `.se/tiers.toml`, and `--tier TIER=MODEL`. The tier files hold a `[tiers]` table; a tier takes one model (`strong = "provider/model"`) or an ordered list (`strong = ["a/one", "b/two"]`, or `--tier strong=a/one,b/two`). A session uses the first model of its tier; a reviewer uses the first model that no author session of the task used. se refuses a tracked `.se/tiers.toml`. |
| `escalated`, `reviewer_tier` | Whether an implementer session runs on the escalation tier, and the tier of the reviewer. `se run` blocks the task instead of escalating onto the reviewer's model. |
| `distinct_from` | Role whose model this session must not use, or null. `se run` maps tiers to models itself and refuses a session whose model equals an author's, or whose tier has no mapping. Other executors must enforce the same rule. Keep the reviewer's tier on a different model from every tier an author can run on, including the escalation tier. |
| `thinking` | Thinking level |
| `max_turns` | Turn budget for the session |
| `tools` | The only tools the session may have (`se_gate`, `se_ask`, `se_ref` are executor-provided) |
| `write_allow` | Globs the session may write |
| `deny` | Globs it may never write, even inside `write_allow` |
| `goal` | `{command, max_iterations}` the session must make pass before stopping, or null |
| `worktree` | Directory to run in, or null for the project root |

Enforcing `tools`, `write_allow`, `deny` and `goal` during the session is optional and only saves tokens. Correctness never depends on it: `se report` reverts writes outside the allowlist, restores locked tests, runs the gate itself and judges the evidence.

For an assessor, write its final message to a file and pass `--output-file`; the core reads the verdict from it. The message must carry exactly one `VERDICT: pass | pass-with-actions | fail` line; none, or more than one, fails the review.

## `se report`

Returns `{task, phase, ok, messages, failures, reason}`. `phase` is the task's new state: `writer`, `implementer`, `review`, `done` or `blocked`. `messages` lists what the core did (reverts, locks, commits); `failures` lists why the session's work was not accepted, and becomes the next brief's "Previous attempt" section. Exit 0 when the work was accepted, 1 when not, 2 for a stale or unknown `run_id`.

## Task state machine

```
writer ──tests named, lint clean, all red──▶ implementer ──gate full green, items satisfied──▶ review ──▶ done
  │ fail twice ─▶ blocked                      │ key/critical: mutation before review
                                               │ no code changed: may go straight to done
                                               │ fail ─▶ implementer at next tier ─▶ fail ─▶ blocked
```

Tasks with no item needing new tests start at `implementer`. Accepted tests are committed and locked; the finished task is committed with `feat(TSK-n): <title>`.
