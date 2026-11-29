//! `reinject` (ADR 0006): what must survive compaction.

/// The text printed at the start of a compacted session: the precedence line, then the
/// project's invariants when it has any.
#[must_use]
pub fn context(invariants: Option<&str>) -> String {
    let mut text = String::from(
        "Bushido precedence: Correctness > Verifiability > Clarity > Simplicity > Performance. Done means `just check` passes.\n",
    );
    if let Some(invariants) = invariants {
        text.push_str(invariants);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn always_states_the_precedence() {
        assert!(context(None).starts_with("Bushido precedence: Correctness > Verifiability"));
    }

    #[test]
    fn appends_the_invariants_verbatim() {
        assert_eq!(context(Some("- a\n")).lines().last(), Some("- a"));
    }
}
