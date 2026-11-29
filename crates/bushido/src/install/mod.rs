//! `bushido add`, `update` and `remove`: put the principles, agents, skills and hook
//! registrations in `~/.claude`, and the project contract in each repository that uses bushido
//! (ADR 0007, ADR 0016).

pub mod installation;
pub mod settings;
pub mod templates;

use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};

use regex::Regex;
use rust_embed::RustEmbed;
use similar::TextDiff;

use crate::hook::run::has_recipe;
use installation::{INSTALLATION, Installation};
use settings::{BinaryPath, Settings, SettingsError};
use templates::{Adopted, State, Template};

#[derive(RustEmbed)]
#[folder = "user/.claude"]
#[exclude = ".DS_Store"]
struct UserAssets;

#[derive(RustEmbed)]
#[folder = "project"]
#[exclude = ".DS_Store"]
struct ProjectAssets;

const SETTINGS: &str = "settings.json";
const SANDBOX_PROFILE: &str = "settings.sandbox.json";
const USER_INSTRUCTIONS: &str = "CLAUDE.md";

/// Files an earlier version installed in `~/.claude` that this one deletes. Append, never remove.
const OBSOLETE_USER_FILES: [&str; 5] = [
    "hooks/guard-bash.sh",
    "hooks/guard-oracle.sh",
    "hooks/post-edit.sh",
    "hooks/stop-gate.sh",
    "hooks/reinject.sh",
];

const GITIGNORE_LINES: [&str; 2] = ["CLAUDE.local.md", ".claude/settings.local.json"];

/// Files that still hold template placeholders are reported.
const PLACEHOLDER_FILES: [&str; 2] = ["AGENTS.md", ".claude/invariants.md"];
const PLACEHOLDER: &str =
    r"<(Project|One sentence|e\.g\.|core|adapters|Facts|Only what|Non-obvious|The three)";

/// How a command runs and where.
#[derive(Debug)]
pub struct Options {
    /// The user's `~/.claude`.
    pub claude_dir: PathBuf,
    /// Report what would change and write nothing.
    pub dry_run: bool,
    /// Also turn on the Bash sandbox (ADR 0001) when the user layer is updated. The settings
    /// merge keeps a sandbox that is already on.
    pub sandbox: bool,
    /// The binary the hooks will run.
    pub binary: BinaryPath,
    /// Names the backup directory, so a run's backups sit together.
    pub stamp: String,
    /// This process's `PATH`, searched for `just` and `prek` (ADR 0021). The hooks run with
    /// Claude Code's environment, whose `PATH` can differ.
    pub path: std::ffi::OsString,
    /// Cargo's install directory, where `cargo install` puts binaries.
    pub cargo_bin: PathBuf,
}

/// What `bushido update` updates (ADR 0016).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    /// The user layer and every listed project.
    Everything,
    /// The user layer only.
    User,
    /// One listed project, by path or by the last component of its path.
    Project(String),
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
    /// The record of adopted templates is not valid (ADR 0014).
    #[error(
        "{path} is not a valid record of adopted templates ({source}). Fix it, or delete it and run `bushido adopt`"
    )]
    Adopted {
        /// The record.
        path: PathBuf,
        /// The cause.
        #[source]
        source: serde_json::Error,
    },
    /// The record was written by a newer bushido, in a format this one cannot read.
    #[error("{path} was written by a newer bushido (record format {format}). Upgrade bushido")]
    NewerRecord {
        /// The record.
        path: PathBuf,
        /// The format it declares.
        format: u64,
    },
    /// The record of adopted templates could not be serialised.
    #[error("could not serialise the record of adopted templates ({0}). This is a bug in bushido")]
    Serialise(#[source] serde_json::Error),
    /// A shipped template is not UTF-8.
    #[error(
        "the {template} template in this binary is not UTF-8 ({source}). This is a bug in bushido"
    )]
    NotUtf8 {
        /// The template's path.
        template: &'static str,
        /// The cause.
        #[source]
        source: std::string::FromUtf8Error,
    },
    /// `~/.claude/bushido.json` is not valid (ADR 0016).
    #[error(
        "{path} is not a valid record of what bushido set up ({source}). Fix it, or delete it, run `bushido update`, and `bushido add` each project again"
    )]
    Installation {
        /// The file.
        path: PathBuf,
        /// The cause.
        #[source]
        source: serde_json::Error,
    },
    /// This binary is older than the one that last updated the layers (ADR 0019).
    #[error(
        "{path} was last updated by bushido {recorded}, and this is bushido {current}, which would put older files back. Run `bushido update` from bushido {recorded} or later (`cargo install bushido --locked`)",
        current = crate::version::CURRENT
    )]
    OlderBinary {
        /// The file that records the newer version.
        path: PathBuf,
        /// The version it records.
        recorded: crate::version::Version,
    },
    /// The list holds a path that is not absolute.
    #[error(
        "{path} lists {entry}, which is not an absolute path. Remove the entry, then `bushido add` the project from its directory"
    )]
    RelativeProject {
        /// The list.
        path: PathBuf,
        /// The entry.
        entry: PathBuf,
    },
    /// A listed project's directory no longer exists.
    #[error("{0} no longer exists. `bushido remove {0}` takes it off the list")]
    ProjectGone(PathBuf),
    /// A project that was never added was named.
    #[error("{0} is not a bushido project. Run `bushido add {0}` first")]
    NotAdded(PathBuf),
    /// A name that matches no listed project.
    #[error("no bushido project is named `{0}`. Pass its path, or `bushido add` it")]
    UnknownProject(String),
    /// A name that matches several listed projects.
    #[error(
        "`{name}` names several bushido projects: {matches}. Pass the path of the one you mean"
    )]
    AmbiguousProject {
        /// The name given.
        name: String,
        /// The projects it matches.
        matches: String,
    },
    /// Some projects failed to update; each was reported with its reason.
    #[error(
        "these projects failed to update: {0}. The reasons are in the output; fix them and run `bushido update` again"
    )]
    UpdateFailed(String),
    /// A template cannot be adopted because the project has no such file.
    #[error("{template} is missing from {project}. Run `bushido add {project}` to add it")]
    NotAdoptable {
        /// The template's path.
        template: &'static str,
        /// The project root.
        project: PathBuf,
    },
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

/// Writes `contents` to a temporary file beside `target` and renames it over `target`, so an
/// interrupted write never leaves a truncated record.
fn write_atomically(target: &Path, contents: &[u8]) -> Result<(), InstallError> {
    let mut temporary = target.as_os_str().to_owned();
    temporary.push(".tmp");
    let temporary = PathBuf::from(temporary);
    write_file(&temporary, contents)?;
    std::fs::rename(&temporary, target).map_err(io_error("replace", target))
}

struct Installer<'a, W: Write> {
    options: &'a Options,
    out: &'a mut W,
}

/// `bushido add`: sets up the project layer in `project` and lists it for `bushido update`,
/// setting up the user layer first when this machine has none.
///
/// # Errors
/// Returns [`InstallError`] for the first thing that fails, naming what to fix.
pub fn add(options: &Options, project: &Path, out: &mut impl Write) -> Result<(), InstallError> {
    let before = Installation::load(&options.claude_dir)?;
    before.check_not_older(&options.claude_dir)?;
    let mut after = before.clone();
    let project = templates::root(project)?;
    let mut installer = Installer::start(options, out)?;
    if before.version().is_none() {
        installer.user()?;
        after.record_update();
    }
    installer.project_layer(&project, Behind::Keep)?;
    if !after.insert(project.clone()) {
        installer.warn(&format!(
            "{} was already added; `bushido update --project {}` updates it",
            project.display(),
            project.display()
        ))?;
    }
    installer.save_installation(&before, &after)?;
    let prek = project.join(Template::PrekConfig.path());
    // In a dry run a missing configuration is one `add` would write.
    let ships_the_hook = !exists(&prek)?
        || std::fs::read(&prek).map_err(io_error("read", &prek))?
            == Template::PrekConfig.text()?.as_bytes();
    let commits = if ships_the_hook {
        "`prek install` in the project to check each commit message".to_owned()
    } else {
        format!(
            "make sure your prek configuration runs the commit check (compare it with `bushido diff {} .pre-commit-config.yaml`), then `prek install`",
            project.display()
        )
    };
    installer.finish(Some(&format!(
        "{commits}; in Claude Code, run /hooks to confirm registration and /doctor prompt-audit in the project"
    )))
}

/// `bushido remove`: takes a project off the list. Its files are left alone.
///
/// # Errors
/// Returns [`InstallError`] when the project is not listed or the list cannot be written.
pub fn remove(options: &Options, project: &str, out: &mut impl Write) -> Result<(), InstallError> {
    let before = Installation::load(&options.claude_dir)?;
    before.check_not_older(&options.claude_dir)?;
    let project = before.resolve(project)?;
    let mut after = before.clone();
    after.remove(&project);
    let mut installer = Installer::start(options, out)?;
    installer.save_installation(&before, &after)?;
    writeln!(
        installer.out,
        "    removed {}; its files are untouched",
        project.display()
    )?;
    installer.finish(None)
}

/// `bushido update`: brings the user layer and the listed projects up to this version, setting
/// up the user layer when this machine has none. Upgrading the binary itself happens before,
/// in [`crate::upgrade`] (ADR 0018).
///
/// # Errors
/// Returns [`InstallError::OlderBinary`] when a newer bushido last updated the layers,
/// [`InstallError::UpdateFailed`] when any project failed (each is reported and the rest still
/// run), and [`InstallError`] for anything else that fails.
pub fn update(options: &Options, scope: &Scope, out: &mut impl Write) -> Result<(), InstallError> {
    let before = Installation::load(&options.claude_dir)?;
    before.check_not_older(&options.claude_dir)?;
    let mut after = before.clone();
    let projects: Vec<PathBuf> = match scope {
        Scope::Everything => before.projects().map(Path::to_path_buf).collect(),
        Scope::User => Vec::new(),
        Scope::Project(query) => vec![before.resolve(query)?],
    };
    let mut installer = Installer::start(options, out)?;
    if matches!(scope, Scope::Everything | Scope::User) {
        installer.user()?;
        after.record_update();
    }
    let mut failed = Vec::new();
    for project in &projects {
        match exists(project) {
            Ok(true) => {}
            Ok(false) if matches!(scope, Scope::Everything) => {
                installer.warn(&format!(
                    "{}; skipped it",
                    InstallError::ProjectGone(project.clone())
                ))?;
                continue;
            }
            Ok(false) => return Err(InstallError::ProjectGone(project.clone())),
            Err(error) => {
                installer.warn(&format!("{}: {error}", project.display()))?;
                failed.push(project.display().to_string());
                continue;
            }
        }
        if let Err(error) = installer.project_layer(project, Behind::Replace) {
            installer.warn(&format!("{}: {error}", project.display()))?;
            failed.push(project.display().to_string());
        }
    }
    if matches!(scope, Scope::Everything) && projects.is_empty() {
        installer.warn("no projects are listed; `bushido add <dir>` adds one")?;
    }
    installer.save_installation(&before, &after)?;
    installer.finish(Some("review each project's changes with `git status`"))?;
    if !failed.is_empty() {
        return Err(InstallError::UpdateFailed(failed.join(", ")));
    }
    Ok(())
}

/// `bushido status`: where the layers stand against this binary, then each template in
/// `project` (ADR 0014, ADR 0019).
///
/// # Errors
/// Returns [`InstallError`] when a record cannot be read.
pub fn status(options: &Options, project: &Path, out: &mut impl Write) -> Result<(), InstallError> {
    let current = crate::version::CURRENT;
    match Installation::load(&options.claude_dir)?.version() {
        None => writeln!(
            out,
            " ! the user layer is not set up; `bushido update` sets it up"
        )?,
        Some(recorded) if recorded < current => writeln!(
            out,
            " ! the user layer was last updated by bushido {recorded}, and this is {current}; `bushido update` brings it up to date"
        )?,
        Some(recorded) if recorded > current => writeln!(
            out,
            " ! the user layer was last updated by bushido {recorded}, newer than this {current}; `cargo install bushido --locked` upgrades it"
        )?,
        Some(_) => {}
    }
    for tool in crate::tools::ALL {
        let found = crate::tools::find(&tool, &options.path, &options.cargo_bin);
        if let Some(complaint) = crate::tools::complaint(&tool, &found) {
            writeln!(out, " ! {complaint}")?;
        }
    }
    templates::status(project, out)
}

/// What the project layer does with a file whose template changed while the file did not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Behind {
    /// Report it (`bushido add`).
    Keep,
    /// Replace it with the template, after a backup (`bushido update`, ADR 0017).
    Replace,
}

impl<'a, W: Write> Installer<'a, W> {
    fn start(options: &'a Options, out: &'a mut W) -> Result<Self, InstallError> {
        if options.dry_run {
            writeln!(out, "==> Dry run, nothing will be written")?;
        }
        Ok(Self { options, out })
    }

    fn finish(self, next: Option<&str>) -> Result<(), InstallError> {
        match (self.options.dry_run, next) {
            (true, _) => writeln!(self.out, "==> Dry run done. Nothing was written.")?,
            (false, Some(next)) => writeln!(self.out, "==> Done. Next: {next}.")?,
            (false, None) => writeln!(self.out, "==> Done.")?,
        }
        Ok(())
    }

    /// The whole user layer: shipped files, settings, and what an earlier version left behind.
    fn user(&mut self) -> Result<(), InstallError> {
        self.user_layer()?;
        self.settings()?;
        if self.options.binary.is_cargo_build_output() {
            self.warn("the hooks run a binary in a Cargo build directory, which `cargo clean` deletes. Run `cargo install bushido --locked`, then `bushido update` from the installed binary")?;
        }
        self.obsolete_files()
    }

    /// Writes `after` when it differs from `before`, so a run that changes nothing writes nothing.
    fn save_installation(
        &mut self,
        before: &Installation,
        after: &Installation,
    ) -> Result<(), InstallError> {
        if after == before {
            return Ok(());
        }
        let path = self.options.claude_dir.join(INSTALLATION);
        if self.options.dry_run {
            writeln!(self.out, "    would write {}", path.display())?;
        } else {
            after.save(&self.options.claude_dir)?;
            writeln!(self.out, "    {}", path.display())?;
        }
        Ok(())
    }

    fn warn(&mut self, message: &str) -> Result<(), InstallError> {
        Ok(writeln!(self.out, " ! {message}")?)
    }

    /// Where a file is backed up: by its path under `~/.claude`, or under `projects/` by its
    /// absolute path for a file elsewhere.
    fn backup_path(&self, file: &Path) -> PathBuf {
        let run = self
            .options
            .claude_dir
            .join("backups")
            .join(format!("bushido-{}", self.options.stamp));
        if let Ok(relative) = file.strip_prefix(&self.options.claude_dir) {
            return run.join(relative);
        }
        let mut path = run.join("projects");
        path.extend(
            file.components()
                .filter(|part| matches!(part, Component::Normal(_))),
        );
        path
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
                        "kept your {}; reconcile it with crates/bushido/user/.claude/CLAUDE.md in the bushido repository",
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

    /// Deletes what an earlier version installed and this one no longer uses, after a backup.
    fn obsolete_files(&mut self) -> Result<(), InstallError> {
        let obsolete: Vec<PathBuf> = OBSOLETE_USER_FILES
            .iter()
            .map(|name| self.options.claude_dir.join(name))
            .collect();
        let mut found = false;
        for path in &obsolete {
            if !exists(path)? {
                continue;
            }
            found = true;
            if self.options.dry_run {
                writeln!(
                    self.out,
                    "    {} is obsolete: would delete it",
                    path.display()
                )?;
                continue;
            }
            self.backup(path)?;
            std::fs::remove_file(path).map_err(io_error("delete", path))?;
            writeln!(
                self.out,
                "    {} is obsolete: deleted it (backup: {})",
                path.display(),
                self.backup_path(path).display()
            )?;
        }
        if found {
            self.remove_if_emptied(&self.options.claude_dir.join("hooks"), &obsolete)?;
        }
        Ok(())
    }

    /// Removes `dir` when nothing but `deleted` was in it. A symbolic link is never removed.
    fn remove_if_emptied(&mut self, dir: &Path, deleted: &[PathBuf]) -> Result<(), InstallError> {
        let is_real_dir = std::fs::symlink_metadata(dir)
            .map_err(io_error("inspect", dir))?
            .is_dir();
        if !is_real_dir {
            return Ok(());
        }
        for entry in std::fs::read_dir(dir).map_err(io_error("read", dir))? {
            if !deleted.contains(&entry.map_err(io_error("read", dir))?.path()) {
                return Ok(());
            }
        }
        if self.options.dry_run {
            writeln!(self.out, "    would delete {} (empty)", dir.display())?;
        } else {
            std::fs::remove_dir(dir).map_err(io_error("delete", dir))?;
            writeln!(self.out, "    deleted {} (empty)", dir.display())?;
        }
        Ok(())
    }

    fn project_layer(&mut self, project: &Path, behind: Behind) -> Result<(), InstallError> {
        let project = templates::root(project)?;
        writeln!(self.out, "==> Project layer -> {}", project.display())?;
        let adopted = Adopted::load(&project)?;
        adopted.check_not_older(&project)?;
        let mut kept = Vec::new();
        let mut added = Vec::new();
        for template in Template::ALL {
            let name = template.path();
            let target = project.join(name);
            if exists(&target)? {
                kept.push(name);
                continue;
            }
            // ADR 0017: a file deleted after it was adopted stays deleted on update.
            if behind == Behind::Replace && adopted.get(template).is_some() {
                continue;
            }
            added.push(template);
            if self.options.dry_run {
                writeln!(self.out, "    would add {name}")?;
                continue;
            }
            write_file(&target, template.text()?.as_bytes())?;
            writeln!(self.out, "    {name}")?;
        }
        self.adoption(&project, behind, &added)?;
        self.adr_directory(&project)?;
        self.gitignore(&project)?;
        if behind == Behind::Keep && !kept.is_empty() {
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

    /// Records each template the project now holds verbatim, replaces or reports a `behind`
    /// file, and warns about the rest of the drift (ADR 0014, ADR 0017).
    fn adoption(
        &mut self,
        project: &Path,
        behind: Behind,
        added: &[Template],
    ) -> Result<(), InstallError> {
        let before = Adopted::load(project)?;
        let mut after = before.clone();
        let mut untracked = 0;
        for entry in templates::entries(project, &before)? {
            let name = entry.template.path();
            match entry.state {
                State::Current => after.record(entry.template, entry.template.text()?),
                // Still missing after the layer was added: in a dry run, one it would add.
                State::Missing if added.contains(&entry.template) => {
                    after.record(entry.template, entry.template.text()?);
                }
                State::Behind if behind == Behind::Replace => {
                    let text = entry.template.text()?;
                    let path = project.join(name);
                    if self.options.dry_run {
                        writeln!(self.out, "    would update {name} (behind)")?;
                    } else {
                        self.backup(&path)?;
                        write_file(&path, text.as_bytes())?;
                        writeln!(
                            self.out,
                            "    updated {name}: the template changed and the file had not (backup: {})",
                            self.backup_path(&path).display()
                        )?;
                    }
                    after.record(entry.template, text);
                }
                State::Behind | State::Diverged => self.warn(&format!(
                    "{name} is {}: {}",
                    entry.state.label(),
                    entry.state.advice()
                ))?,
                State::Untracked => untracked += 1,
                State::Edited | State::Missing => {}
            }
        }
        if untracked > 0 {
            self.warn(&format!(
                "{untracked} template(s) differ with no adoption recorded, so their drift is not measured. See `bushido status {}`",
                project.display()
            ))?;
        }
        if after == before {
            return Ok(());
        }
        if self.options.dry_run {
            writeln!(self.out, "    would write {}", templates::ADOPTED)?;
        } else {
            after.save(project)?;
            writeln!(self.out, "    {}", templates::ADOPTED)?;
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
