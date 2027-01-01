use repolens_core::storage::RepoStoragePaths;
use serde_json::Value;
use std::process::Command;

fn bootstrap_contract_path() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../bootstrap.yaml")
        .canonicalize()
        .unwrap()
}

fn init_bootstrap_repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    Command::new("git")
        .args(["init"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    Command::new("git")
        .args(["config", "user.email", "bootstrap@test.invalid"])
        .current_dir(dir.path())
        .output()
        .unwrap();
    Command::new("git")
        .args(["config", "user.name", "Bootstrap Test"])
        .current_dir(dir.path())
        .output()
        .unwrap();

    std::fs::create_dir_all(dir.path().join("docs")).unwrap();
    std::fs::write(dir.path().join("docs/runtime.md"), "seed\n").unwrap();
    std::fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"bootstrap-fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    std::fs::create_dir_all(dir.path().join("src")).unwrap();
    std::fs::write(dir.path().join("src/lib.rs"), "pub fn fixture() {}\n").unwrap();
    std::fs::write(
        dir.path().join("bootstrap.yaml"),
        std::fs::read(bootstrap_contract_path()).unwrap(),
    )
    .unwrap();

    Command::new("git")
        .args(["add", "."])
        .current_dir(dir.path())
        .output()
        .unwrap();
    Command::new("git")
        .args(["commit", "-m", "seed"])
        .current_dir(dir.path())
        .output()
        .unwrap();

    dir
}

fn repolens_bin() -> &'static str {
    env!("CARGO_BIN_EXE_repolens")
}

fn assert_json_error(output: &std::process::Output, expected: &str) {
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let value: Value = serde_json::from_slice(&output.stderr).unwrap();
    assert_eq!(value.as_object().unwrap().len(), 1);
    assert!(
        value["error"].as_str().unwrap().contains(expected),
        "{value}"
    );
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod terminal {
    use super::*;
    use rustix::fs::{fcntl_setfl, open, Mode, OFlags};
    use rustix::pty::{grantpt, openpt, ptsname, unlockpt, OpenptFlags};
    use std::fs::File;
    use std::io::Read;
    use std::process::Output;

    fn pty() -> (File, File) {
        let reader = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
        grantpt(&reader).unwrap();
        unlockpt(&reader).unwrap();
        let path = ptsname(&reader, Vec::new()).unwrap();
        let flags = OFlags::WRONLY | OFlags::NOCTTY | OFlags::CLOEXEC;
        let writer = open(path, flags, Mode::empty()).unwrap();
        (reader.into(), writer.into())
    }

    fn tty_stderr(args: &[&str], ci: bool) -> Output {
        let (mut reader, writer) = pty();
        let mut cmd = Command::new(repolens_bin());
        cmd.arg("bootstrap")
            .args(args)
            .env_remove("CI")
            .env("NO_COLOR", "1");
        if ci {
            cmd.env("CI", "true");
        }
        let mut out = cmd.stderr(writer).output().unwrap();
        // macOS discards buffered output when the last writer closes.
        // Keep cmd alive and drain the PTY after the child exits.
        fcntl_setfl(&reader, OFlags::NONBLOCK).unwrap();
        if let Err(e) = reader.read_to_end(&mut out.stderr) {
            assert_eq!(e.kind(), std::io::ErrorKind::WouldBlock);
        }
        out
    }

    #[test]
    fn parse_errors_keep_usage_on_separate_lines_with_piped_stdout() {
        let out = tty_stderr(&["finish"], false);
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        let text = String::from_utf8(out.stderr).unwrap();
        assert!(text.lines().any(|s| s.trim() == "--root <ROOT>"), "{text}");
        assert!(
            text.lines()
                .any(|s| s.starts_with("Usage: repolens bootstrap finish")),
            "{text}"
        );
        assert!(!text.contains("\\n"), "{text}");
    }

    #[test]
    fn long_usage_and_runtime_paths_fit_the_terminal() {
        let path = format!("missing/{}tail", "文…".repeat(30));
        for args in [&["start"][..], &["finish", "--root", &path]] {
            let out = tty_stderr(args, false);
            assert_eq!(out.status.code(), Some(1));
            let text = String::from_utf8(out.stderr).unwrap();
            for line in text.lines() {
                let width = unicode_width::UnicodeWidthStr::width(line) + line.matches('…').count();
                assert!(width <= 80, "{width} columns: {line}");
            }
            if args[0] == "start" {
                assert!(text.contains("Usage: repolens bootstrap start"));
                assert!(text.contains("--intended-path <INTENDED_PATHS>"));
            } else {
                assert!(
                    text.lines()
                        .map(str::trim_start)
                        .collect::<String>()
                        .contains(&path),
                    "{text}"
                );
            }
        }
    }

    #[test]
    fn runtime_errors_show_the_cause_without_terminal_controls() {
        let out = tty_stderr(&["abort", "--root", "/missing/\x1b[2Jbad\rpath"], false);
        assert_eq!(out.status.code(), Some(1));
        assert!(out.stdout.is_empty());
        let text = String::from_utf8(out.stderr).unwrap().replace("\r\n", "\n");
        assert!(
            text.lines()
                .skip(1)
                .any(|s| s.contains("Cannot resolve --root")),
            "{text}"
        );
        assert!(!text.contains(['\x1b', '\r']), "{text}");
    }

    #[test]
    fn ci_keeps_json_even_with_a_terminal_on_stderr() {
        let parse = tty_stderr(&["finish"], true);
        assert_json_error(&parse, "\n  --root");
        let runtime = tty_stderr(&["abort", "--root", "/missing/\x1b[2Jbad\rpath"], true);
        assert_json_error(&runtime, "\x1b[2Jbad\rpath");
    }

    #[test]
    fn a_terminal_on_stdout_alone_keeps_json_on_stderr() {
        let (_reader, writer) = pty();
        let out = Command::new(repolens_bin())
            .args(["bootstrap", "start"])
            .env_remove("CI")
            .stdout(writer)
            .output()
            .unwrap();
        assert_json_error(&out, "--root");
    }

    #[test]
    fn help_stays_on_stdout() {
        let out = tty_stderr(&["finish", "--help"], false);
        assert!(out.status.success());
        assert!(out.stderr.is_empty());
        assert!(String::from_utf8(out.stdout)
            .unwrap()
            .contains("Usage: repolens bootstrap finish"));
    }
}

#[test]
fn bootstrap_start_emits_json() {
    let repo = init_bootstrap_repo();
    let output = Command::new(repolens_bin())
        .args([
            "bootstrap",
            "start",
            "--root",
            repo.path().to_str().unwrap(),
            "--task-type",
            "docs_only",
            "--goal",
            "Update docs",
            "--intended-path",
            "docs/**",
        ])
        .output()
        .unwrap();

    assert!(output.status.success());
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(value["runId"].as_str().is_some());
    assert_eq!(value["boundedPaths"][0], "docs/**");
}

#[test]
fn bootstrap_start_failure_emits_json() {
    let output = Command::new(repolens_bin())
        .args([
            "bootstrap",
            "start",
            "--root",
            "/definitely-not-a-real-bootstrap-repo",
            "--task-type",
            "docs_only",
            "--goal",
            "Update docs",
            "--intended-path",
            "docs/**",
        ])
        .output()
        .unwrap();

    assert_json_error(&output, "Cannot resolve --root");
}

#[test]
fn bootstrap_start_parse_failure_emits_json() {
    let output = Command::new(repolens_bin())
        .args(["bootstrap", "start", "--root", "/tmp"])
        .output()
        .unwrap();

    assert_json_error(&output, "required arguments");
}

#[test]
fn bootstrap_finish_uses_current_when_run_is_omitted() {
    let repo = init_bootstrap_repo();

    let start = Command::new(repolens_bin())
        .args([
            "bootstrap",
            "start",
            "--root",
            repo.path().to_str().unwrap(),
            "--task-type",
            "docs_only",
            "--goal",
            "Update docs",
            "--intended-path",
            "docs/**",
        ])
        .output()
        .unwrap();
    assert!(start.status.success());
    let start_value: Value = serde_json::from_slice(&start.stdout).unwrap();
    let run_id = start_value["runId"].as_str().unwrap().to_string();

    std::fs::write(repo.path().join("docs/runtime.md"), "updated\n").unwrap();

    let finish = Command::new(repolens_bin())
        .args([
            "bootstrap",
            "finish",
            "--root",
            repo.path().to_str().unwrap(),
        ])
        .output()
        .unwrap();

    assert!(finish.status.success());
    let value: Value = serde_json::from_slice(&finish.stdout).unwrap();
    assert_eq!(value["status"], "succeeded");
    assert_eq!(value["runId"], run_id);
}

#[test]
fn bootstrap_finish_requires_current_when_run_is_omitted() {
    let repo = init_bootstrap_repo();
    let start = Command::new(repolens_bin())
        .args([
            "bootstrap",
            "start",
            "--root",
            repo.path().to_str().unwrap(),
            "--task-type",
            "docs_only",
            "--goal",
            "Update docs",
            "--intended-path",
            "docs/**",
        ])
        .output()
        .unwrap();
    assert!(start.status.success());

    std::fs::write(repo.path().join("docs/runtime.md"), "updated\n").unwrap();
    std::fs::remove_file(RepoStoragePaths::bootstrap_current_path(repo.path())).unwrap();

    let finish = Command::new(repolens_bin())
        .args([
            "bootstrap",
            "finish",
            "--root",
            repo.path().to_str().unwrap(),
        ])
        .output()
        .unwrap();

    assert_json_error(&finish, "CURRENT");
}

#[test]
fn bootstrap_abort_requires_current_when_run_is_omitted() {
    let repo = init_bootstrap_repo();
    let start = Command::new(repolens_bin())
        .args([
            "bootstrap",
            "start",
            "--root",
            repo.path().to_str().unwrap(),
            "--task-type",
            "docs_only",
            "--goal",
            "Update docs",
            "--intended-path",
            "docs/**",
        ])
        .output()
        .unwrap();
    assert!(start.status.success());

    std::fs::write(
        RepoStoragePaths::bootstrap_current_path(repo.path()),
        "not-a-runtime-run-id\n",
    )
    .unwrap();

    let abort = Command::new(repolens_bin())
        .args([
            "bootstrap",
            "abort",
            "--root",
            repo.path().to_str().unwrap(),
        ])
        .output()
        .unwrap();

    assert_json_error(&abort, "CURRENT");
}
