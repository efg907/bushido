//! The project templates and the record of what a project adopted of them (ADR 0014).

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use clap::ValueEnum;
use clap::builder::PossibleValue;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use similar::TextDiff;

use super::{InstallError, ProjectAssets, exists, io_error, write_atomically};
use crate::version::{CURRENT, Version};

/// The record of adopted templates, relative to the project root.
pub const ADOPTED: &str = ".claude/bushido-adopted.json";

/// A file bushido ships into a project, copied only when absent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Template {
    /// `AGENTS.md`
    Agents,
    /// `CLAUDE.md`
    Claude,
    /// `justfile`
    Justfile,
    /// `.claude/settings.json`
    Settings,
    /// `.claude/rules/tests.md`
    TestsRule,
    /// `.claude/invariants.md`
    Invariants,
    /// `.claude/oracle-paths.example`
    OraclePaths,
    /// `.pre-commit-config.yaml`
    PrekConfig,
    /// `committed.toml`
    CommitRules,
}

impl Template {
    /// Every template, in the order they are reported.
    pub const ALL: [Self; 9] = [
        Self::Agents,
        Self::Claude,
        Self::Justfile,
        Self::Settings,
        Self::TestsRule,
        Self::Invariants,
        Self::OraclePaths,
        Self::PrekConfig,
        Self::CommitRules,
    ];

    /// The path relative to the project root, which is also the template's name.
    #[must_use]
    pub const fn path(self) -> &'static str {
        match self {
            Self::Agents => "AGENTS.md",
            Self::Claude => "CLAUDE.md",
            Self::Justfile => "justfile",
            Self::Settings => ".claude/settings.json",
            Self::TestsRule => ".claude/rules/tests.md",
            Self::Invariants => ".claude/invariants.md",
            Self::OraclePaths => ".claude/oracle-paths.example",
            Self::PrekConfig => ".pre-commit-config.yaml",
            Self::CommitRules => "committed.toml",
        }
    }

    /// The text this binary ships.
    ///
    /// # Errors
    /// Returns [`InstallError::MissingAsset`] when the template is not embedded, and
    /// [`InstallError::NotUtf8`] when it is not UTF-8.
    pub fn text(self) -> Result<String, InstallError> {
        let asset =
            ProjectAssets::get(self.path()).ok_or(InstallError::MissingAsset(self.path()))?;
        String::from_utf8(asset.data.into_owned()).map_err(|source| InstallError::NotUtf8 {
            template: self.path(),
            source,
        })
    }
}

impl ValueEnum for Template {
    fn value_variants<'a>() -> &'a [Self] {
        &Self::ALL
    }

    fn to_possible_value(&self) -> Option<PossibleValue> {
        Some(PossibleValue::new(self.path()))
    }
}

/// Where a project file stands against its template (ADR 0014).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// The file is absent.
    Missing,
    /// The file equals the template.
    Current,
    /// The file differs; the template has not changed since adoption.
    Edited,
    /// The file is the adopted text; the template has changed since.
    Behind,
    /// The file and the template have both changed since adoption.
    Diverged,
    /// The file differs from the template, and no adoption is recorded.
    Untracked,
}

impl State {
    /// Classifies a file from its contents, the current template and the adopted text.
    #[must_use]
    pub fn of(file: Option<&[u8]>, template: &[u8], adopted: Option<&[u8]>) -> Self {
        match (file, adopted) {
            (None, _) => Self::Missing,
            (Some(file), _) if file == template => Self::Current,
            (Some(_), None) => Self::Untracked,
            (Some(_), Some(adopted)) if adopted == template => Self::Edited,
            (Some(file), Some(adopted)) if file == adopted => Self::Behind,
            (Some(_), Some(_)) => Self::Diverged,
        }
    }

    /// The word `bushido status` prints.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Current => "current",
            Self::Edited => "edited",
            Self::Behind => "behind",
            Self::Diverged => "diverged",
            Self::Untracked => "untracked",
        }
    }

    /// What it means and what to do about it.
    #[must_use]
    pub const fn advice(self) -> &'static str {
        match self {
            Self::Missing => "`bushido add <dir>` adds it",
            Self::Current => "matches the template",
            Self::Edited => "your changes; the template has not changed since you adopted it",
            Self::Behind => {
                "the template changed and you have not edited the file; `bushido update` replaces it"
            }
            Self::Diverged => "the template changed and so did the file; reconcile them",
            Self::Untracked => "differs from the template, and no adoption is recorded",
        }
    }

    /// Whether `bushido diff` has something to show.
    #[must_use]
    pub const fn drifted(self) -> bool {
        matches!(self, Self::Behind | Self::Diverged | Self::Untracked)
    }
}

/// The version of the [`ADOPTED`] format this binary writes. A version that only adds keys
/// keeps it; one that changes the meaning of a key raises it.
const FORMAT: u64 = 1;

/// The contents of [`ADOPTED`]: each template's text as the project adopted it.
///
/// A record is committed and shared, so keys this binary does not know, written by a newer
/// one, are kept through a load and a save. `version` names the bushido that last changed it,
/// so an older one on a teammate's machine does not put older templates back (ADR 0019).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Adopted {
    format: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    version: Option<Version>,
    templates: BTreeMap<String, String>,
    #[serde(flatten)]
    newer: Map<String, Value>,
}

impl Default for Adopted {
    fn default() -> Self {
        Self {
            format: FORMAT,
            version: None,
            templates: BTreeMap::new(),
            newer: Map::new(),
        }
    }
}

impl Adopted {
    /// The record in `project`, empty when there is none.
    ///
    /// # Errors
    /// Returns [`InstallError`] when the record cannot be read or parsed.
    pub fn load(project: &Path) -> Result<Self, InstallError> {
        let path = project.join(ADOPTED);
        if !exists(&path)? {
            return Ok(Self::default());
        }
        let text = std::fs::read_to_string(&path).map_err(io_error("read", &path))?;
        let adopted: Self =
            serde_json::from_str(&text).map_err(|source| InstallError::Adopted {
                path: path.clone(),
                source,
            })?;
        if adopted.format > FORMAT {
            return Err(InstallError::NewerRecord {
                path,
                format: adopted.format,
            });
        }
        Ok(adopted)
    }

    /// Refuses a binary older than the one that last changed the record.
    ///
    /// # Errors
    /// Returns [`InstallError::OlderBinary`] when this binary is older.
    pub fn check_not_older(&self, project: &Path) -> Result<(), InstallError> {
        match self.version {
            Some(recorded) if recorded > CURRENT => Err(InstallError::OlderBinary {
                path: project.join(ADOPTED),
                recorded,
            }),
            _ => Ok(()),
        }
    }

    /// Writes the record into `project`.
    ///
    /// # Errors
    /// Returns [`InstallError`] when the record cannot be written.
    pub fn save(&self, project: &Path) -> Result<(), InstallError> {
        let path = project.join(ADOPTED);
        let stamped = Self {
            version: Some(CURRENT),
            ..self.clone()
        };
        let mut text = serde_json::to_string_pretty(&stamped).map_err(InstallError::Serialise)?;
        text.push('\n');
        write_atomically(&path, text.as_bytes())
    }

    /// The text adopted for `template`, if any.
    #[must_use]
    pub fn get(&self, template: Template) -> Option<&str> {
        self.templates.get(template.path()).map(String::as_str)
    }

    /// Records `text` as adopted for `template`.
    pub fn record(&mut self, template: Template, text: String) {
        self.templates.insert(template.path().to_owned(), text);
    }
}

/// One template in a project, with everything needed to classify and diff it.
#[derive(Debug)]
pub struct Entry {
    /// Which template.
    pub template: Template,
    /// Where it stands.
    pub state: State,
    file: Option<Vec<u8>>,
    text: String,
    adopted: Option<String>,
}

impl Entry {
    /// The difference `bushido diff` prints, or `None` when the file has not drifted.
    #[must_use]
    pub fn diff(&self) -> Option<String> {
        let name = self.template.path();
        let (old, from) = match self.state {
            State::Behind | State::Diverged => (self.adopted.clone()?, "the text you adopted"),
            State::Untracked => (
                String::from_utf8_lossy(self.file.as_deref()?).into_owned(),
                "your file",
            ),
            State::Missing | State::Current | State::Edited => return None,
        };
        let diff = TextDiff::from_lines(&old, &self.text);
        Some(format!(
            "# {name} is {}: from {from} to the template\n{}",
            self.state.label(),
            diff.unified_diff()
                .context_radius(3)
                .header(&format!("a/{name}"), &format!("b/{name}"))
        ))
    }
}

/// The root of an existing project directory.
///
/// # Errors
/// Returns [`InstallError::NotADirectory`] when `project` is not a directory.
pub fn root(project: &Path) -> Result<PathBuf, InstallError> {
    if !project.is_dir() {
        return Err(InstallError::NotADirectory(project.to_path_buf()));
    }
    project.canonicalize().map_err(io_error("resolve", project))
}

/// Every template in `project`, classified against `adopted`.
///
/// # Errors
/// Returns [`InstallError`] when a file cannot be read.
pub fn entries(project: &Path, adopted: &Adopted) -> Result<Vec<Entry>, InstallError> {
    Template::ALL
        .into_iter()
        .map(|template| {
            let path = project.join(template.path());
            let file = if exists(&path)? {
                Some(std::fs::read(&path).map_err(io_error("read", &path))?)
            } else {
                None
            };
            let text = template.text()?;
            let adopted = adopted.get(template).map(str::to_owned);
            let state = State::of(
                file.as_deref(),
                text.as_bytes(),
                adopted.as_deref().map(str::as_bytes),
            );
            Ok(Entry {
                template,
                state,
                file,
                text,
                adopted,
            })
        })
        .collect()
}

/// `bushido status`: prints where each template in `project` stands.
///
/// # Errors
/// Returns [`InstallError`] when the project or its record cannot be read.
pub fn status(project: &Path, out: &mut impl Write) -> Result<(), InstallError> {
    let project = root(project)?;
    let entries = entries(&project, &Adopted::load(&project)?)?;
    writeln!(out, "==> Templates in {}", project.display())?;
    let width = Template::ALL
        .map(|t| t.path().len())
        .into_iter()
        .max()
        .unwrap_or(0);
    for entry in &entries {
        writeln!(
            out,
            "    {:<9} {:<width$}  {}",
            entry.state.label(),
            entry.template.path(),
            entry.state.advice()
        )?;
    }
    if entries.iter().any(|e| e.state.drifted()) {
        writeln!(
            out,
            "==> Next: `bushido diff {0}`, reconcile each file, then `bushido adopt {0} <template>…`",
            project.display()
        )?;
    }
    Ok(())
}

/// `bushido diff`: prints what drifted in `project`, for the templates in `only` or all of them
/// when it is empty, as a patch `git apply` takes in the project root.
///
/// # Errors
/// Returns [`InstallError`] when the project or its record cannot be read.
pub fn diff(project: &Path, only: &[Template], out: &mut impl Write) -> Result<(), InstallError> {
    let project = root(project)?;
    for entry in entries(&project, &Adopted::load(&project)?)? {
        if !only.is_empty() && !only.contains(&entry.template) {
            continue;
        }
        if let Some(diff) = entry.diff() {
            write!(out, "{diff}")?;
        }
    }
    Ok(())
}

/// `bushido adopt`: records the current text of each template as adopted by `project`.
///
/// # Errors
/// Returns [`InstallError::NotAdoptable`] for a template whose file is missing, and
/// [`InstallError`] when the record cannot be read or written.
pub fn adopt(
    project: &Path,
    templates: &[Template],
    out: &mut impl Write,
) -> Result<(), InstallError> {
    let project = root(project)?;
    let mut adopted = Adopted::load(&project)?;
    adopted.check_not_older(&project)?;
    for &template in templates {
        if !exists(&project.join(template.path()))? {
            return Err(InstallError::NotAdoptable {
                template: template.path(),
                project,
            });
        }
        adopted.record(template, template.text()?);
    }
    adopted.save(&project)?;
    for template in templates {
        writeln!(out, "    adopted {}", template.path())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    #[test]
    fn each_state_is_reached() {
        let t = b"template".as_slice();
        assert_eq!(State::of(None, t, Some(t)), State::Missing);
        assert_eq!(State::of(Some(t), t, None), State::Current);
        assert_eq!(State::of(Some(t), t, Some(b"old")), State::Current);
        assert_eq!(State::of(Some(b"mine"), t, None), State::Untracked);
        assert_eq!(State::of(Some(b"mine"), t, Some(t)), State::Edited);
        assert_eq!(State::of(Some(b"old"), t, Some(b"old")), State::Behind);
        assert_eq!(State::of(Some(b"mine"), t, Some(b"old")), State::Diverged);
    }

    #[test]
    fn a_template_name_round_trips_and_an_unknown_one_is_refused() {
        for template in Template::ALL {
            assert_eq!(Template::from_str(template.path(), false), Ok(template));
            assert!(template.text().is_ok(), "{} is embedded", template.path());
        }
        assert!(Template::from_str("README.md", false).is_err());
    }

    #[test]
    fn every_shipped_project_file_but_the_gitignore_is_a_template() {
        let mut shipped: Vec<String> = ProjectAssets::iter()
            .map(std::borrow::Cow::into_owned)
            .filter(|name| name != ".gitignore")
            .collect();
        shipped.sort();
        let mut templates: Vec<String> = Template::ALL.map(|t| t.path().to_owned()).to_vec();
        templates.sort();
        assert_eq!(shipped, templates);
    }

    #[test]
    fn the_record_keys_templates_by_path_and_keeps_what_a_newer_version_wrote() {
        let mut adopted = Adopted::default();
        adopted.record(Template::Justfile, "check:\n".into());
        let text = serde_json::to_string(&adopted).expect("serialises");
        assert_eq!(text, r#"{"format":1,"templates":{"justfile":"check:\n"}}"#);
        assert_eq!(
            serde_json::from_str::<Adopted>(&text).expect("parses"),
            adopted
        );

        let newer = r#"{"format":1,"templates":{"later.md":"x"},"answers":{"name":"p"}}"#;
        let mut kept: Adopted = serde_json::from_str(newer).expect("parses");
        kept.record(Template::Claude, "y".into());
        let saved: Value =
            serde_json::from_str(&serde_json::to_string(&kept).expect("serialises")).expect("JSON");
        assert_eq!(saved["templates"]["later.md"], "x");
        assert_eq!(saved["answers"]["name"], "p");
    }

    fn text() -> impl Strategy<Value = Option<Vec<u8>>> {
        prop::option::of(prop::collection::vec(0u8..3, 0..3))
    }

    proptest! {
        #[test]
        fn current_means_equal_to_the_template_and_drift_means_neither_equal_nor_merely_edited(
            file in text(), template in prop::collection::vec(0u8..3, 0..3), adopted in text(),
        ) {
            let state = State::of(file.as_deref(), &template, adopted.as_deref());
            prop_assert_eq!(state == State::Missing, file.is_none());
            prop_assert_eq!(state == State::Current, file.as_deref() == Some(template.as_slice()));
            if state.drifted() {
                prop_assert_ne!(file.as_deref(), Some(template.as_slice()));
                prop_assert_ne!(adopted.as_deref(), Some(template.as_slice()));
            }
            if adopted.as_deref() == Some(template.as_slice()) {
                prop_assert!(!state.drifted(), "adopting the template clears drift");
            }
        }
    }
}
