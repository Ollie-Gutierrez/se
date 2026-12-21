#!/bin/sh
# End to end: one real task through real maki with the se adapter loaded.
# Usage: SE_E2E_MODEL=provider/model SE_E2E_REVIEW_MODEL=other/model adapters/maki/e2e/run.sh [workdir]
# Both model variables take one provider/model spec or a comma-separated list,
# like `se run --tier`: a list gives the session a fallback model, and the
# reviewer takes the first model no author session used.
# Builds a throwaway calculator project, loads the adapter as a project
# plugin, and runs `se run` on TSK-001. Costs a few cents of model usage.
set -eu
here=$(cd "$(dirname "$0")/.." && pwd)
model=${SE_E2E_MODEL:?set SE_E2E_MODEL to a provider/model spec}
se=${SE_BIN:-se}
work=${1:-$(mktemp -d)}
mkdir -p "$work/se" "$work/src" "$work/.maki"
cd "$work"
cp -r "$here/lua" .maki/lua
cp "$here/plugin.toml" .maki/plugin.toml
echo 'require("se").setup()' > .maki/init.lua
cat > se/project-plan.md <<'S'
# SEMP

## Test paths

- tests/**

## Tailoring

| Process | How | Reason |
|---|---|---|
| Stakeholder needs and requirements | Full (`se/requirements.md`) | |
| Architecture and design decisions | Full (one script; the design is the task brief) | |
| Verification and gate checks | Full (`se/gate`, `se check`) | |
| Technical reviews | Full (the assessor session of `se run`) | |
| Configuration management and change control | Full (git, commits by `se report`) | |
| Risk and assumption management | N/A | Throwaway one-task project |
| Tailoring | Full (this table) | |
| Corpus as a requirements source | N/A | No corpus in the work project |
S
cat > se/requirements.md <<'S'
# Requirements

## STR-001 Add numbers
source: brief
comply: full
rationale: The calculator exists to add.
class: functional
verify: T
criteria: `sh src/add.sh 2 3` prints 5 and `sh src/add.sh -4 1` prints -3.

The calculator shall print the sum of two integers given as arguments.
S
cat > se/tasks.md <<'S'
# Tasks

## TSK-001 Add
see: STR-001
status: todo
owns: src/add.sh
S
cat > se/gate <<'S'
#!/bin/sh
# Every tests/*.sh is one test case; exit 0 passes.
fast() { for f in tests/*.sh src/*.sh; do [ -e "$f" ] || continue; sh -n "$f" || return 1; done; }
tests() {
  out="$SE_RESULTS/junit.xml"; echo '<testsuite>' > "$out"; trc=0
  for f in tests/*.sh; do
    [ -e "$f" ] || continue; n=$(basename "$f" .sh)
    if sh "$f" >/dev/null 2>&1; then echo "<testcase name=\"$n\"/>" >> "$out"
    else echo "<testcase name=\"$n\"><failure/></testcase>" >> "$out"; trc=1; fi
  done
  echo '</testsuite>' >> "$out"; return $trc
}
case $1 in fast) fast ;; test) tests ;; full) rc=0; fast || rc=1; tests || rc=1; exit $rc ;; *) exit 3 ;; esac
S
chmod +x se/gate
printf 'se/.results/\nse/.runs/\n' > .gitignore
# The built-in maki template plus --trust, so the project-local adapter loads.
sed -e "s/\"maki\", \"-p\",/\"maki\", \"-p\", \"--trust\",/" -e "s/--system-prompt/${SE_E2E_PROMPT_FLAG:---system-prompt}/" "$here/../../knowledge/harnesses/maki.toml" > harness.toml
git init -q && git config user.name e2e && git config user.email e2e@local && git add -A && git commit -qm init
# SE_E2E_REVIEW_MODEL may hold several models, comma-separated like SE_E2E_MODEL;
# the reviewer takes the first one the author session did not use.
"$se" run --task TSK-001 --harness-file harness.toml --tier "medium=$model" --tier "strong=${SE_E2E_REVIEW_MODEL:?set SE_E2E_REVIEW_MODEL to a provider/model spec the author does not use, or a comma-separated list}" --timeout 600
echo "--- tasks"; cat se/tasks.md
echo "--- git log"; git log --oneline
echo "--- ledger"; cat se/reviews/ledger.jsonl 2>/dev/null || true
echo "workdir: $work"
