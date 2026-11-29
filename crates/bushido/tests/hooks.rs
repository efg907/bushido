//! The hooks as Claude Code runs them: JSON on stdin, a decision on stdout, an exit code.

use std::error::Error;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

type Test = Result<(), Box<dyn Error>>;

fn run(hook: &str, project: &Path, stdin: &Value) -> Result<Output, Box<dyn Error>> {
    run_with_path(
        hook,
        project,
        stdin,
        &std::env::var_os("PATH").unwrap_or_default(),
    )
}

fn run_with_path(
    hook: &str,
    project: &Path,
    stdin: &Value,
    path: &std::ffi::OsStr,
) -> Result<Output, Box<dyn Error>> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_bushido"))
        .args(["hook", hook])
        .env("CLAUDE_PROJECT_DIR", project)
        .env("PATH", path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .ok_or("stdin is piped")?
        .write_all(stdin.to_string().as_bytes())?;
    Ok(child.wait_with_output()?)
}

fn project() -> Result<tempfile::TempDir, Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    for file in ["tests/a.rs", "src/lib.rs", "benches/x.rs"] {
        let path = dir.path().join(file);
        std::fs::create_dir_all(path.parent().ok_or("a file has a parent")?)?;
        std::fs::write(path, "")?;
    }
    Ok(dir)
}

fn edit(project: &Path, relative: &str) -> Value {
    json!({ "tool_input": { "file_path": project.join(relative) } })
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn guard_oracle_asks_about_an_existing_test_with_the_documented_shape() -> Test {
    let dir = project()?;
    let out = run("guard-oracle", dir.path(), &edit(dir.path(), "tests/a.rs"))?;
    assert_eq!(out.status.code(), Some(0));
    let json: Value = serde_json::from_slice(&out.stdout)?;
    assert_eq!(json["hookSpecificOutput"]["hookEventName"], "PreToolUse");
    assert_eq!(json["hookSpecificOutput"]["permissionDecision"], "ask");
    Ok(())
}

#[test]
fn guard_oracle_stays_silent_for_source_and_for_a_new_test() -> Test {
    let dir = project()?;
    for relative in ["src/lib.rs", "tests/brand-new.rs"] {
        let out = run("guard-oracle", dir.path(), &edit(dir.path(), relative))?;
        assert_eq!(
            (out.status.code(), out.stdout.as_slice()),
            (Some(0), b"".as_slice()),
            "{relative}"
        );
    }
    Ok(())
}

#[test]
fn guard_oracle_reads_project_patterns() -> Test {
    let dir = project()?;
    std::fs::create_dir_all(dir.path().join(".claude"))?;
    std::fs::write(
        dir.path().join(".claude/oracle-paths"),
        "# project oracle\n\n(^|/)benches/\n",
    )?;
    let out = run(
        "guard-oracle",
        dir.path(),
        &edit(dir.path(), "benches/x.rs"),
    )?;
    assert!(String::from_utf8(out.stdout)?.contains("\"ask\""));
    Ok(())
}

#[test]
fn guard_oracle_fails_closed_on_a_broken_pattern_file() -> Test {
    let dir = project()?;
    std::fs::create_dir_all(dir.path().join(".claude"))?;
    std::fs::write(dir.path().join(".claude/oracle-paths"), "(unclosed\n")?;
    let out = run("guard-oracle", dir.path(), &edit(dir.path(), "tests/a.rs"))?;
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("line 1 of .claude/oracle-paths"));
    Ok(())
}

#[test]
fn guard_oracle_fails_closed_when_the_pattern_file_cannot_be_read() -> Test {
    let dir = project()?;
    std::fs::create_dir_all(dir.path().join(".claude/oracle-paths"))?;
    let out = run("guard-oracle", dir.path(), &edit(dir.path(), "tests/a.rs"))?;
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("could not read"));
    Ok(())
}

#[test]
fn guard_bash_blocks_with_the_reason_on_stderr() -> Test {
    let dir = project()?;
    let out = run(
        "guard-bash",
        dir.path(),
        &json!({ "tool_input": { "command": "git push -f" } }),
    )?;
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("Blocked: Force push."));
    Ok(())
}

#[test]
fn guard_bash_allows_a_commit_that_only_mentions_the_flag() -> Test {
    let dir = project()?;
    let command = "git commit -m \"never --no-verify\"";
    let out = run(
        "guard-bash",
        dir.path(),
        &json!({ "tool_input": { "command": command } }),
    )?;
    assert_eq!(out.status.code(), Some(0));
    Ok(())
}

#[test]
fn every_guard_fails_closed_on_input_it_cannot_parse() -> Test {
    let dir = project()?;
    for hook in ["guard-bash", "guard-oracle"] {
        let out = run(hook, dir.path(), &json!("not an object"))?;
        assert_eq!(out.status.code(), Some(2), "{hook}");
        assert!(
            stderr(&out).contains("Claude Code changed the hook protocol"),
            "{hook}"
        );
    }
    Ok(())
}

fn git(project: &Path, args: &[&str]) -> Test {
    let status = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .current_dir(project)
        .stdout(Stdio::null())
        .status()?;
    assert!(status.success(), "git {args:?}");
    Ok(())
}

/// A committed project whose `justfile` records every recipe that runs in `ran/`.
fn gated_project(fix_exit: i32, check_exit: i32) -> Result<tempfile::TempDir, Box<dyn Error>> {
    let dir = project()?;
    std::fs::write(
        dir.path().join("justfile"),
        format!(
            "fix *files:\n    @mkdir -p ran && touch ran/fix\n    @echo FIX-OUTPUT >&2; exit {fix_exit}\n\n\
             check:\n    @mkdir -p ran && touch ran/check\n    @echo CHECK-OUTPUT; exit {check_exit}\n"
        ),
    )?;
    std::fs::write(dir.path().join(".gitignore"), "ran/\n")?;
    git(dir.path(), &["init", "-q"])?;
    git(dir.path(), &["add", "-A"])?;
    git(dir.path(), &["commit", "-q", "-m", "x"])?;
    Ok(dir)
}

fn ran(project: &Path, recipe: &str) -> bool {
    project.join("ran").join(recipe).exists()
}

#[test]
fn post_edit_returns_a_failing_fix_to_claude() -> Test {
    let dir = gated_project(1, 0)?;
    let out = run("post-edit", dir.path(), &edit(dir.path(), "src/lib.rs"))?;
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("just fix"));
    assert!(stderr(&out).contains("FIX-OUTPUT"));
    Ok(())
}

#[test]
fn post_edit_is_silent_when_fix_succeeds() -> Test {
    let dir = gated_project(0, 0)?;
    let out = run("post-edit", dir.path(), &edit(dir.path(), "src/lib.rs"))?;
    assert_eq!(
        (out.status.code(), out.stderr.as_slice()),
        (Some(0), b"".as_slice())
    );
    assert!(ran(dir.path(), "fix"));
    Ok(())
}

#[test]
fn post_edit_leaves_a_file_outside_the_project_alone() -> Test {
    let dir = gated_project(1, 0)?;
    let elsewhere = project()?;
    let out = run(
        "post-edit",
        dir.path(),
        &edit(elsewhere.path(), "src/lib.rs"),
    )?;
    assert_eq!(out.status.code(), Some(0));
    assert!(!ran(dir.path(), "fix"));
    Ok(())
}

#[test]
fn post_edit_does_nothing_without_a_fix_recipe() -> Test {
    let dir = project()?;
    std::fs::write(dir.path().join("justfile"), "check:\n    @true\n")?;
    let out = run("post-edit", dir.path(), &edit(dir.path(), "src/lib.rs"))?;
    assert_eq!(out.status.code(), Some(0));
    Ok(())
}

fn stop(project: &Path, active: bool) -> Result<Output, Box<dyn Error>> {
    run("stop-gate", project, &json!({ "stop_hook_active": active }))
}

#[test]
fn stop_gate_keeps_claude_working_when_check_fails_on_a_dirty_tree() -> Test {
    let dir = gated_project(0, 1)?;
    std::fs::write(dir.path().join("src/lib.rs"), "changed")?;
    let out = stop(dir.path(), false)?;
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("The change is not done"));
    assert!(stderr(&out).contains("CHECK-OUTPUT"));
    Ok(())
}

#[test]
fn stop_gate_passes_when_check_passes() -> Test {
    let dir = gated_project(0, 0)?;
    std::fs::write(dir.path().join("src/lib.rs"), "changed")?;
    assert_eq!(stop(dir.path(), false)?.status.code(), Some(0));
    assert!(ran(dir.path(), "check"));
    Ok(())
}

#[test]
fn stop_gate_skips_a_clean_tree_and_a_reentry() -> Test {
    let dir = gated_project(0, 1)?;
    assert_eq!(stop(dir.path(), false)?.status.code(), Some(0));
    std::fs::write(dir.path().join("src/lib.rs"), "changed")?;
    assert_eq!(stop(dir.path(), true)?.status.code(), Some(0));
    assert!(!ran(dir.path(), "check"));
    Ok(())
}

#[test]
fn reinject_prints_the_precedence_and_the_invariants() -> Test {
    let dir = project()?;
    let bare = run("reinject", dir.path(), &json!({}))?;
    assert!(String::from_utf8(bare.stdout)?.starts_with("Bushido precedence:"));
    std::fs::create_dir_all(dir.path().join(".claude"))?;
    std::fs::write(
        dir.path().join(".claude/invariants.md"),
        "- core performs no I/O\n",
    )?;
    let with = run("reinject", dir.path(), &json!({}))?;
    assert!(String::from_utf8(with.stdout)?.ends_with("- core performs no I/O\n"));
    Ok(())
}

#[test]
fn reinject_fails_loudly_when_the_invariants_cannot_be_read() -> Test {
    let dir = project()?;
    std::fs::create_dir_all(dir.path().join(".claude/invariants.md"))?;
    let out = run("reinject", dir.path(), &json!({}))?;
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("could not read"));
    Ok(())
}

#[test]
fn a_machine_without_just_has_no_contract_and_a_broken_just_is_an_error() -> Test {
    let dir = project()?;
    let call = edit(dir.path(), "src/lib.rs");
    let empty = tempfile::tempdir()?;
    let out = run_with_path("post-edit", dir.path(), &call, empty.path().as_os_str())?;
    assert_eq!(out.status.code(), Some(0));

    std::fs::write(empty.path().join("just"), "not executable")?;
    let out = run_with_path("post-edit", dir.path(), &call, empty.path().as_os_str())?;
    assert_eq!(out.status.code(), Some(2));
    assert!(stderr(&out).contains("could not run `just --summary`"));
    Ok(())
}

#[test]
fn a_project_with_a_justfile_on_a_machine_without_just_is_told_how_to_install_it() -> Test {
    let empty = tempfile::tempdir()?;
    for justfile in ["justfile", "Justfile", ".justfile"] {
        let dir = project()?;
        std::fs::write(dir.path().join(justfile), "check:\n    @true\n")?;
        let out = run_with_path(
            "post-edit",
            dir.path(),
            &edit(dir.path(), "src/lib.rs"),
            empty.path().as_os_str(),
        )?;
        assert_eq!(out.status.code(), Some(2), "{justfile}: {}", stderr(&out));
        assert!(
            stderr(&out).contains("`just` is not installed"),
            "{}",
            stderr(&out)
        );
        assert!(stderr(&out).contains("bushido update"), "{}", stderr(&out));
        let out = run_with_path(
            "stop-gate",
            dir.path(),
            &json!({}),
            empty.path().as_os_str(),
        )?;
        assert_eq!(out.status.code(), Some(2), "{justfile}: {}", stderr(&out));
    }
    Ok(())
}
