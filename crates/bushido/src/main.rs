//! The `bushido` command: hooks for Claude Code.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use bushido::hook::Hook;
use bushido::hook::run::{Context, Outcome};
use bushido::install::settings::BinaryPath;
use bushido::install::templates::{self, Template};
use bushido::install::{self, Options, Scope};
use bushido::tools::{self, Found, Need, Tool};
use bushido::upgrade::{self, Upgrade};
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
    /// Set up a project: the `justfile` contract, settings and templates, and list it for
    /// `bushido update`. Sets up the user layer first on a machine that has none.
    Add {
        /// Report what would change and write nothing.
        #[arg(long)]
        dry_run: bool,
        /// The repository.
        #[arg(default_value = ".")]
        project: PathBuf,
    },
    /// Upgrade bushido, then bring the user layer and every added project up to it, from any
    /// directory. Sets up the user layer on a machine that has none.
    Update {
        /// Report what would change and write nothing, the upgrade included.
        #[arg(long)]
        dry_run: bool,
        /// Update the layers with this bushido, without `cargo install bushido --locked` first.
        #[arg(long)]
        no_upgrade: bool,
        /// Also turn on Claude Code's Bash sandbox with bushido's profile.
        #[arg(long, conflicts_with = "project")]
        with_sandbox: bool,
        /// Only the user layer.
        #[arg(long, conflicts_with = "project")]
        user: bool,
        /// Only this project: its path, or the last component of its path.
        #[arg(long)]
        project: Option<String>,
    },
    /// Take a project off the list `bushido update` walks. Its files are left alone.
    Remove {
        /// The project: its path, or the last component of its path.
        project: String,
    },
    /// Show where each project template stands against the one this binary ships.
    Status {
        /// The repository to inspect.
        #[arg(default_value = ".")]
        project: PathBuf,
    },
    /// Show what each drifted template changed since the project adopted it, as a patch
    /// `git apply` takes in the project root.
    Diff {
        /// The repository to inspect.
        #[arg(default_value = ".")]
        project: PathBuf,
        /// Only these templates, by path.
        templates: Vec<Template>,
    },
    /// Record that a project has reconciled its files with the templates this binary ships.
    Adopt {
        /// The repository.
        project: PathBuf,
        /// The templates to record, by path.
        #[arg(required = true)]
        templates: Vec<Template>,
    },
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Hook { name } => hook(name),
        Command::Add { dry_run, project } => add(dry_run, &project),
        Command::Update {
            dry_run,
            no_upgrade,
            with_sandbox,
            user,
            project,
        } => update(&Update {
            dry_run,
            no_upgrade,
            with_sandbox,
            scope: match (user, project) {
                (true, _) => Scope::User,
                (false, Some(project)) => Scope::Project(project),
                (false, None) => Scope::Everything,
            },
        }),
        Command::Remove { project } => run(false, false, |options, out| {
            install::remove(options, &project, out)
        }),
        Command::Status { project } => run(false, false, |options, out| {
            install::status(options, &project, out)
        }),
        Command::Diff { project, templates } => exit(templates::diff(
            &project,
            &templates,
            &mut std::io::stdout(),
        )),
        Command::Adopt { project, templates } => exit(templates::adopt(
            &project,
            &templates,
            &mut std::io::stdout(),
        )),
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

/// The parsed `bushido update` command.
struct Update {
    dry_run: bool,
    no_upgrade: bool,
    with_sandbox: bool,
    scope: Scope,
}

impl Update {
    /// The arguments that run the layers' part of this update in another binary. Only an
    /// update of everything or of the user layer upgrades, so only those are passed on.
    fn layers_only(&self, user_only: bool) -> Vec<&'static str> {
        let mut args = vec!["update", "--no-upgrade"];
        if self.with_sandbox {
            args.push("--with-sandbox");
        }
        if user_only {
            args.push("--user");
        }
        args
    }
}

/// Each tool the contract runs, as found on this process's `PATH`.
fn found_tools(options: &Options) -> [(Tool, Found); 2] {
    tools::ALL.map(|tool| {
        let found = tools::find(&tool, &options.path, &options.cargo_bin);
        (tool, found)
    })
}

/// The tools to `cargo install`.
fn to_install(found: &[(Tool, Found)], keep_current: bool) -> Vec<&'static str> {
    found
        .iter()
        .filter(|(tool, found)| tools::need(tool, found, keep_current) == Need::Install)
        .map(|(tool, _)| tool.name)
        .collect()
}

/// Reports each tool as it stands now, leaving out the ones about to be installed. Run once,
/// after any install, so a tool is reported once and in its final state.
fn report_tools(options: &Options, installing: &[&str]) {
    for (tool, found) in found_tools(options) {
        if installing.contains(&tool.name) {
            continue;
        }
        if let Some(complaint) = tools::complaint(&tool, &found) {
            println!(" ! {complaint}");
        }
    }
}

fn elsewhere_note(options: &Options) {
    println!(
        " ! this bushido at {} is not in Cargo's install directory {}; skipped `{}`. Upgrade it the way you installed it, then run `bushido update`",
        options.binary.as_path().display(),
        options.cargo_bin.display(),
        upgrade::COMMAND
    );
}

/// ADR 0021: `add` installs the tools the contract runs when they are missing, then sets up
/// the project.
fn add(dry_run: bool, project: &std::path::Path) -> ExitCode {
    let options = match options(dry_run, false) {
        Ok(options) => options,
        Err(message) => return exit(Err(message)),
    };
    let wanted = to_install(&found_tools(&options), false);
    if dry_run {
        if !wanted.is_empty() {
            println!("    would run `{}`", upgrade::command(&wanted));
        }
        report_tools(&options, &wanted);
    } else {
        if let Err(error) = upgrade::install(&upgrade::cargo(), &wanted, upgrade::For::Add) {
            return exit(Err(error));
        }
        report_tools(&options, &[]);
    }
    exit(install::add(&options, project, &mut std::io::stdout()))
}

/// ADR 0018, ADR 0021: when the user layer is in scope, upgrade bushido and the tools first,
/// then let the binary that ships the newest layers write them, and report the tools.
fn update(update: &Update) -> ExitCode {
    let options = match options(update.dry_run, update.with_sandbox) {
        Ok(options) => options,
        Err(message) => return exit(Err(message)),
    };
    let upgrades = !update.no_upgrade && matches!(update.scope, Scope::Everything | Scope::User);
    let managed = upgrade::manages(&options.binary, &options.cargo_bin);
    if !upgrades {
        report_tools(&options, &[]);
    } else if update.dry_run {
        let wanted = to_install(&found_tools(&options), true);
        let crates = upgrade::crates(managed, &wanted);
        if !crates.is_empty() {
            println!(
                "    would run `{}`; what follows is what this bushido would write, and a newer one may write more",
                upgrade::command(&crates)
            );
        }
        if !managed {
            elsewhere_note(&options);
        }
        report_tools(&options, &wanted);
    } else {
        let wanted = to_install(&found_tools(&options), true);
        match upgrade::upgrade(
            &upgrade::cargo(),
            &options.binary,
            &options.cargo_bin,
            &wanted,
        ) {
            Ok(Upgrade::Current) => report_tools(&options, &[]),
            Ok(Upgrade::Elsewhere { .. }) => {
                elsewhere_note(&options);
                report_tools(&options, &[]);
            }
            Ok(Upgrade::Installed(version)) => {
                // The new binary reports the tools, as they stand after this install.
                println!("==> bushido {version} installed; it updates the layers");
                let user_only = matches!(update.scope, Scope::User);
                return relaunch(options.binary.as_path(), &update.layers_only(user_only));
            }
            Err(error) => return exit(Err(error)),
        }
    }
    exit(install::update(
        &options,
        &update.scope,
        &mut std::io::stdout(),
    ))
}

fn relaunch(binary: &std::path::Path, args: &[&str]) -> ExitCode {
    match std::process::Command::new(binary).args(args).status() {
        Ok(status) => status
            .code()
            .and_then(|code| u8::try_from(code).ok())
            .map_or(ExitCode::FAILURE, ExitCode::from),
        Err(error) => exit(Err(format!(
            "could not run the upgraded bushido at {} ({error}). Run `bushido update --no-upgrade`",
            binary.display()
        ))),
    }
}

fn run(
    dry_run: bool,
    sandbox: bool,
    command: impl FnOnce(&Options, &mut std::io::Stdout) -> Result<(), install::InstallError>,
) -> ExitCode {
    exit(
        options(dry_run, sandbox).and_then(|options| {
            command(&options, &mut std::io::stdout()).map_err(|e| e.to_string())
        }),
    )
}

fn exit(result: Result<(), impl std::fmt::Display>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("bushido: {message}");
            ExitCode::FAILURE
        }
    }
}

fn options(dry_run: bool, sandbox: bool) -> Result<Options, String> {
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
        dry_run,
        sandbox,
        binary: BinaryPath::new(&exe).map_err(|e| e.to_string())?,
        stamp,
        path: std::env::var_os("PATH").unwrap_or_default(),
        cargo_bin: upgrade::install_dir()
            .ok_or("HOME is not set. Set it to your home directory")?,
    })
}

fn report(outcome: &Outcome) -> std::io::Result<()> {
    std::io::stdout().write_all(outcome.stdout.as_bytes())?;
    std::io::stderr().write_all(outcome.stderr.as_bytes())
}
