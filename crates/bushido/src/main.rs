//! The `bushido` command: hooks for Claude Code.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use bushido::hook::Hook;
use bushido::hook::run::{Context, Outcome};
use bushido::install::Options;
use bushido::install::settings::BinaryPath;
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run one hook: reads the hook input from stdin, answers on stdout and the exit code.
    Hook { name: Hook },
    /// Install the principles, agents, skills and hook registrations into `~/.claude`, and the
    /// project contract into a repository.
    Install {
        /// Report what would change and write nothing.
        #[arg(long)]
        dry_run: bool,
        /// Also turn on Claude Code's Bash sandbox with bushido's profile.
        #[arg(long)]
        with_sandbox: bool,
        /// A repository to give the project contract.
        project: Option<PathBuf>,
    },
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Hook { name } => hook(name),
        Command::Install {
            dry_run,
            with_sandbox,
            project,
        } => install(dry_run, with_sandbox, project),
    }
}

fn hook(name: Hook) -> ExitCode {
    let outcome = match Context::from_environment() {
        Ok(context) => name.run(&context),
        Err(message) => Outcome::block(format!("bushido: {message}\n")),
    };
    match report(&outcome) {
        Ok(()) => ExitCode::from(outcome.code),
        Err(e) => {
            eprintln!("bushido: could not report the hook outcome ({e})");
            ExitCode::from(2)
        }
    }
}

fn install(dry_run: bool, sandbox: bool, project: Option<PathBuf>) -> ExitCode {
    match install_options(dry_run, sandbox, project).and_then(|options| {
        bushido::install::run(&options, &mut std::io::stdout()).map_err(|e| e.to_string())
    }) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("bushido: {message}");
            ExitCode::FAILURE
        }
    }
}

fn install_options(
    dry_run: bool,
    sandbox: bool,
    project: Option<PathBuf>,
) -> Result<Options, String> {
    let home = std::env::var_os("HOME").ok_or("HOME is not set. Set it to your home directory")?;
    let exe =
        std::env::current_exe().map_err(|e| format!("could not find the bushido binary ({e})"))?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| format!("the clock is before 1970 ({e})"))?
        .as_secs()
        .to_string();
    Ok(Options {
        claude_dir: PathBuf::from(home).join(".claude"),
        project,
        dry_run,
        sandbox,
        binary: BinaryPath::new(&exe).map_err(|e| e.to_string())?,
        stamp,
    })
}

fn report(outcome: &Outcome) -> std::io::Result<()> {
    std::io::stdout().write_all(outcome.stdout.as_bytes())?;
    std::io::stderr().write_all(outcome.stderr.as_bytes())
}
