//! Hook protocol types shared by every hook.

pub mod bash;
pub mod just;
pub mod oracle;
pub mod reinject;
pub mod run;
pub mod shell;

use clap::ValueEnum;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// What a `PreToolUse` hook tells Claude Code to do with a tool call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Let the call proceed without comment.
    Allow,
    /// Ask the user before the call proceeds, giving the reason.
    Ask {
        /// Shown to the user and to Claude.
        reason: String,
    },
}

impl Decision {
    /// The JSON a hook prints on stdout, or `None` when it has nothing to say.
    #[must_use]
    pub fn to_output(&self) -> Option<Value> {
        match self {
            Self::Allow => None,
            Self::Ask { reason } => Some(json!({
                "hookSpecificOutput": {
                    "hookEventName": "PreToolUse",
                    "permissionDecision": "ask",
                    "permissionDecisionReason": reason,
                }
            })),
        }
    }
}

/// The hook input was not valid JSON of the expected shape.
#[derive(Debug, thiserror::Error)]
#[error(
    "hook input is not the JSON Claude Code documents for this tool ({0}). Update bushido, or report this if Claude Code changed the hook protocol"
)]
pub struct InputError(#[from] serde_json::Error);

#[derive(Deserialize)]
struct Envelope<T> {
    tool_input: T,
}

/// Parses a hook's stdin into the `tool_input` of the call.
///
/// # Errors
/// Returns [`InputError`] when `stdin` is not JSON with a `tool_input` object of shape `T`.
pub fn parse_tool_input<T: DeserializeOwned>(stdin: &str) -> Result<T, InputError> {
    Ok(serde_json::from_str::<Envelope<T>>(stdin)?.tool_input)
}

/// The `tool_input` of an Edit or Write call.
#[derive(Debug, Deserialize)]
pub struct EditCall {
    file_path: Option<String>,
}

impl EditCall {
    /// The file the call targets, if it names one.
    #[must_use]
    pub fn file_path(&self) -> Option<&str> {
        self.file_path.as_deref().filter(|p| !p.is_empty())
    }
}

/// The part of a `Stop` hook's input that the gate reads.
#[derive(Debug, Deserialize)]
pub struct StopInput {
    #[serde(default)]
    stop_hook_active: bool,
}

impl StopInput {
    /// Parses the hook's stdin.
    ///
    /// # Errors
    /// Returns [`InputError`] when `stdin` is not a JSON object.
    pub fn parse(stdin: &str) -> Result<Self, InputError> {
        Ok(serde_json::from_str(stdin)?)
    }

    /// Whether Claude is already continuing because a Stop hook blocked, which means the gate
    /// must not run again.
    #[must_use]
    pub fn is_reentry(&self) -> bool {
        self.stop_hook_active
    }
}

/// The `tool_input` of a Bash call.
#[derive(Debug, Deserialize)]
pub struct BashCall {
    command: Option<String>,
}

impl BashCall {
    /// The command line, empty when the call names none.
    #[must_use]
    pub fn command(&self) -> &str {
        self.command.as_deref().unwrap_or_default()
    }
}

/// The hooks bushido ships. The registry below is the one place that says when each runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Hook {
    /// Blocks destructive or gate-bypassing shell commands (ADR 0013).
    GuardBash,
    /// Asks before an existing test or gate changes (ADR 0003).
    GuardOracle,
    /// Runs `just fix` on an edited file (ADR 0004).
    PostEdit,
    /// Restores the precedence line and invariants after compaction (ADR 0006).
    Reinject,
    /// Keeps Claude working until `just check` passes (ADR 0005).
    StopGate,
}

impl Hook {
    /// Every hook, in the order they are registered.
    pub const ALL: [Self; 5] = [
        Self::GuardBash,
        Self::GuardOracle,
        Self::PostEdit,
        Self::StopGate,
        Self::Reinject,
    ];

    /// The name used on the command line and in `settings.json`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::GuardBash => "guard-bash",
            Self::GuardOracle => "guard-oracle",
            Self::PostEdit => "post-edit",
            Self::Reinject => "reinject",
            Self::StopGate => "stop-gate",
        }
    }

    /// The Claude Code event the hook listens to.
    #[must_use]
    pub const fn event(self) -> &'static str {
        match self {
            Self::GuardBash | Self::GuardOracle => "PreToolUse",
            Self::PostEdit => "PostToolUse",
            Self::Reinject => "SessionStart",
            Self::StopGate => "Stop",
        }
    }

    /// Which tool calls or session starts trigger it, if the event takes a matcher.
    #[must_use]
    pub const fn matcher(self) -> Option<&'static str> {
        match self {
            Self::GuardBash => Some("Bash"),
            Self::GuardOracle | Self::PostEdit => Some("Edit|Write"),
            Self::Reinject => Some("compact"),
            Self::StopGate => None,
        }
    }

    /// Seconds before Claude Code cancels the hook (ADR 0009).
    #[must_use]
    pub const fn timeout_seconds(self) -> u32 {
        match self {
            Self::GuardBash | Self::GuardOracle | Self::Reinject => 10,
            Self::PostEdit => 120,
            Self::StopGate => 600,
        }
    }

    /// Runs the hook.
    #[must_use]
    pub fn run(self, context: &run::Context) -> run::Outcome {
        match self {
            Self::GuardBash => run::guard_bash(context),
            Self::GuardOracle => run::guard_oracle(context),
            Self::PostEdit => run::post_edit(context),
            Self::Reinject => run::reinject(context),
            Self::StopGate => run::stop_gate(context),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_registry_names_match_the_command_line_names() {
        for hook in Hook::ALL {
            let possible = hook.to_possible_value().expect("every variant has a name");
            assert_eq!(possible.get_name(), hook.name());
        }
    }

    #[test]
    fn every_hook_is_registered_once_with_a_timeout() {
        let mut seen = Hook::ALL.to_vec();
        seen.sort_by_key(|h| h.name());
        seen.dedup();
        assert_eq!(seen.len(), Hook::value_variants().len());
        assert!(Hook::ALL.iter().all(|h| h.timeout_seconds() > 0));
    }
}
