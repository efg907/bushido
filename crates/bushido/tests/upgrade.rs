//! `bushido update`'s upgrade step (ADR 0018), against a fake Cargo named by `$CARGO` and a copy
//! of the binary in a throwaway directory. Nothing reaches the network or the real `~/.claude`.
#![cfg(unix)]

use std::error::Error;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::{Mutex, MutexGuard, PoisonError};

type Test = Result<(), Box<dyn Error>>;

/// These tests write executables and then run them. Under a threaded runner such as
/// `cargo test`, a child that another thread is starting holds each file open for writing until
/// it execs, and Linux then refuses to run the file ("Text file busy"). One machine at a time
/// keeps every write and run in this process apart.
static SERIAL: Mutex<()> = Mutex::new(());

struct Machine {
    root: tempfile::TempDir,
    bushido: PathBuf,
    cargo: PathBuf,
    _serial: MutexGuard<'static, ()>,
}

impl Machine {
    fn home(&self) -> PathBuf {
        self.root.path().join("home")
    }

    /// What the fake Cargo was asked, or `None` if it never ran.
    fn cargo_log(&self) -> Option<String> {
        std::fs::read_to_string(self.root.path().join("cargo.log")).ok()
    }

    fn run(&self, bushido: &Path, args: &[&str]) -> Result<Output, Box<dyn Error>> {
        Ok(std::process::Command::new(bushido)
            .args(args)
            .env("HOME", self.home())
            .env("CARGO", &self.cargo)
            .env("CARGO_INSTALL_ROOT", self.root.path())
            .current_dir(self.root.path())
            .output()?)
    }

    fn update(&self, args: &[&str]) -> Result<Output, Box<dyn Error>> {
        let mut all = vec!["update"];
        all.extend(args);
        self.run(&self.bushido, &all)
    }
}

fn script(path: &Path, body: &str) -> Test {
    std::fs::write(path, format!("#!/bin/sh\n{body}\n"))?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    Ok(())
}

/// A machine with bushido copied into Cargo's install directory, `<root>/bin`, and a Cargo that
/// logs its arguments, then runs `then`.
fn machine(then: &str) -> Result<Machine, Box<dyn Error>> {
    let serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let root = tempfile::tempdir()?;
    let bin = root.path().join("bin");
    std::fs::create_dir_all(&bin)?;
    let bushido = bin.join("bushido");
    std::fs::copy(env!("CARGO_BIN_EXE_bushido"), &bushido)?;
    let cargo = root.path().join("cargo");
    let log = root.path().join("cargo.log");
    script(
        &cargo,
        &format!("echo \"$@\" >> '{}'\n{then}", log.display()),
    )?;
    Ok(Machine {
        root,
        bushido,
        cargo,
        _serial: serial,
    })
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn when_cargo_has_nothing_newer_this_binary_updates_the_layers() -> Test {
    let m = machine("exit 0")?;
    let output = m.update(&["--user"])?;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(m.cargo_log().as_deref(), Some("install bushido --locked\n"));
    assert!(m.home().join(".claude/settings.json").is_file());
    Ok(())
}

/// Makes the fake Cargo replace bushido with a script that answers `--version` with
/// `version` and otherwise records its arguments in `handed.log` and exits with `code`.
///
/// Like Cargo, it writes the new binary beside the old one and renames it into place: Linux
/// refuses to write over a running executable ("Text file busy") but allows a rename over it.
fn cargo_installs(m: &Machine, version: &str, code: u8) -> Result<PathBuf, Box<dyn Error>> {
    let handed = m.root.path().join("handed.log");
    let replacement = format!(
        "if [ \"$1\" = --version ]; then echo '{version}'; else echo \"$@\" > '{}'; exit {code}; fi",
        handed.display()
    );
    let staged = m.bushido.with_file_name("bushido.staged");
    script(
        &m.cargo,
        &format!(
            "echo \"$@\" >> '{log}'\ncat > '{staged}' <<'NEWER'\n#!/bin/sh\n{replacement}\nNEWER\nchmod 755 '{staged}'\nmv -f '{staged}' '{bushido}'",
            log = m.root.path().join("cargo.log").display(),
            staged = staged.display(),
            bushido = m.bushido.display()
        ),
    )?;
    Ok(handed)
}

#[test]
fn a_newer_binary_from_cargo_updates_the_layers_with_the_same_scope() -> Test {
    let m = machine("")?;
    let handed = cargo_installs(&m, "bushido 9.9.9", 0)?;
    let output = m.update(&["--user", "--with-sandbox"])?;
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("bushido 9.9.9 installed"),
        "{}",
        stdout(&output)
    );
    assert_eq!(
        std::fs::read_to_string(&handed)?,
        "update --no-upgrade --with-sandbox --user\n"
    );
    assert!(
        !m.home().join(".claude").exists(),
        "the old binary leaves the layers to the new one"
    );
    Ok(())
}

#[test]
fn an_update_of_everything_hands_on_no_scope_and_the_new_binary_exit_status() -> Test {
    let m = machine("")?;
    let handed = cargo_installs(&m, "bushido 9.9.9", 3)?;
    let output = m.update(&[])?;
    assert_eq!(output.status.code(), Some(3));
    assert_eq!(std::fs::read_to_string(&handed)?, "update --no-upgrade\n");
    Ok(())
}

#[test]
fn an_older_binary_from_cargo_is_refused_and_never_run() -> Test {
    let m = machine("")?;
    let handed = cargo_installs(&m, "bushido 0.0.1", 0)?;
    let output = m.update(&[])?;
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("installed bushido 0.0.1, older than"),
        "{}",
        stderr(&output)
    );
    assert!(!handed.exists(), "the older binary writes nothing");
    assert!(!m.home().join(".claude").exists());
    Ok(())
}

#[test]
fn a_binary_that_reports_no_version_is_an_error_with_a_fix() -> Test {
    let m = machine("")?;
    cargo_installs(&m, "nonsense", 0)?;
    let output = m.update(&[])?;
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("not a bushido version"),
        "{}",
        stderr(&output)
    );
    assert!(stderr(&output).contains("--force"), "{}", stderr(&output));
    Ok(())
}

#[test]
fn a_missing_cargo_names_the_way_round_it() -> Test {
    let m = machine("exit 0")?;
    std::fs::remove_file(&m.cargo)?;
    let output = m.update(&[])?;
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("https://rustup.rs"),
        "{}",
        stderr(&output)
    );
    assert!(
        stderr(&output).contains("--no-upgrade"),
        "{}",
        stderr(&output)
    );
    Ok(())
}

#[test]
fn a_failing_cargo_stops_the_update_and_names_the_way_round_it() -> Test {
    let m = machine("exit 3")?;
    let output = m.update(&[])?;
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("--no-upgrade"),
        "{}",
        stderr(&output)
    );
    assert!(!m.home().join(".claude").exists());
    Ok(())
}

#[test]
fn a_dry_run_no_upgrade_or_project_update_never_runs_cargo() -> Test {
    let m = machine("exit 0")?;
    let dry = m.update(&["--dry-run"])?;
    assert!(dry.status.success(), "{}", stderr(&dry));
    assert!(
        stdout(&dry).contains("would run `cargo install bushido --locked`"),
        "{}",
        stdout(&dry)
    );
    assert!(
        !m.home().join(".claude").exists(),
        "a dry run writes nothing"
    );
    assert!(m.update(&["--no-upgrade", "--user"])?.status.success());
    let project = m.update(&["--project", "nowhere"])?;
    assert!(!project.status.success());
    assert!(
        stderr(&project).contains("no bushido project is named `nowhere`"),
        "{}",
        stderr(&project)
    );
    assert_eq!(m.cargo_log(), None);
    Ok(())
}

#[test]
fn a_binary_outside_cargos_install_directory_skips_the_upgrade() -> Test {
    let m = machine("exit 0")?;
    let output = m.run(
        Path::new(env!("CARGO_BIN_EXE_bushido")),
        &["update", "--user"],
    )?;
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("is not in Cargo's install directory"),
        "{}",
        stdout(&output)
    );
    assert!(
        m.home().join(".claude/settings.json").is_file(),
        "the layers still update"
    );
    assert_eq!(m.cargo_log(), None);
    Ok(())
}
