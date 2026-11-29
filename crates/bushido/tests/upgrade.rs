//! `bushido update`'s upgrade step (ADR 0018), against a fake Cargo named by `$CARGO` and a copy
//! of the binary in a throwaway directory. Nothing reaches the network or the real `~/.claude`.
#![cfg(unix)]

use std::error::Error;
use std::ffi::OsString;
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
    /// Where `just` and `prek` are installed some other way, as by Homebrew.
    tools: PathBuf,
    /// The `PATH` bushido runs with: `tools`, then Cargo's install directory, and nothing else.
    path: OsString,
    _serial: MutexGuard<'static, ()>,
}

impl Machine {
    fn home(&self) -> PathBuf {
        self.root.path().join("home")
    }

    /// Cargo's install directory.
    fn bin(&self) -> PathBuf {
        self.root.path().join("bin")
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
            .env("PATH", &self.path)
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

/// A fake `just` or `prek` that reports `version`, and lists recipes as `just --summary` does.
fn tool(path: &Path, name: &str, version: &str) -> Test {
    script(
        path,
        &format!(
            "case \"$1\" in --version) echo '{name} {version}';; --summary) echo 'check fix test';; esac"
        ),
    )
}

/// A machine with bushido copied into Cargo's install directory, `<root>/bin`; tested `just`
/// and `prek` installed some other way; and a Cargo that logs its arguments, installs a newer
/// `just` or `prek` when asked for one, then runs `then`.
fn machine(then: &str) -> Result<Machine, Box<dyn Error>> {
    let serial = SERIAL.lock().unwrap_or_else(PoisonError::into_inner);
    let root = tempfile::tempdir()?;
    let bin = root.path().join("bin");
    let tools = root.path().join("tools");
    let stock = root.path().join("crates-io");
    for dir in [&bin, &tools, &stock] {
        std::fs::create_dir_all(dir)?;
    }
    let bushido = bin.join("bushido");
    std::fs::copy(env!("CARGO_BIN_EXE_bushido"), &bushido)?;
    tool(&tools.join("just"), "just", "1.59.0")?;
    tool(&tools.join("prek"), "prek", "0.5.12")?;
    tool(&stock.join("just"), "just", "9.0.0")?;
    tool(&stock.join("prek"), "prek", "9.0.0")?;
    for program in ["cat", "cp", "mv", "chmod"] {
        // POSIX puts these in /bin on macOS and Linux alike.
        std::os::unix::fs::symlink(Path::new("/bin").join(program), tools.join(program))?;
    }
    let cargo = root.path().join("cargo");
    let log = root.path().join("cargo.log");
    let (stock, bin_text) = (stock.display(), bin.display());
    script(
        &cargo,
        &format!(
            "echo \"$@\" >> '{}'\nfor crate in \"$@\"; do\n  if [ -f '{stock}'/\"$crate\" ]; then cp '{stock}'/\"$crate\" '{bin_text}'/\"$crate\".staged && mv -f '{bin_text}'/\"$crate\".staged '{bin_text}'/\"$crate\"; fi\ndone\n{then}",
            log.display()
        ),
    )?;
    let path = std::env::join_paths([&tools, &bin])?;
    Ok(Machine {
        root,
        bushido,
        cargo,
        tools,
        path,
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

#[test]
fn update_installs_a_missing_tool_in_the_same_cargo_install() -> Test {
    let m = machine("exit 0")?;
    std::fs::remove_file(m.tools.join("prek"))?;
    let output = m.update(&["--user"])?;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        m.cargo_log().as_deref(),
        Some("install bushido prek --locked\n")
    );
    assert!(m.bin().join("prek").is_file());
    assert!(!stdout(&output).contains(" ! "), "{}", stdout(&output));
    Ok(())
}

#[test]
fn update_keeps_the_tools_cargo_manages_current_and_leaves_the_others() -> Test {
    let m = machine("exit 0")?;
    std::fs::rename(m.tools.join("just"), m.bin().join("just"))?;
    let output = m.update(&["--user"])?;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        m.cargo_log().as_deref(),
        Some("install bushido just --locked\n")
    );
    Ok(())
}

#[test]
fn a_tool_installed_some_other_way_that_is_too_old_is_reported_not_replaced() -> Test {
    let m = machine("exit 0")?;
    tool(&m.tools.join("prek"), "prek", "0.5.0")?;
    let output = m.update(&["--user"])?;
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("prek 0.5.0")
            && stdout(&output).contains("the way you installed it"),
        "{}",
        stdout(&output)
    );
    assert_eq!(m.cargo_log().as_deref(), Some("install bushido --locked\n"));
    Ok(())
}

#[test]
fn without_an_upgrade_a_missing_tool_is_reported_and_nothing_is_installed() -> Test {
    let m = machine("exit 0")?;
    std::fs::remove_file(m.tools.join("prek"))?;
    let dry = m.update(&["--dry-run"])?;
    assert!(
        stdout(&dry).contains("would run `cargo install bushido prek --locked`"),
        "{}",
        stdout(&dry)
    );
    let offline = m.update(&["--no-upgrade", "--user"])?;
    assert!(offline.status.success(), "{}", stderr(&offline));
    assert!(
        stdout(&offline).contains("prek is not installed"),
        "{}",
        stdout(&offline)
    );
    assert_eq!(m.cargo_log(), None);
    Ok(())
}

#[test]
fn a_tool_installed_off_path_is_reported() -> Test {
    let mut m = machine("exit 0")?;
    std::fs::remove_file(m.tools.join("prek"))?;
    m.path = m.tools.clone().into_os_string();
    let output = m.update(&["--user"])?;
    assert!(
        stdout(&output).contains("which is not on PATH"),
        "{}",
        stdout(&output)
    );
    Ok(())
}

#[test]
fn add_installs_the_missing_tools_then_sets_up_the_project() -> Test {
    let m = machine("exit 0")?;
    std::fs::remove_file(m.tools.join("just"))?;
    let project = m.root.path().join("project");
    std::fs::create_dir_all(&project)?;
    let output = m.run(&m.bushido, &["add", &project.display().to_string()])?;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(m.cargo_log().as_deref(), Some("install just --locked\n"));
    assert!(project.join("justfile").is_file());
    Ok(())
}

#[test]
fn add_installs_nothing_when_the_tools_are_there() -> Test {
    let m = machine("exit 0")?;
    let project = m.root.path().join("project");
    std::fs::create_dir_all(&project)?;
    let output = m.run(&m.bushido, &["add", &project.display().to_string()])?;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(m.cargo_log(), None, "add never upgrades what is there");
    Ok(())
}

#[test]
fn add_leaves_a_current_tool_cargo_manages_alone_and_a_dry_run_runs_nothing() -> Test {
    let m = machine("exit 0")?;
    std::fs::rename(m.tools.join("just"), m.bin().join("just"))?;
    let project = m.root.path().join("project");
    std::fs::create_dir_all(&project)?;
    let output = m.run(&m.bushido, &["add", &project.display().to_string()])?;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        m.cargo_log(),
        None,
        "add does not keep tools current; update does"
    );

    std::fs::remove_file(m.tools.join("prek"))?;
    let other = m.root.path().join("other");
    std::fs::create_dir_all(&other)?;
    let dry = m.run(
        &m.bushido,
        &["add", "--dry-run", &other.display().to_string()],
    )?;
    assert!(
        stdout(&dry).contains("would run `cargo install prek --locked`"),
        "{}",
        stdout(&dry)
    );
    assert_eq!(m.cargo_log(), None);
    assert!(!other.join("justfile").exists());
    Ok(())
}

#[test]
fn a_failing_install_during_add_says_how_add_goes_on() -> Test {
    let m = machine("exit 3")?;
    std::fs::remove_file(m.tools.join("prek"))?;
    let project = m.root.path().join("project");
    std::fs::create_dir_all(&project)?;
    let output = m.run(&m.bushido, &["add", &project.display().to_string()])?;
    assert!(!output.status.success());
    assert!(
        stderr(&output).contains("install them another way, then run `bushido add` again"),
        "{}",
        stderr(&output)
    );
    assert!(
        !stderr(&output).contains("--no-upgrade"),
        "{}",
        stderr(&output)
    );
    Ok(())
}

#[test]
fn a_newer_bushido_reports_each_tool_once_after_the_upgrade() -> Test {
    let m = machine("")?;
    // The newer bushido is this test binary, handed the layers as `update --no-upgrade`.
    let staged = m.bushido.with_file_name("bushido.staged");
    let real = env!("CARGO_BIN_EXE_bushido");
    script(
        &m.cargo,
        &format!(
            "echo \"$@\" >> '{log}'\ncat > '{staged}' <<'NEWER'\n#!/bin/sh\nif [ \"$1\" = --version ]; then echo 'bushido 9.9.9'; else exec '{real}' \"$@\"; fi\nNEWER\nchmod 755 '{staged}'\nmv -f '{staged}' '{bushido}'",
            log = m.root.path().join("cargo.log").display(),
            staged = staged.display(),
            bushido = m.bushido.display()
        ),
    )?;
    tool(&m.tools.join("prek"), "prek", "0.5.0")?;
    let output = m.update(&["--user"])?;
    assert!(output.status.success(), "{}", stderr(&output));
    assert_eq!(
        stdout(&output).matches("prek 0.5.0").count(),
        1,
        "{}",
        stdout(&output)
    );
    Ok(())
}

#[test]
fn a_dry_run_names_the_skip_a_real_run_would_note() -> Test {
    let m = machine("exit 0")?;
    let output = m.run(
        Path::new(env!("CARGO_BIN_EXE_bushido")),
        &["update", "--dry-run", "--user"],
    )?;
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(
        stdout(&output).contains("is not in Cargo's install directory"),
        "{}",
        stdout(&output)
    );
    assert_eq!(m.cargo_log(), None);
    Ok(())
}
