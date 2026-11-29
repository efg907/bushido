//! Pure helpers for hooks that run `just` recipes (ADRs 0004 and 0005).

/// Whether the output of `just --summary` lists `recipe`. Matches whole names only.
#[must_use]
pub fn has_recipe(summary: &str, recipe: &str) -> bool {
    summary.split_whitespace().any(|name| name == recipe)
}

/// The last `count` lines of `text`, joined by newlines.
#[must_use]
pub fn tail(text: &str, count: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(count)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn a_recipe_is_matched_by_whole_name() {
        assert!(has_recipe("check fix test", "fix"));
        assert!(!has_recipe("check fixup test", "fix"));
        assert!(!has_recipe("", "fix"));
    }

    #[test]
    fn tail_keeps_the_last_lines() {
        assert_eq!(tail("a\nb\nc\nd", 2), "c\nd");
        assert_eq!(tail("a\nb", 5), "a\nb");
        assert_eq!(tail("a\nb", 0), "");
    }

    proptest! {
        #[test]
        fn tail_matches_a_model_that_takes_lines_from_the_end(text in "[a-z\\n]*", count in 0usize..8) {
            let mut model: Vec<&str> = text.lines().rev().take(count).collect();
            model.reverse();
            prop_assert_eq!(tail(&text, count), model.join("\n"));
        }

        #[test]
        fn a_listed_name_is_always_found(names in prop::collection::vec("[a-z]{1,6}", 1..5), pick in 0usize..5) {
            let name = &names[pick % names.len()];
            prop_assert!(has_recipe(&names.join(" "), name));
        }
    }
}
