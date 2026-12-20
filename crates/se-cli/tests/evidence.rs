#![allow(non_snake_case)]
//! Evidence end to end in a scratch git repo: gate stamping, adapters,
//! predicates, staleness, signing, and the cheats evidence must refuse.

use std::path::{Path, PathBuf};
use std::process::Command;

fn sh(dir: &Path, cmd: &str) {
    let ok = Command::new("sh").arg("-c").arg(cmd).current_dir(dir).status().unwrap().success();
    assert!(ok, "{cmd}");
}

fn se(root: &Path, args: &[&str]) -> (i32, String) {
    let out =
        Command::new(env!("CARGO_BIN_EXE_se")).args(args).current_dir(root).env_remove("SE_ROOT").output().unwrap();
    (
        out.status.code().unwrap(),
        format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)),
    )
}

const SEMP: &str = "# SEMP

## Environments

| Name | Description |
|---|---|
| ref | CI runner |

## Evidence adapters

| Name | Input | Command | Fixture |
|---|---|---|---|
| junit | se/.results/**/*.xml | builtin:junit | |
| json | se/.results/**/*.jsonl | builtin:json | |
| csv | se/.results/**/*.csv | tools/csv-adapter | tools/csv-fixture |

## Tailoring

| Process | How | Reason |
|---|---|---|
| Stakeholder needs and requirements | Full | |
| Architecture and design decisions | Full | |
| Verification and gate checks | Full | |
| Technical reviews | Full | |
| Configuration management and change control | Full | |
| Risk and assumption management | Full | |
| Tailoring | Full | |
| Corpus as a requirements source | N/A | Descoped per DEC-003 |
";

const ITEMS: &str = "# Requirements

## STR-001 Saves
source: brief
comply: full
rationale: r
class: functional
verify: T
criteria: c

The system shall save.

## STR-002 Fast save
source: brief
comply: full
rationale: r
class: performance
verify: T
criteria: p95 save under 50 ms on ref.
check: p95(save) <= 50 ms, n >= 3, env = ref

The system shall save within 50 ms.

## STR-003 Startup
source: brief
comply: full
rationale: r
class: performance
verify: T
criteria: c
check: max(startup) <= 1 s

The system shall start within 1 s.

## STR-004 Looks right
source: brief
comply: full
rationale: r
class: usability
verify: D
criteria: The author accepts the layout.

The system shall look right.
";

// The gate writes JUnit, canonical JSON with a forged fingerprint, and a CSV
// that only the project's command adapter understands.
const GATE: &str = r#"#!/bin/sh
cat > "$SE_RESULTS/junit.xml" <<EOF
<testsuite><testcase classname="save" name="test_STR_001_saves"/></testsuite>
EOF
cat > "$SE_RESULTS/m.jsonl" <<EOF
{"item":"STR-002","method":"T","kind":"measurement","metric":"save","samples":[10,20,30],"unit":"ms","env":"ref","fingerprint":"forged"}
EOF
printf 'STR-003,startup,$(cat src/startup_ms),ms\n' > "$SE_RESULTS/startup.csv"
"#;

const CSV_ADAPTER: &str = r#"#!/bin/sh
while IFS=, read -r item metric value unit; do
  printf '{"item":"%s","method":"T","kind":"measurement","metric":"%s","value":%s,"unit":"%s"}\n' "$item" "$metric" "$value" "$unit"
done < "$1"
"#;

fn project(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("se-evidence-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for d in ["se", "src", "tools/csv-fixture"] {
        std::fs::create_dir_all(root.join(d)).unwrap();
    }
    let w = |p: &str, s: &str| std::fs::write(root.join(p), s).unwrap();
    w("se/project-plan.md", SEMP);
    w("se/requirements.md", ITEMS);
    w("se/gate", &GATE.replace("$(cat src/startup_ms)", "'\"$(cat src/startup_ms)\"'"));
    w("tools/csv-adapter", CSV_ADAPTER);
    w("tools/csv-fixture/input.csv", "STR-9,t,5,ms\n");
    w(
        "tools/csv-fixture/expected.jsonl",
        "{\"item\":\"STR-9\",\"method\":\"T\",\"kind\":\"measurement\",\"metric\":\"t\",\"value\":5,\"unit\":\"ms\"}\n",
    );
    w("src/startup_ms", "800");
    w(".gitignore", "se/.results/\n");
    sh(
        &root,
        "chmod +x se/gate tools/csv-adapter && git init -q && git add -A && git -c user.name=t -c user.email=t@t commit -qm init",
    );
    root
}

#[test]
fn test_SYR_021_evidence_end_to_end() {
    let root = project("e2e");
    assert_eq!(se(&root, &["check"]).0, 0, "{}", se(&root, &["check"]).1);
    assert_eq!(se(&root, &["evidence", "--check"]).0, 0, "{}", se(&root, &["evidence", "--check"]).1);

    // Before any gate run nothing is evidence.
    let (code, out) = se(&root, &["vcrm", "--strict"]);
    assert_eq!(code, 1);
    assert!(out.contains("0/4 satisfied"), "{out}");

    let (code, out) = se(&root, &["gate", "full"]);
    assert_eq!(code, 0, "{out}");
    let (_, out) = se(&root, &["vcrm"]);
    assert!(out.contains("STR-001 satisfied"), "{out}");
    assert!(out.contains("STR-002 satisfied"), "the forged fingerprint is replaced by the stamp: {out}");
    assert!(out.contains("ok percentile(save) = 30 ms <= 50 ms"), "{out}");
    assert!(out.contains("STR-003 satisfied"), "command adapter: {out}");
    assert!(out.contains("STR-004 no-evidence"), "{out}");

    // the owner demonstrates STR-004.
    assert_eq!(se(&root, &["sign", "STR-004", "--result", "pass", "--by", "owner"]).0, 0);
    assert_eq!(se(&root, &["vcrm", "--strict"]).0, 0, "{}", se(&root, &["vcrm"]).1);

    // Changing code makes all evidence stale, signed included.
    std::fs::write(root.join("src/startup_ms"), "1500").unwrap();
    let (_, out) = se(&root, &["vcrm"]);
    assert!(out.contains("STR-001 stale") && out.contains("STR-004 stale"), "{out}");

    // Fresh run: se judges the measurement against check:, not the test.
    se(&root, &["gate", "full"]);
    let (code, out) = se(&root, &["vcrm", "--strict"]);
    assert_eq!(code, 1);
    assert!(out.contains("STR-003 failed") && out.contains("FAIL max(startup) = 1.5 s <= 1 s"), "{out}");
}

#[test]
fn test_SYR_020_adapter_fixture_rejects() {
    let root = project("adapter");
    std::fs::write(
        root.join("tools/csv-adapter"),
        "#!/bin/sh\necho '{\"item\":\"STR-9\",\"method\":\"T\",\"kind\":\"verdict\",\"result\":\"pass\"}'\n",
    )
    .unwrap();
    let (code, out) = se(&root, &["evidence", "--check"]);
    assert_eq!(code, 1);
    assert!(out.contains("fixture output differs"), "{out}");
}

#[test]
fn test_SYR_021_unstamped_gate() {
    let root = project("gate");
    std::fs::write(root.join("se/gate"), "#!/bin/sh\necho 900 > src/startup_ms\n").unwrap();
    let (code, out) = se(&root, &["gate", "full"]);
    assert_eq!(code, 1);
    assert!(out.contains("not stamped"), "{out}");
    assert!(!root.join("se/.results/full/FINGERPRINT").exists());
}

#[test]
fn test_SYR_010_status_rolls_up() {
    let root = std::env::temp_dir().join(format!("se-rollup-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for d in ["se", "src"] {
        std::fs::create_dir_all(root.join(d)).unwrap();
    }
    let w = |p: &str, s: &str| std::fs::write(root.join(p), s).unwrap();
    w("se/project-plan.md", SEMP);
    w("se/stakeholders.md", "# Stakeholders\n\n## STK-001 Owner\ninterest: high\ninfluence: high\n");
    w(
        "se/needs.md",
        "# Needs\n\n## NEED-001 Sum\nsource: STK-001\nrationale: r\npriority: must\nvalidate: v\ngroup: function\n\nThe stakeholders need the system to add.\n",
    );
    w(
        "se/requirements.md",
        "# Requirements\n\n## STR-001 Add\nfrom: NEED-001\nderivation: d\nrationale: r\nclass: functional\ncomply: full\n\nThe system shall add.\n\n## SYR-001 Add two integers\nfrom: STR-001\nderivation: d\nrationale: r\nclass: functional\nverify: T\ncriteria: Adding 2 and 3 prints 5.\n\nThe calculator shall print the sum of two integers.\n",
    );
    w(
        "se/gate",
        "#!/bin/sh\ncase $1 in fast) ;; test|full) printf '<testsuite><testcase name=\"test_SYR_001_adds\"/></testsuite>' > \"$SE_RESULTS/j.xml\" ;; *) exit 3 ;; esac\n",
    );
    w("src/lib.rs", "");
    w(".gitignore", "se/.results/\nse/.runs/\n");
    sh(
        &root,
        "chmod +x se/gate && git init -q && git config user.name t && git config user.email t@t && git add -A && git commit -qm init",
    );
    let (code, out) = se(&root, &["gate", "full"]);
    assert_eq!(code, 0, "{out}");
    let (_, out) = se(&root, &["vcrm"]);
    assert!(out.contains("SYR-001 satisfied"), "{out}");
    assert!(out.contains("STR-001 satisfied") && out.contains("through children"), "{out}");
    assert!(out.contains("NEED-001 satisfied"), "status closes upward to the need: {out}");
    // A failing child must fail the parent.
    std::fs::write(root.join("se/gate"), "#!/bin/sh\ncase $1 in fast) ;; test|full) printf '<testsuite><testcase name=\"test_SYR_001_adds\"><failure/></testcase></testsuite>' > \"$SE_RESULTS/j.xml\" ;; *) exit 3 ;; esac\n").unwrap();
    sh(&root, "git add -A && git commit -qm red");
    se(&root, &["gate", "full"]);
    let (_, out) = se(&root, &["vcrm"]);
    assert!(out.contains("STR-001 failed"), "a failed child fails the parent: {out}");
}

#[test]
fn test_SYR_018_sign_requires_a_signer() {
    let root = std::env::temp_dir().join(format!("se-sign-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("se")).unwrap();
    std::fs::write(root.join("se/project-plan.md"), "# SEMP\n").unwrap();
    std::fs::write(
        root.join("se/stakeholders.md"),
        "# Stakeholders\n\n## STK-001 Owner\ninterest: high\ninfluence: high\n",
    )
    .unwrap();
    std::fs::write(
        root.join("se/needs.md"),
        "# Needs\n\n## NEED-001 Sum\nsource: STK-001\nrationale: r\npriority: must\nvalidate: v\ngroup: function\n\nThe stakeholders need the system to add.\n",
    )
    .unwrap();
    let (code, out) = se(&root, &["sign", "NEED-001", "--result", "pass"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("no signer"), "{out}");
}
