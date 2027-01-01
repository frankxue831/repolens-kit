//! A foreign lockfile must not satisfy the detected primary build system.
//! The public dependency-risk fields retain their generic inventory meaning.

use std::fs;

use repolens_app::evidence_findings::{F_CARGO_LOCK_STATE, F_LOCKFILE_MISSING_NON_CARGO};
use repolens_app::scan::ScanService;
use repolens_app::summary::{SummaryMemoryTier, SummaryService};
use repolens_core::model::evidence::EvidenceFinding;
use serde_json::Value;

const PY_CLI: &str = "[project]\nname = \"tool\"\nversion = \"0.1.0\"\n\n\
    [project.scripts]\ntool = \"tool.cli:main\"\n";
const POETRY_CLI: &str = "[project]\nname = \"tool\"\nversion = \"0.1.0\"\n\n\
    [project.scripts]\ntool = \"tool.cli:main\"\n\n[tool.poetry]\npackage-mode = true\n";

struct Observation {
    profile: Value,
    findings: Vec<EvidenceFinding>,
}

impl Observation {
    fn missing(&self) -> Option<&EvidenceFinding> {
        self.findings
            .iter()
            .find(|f| f.id.as_str() == F_LOCKFILE_MISSING_NON_CARGO)
    }

    fn assert_generic_risk(&self, present: bool, level: &str) {
        let risk = &self.profile["health"]["dependencyRisk"];
        assert_eq!(risk["lockfilePresent"], present);
        assert_eq!(risk["riskLevel"], level);
    }
}

fn scan(files: &[(&str, &str)]) -> Observation {
    let dir = tempfile::tempdir().unwrap();
    for (rel, body) in files {
        let path = dir.path().join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    }
    let result = ScanService::new().run(dir.path(), true, 100).unwrap();
    let profile: Value =
        serde_json::from_slice(&fs::read(result.pack_dir.join("project-profile.json")).unwrap())
            .unwrap();
    let summary =
        SummaryService::summarize(&result.pack_dir, Some(dir.path()), SummaryMemoryTier::Skip)
            .unwrap();
    let observation = Observation {
        profile,
        findings: summary.evidence_findings,
    };
    let persisted_missing = observation.profile["health"]["evidenceFindings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["id"] == F_LOCKFILE_MISSING_NON_CARGO);
    assert_eq!(persisted_missing, observation.missing().is_some());
    observation
}

fn python(manifest: &str, extra: &[(&str, &str)]) -> Observation {
    let mut files = vec![
        ("pyproject.toml", manifest),
        ("tool/__init__.py", ""),
        ("tool/cli.py", "def main():\n    return 0\n"),
    ];
    files.extend_from_slice(extra);
    scan(&files)
}

#[test]
fn poetry_cli_lockfile_matrix_preserves_generic_risk() {
    let cases: &[(&[&str], bool, bool, &str)] = &[
        (&[], true, false, "medium"),
        (&["package-lock.json"], true, true, "low"),
        (&["uv.lock"], true, true, "low"),
        (&["poetry.lock"], false, true, "low"),
        (
            &["poetry.lock", "package-lock.json", "uv.lock"],
            false,
            true,
            "low",
        ),
    ];
    let mut mismatches = Vec::new();
    for (locks, missing, generic_present, risk_level) in cases {
        let extra: Vec<_> = locks.iter().map(|name| (*name, "# fixture\n")).collect();
        let observation = python(POETRY_CLI, &extra);
        assert_eq!(observation.profile["buildSystem"]["name"], "Python");
        assert_eq!(observation.profile["buildSystem"]["details"], "poetry");
        assert_eq!(observation.profile["projectType"], "CLI");
        observation.assert_generic_risk(*generic_present, risk_level);
        if observation.missing().is_some() != *missing {
            mismatches.push(*locks);
        }
        if let Some(finding) = observation.missing() {
            assert!(finding.inference.statement.contains("poetry.lock"));
        }
    }
    assert!(
        mismatches.is_empty(),
        "wrong missing advice for {mismatches:?}"
    );
}

#[test]
fn matching_absence_is_attributed_separately_from_generic_presence() {
    let observation = python(POETRY_CLI, &[("package-lock.json", "{}\n")]);
    observation.assert_generic_risk(true, "low");
    let finding = observation.missing().expect("poetry.lock is still missing");
    let value = serde_json::to_value(finding).unwrap();
    let judgment = value["evidence"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item.get("observedMetric").is_some())
        .unwrap();
    assert_eq!(judgment["observedValue"]["lockfilePresent"], true);
    assert_eq!(judgment["observedValue"]["matchingLockfilePresent"], false);
    assert_eq!(
        judgment["observedValue"]["expectedLockfiles"],
        serde_json::json!(["poetry.lock"])
    );
}

#[test]
fn unidentified_python_tool_with_uv_lock_keeps_generic_signal_and_no_advice() {
    let observation = python(PY_CLI, &[("uv.lock", "version = 1\n")]);
    assert!(observation.profile["buildSystem"]["details"].is_null());
    observation.assert_generic_risk(true, "low");
    assert!(observation.missing().is_none());
}

#[test]
fn plain_pip_and_maven_keep_no_lockfile_advice() {
    let pip = python(PY_CLI, &[("requirements.txt", "click\n")]);
    pip.assert_generic_risk(false, "low");
    assert!(pip.missing().is_none());
    let maven = scan(&[(
        "pom.xml",
        "<project><artifactId>tool</artifactId></project>\n",
    )]);
    maven.assert_generic_risk(false, "low");
    assert!(maven.missing().is_none());
}

#[test]
fn poetry_library_keeps_its_exemption() {
    let observation = python("[project]\nname = \"lib\"\n\n[tool.poetry]\n", &[]);
    assert_eq!(observation.profile["projectType"], "LIBRARY");
    assert!(observation.missing().is_none());
}

#[test]
fn node_supported_lockfiles_remain_interchangeable() {
    for lock in ["package-lock.json", "yarn.lock", "pnpm-lock.yaml"] {
        let observation = scan(&[
            ("package.json", r#"{"name":"tool","bin":{"tool":"cli.js"}}"#),
            ("cli.js", "console.log('tool');\n"),
            (lock, "# fixture\n"),
        ]);
        observation.assert_generic_risk(true, "low");
        assert!(observation.missing().is_none(), "{lock}");
    }
}

#[test]
fn cargo_keeps_its_specialized_missing_lockfile_finding() {
    let observation = scan(&[
        (
            "Cargo.toml",
            "[package]\nname = \"tool\"\nversion = \"0.1.0\"\n",
        ),
        ("src/main.rs", "fn main() {}\n"),
        ("package-lock.json", "{}\n"),
    ]);
    observation.assert_generic_risk(true, "low");
    assert!(observation.missing().is_none());
    let cargo = observation
        .findings
        .iter()
        .find(|f| f.id.as_str() == F_CARGO_LOCK_STATE)
        .expect("Cargo has its own lock-state finding");
    assert!(cargo.title.contains("absent"));
}

#[test]
fn other_recognized_python_tools_reject_foreign_locks() {
    for (tool, own) in [
        ("uv", "uv.lock"),
        ("pdm", "pdm.lock"),
        ("pipenv", "Pipfile.lock"),
    ] {
        let manifest = if tool == "pipenv" {
            PY_CLI.to_string()
        } else {
            format!("{PY_CLI}\n[tool.{tool}]\n")
        };
        let mut extra = vec![("package-lock.json", "{}\n")];
        if tool == "pipenv" {
            extra.push(("Pipfile", "[packages]\nclick = \"*\"\n"));
        }
        let observation = python(&manifest, &extra);
        observation.assert_generic_risk(true, "low");
        let finding = observation.missing().expect("the tool's lock is missing");
        assert!(finding.inference.statement.contains(own));
    }
}

#[test]
fn node_and_go_do_not_accept_python_locks() {
    for files in [
        vec![
            ("package.json", r#"{"name":"tool","bin":{"tool":"cli.js"}}"#),
            ("cli.js", "console.log('tool');\n"),
            ("poetry.lock", "# fixture\n"),
        ],
        vec![
            ("go.mod", "module example.com/tool\n\ngo 1.22\n"),
            ("main.go", "package main\nfunc main() {}\n"),
            ("poetry.lock", "# fixture\n"),
        ],
    ] {
        let observation = scan(&files);
        observation.assert_generic_risk(true, "low");
        assert!(observation.missing().is_some());
    }
}

#[test]
fn directory_or_nested_lockfile_cannot_satisfy_the_primary_root() {
    for path in ["poetry.lock/README.txt", "frontend/poetry.lock"] {
        let observation = python(POETRY_CLI, &[(path, "# not a root lockfile\n")]);
        observation.assert_generic_risk(false, "medium");
        assert!(observation.missing().is_some(), "{path}");
    }
}

#[test]
fn excluded_lockfiles_keep_inventory_semantics_but_must_match_the_tool() {
    for (lock, missing) in [("poetry.lock", false), ("package-lock.json", true)] {
        let ignore = format!("/{lock}\n");
        let observation = python(
            POETRY_CLI,
            &[(".gitignore", &ignore), (lock, "# fixture\n")],
        );
        observation.assert_generic_risk(true, "low");
        assert_eq!(observation.missing().is_some(), missing, "{lock}");
    }
}
