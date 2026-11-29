//! The first step of `bushido update`: ask Cargo for the newest bushido (ADR 0018).

use std::cmp::Ordering;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::install::settings::BinaryPath;
use crate::version::{CURRENT, Version};

/// The command that upgrades bushido.
pub const COMMAND: &str = "cargo install bushido --locked";

/// What the upgrade did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Upgrade {
    /// This binary is the newest; it updates the layers itself.
    Current,
    /// Cargo replaced the binary with this version, which must update the layers, because the
    /// layers it ships are embedded in it.
    Installed(Version),
    /// The running binary is not in Cargo's install directory: a development build, or one
    /// installed some other way. `cargo install` would put a second bushido beside it.
    Elsewhere {
        /// Where Cargo installs binaries.
        install_dir: PathBuf,
    },
}

/// What can stop the upgrade.
#[derive(Debug, thiserror::Error)]
pub enum UpgradeError {
    /// Cargo could not be started.
    #[error(
        "could not run `{cargo}` ({source}). Install Rust from https://rustup.rs, or pass --no-upgrade to update the layers with this bushido"
    )]
    Cargo {
        /// The program run.
        cargo: String,
        /// The cause.
        #[source]
        source: std::io::Error,
    },
    /// Cargo ran and failed.
    #[error(
        "`{COMMAND}` failed ({0}). Fix the error it printed, or pass --no-upgrade to update the layers with this bushido"
    )]
    Failed(std::process::ExitStatus),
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

fn same_directory(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Runs [`COMMAND`] with `cargo` when `binary`, the path the hooks run, is in `install_dir`,
/// then asks that binary which version it now is.
///
/// # Errors
/// Returns [`UpgradeError`] when Cargo cannot run or fails, installs an older bushido, or the
/// binary reports no version.
pub fn upgrade(
    cargo: &OsString,
    binary: &BinaryPath,
    install_dir: &Path,
) -> Result<Upgrade, UpgradeError> {
    let managed = binary
        .as_path()
        .parent()
        .is_some_and(|here| same_directory(here, install_dir));
    if !managed {
        return Ok(Upgrade::Elsewhere {
            install_dir: install_dir.to_path_buf(),
        });
    }
    let status = Command::new(cargo)
        .args(["install", "bushido", "--locked"])
        .status()
        .map_err(|source| UpgradeError::Cargo {
            cargo: cargo.to_string_lossy().into_owned(),
            source,
        })?;
    if !status.success() {
        return Err(UpgradeError::Failed(status));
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
