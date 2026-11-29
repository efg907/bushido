//! `guard-oracle` (ADR 0003): changing an existing test or gate asks the user first.

use regex::Regex;

const BUILTIN: &[&str] = &[
    r"(^|/)(tests?|__tests__|spec)/",
    r"(^|/)tests\.rs$",
    r"_test\.[^/]+$",
    r"\.(test|spec)\.[^/]+$",
    r"(^|/)test_[^/]+\.py$",
    r"(^|/)(justfile|\.justfile)$",
    r"^\.github/workflows/",
    r"(^|/)(\.pre-commit-config\.yaml|deny\.toml|clippy\.toml|rustfmt\.toml|\.rustfmt\.toml)$",
    r"(^|/)\.claude/(settings\.json|oracle-paths|hooks/)",
];

const DOCUMENTATION_SUFFIXES: &[&str] = &[".md", ".txt", ".rst"];

/// A line of `.claude/oracle-paths` is not a valid regular expression.
#[derive(Debug, thiserror::Error)]
#[error(
    "line {line} of .claude/oracle-paths is not a valid regular expression ({source}). Fix or delete the line"
)]
pub struct PatternError {
    line: usize,
    source: regex::Error,
}

/// The set of paths whose modification needs the user's approval.
#[derive(Debug)]
pub struct Oracle {
    pattern: Regex,
}

impl Oracle {
    /// The built-in oracle plus a project's patterns: one regular expression per line, blank
    /// lines and `#` lines ignored.
    ///
    /// # Errors
    /// Returns [`PatternError`] naming the first line that is not a valid regular expression.
    pub fn new(project_patterns: &str) -> Result<Self, PatternError> {
        let mut alternatives: Vec<&str> = BUILTIN.to_vec();
        for (index, line) in project_patterns.lines().enumerate() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            Regex::new(line).map_err(|source| PatternError {
                line: index + 1,
                source,
            })?;
            alternatives.push(line);
        }
        let joined = alternatives
            .iter()
            .map(|a| format!("(?:{a})"))
            .collect::<Vec<_>>()
            .join("|");
        // Every alternative parsed on its own, so the union cannot fail to parse.
        let pattern = Regex::new(&joined).map_err(|source| PatternError { line: 0, source })?;
        Ok(Self { pattern })
    }

    /// Whether editing `relative` (a path relative to the project) touches the oracle.
    #[must_use]
    pub fn protects(&self, relative: &str) -> bool {
        !is_documentation(relative) && self.pattern.is_match(relative)
    }
}

fn is_documentation(path: &str) -> bool {
    DOCUMENTATION_SUFFIXES
        .iter()
        .any(|suffix| path.ends_with(suffix))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn builtin() -> Oracle {
        Oracle::new("").expect("built-in patterns are valid")
    }

    #[test]
    fn protects_tests_and_gates() {
        let oracle = builtin();
        for path in [
            "tests/a.rs",
            "src/foo/tests.rs",
            "deny.toml",
            ".pre-commit-config.yaml",
            "justfile",
            ".github/workflows/ci.yml",
            "src/foo_test.go",
            "web/app.test.ts",
            "pkg/test_parse.py",
            ".claude/settings.json",
            ".claude/hooks/guard.sh",
        ] {
            assert!(oracle.protects(path), "{path} should be protected");
        }
    }

    #[test]
    fn leaves_source_and_documentation_alone() {
        let oracle = builtin();
        for path in [
            "src/lib.rs",
            "benches/x.rs",
            "tests/README.md",
            "docs/notes.txt",
            "tests/spec.rst",
        ] {
            assert!(!oracle.protects(path), "{path} should be free");
        }
    }

    #[test]
    fn project_patterns_extend_the_oracle() {
        let oracle = Oracle::new("# project oracle\n\n(^|/)benches/\n").expect("valid");
        assert!(oracle.protects("benches/x.rs"));
        assert!(!oracle.protects("src/lib.rs"));
    }

    #[test]
    fn an_invalid_project_pattern_names_its_line() {
        let error = Oracle::new("# ok\n(unclosed\n").expect_err("must reject");
        assert!(
            error
                .to_string()
                .starts_with("line 2 of .claude/oracle-paths"),
            "{error}"
        );
    }

    proptest! {
        #[test]
        fn documentation_is_never_protected(stem in ".*", suffix in prop::sample::select(DOCUMENTATION_SUFFIXES)) {
            let oracle = Oracle::new("(?s).*").expect("valid");
            let path = format!("{stem}{suffix}");
            prop_assert!(!oracle.protects(&path));
        }

        #[test]
        fn extra_patterns_only_widen_the_oracle(path in ".*", extra in "[a-z/]{1,8}") {
            let narrow = builtin();
            let wide = Oracle::new(&extra).expect("literal patterns are valid");
            prop_assert!(!narrow.protects(&path) || wide.protects(&path));
        }

        #[test]
        fn any_path_is_classified_without_panicking(path in "\\PC*") {
            let _ = builtin().protects(&path);
        }
    }
}
