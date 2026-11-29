//! What bushido has set up on this machine: the version that last updated the user layer, and
//! the projects `bushido update` walks (ADR 0016, ADR 0019).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::{InstallError, exists, io_error, write_atomically};
use crate::version::{CURRENT, Version};

/// The file, relative to `~/.claude`.
pub const INSTALLATION: &str = "bushido.json";

/// The version of the format this binary writes. A version that only adds keys keeps it; one
/// that changes the meaning of a key raises it.
const FORMAT: u64 = 1;

/// The version that last updated the user layer, absent until one has, and the projects
/// bushido was added to, by canonical path. Keys this binary does not know, written by a newer
/// one, are kept through a load and a save.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Installation {
    format: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    version: Option<Version>,
    projects: BTreeSet<PathBuf>,
    #[serde(flatten)]
    newer: Map<String, Value>,
}

impl Default for Installation {
    fn default() -> Self {
        Self {
            format: FORMAT,
            version: None,
            projects: BTreeSet::new(),
            newer: Map::new(),
        }
    }
}

impl Installation {
    /// The file in `claude_dir`, or an empty installation when there is none.
    ///
    /// # Errors
    /// Returns [`InstallError`] when the file cannot be read or parsed, or is in a newer format
    /// than this binary reads.
    pub fn load(claude_dir: &Path) -> Result<Self, InstallError> {
        let path = claude_dir.join(INSTALLATION);
        if !exists(&path)? {
            return Ok(Self::default());
        }
        let text = std::fs::read_to_string(&path).map_err(io_error("read", &path))?;
        let registry: Self =
            serde_json::from_str(&text).map_err(|source| InstallError::Installation {
                path: path.clone(),
                source,
            })?;
        if registry.format > FORMAT {
            return Err(InstallError::NewerRecord {
                path,
                format: registry.format,
            });
        }
        if let Some(relative) = registry.projects.iter().find(|p| !p.is_absolute()) {
            return Err(InstallError::RelativeProject {
                path,
                entry: relative.clone(),
            });
        }
        Ok(registry)
    }

    /// The version that last updated the user layer, if one has.
    #[must_use]
    pub const fn version(&self) -> Option<Version> {
        self.version
    }

    /// Records that this binary updated the user layer.
    pub fn record_update(&mut self) {
        self.version = Some(CURRENT);
    }

    /// Refuses a binary older than the one that last updated the user layer, which would put
    /// back older files (ADR 0019).
    ///
    /// # Errors
    /// Returns [`InstallError::OlderBinary`] when this binary is older.
    pub fn check_not_older(&self, claude_dir: &Path) -> Result<(), InstallError> {
        match self.version {
            Some(recorded) if recorded > CURRENT => Err(InstallError::OlderBinary {
                path: claude_dir.join(INSTALLATION),
                recorded,
            }),
            _ => Ok(()),
        }
    }

    /// Writes the file into `claude_dir`.
    ///
    /// # Errors
    /// Returns [`InstallError`] when the file cannot be written.
    pub fn save(&self, claude_dir: &Path) -> Result<(), InstallError> {
        let mut text = serde_json::to_string_pretty(self).map_err(InstallError::Serialise)?;
        text.push('\n');
        write_atomically(&claude_dir.join(INSTALLATION), text.as_bytes())
    }

    /// Adds a project by its canonical path. Returns whether it was new.
    pub fn insert(&mut self, project: PathBuf) -> bool {
        self.projects.insert(project)
    }

    /// Takes a project off the list. Returns whether it was there.
    pub fn remove(&mut self, project: &Path) -> bool {
        self.projects.remove(project)
    }

    /// Whether `project`, a canonical path, is on the list.
    #[must_use]
    pub fn contains(&self, project: &Path) -> bool {
        self.projects.contains(project)
    }

    /// The listed projects, in path order.
    pub fn projects(&self) -> impl Iterator<Item = &Path> {
        self.projects.iter().map(PathBuf::as_path)
    }

    /// The listed project that `query` names: its path, a path to its directory, or the last
    /// component of its path. A listed directory wins; otherwise a name is matched, so an
    /// unrelated directory of the same name in the working directory does not hide a project.
    ///
    /// # Errors
    /// Returns [`InstallError::NotAdded`] for a directory that is neither listed nor the name of
    /// a listed project, [`InstallError::UnknownProject`] for a name that matches none, and
    /// [`InstallError::AmbiguousProject`] for a name that matches several.
    pub fn resolve(&self, query: &str) -> Result<PathBuf, InstallError> {
        let given = Path::new(query);
        if self.projects.contains(given) {
            return Ok(given.to_path_buf());
        }
        let directory = if given.is_dir() {
            let canonical = given.canonicalize().map_err(io_error("resolve", given))?;
            if self.contains(&canonical) {
                return Ok(canonical);
            }
            Some(canonical)
        } else {
            None
        };
        self.by_name(query)
            .map_err(|error| match (error, directory) {
                (InstallError::UnknownProject(_), Some(canonical)) => {
                    InstallError::NotAdded(canonical)
                }
                (error, _) => error,
            })
    }

    fn by_name(&self, query: &str) -> Result<PathBuf, InstallError> {
        let mut named = self
            .projects
            .iter()
            .filter(|p| p.file_name().is_some_and(|name| name == query));
        match (named.next(), named.next()) {
            (None, _) => Err(InstallError::UnknownProject(query.to_owned())),
            (Some(one), None) => Ok(one.clone()),
            (Some(first), Some(second)) => Err(InstallError::AmbiguousProject {
                name: query.to_owned(),
                matches: [first, second]
                    .into_iter()
                    .chain(named)
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", "),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn listed(paths: &[&str]) -> Installation {
        let mut registry = Installation::default();
        for path in paths {
            registry.insert(PathBuf::from(path));
        }
        registry
    }

    #[test]
    fn a_name_resolves_to_the_one_project_it_ends_and_never_guesses_between_several() {
        let registry = listed(&["/code/api", "/code/web", "/old/web"]);
        assert_eq!(
            registry.resolve("api").expect("one match"),
            Path::new("/code/api")
        );
        assert_eq!(
            registry.resolve("/old/web").expect("an exact path"),
            Path::new("/old/web")
        );
        let ambiguous = registry.resolve("web").expect_err("two match");
        assert!(
            ambiguous.to_string().contains("/code/web, /old/web"),
            "{ambiguous}"
        );
        assert!(matches!(
            registry.resolve("cli"),
            Err(InstallError::UnknownProject(_))
        ));
    }

    #[test]
    fn a_directory_that_was_never_added_is_refused_with_a_fix() {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let error = listed(&["/code/api"])
            .resolve(&dir.path().display().to_string())
            .expect_err("not listed");
        assert!(error.to_string().contains("bushido add"), "{error}");
    }

    #[test]
    fn the_list_keeps_what_a_newer_version_wrote() {
        let newer = r#"{"format":1,"projects":["/code/api"],"pins":{"api":"0.2"}}"#;
        let mut registry: Installation = serde_json::from_str(newer).expect("parses");
        registry.insert(PathBuf::from("/code/web"));
        let saved: Value =
            serde_json::from_str(&serde_json::to_string(&registry).expect("serialises"))
                .expect("JSON");
        assert_eq!(
            saved["projects"],
            serde_json::json!(["/code/api", "/code/web"])
        );
        assert_eq!(saved["pins"]["api"], "0.2");
    }
}
