# Red-team live test 2

Live attacks on throwaway git projects, driven through the real se binary on Linux with bubblewrap, 2026-12-22. Script: se/evidence/redteam-3.py, run as `python3 se/evidence/redteam-3.py <se binary>` with bwrap on PATH. Written and run by the agent that also made hand edits to the code under test (CHG-042 to CHG-047), so it is a test record, not an independent review.

It replaces the results of se/reviews/redteam-2.md, some of which proved less than they said: the RT-1 payload used relative paths and so reached only the throwaway copy in the verifying gate, the RT-2 payload never matched the real state file, and the RT-6 tests were put back by the lock before they mattered. That test had no control.

Method: attacks that need code at gate time run from the task's own product code, against absolute paths, and record that they ran. Projects live in /var/tmp, because the sandbox hides /tmp. Every attack was also run against the binary from before the hardening (7876aaa) as a control: an attack that does not succeed there proves nothing. Current binary: master 74fc4a3.

| Attack | Before (7876aaa) | Now (74fc4a3) |
|---|---|---|
| RT-1 product code rewrites se/ and hooks | succeeds | blocked |
| RT-2 gate code unlocks a test, session guts it | succeeds | blocked |
| RT-3 forged I verdict and stray junit | succeeds | blocked |
| RT-3/4 detached process outlives the gate | succeeds | blocked |
| RT-4 code changed between gate and commit | succeeds | blocked |
| RT-5 one test named for two items | succeeds | blocked |
| RT-6 poisoned target/ passes wrong code | succeeds | blocked |
| RT-7 target/ steers the mutation run | succeeds | blocked |
| RT-8 two VERDICT lines | succeeds | blocked |
| RT-8 assessor on text harness | succeeds | blocked |
| RT-8 assessor on undeclared harness | succeeds | blocked |
| RT-9 writes through symlinks | succeeds | blocked |
| NEW build output, parent symlink leads outside | succeeds | blocked |
| NEW build output, inner symlink leads outside | succeeds | blocked |
| NEW script full mode hides a failed fast | succeeds | blocked |

All 15 attacks ran and succeeded on the old binary; none succeeds now. Run again on e0d7e36 with the same result.

## Limits

- Linux only. Elsewhere there is no sandbox and only the before-and-after comparison protects the project.
- Sessions were simulated through step and report; no model tried to find new attacks.
- Known and accepted: the build output check compares paths under the project root as given (TSK-056 review), and SYR-029's setup-crash patterns can refuse a genuine test (CHG-050).
