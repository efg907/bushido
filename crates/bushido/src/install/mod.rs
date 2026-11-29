//! `bushido install`: put the principles, agents, skills and hook registrations in `~/.claude`,
//! and the project contract in a repository (ADR 0007).

pub mod settings;

use std::io::{self, Write};
use std::path::{Path, PathBuf};

use regex::Regex;
use rust_embed::RustEmbed;
use similar::TextDiff;

use crate::hook::Hook;
use crate::hook::run::has_recipe;
use settings::{BinaryPath, Settings, SettingsError};

#[derive(RustEmbed)]
#[folder = "../../user/.claude"]
#[exclude = ".DS_Store"]
struct UserAssets;

#[derive(RustEmbed)]
#[folder = "../../project"]
#[exclude = ".DS_Store"]
struct ProjectAssets;

const SETTINGS: &str = "settings.json";
const SANDBOX_PROFILE: &str = "settings.sandbox.json";
const USER_INSTRUCTIONS: &str = "CLAUDE.md";

/// Files copied into a project, only when absent.
const PROJECT_FILES: [&str; 7] = [
    "AGENTS.md",
    "CLAUDE.md",
    "justfile",
    ".claude/settings.json",
    ".claude/rules/tests.md",
    ".claude/invariants.md",
    ".claude/oracle-paths.example",
];

const GITIGNORE_LINES: [&str; 2] = ["CLAUDE.local.md", ".claude/settings.local.json"];

/// Files that still hold template placeholders are reported.
const PLACEHOLDER_FILES: [&str; 2] = ["AGENTS.md", ".claude/invariants.md"];
const PLACEHOLDER: &str =
    r"<(Project|One sentence|e\.g\.|core|adapters|Facts|Only what|Non-obvious|The three)";

/// What an install does and where.
#[derive(Debug)]
pub struct Options {
    /// The user's `~/.claude`.
    pub claude_dir: PathBuf,
    /// A repository to give the project contract, if any.
    pub project: Option<PathBuf>,
    /// Report what would change and write nothing.
    pub dry_run: bool,
    /// Also turn on the Bash sandbox (ADR 0001).
    pub sandbox: bool,
    /// The binary the hooks will run.
    pub binary: BinaryPath,
    /// Names the backup directory, so a run's backups sit together.
    pub stamp: String,
}

/// What can stop an install.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    /// A file operation failed.
    #[error("could not {action} {path} ({source}). Check the path and its permissions")]
    Io {
        /// What was attempted.
        action: &'static str,
        /// The file or directory involved.
        path: PathBuf,
        /// The cause.
        #[source]
        source: io::Error,
    },
    /// Reporting progress failed.
    #[error("could not write the report ({0})")]
    Report(#[from] io::Error),
    /// The settings could not be merged.
    #[error(transparent)]
    Settings(#[from] SettingsError),
    /// The project argument is not a directory.
    #[error("{0} is not a directory. Pass the root of a repository")]
    NotADirectory(PathBuf),
    /// The project has no `check` recipe after the install.
    #[error("no `check` recipe in {0}. Add the `justfile` contract: `check` is the whole gate")]
    NoCheckRecipe(PathBuf),
    /// A shipped file is missing from the binary.
    #[error("{0} is not embedded in this binary. This is a bug in bushido")]
    MissingAsset(&'static str),
}

fn io_error(action: &'static str, path: &Path) -> impl FnOnce(io::Error) -> InstallError {
    let path = path.to_path_buf();
    move |source| InstallError::Io {
        action,
        path,
        source,
    }
}

fn exists(path: &Path) -> Result<bool, InstallError> {
    path.try_exists().map_err(io_error("inspect", path))
}

fn write_file(target: &Path, contents: &[u8]) -> Result<(), InstallError> {
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(io_error("create", parent))?;
    }
    std::fs::write(target, contents).map_err(io_error("write", target))
}

struct Installer<'a, W: Write> {
    options: &'a Options,
    out: &'a mut W,
}

/// Runs an install, reporting progress to `out`.
///
/// # Errors
/// Returns [`InstallError`] for the first thing that fails, naming what to fix.
pub fn run(options: &Options, out: &mut impl Write) -> Result<(), InstallError> {
    let mut installer = Installer { options, out };
    if options.dry_run {
        writeln!(installer.out, "==> Dry run, nothing will be written")?;
    }
    installer.user_layer()?;
    installer.settings()?;
    if options.binary.is_cargo_build_output() {
        installer.warn("the hooks run a binary in a Cargo build directory, which `cargo clean` deletes. Run `cargo install --path crates/bushido`, then `bushido install` from the installed binary")?;
    }
    installer.obsolete_scripts()?;
    if let Some(project) = &options.project {
        installer.project_layer(project)?;
    }
    if options.dry_run {
        writeln!(installer.out, "==> Dry run done. Nothing was written.")?;
    } else {
        writeln!(
            installer.out,
            "==> Done. Next: in Claude Code, run /hooks to confirm registration, then /doctor prompt-audit in each project."
        )?;
    }
    Ok(())
}

impl<W: Write> Installer<'_, W> {
    fn warn(&mut self, message: &str) -> Result<(), InstallError> {
        Ok(writeln!(self.out, " ! {message}")?)
    }

    fn backup_path(&self, file: &Path) -> PathBuf {
        let relative = file.strip_prefix(&self.options.claude_dir).unwrap_or(file);
        self.options
            .claude_dir
            .join("backups")
            .join(format!("bushido-{}", self.options.stamp))
            .join(relative)
    }

    /// Copies a file that is about to change into the backup directory.
    fn backup(&self, file: &Path) -> Result<(), InstallError> {
        if !exists(file)? {
            return Ok(());
        }
        let target = self.backup_path(file);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(io_error("create", parent))?;
        }
        std::fs::copy(file, &target).map_err(io_error("back up", file))?;
        Ok(())
    }

    /// Writes `contents` to `target` when it differs, backing up what it replaces.
    fn install_file(&mut self, target: &Path, contents: &[u8]) -> Result<(), InstallError> {
        if exists(target)? && std::fs::read(target).map_err(io_error("read", target))? == contents {
            return Ok(());
        }
        if self.options.dry_run {
            writeln!(self.out, "    would write {}", target.display())?;
            return Ok(());
        }
        self.backup(target)?;
        write_file(target, contents)?;
        writeln!(self.out, "    {}", target.display())?;
        Ok(())
    }

    fn user_layer(&mut self) -> Result<(), InstallError> {
        writeln!(
            self.out,
            "==> User layer -> {}",
            self.options.claude_dir.display()
        )?;
        let mut names: Vec<_> = UserAssets::iter()
            .map(std::borrow::Cow::into_owned)
            .collect();
        names.sort();
        for name in names
            .iter()
            .filter(|n| !matches!(n.as_str(), SETTINGS | SANDBOX_PROFILE))
        {
            let asset = UserAssets::get(name).ok_or(InstallError::MissingAsset("a user file"))?;
            let target = self.options.claude_dir.join(name);
            if name == USER_INSTRUCTIONS && exists(&target)? {
                let kept_as_is = std::fs::read(&target).map_err(io_error("read", &target))?
                    == asset.data.as_ref();
                if !kept_as_is {
                    self.warn(&format!(
                        "kept your {}; reconcile it with user/.claude/CLAUDE.md in the bushido repository",
                        target.display()
                    ))?;
                }
                continue;
            }
            self.install_file(&target, &asset.data)?;
        }
        Ok(())
    }

    fn shipped(name: &'static str) -> Result<Settings, InstallError> {
        let asset = UserAssets::get(name).ok_or(InstallError::MissingAsset(name))?;
        Ok(settings::parse(&String::from_utf8_lossy(&asset.data))?)
    }

    fn settings(&mut self) -> Result<(), InstallError> {
        writeln!(self.out, "==> Merging {SETTINGS}")?;
        let path = self.options.claude_dir.join(SETTINGS);
        let current = if exists(&path)? {
            settings::parse(&std::fs::read_to_string(&path).map_err(io_error("read", &path))?)?
        } else {
            Settings::new()
        };
        let mut merged =
            settings::merge(&current, &Self::shipped(SETTINGS)?, &self.options.binary)?;
        if self.options.sandbox {
            merged = settings::enable_sandbox(&merged, &Self::shipped(SANDBOX_PROFILE)?)?;
        }
        if merged == current {
            writeln!(self.out, "    {} (unchanged)", path.display())?;
            return Ok(());
        }
        let render = |settings: &Settings| {
            let mut text = serde_json::to_string_pretty(settings).unwrap_or_default();
            text.push('\n');
            text
        };
        let (before, after) = (render(&current), render(&merged));
        if self.options.dry_run {
            writeln!(self.out, "    would change {}:", path.display())?;
            let diff = TextDiff::from_lines(&before, &after);
            write!(
                self.out,
                "{}",
                diff.unified_diff()
                    .context_radius(2)
                    .header("current", "merged")
            )?;
            return Ok(());
        }
        self.backup(&path)?;
        write_file(&path, after.as_bytes())?;
        writeln!(
            self.out,
            "    {} (backup: {})",
            path.display(),
            self.backup_path(&path).display()
        )?;
        Ok(())
    }

    /// Hook scripts an earlier version installed are no longer referenced.
    fn obsolete_scripts(&mut self) -> Result<(), InstallError> {
        for hook in Hook::ALL {
            let script = self
                .options
                .claude_dir
                .join("hooks")
                .join(format!("{}.sh", hook.name()));
            if exists(&script)? {
                self.warn(&format!(
                    "{} is obsolete: hooks now run from the bushido binary. Delete it",
                    script.display()
                ))?;
            }
        }
        Ok(())
    }

    fn project_layer(&mut self, project: &Path) -> Result<(), InstallError> {
        if !project.is_dir() {
            return Err(InstallError::NotADirectory(project.to_path_buf()));
        }
        let project = project
            .canonicalize()
            .map_err(io_error("resolve", project))?;
        writeln!(self.out, "==> Project layer -> {}", project.display())?;
        let mut kept = Vec::new();
        for name in PROJECT_FILES {
            let target = project.join(name);
            if exists(&target)? {
                kept.push(name);
                continue;
            }
            if self.options.dry_run {
                writeln!(self.out, "    would add {name}")?;
                continue;
            }
            let asset =
                ProjectAssets::get(name).ok_or(InstallError::MissingAsset("a project file"))?;
            write_file(&target, &asset.data)?;
            writeln!(self.out, "    {name}")?;
        }
        self.adr_directory(&project)?;
        self.gitignore(&project)?;
        if !kept.is_empty() {
            self.warn(&format!(
                "kept existing: {} (reconcile during the audit)",
                kept.join(" ")
            ))?;
        }
        self.placeholders(&project)?;
        if !self.options.dry_run
            && !has_recipe(&project, "check").map_err(|e| InstallError::Io {
                action: "run `just --summary` in",
                path: project.clone(),
                source: io::Error::other(e),
            })?
        {
            return Err(InstallError::NoCheckRecipe(project));
        }
        Ok(())
    }

    /// An ADR directory that already holds records needs no placeholder.
    fn adr_directory(&mut self, project: &Path) -> Result<(), InstallError> {
        let adr = project.join("docs/adr");
        let populated = adr.is_dir()
            && std::fs::read_dir(&adr)
                .map_err(io_error("read", &adr))?
                .next()
                .is_some();
        if populated {
            return Ok(());
        }
        if self.options.dry_run {
            writeln!(self.out, "    would add docs/adr/.gitkeep")?;
        } else {
            write_file(&adr.join(".gitkeep"), b"")?;
            writeln!(self.out, "    docs/adr/.gitkeep")?;
        }
        Ok(())
    }

    fn gitignore(&mut self, project: &Path) -> Result<(), InstallError> {
        let path = project.join(".gitignore");
        let mut text = if exists(&path)? {
            std::fs::read_to_string(&path).map_err(io_error("read", &path))?
        } else {
            String::new()
        };
        let mut changed = false;
        for line in GITIGNORE_LINES {
            if text.lines().any(|existing| existing == line) {
                continue;
            }
            if self.options.dry_run {
                writeln!(self.out, "    would add {line} to .gitignore")?;
                continue;
            }
            if !text.is_empty() && !text.ends_with('\n') {
                text.push('\n');
            }
            text.push_str(line);
            text.push('\n');
            changed = true;
        }
        if changed {
            std::fs::write(&path, text).map_err(io_error("write", &path))?;
        }
        Ok(())
    }

    fn placeholders(&mut self, project: &Path) -> Result<(), InstallError> {
        let Ok(placeholder) = Regex::new(PLACEHOLDER) else {
            return Err(InstallError::MissingAsset("the placeholder pattern"));
        };
        for name in PLACEHOLDER_FILES {
            let path = project.join(name);
            if exists(&path)?
                && placeholder
                    .is_match(&std::fs::read_to_string(&path).map_err(io_error("read", &path))?)
            {
                self.warn(&format!(
                    "{name} still has template placeholders; fill them in"
                ))?;
            }
        }
        Ok(())
    }
}
