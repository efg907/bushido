//! The hooks as processes: read the input, touch the project, report an [`Outcome`].

use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};

use super::oracle::Oracle;
use super::{BashCall, Decision, EditCall, StopInput, bash, just, parse_tool_input, reinject};

/// What a hook reports to Claude Code. Exit code 2 blocks a `PreToolUse` call, sends the
/// failure of a `PostToolUse` hook to Claude, and keeps Claude working after a `Stop`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// The process exit code.
    pub code: u8,
    /// Printed on stdout.
    pub stdout: String,
    /// Printed on stderr.
    pub stderr: String,
}

// ADR 0012
const BLOCK: u8 = 2;

impl Outcome {
    fn say(stdout: String) -> Self {
        Self {
            stdout,
            ..Self::default()
        }
    }

    /// An outcome that blocks, with `stderr` as the reason.
    #[must_use]
    pub fn block(stderr: String) -> Self {
        Self {
            code: BLOCK,
            stderr,
            ..Self::default()
        }
    }
}

/// Where a hook runs.
#[derive(Debug)]
pub struct Context {
    /// The project root: `CLAUDE_PROJECT_DIR`, or the working directory.
    pub root: PathBuf,
    /// Everything read from stdin.
    pub stdin: String,
}

impl Context {
    /// Reads stdin and the project root.
    ///
    /// # Errors
    /// Returns a message when stdin cannot be read or there is no project root.
    pub fn from_environment() -> Result<Self, String> {
        let mut stdin = String::new();
        io::stdin()
            .read_to_string(&mut stdin)
            .map_err(|e| format!("could not read the hook input ({e})"))?;
        let root = match std::env::var_os("CLAUDE_PROJECT_DIR") {
            Some(dir) => PathBuf::from(dir),
            None => std::env::current_dir()
                .map_err(|e| format!("no CLAUDE_PROJECT_DIR and no working directory ({e})"))?,
        };
        Ok(Self { root, stdin })
    }
}

fn failed(message: &str) -> Outcome {
    Outcome::block(format!("bushido: {message}\n"))
}

/// `guard-bash` (ADR 0013).
#[must_use]
pub fn guard_bash(context: &Context) -> Outcome {
    let call: BashCall = match parse_tool_input(&context.stdin) {
        Ok(call) => call,
        Err(e) => return failed(&e.to_string()),
    };
    match bash::check(call.command()) {
        Ok(()) => Outcome::default(),
        Err(violation) => failed(&format!("Blocked: {violation}")),
    }
}

/// `guard-oracle` (ADR 0003).
#[must_use]
pub fn guard_oracle(context: &Context) -> Outcome {
    match oracle_decision(context) {
        Ok(decision) => decision
            .to_output()
            .map_or_else(Outcome::default, |json| Outcome::say(format!("{json}\n"))),
        Err(message) => failed(&message),
    }
}

fn oracle_decision(context: &Context) -> Result<Decision, String> {
    let input: EditCall = parse_tool_input(&context.stdin).map_err(|e| e.to_string())?;
    let Some(file) = input.file_path() else {
        return Ok(Decision::Allow);
    };
    if !Path::new(file).exists() {
        return Ok(Decision::Allow);
    }
    let patterns_file = context.root.join(".claude/oracle-paths");
    let patterns = match std::fs::read_to_string(&patterns_file) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => {
            return Err(format!(
                "could not read {} ({e}). Fix its permissions",
                patterns_file.display()
            ));
        }
    };
    let oracle = Oracle::new(&patterns).map_err(|e| e.to_string())?;
    let relative = Path::new(file)
        .strip_prefix(&context.root)
        .unwrap_or(Path::new(file))
        .to_string_lossy();
    Ok(if oracle.protects(&relative) {
        Decision::Ask {
            reason: format!(
                "Modifies the oracle ({relative}). State why the existing assertion or gate is wrong."
            ),
        }
    } else {
        Decision::Allow
    })
}

/// `post-edit` (ADR 0004).
#[must_use]
pub fn post_edit(context: &Context) -> Outcome {
    match run_post_edit(context) {
        Ok(outcome) => outcome,
        Err(message) => failed(&message),
    }
}

fn run_post_edit(context: &Context) -> Result<Outcome, String> {
    let input: EditCall = parse_tool_input(&context.stdin).map_err(|e| e.to_string())?;
    let Some(file) = input.file_path() else {
        return Ok(Outcome::default());
    };
    if !Path::new(file).starts_with(&context.root) || !has_recipe(&context.root, "fix")? {
        return Ok(Outcome::default());
    }
    let (status, output) = run_just(&context.root, &["fix", file])?;
    if status.success() {
        return Ok(Outcome::default());
    }
    Ok(Outcome::block(format!(
        "just fix {file} failed. Resolve before continuing:\n{}\n",
        just::tail(&output, 40)
    )))
}

/// `stop-gate` (ADR 0005).
#[must_use]
pub fn stop_gate(context: &Context) -> Outcome {
    match run_stop_gate(context) {
        Ok(outcome) => outcome,
        Err(message) => failed(&message),
    }
}

fn run_stop_gate(context: &Context) -> Result<Outcome, String> {
    let input = StopInput::parse(&context.stdin).map_err(|e| e.to_string())?;
    if input.is_reentry() || !has_recipe(&context.root, "check")? || !has_changes(&context.root)? {
        return Ok(Outcome::default());
    }
    let (status, output) = run_just(&context.root, &["check"])?;
    if status.success() {
        return Ok(Outcome::default());
    }
    Ok(Outcome::block(format!(
        "just check failed. The change is not done. Fix the cause, not the test:\n{}\n",
        just::tail(&output, 60)
    )))
}

/// `reinject` (ADR 0006).
#[must_use]
pub fn reinject(context: &Context) -> Outcome {
    let path = context.root.join(".claude/invariants.md");
    match std::fs::read_to_string(&path) {
        Ok(text) => Outcome::say(reinject::context(Some(&text))),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Outcome::say(reinject::context(None)),
        Err(e) => failed(&format!(
            "could not read {} ({e}). Fix its permissions",
            path.display()
        )),
    }
}

/// A project without a justfile has no contract and nothing to run. A project with one on a
/// machine without `just` is an error, so the gate never switches off unseen (ADR 0021).
pub(crate) fn has_recipe(root: &Path, recipe: &str) -> Result<bool, String> {
    match Command::new("just")
        .arg("--summary")
        .current_dir(root)
        .stderr(Stdio::null())
        .output()
    {
        Ok(out) => {
            Ok(out.status.success()
                && just::has_recipe(&String::from_utf8_lossy(&out.stdout), recipe))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            if has_justfile(root)? {
                Err(format!(
                    "{} has a justfile, but `just` is not installed, so its gate cannot run. Run `bushido update`, or `cargo install just --locked`",
                    root.display()
                ))
            } else {
                Ok(false)
            }
        }
        Err(e) => Err(format!("could not run `just --summary` ({e})")),
    }
}

/// Whether `root` holds a justfile under a name `just` reads: `justfile` or `.justfile`, in
/// any case.
fn has_justfile(root: &Path) -> Result<bool, String> {
    let entries =
        std::fs::read_dir(root).map_err(|e| format!("could not read {} ({e})", root.display()))?;
    for entry in entries {
        let name = entry
            .map_err(|e| format!("could not read {} ({e})", root.display()))?
            .file_name();
        if name.eq_ignore_ascii_case("justfile") || name.eq_ignore_ascii_case(".justfile") {
            return Ok(true);
        }
    }
    Ok(false)
}

fn has_changes(root: &Path) -> Result<bool, String> {
    let out = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(root)
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("could not run `git status` ({e}). Install git"))?;
    Ok(out.status.success() && !out.stdout.is_empty())
}

/// Runs `just <args>` in `root`, returning its status and stdout and stderr interleaved.
fn run_just(root: &Path, args: &[&str]) -> Result<(ExitStatus, String), String> {
    let (mut reader, writer) = io::pipe().map_err(|e| format!("could not create a pipe ({e})"))?;
    let mut command = Command::new("just");
    command.args(args).current_dir(root);
    command
        .stdout(writer.try_clone().map_err(|e| e.to_string())?)
        .stderr(writer);
    let mut child = command
        .spawn()
        .map_err(|e| format!("could not run `just {}` ({e})", args.join(" ")))?;
    drop(command);
    let mut output = String::new();
    reader
        .read_to_string(&mut output)
        .map_err(|e| format!("could not read the output of `just` ({e})"))?;
    let status = child
        .wait()
        .map_err(|e| format!("could not wait for `just` ({e})"))?;
    Ok((status, output))
}
