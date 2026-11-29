//! The first step of `bushido update` and `bushido add`: ask Cargo for the newest bushido
//! (ADR 0018) and for the tools the contract runs (ADR 0021).

use std::cmp::Ordering;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::install::settings::BinaryPath;
use crate::version::{CURRENT, Version};

/// The command that upgrades bushido.
pub const COMMAND: &str = "cargo install bushido --locked";

/// The `cargo install` command line for `crates`.
#[must_use]
pub fn command(crates: &[&str]) -> String {
    format!("cargo install {} --locked", crates.join(" "))
}

/// What the upgrade did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Upgrade {
    /// This binary is the newest; it updates the layers itself.
    Current,
    /// Cargo replaced the binary with this version, which must update the layers, because the
    /// layers it ships are embedded in it.
    Installed(Version),
    /// The running binary is not in Cargo's install directory: a development build, or one
    /// installed some other way. `cargo install` would put a second bushido beside it, so it
    /// installs only the tools.
    Elsewhere {
        /// Where Cargo installs binaries.
        install_dir: PathBuf,
    },
}

/// The command that ran Cargo, which decides how to go on without it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum For {
    /// `bushido update`, which can go on with `--no-upgrade`.
    Update,
    /// `bushido add`, which needs the tools it was installing.
    Add,
}

impl std::fmt::Display for For {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Update => "pass --no-upgrade to update the layers with this bushido",
            Self::Add => "install them another way, then run `bushido add` again",
        })
    }
}

/// What can stop the upgrade.
#[derive(Debug, thiserror::Error)]
pub enum UpgradeError {
    /// Cargo could not be started.
    #[error("could not run `{cargo}` ({source}). Install Rust from https://rustup.rs, or {next}")]
    Cargo {
        /// The program run.
        cargo: String,
        /// How to go on without it.
        next: For,
        /// The cause.
        #[source]
        source: std::io::Error,
    },
    /// Cargo ran and failed.
    #[error("`{command}` failed ({status}). Fix the error it printed, or {next}")]
    Failed {
        /// The command run.
        command: String,
        /// How to go on without it.
        next: For,
        /// How it ended.
        status: std::process::ExitStatus,
    },
    /// Cargo installed a bushido older than this one, which must not write the layers.
    #[error(
        "`{COMMAND}` installed bushido {installed}, older than this bushido {current}, at {binary}. Reinstall {current} or later (`{COMMAND} --force --version {current}`, or `cargo install --path` from its source), then run `bushido update --no-upgrade`",
        current = CURRENT
    )]
    Downgraded {
        /// The binary Cargo replaced.
        binary: String,
        /// The version it is now.
        installed: Version,
    },
    /// The binary after the upgrade does not report a version.
    #[error(
        "`{binary} --version` printed {output:?}, not a bushido version. Run `{COMMAND} --force` to reinstall it"
    )]
    Version {
        /// The binary asked.
        binary: String,
        /// What it printed.
        output: String,
    },
}

/// The Cargo to run: `$CARGO` when set, as Cargo sets it for the programs it runs, else `cargo`.
#[must_use]
pub fn cargo() -> OsString {
    std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into())
}

/// Where `cargo install` puts binaries: `$CARGO_INSTALL_ROOT/bin`, else `$CARGO_HOME/bin`,
/// else `~/.cargo/bin`, as Cargo documents. `None` when none of them is set.
#[must_use]
pub fn install_dir() -> Option<PathBuf> {
    let env = |name: &str| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    env("CARGO_INSTALL_ROOT")
        .or_else(|| env("CARGO_HOME"))
        .or_else(|| env("HOME").map(|home| home.join(".cargo")))
        .map(|root| root.join("bin"))
}

/// Whether Cargo manages `binary`, so `cargo install bushido` replaces it.
#[must_use]
pub fn manages(binary: &BinaryPath, install_dir: &Path) -> bool {
    crate::tools::in_install_dir(binary.as_path(), install_dir)
}

/// The crates one `cargo install` covers: bushido when Cargo manages it, then `tools`.
#[must_use]
pub fn crates<'a>(bushido: bool, tools: &[&'a str]) -> Vec<&'a str> {
    let mut crates = Vec::new();
    if bushido {
        crates.push("bushido");
    }
    crates.extend_from_slice(tools);
    crates
}

/// Runs `cargo install <crates> --locked`, doing nothing for no crates.
///
/// # Errors
/// Returns [`UpgradeError`] when Cargo cannot run or fails.
pub fn install(cargo: &OsString, crates: &[&str], next: For) -> Result<(), UpgradeError> {
    if crates.is_empty() {
        return Ok(());
    }
    let status = Command::new(cargo)
        .arg("install")
        .args(crates)
        .arg("--locked")
        .status()
        .map_err(|source| UpgradeError::Cargo {
            cargo: cargo.to_string_lossy().into_owned(),
            next,
            source,
        })?;
    if status.success() {
        Ok(())
    } else {
        Err(UpgradeError::Failed {
            command: command(crates),
            next,
            status,
        })
    }
}

/// Runs `cargo install` for bushido, when Cargo manages `binary`, the path the hooks run, and
/// for `tools`, then asks that binary which version it now is.
///
/// # Errors
/// Returns [`UpgradeError`] when Cargo cannot run or fails, installs an older bushido, or the
/// binary reports no version.
pub fn upgrade(
    cargo: &OsString,
    binary: &BinaryPath,
    install_dir: &Path,
    tools: &[&str],
) -> Result<Upgrade, UpgradeError> {
    let managed = manages(binary, install_dir);
    install(cargo, &crates(managed, tools), For::Update)?;
    if !managed {
        return Ok(Upgrade::Elsewhere {
            install_dir: install_dir.to_path_buf(),
        });
    }
    let installed = installed_version(binary.as_path())?;
    match installed.cmp(&CURRENT) {
        Ordering::Equal => Ok(Upgrade::Current),
        Ordering::Greater => Ok(Upgrade::Installed(installed)),
        Ordering::Less => Err(UpgradeError::Downgraded {
            binary: binary.as_path().display().to_string(),
            installed,
        }),
    }
}

fn installed_version(binary: &Path) -> Result<Version, UpgradeError> {
    let unreadable = |output: String| UpgradeError::Version {
        binary: binary.display().to_string(),
        output,
    };
    let output = Command::new(binary)
        .arg("--version")
        .output()
        .map_err(|e| unreadable(e.to_string()))?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    text.strip_prefix("bushido ")
        .and_then(|version| version.parse().ok())
        .ok_or_else(|| unreadable(text.clone()))
}
