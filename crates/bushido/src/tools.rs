//! The tools the project contract runs, `just` and `prek`, and what each needs (ADR 0021).

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::version::Version;

/// A tool the contract runs, published on crates.io under its own name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tool {
    /// The binary and the crate.
    pub name: &'static str,
    /// The oldest version bushido was tested with.
    pub minimum: Version,
}

const fn version(major: u64, minor: u64, patch: u64) -> Version {
    Version::new(major, minor, patch)
}

/// Every tool, in the order they are installed and reported.
pub const ALL: [Tool; 2] = [
    Tool {
        name: "just",
        minimum: version(1, 45, 0),
    },
    Tool {
        name: "prek",
        minimum: version(0, 5, 12),
    },
];

/// Where a tool was found, and what it says it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// No executable of that name is on `PATH` or in Cargo's install directory.
    Missing,
    /// It is in Cargo's install directory, which `PATH` does not reach.
    OffPath {
        /// The executable.
        path: PathBuf,
    },
    /// It is on `PATH` and reports a version.
    Installed {
        /// The executable `PATH` resolves to.
        path: PathBuf,
        /// Its version.
        version: Version,
        /// Whether it is in Cargo's install directory, so `cargo install` manages it.
        managed: bool,
    },
    /// It is on `PATH` but does not report a version bushido can read.
    Unreadable {
        /// The executable `PATH` resolves to.
        path: PathBuf,
        /// How `--version` ended, and what it printed.
        output: String,
        /// Whether it is in Cargo's install directory, so `cargo install` manages it.
        managed: bool,
    },
}

/// What bushido does about a tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Need {
    /// Nothing: it is there, new enough, and Cargo is not asked to keep it current.
    Nothing,
    /// `cargo install` it.
    Install,
    /// Tell the user: installing it would not help, or it is not Cargo's to change.
    Warn(String),
}

/// The file `name` names in `dir`, with the platform's executable suffix.
fn executable_in(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.metadata()
        .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    path.is_file()
}

/// The version in a tool's `--version` line, such as `just 1.59.0` or
/// `prek 0.5.12 (Homebrew 2026-11-26)`. A pre-release or build suffix (`1.60.0-rc.1`,
/// `0.6.0+abc`) is dropped: a release candidate counts as the release it leads to.
#[must_use]
pub fn parse_version(name: &str, output: &str) -> Option<Version> {
    let mut words = output.split_whitespace();
    (words.next() == Some(name))
        .then(|| words.next())
        .flatten()
        .and_then(|word| word.split(['-', '+']).next())
        .and_then(|core| core.parse().ok())
}

/// Whether `executable` is in `install_dir`, Cargo's install directory, so `cargo install`
/// manages it.
#[must_use]
pub fn in_install_dir(executable: &Path, install_dir: &Path) -> bool {
    let canonical = |path: &Path| path.canonicalize().ok();
    executable
        .parent()
        .and_then(canonical)
        .is_some_and(|dir| Some(dir) == canonical(install_dir))
}

/// Finds `tool` on `path`, or else in `install_dir`, and asks it for its version.
#[must_use]
pub fn find(tool: &Tool, path: &OsStr, install_dir: &Path) -> Found {
    let on_path = std::env::split_paths(path)
        .map(|dir| executable_in(&dir, tool.name))
        .find(|candidate| is_executable(candidate));
    let Some(executable) = on_path else {
        let installed = executable_in(install_dir, tool.name);
        return if is_executable(&installed) {
            Found::OffPath { path: installed }
        } else {
            Found::Missing
        };
    };
    let managed = in_install_dir(&executable, install_dir);
    let (version, output) = match Command::new(&executable).arg("--version").output() {
        Ok(out) => {
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_owned();
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_owned();
            let version = out
                .status
                .success()
                .then(|| parse_version(tool.name, &stdout))
                .flatten();
            (
                version,
                format!("{}; stdout {stdout:?}; stderr {stderr:?}", out.status),
            )
        }
        Err(e) => (None, e.to_string()),
    };
    match version {
        Some(version) => Found::Installed {
            path: executable,
            version,
            managed,
        },
        None => Found::Unreadable {
            path: executable,
            output,
            managed,
        },
    }
}

fn off_path(tool: &Tool, path: &Path) -> String {
    let dir = path.parent().unwrap_or(path).display();
    format!(
        "{} is installed in {dir}, which is not on PATH, so the hooks cannot run it; add {dir} to PATH",
        tool.name
    )
}

/// What `tool`, found as `found`, needs. With `keep_current`, a tool Cargo manages is
/// reinstalled so that it stays current, as `bushido update` keeps bushido current.
#[must_use]
pub fn need(tool: &Tool, found: &Found, keep_current: bool) -> Need {
    match found {
        Found::Missing | Found::Unreadable { managed: true, .. } => Need::Install,
        Found::OffPath { path } => Need::Warn(off_path(tool, path)),
        Found::Installed {
            version,
            managed: true,
            ..
        } => {
            if keep_current || *version < tool.minimum {
                Need::Install
            } else {
                Need::Nothing
            }
        }
        Found::Installed { path, version, .. } if *version < tool.minimum => Need::Warn(format!(
            "{} {version} at {} is older than {}, the oldest bushido is tested with; upgrade it the way you installed it",
            tool.name,
            path.display(),
            tool.minimum
        )),
        Found::Installed { .. } => Need::Nothing,
        Found::Unreadable { path, output, .. } => Need::Warn(format!(
            "{} at {} did not report a version bushido can read ({output}); reinstall it the way you installed it",
            tool.name,
            path.display()
        )),
    }
}

/// What to say about `tool` when bushido will not install it now: `None` when it is fine.
#[must_use]
pub fn complaint(tool: &Tool, found: &Found) -> Option<String> {
    match (found, need(tool, found, false)) {
        (Found::Missing, _) => Some(format!(
            "{} is not installed, and the project contract runs it; `bushido update` installs it",
            tool.name
        )),
        (Found::Installed { path, version, .. }, Need::Install) => Some(format!(
            "{} {version} at {} is older than {}, the oldest bushido is tested with; `bushido update` upgrades it",
            tool.name,
            path.display(),
            tool.minimum
        )),
        (Found::Unreadable { path, output, .. }, Need::Install) => Some(format!(
            "{} at {} did not report a version bushido can read ({output}); `bushido update` reinstalls it",
            tool.name,
            path.display()
        )),
        (_, Need::Warn(message)) => Some(message),
        (_, Need::Install | Need::Nothing) => None,
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn v(text: &str) -> Version {
        text.parse().expect("a version")
    }

    const PREK: Tool = ALL[1];

    #[test]
    fn a_pre_release_or_build_suffix_counts_as_its_release() {
        assert_eq!(parse_version("just", "just 1.60.0-rc.1"), Some(v("1.60.0")));
        assert_eq!(parse_version("prek", "prek 0.6.0+abc123"), Some(v("0.6.0")));
        assert_eq!(parse_version("prek", "prek -0.6.0"), None);
    }

    proptest! {
        #[test]
        fn any_output_is_read_without_panicking(name in "(just|prek|[a-z]{1,5})", output in "\\PC*") {
            let _ = parse_version(&name, &output);
        }

        #[test]
        fn a_version_line_reads_back_whatever_follows_it(
            name in "(just|prek)",
            major in 0u64..200, minor in 0u64..200, patch in 0u64..200,
            suffix in "((-|\\+)[0-9A-Za-z.]{1,8})?",
            trailing in "( \\([A-Za-z0-9 -]{0,20}\\))?",
        ) {
            let line = format!("{name} {major}.{minor}.{patch}{suffix}{trailing}");
            prop_assert_eq!(parse_version(&name, &line), Some(Version::new(major, minor, patch)));
        }
    }

    #[test]
    fn a_version_line_is_read_whatever_follows_it() {
        assert_eq!(parse_version("just", "just 1.59.0"), Some(v("1.59.0")));
        assert_eq!(
            parse_version("prek", "prek 0.5.12 (Homebrew 2026-11-26)"),
            Some(v("0.5.12"))
        );
        assert_eq!(parse_version("prek", "just 1.59.0"), None);
        assert_eq!(parse_version("just", "just"), None);
        assert_eq!(parse_version("just", "just one"), None);
        assert_eq!(parse_version("just", ""), None);
    }

    fn installed(version: &str, managed: bool) -> Found {
        Found::Installed {
            path: PathBuf::from("/bin/prek"),
            version: v(version),
            managed,
        }
    }

    #[test]
    fn cargo_installs_what_is_missing_or_its_own_and_warns_about_the_rest() {
        assert_eq!(need(&PREK, &Found::Missing, false), Need::Install);
        assert_eq!(
            need(&PREK, &installed("0.5.12", true), false),
            Need::Nothing
        );
        assert_eq!(need(&PREK, &installed("0.5.12", true), true), Need::Install);
        assert_eq!(
            need(&PREK, &installed("0.5.11", true), false),
            Need::Install
        );
        assert_eq!(
            need(&PREK, &installed("0.5.12", false), true),
            Need::Nothing
        );
        assert_eq!(
            need(&PREK, &installed("0.9.0", false), false),
            Need::Nothing
        );
        assert!(matches!(
            need(&PREK, &installed("0.5.11", false), true),
            Need::Warn(message) if message.contains("older than 0.5.12")
        ));
        let unreadable = |managed| Found::Unreadable {
            path: PathBuf::from("/bin/prek"),
            output: "nonsense".into(),
            managed,
        };
        assert_eq!(need(&PREK, &unreadable(true), false), Need::Install);
        assert!(matches!(
            need(&PREK, &unreadable(false), true),
            Need::Warn(m) if m.contains("the way you installed it")
        ));
        assert!(matches!(
            need(&PREK, &Found::OffPath { path: PathBuf::from("/c/bin/prek") }, true),
            Need::Warn(m) if m.contains("add /c/bin to PATH")
        ));
    }

    #[test]
    fn a_complaint_names_the_command_that_fixes_it() {
        assert!(
            complaint(&PREK, &Found::Missing)
                .is_some_and(|m| m.contains("`bushido update` installs"))
        );
        assert!(
            complaint(&PREK, &installed("0.5.11", true))
                .is_some_and(|m| m.contains("`bushido update` upgrades"))
        );
        assert!(
            complaint(&PREK, &installed("0.5.11", false))
                .is_some_and(|m| m.contains("the way you installed it"))
        );
        assert_eq!(complaint(&PREK, &installed("0.5.12", false)), None);
        assert_eq!(complaint(&PREK, &installed("0.5.12", true)), None);
    }

    #[cfg(unix)]
    #[test]
    fn the_tools_are_found_on_path_in_order_and_only_when_executable() {
        use std::os::unix::fs::PermissionsExt;
        let first = tempfile::tempdir().expect("a directory");
        let second = tempfile::tempdir().expect("a directory");
        let write = |dir: &Path, body: &str, mode: u32| {
            let path = dir.join("prek");
            std::fs::write(&path, format!("#!/bin/sh\necho '{body}'\n")).expect("written");
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode))
                .expect("permissions");
        };
        let path = std::env::join_paths([first.path(), second.path()]).expect("a PATH");
        assert_eq!(find(&PREK, &path, second.path()), Found::Missing);
        write(second.path(), "prek 0.6.0", 0o755);
        write(first.path(), "prek 0.5.0", 0o644);
        assert!(matches!(
            find(&PREK, &path, second.path()),
            Found::Installed { version, managed: true, .. } if version == v("0.6.0")
        ));
        write(first.path(), "prek 0.5.0", 0o755);
        assert!(matches!(
            find(&PREK, &path, second.path()),
            Found::Installed { version, managed: false, .. } if version == v("0.5.0")
        ));
    }
}
