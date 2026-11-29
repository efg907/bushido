//! `bushido install` against throwaway directories: it never touches the real `~/.claude`.

use std::error::Error;
use std::path::{Path, PathBuf};

use bushido::install::settings::BinaryPath;
use bushido::install::{InstallError, Options, run};
use serde_json::{Value, json};

type Test = Result<(), Box<dyn Error>>;

struct Sandbox {
    _root: tempfile::TempDir,
    claude: PathBuf,
    project: PathBuf,
}

fn sandbox() -> Result<Sandbox, Box<dyn Error>> {
    let root = tempfile::tempdir()?;
    let claude = root.path().join("home/.claude");
    let project = root.path().join("proj");
    std::fs::create_dir_all(&claude)?;
    std::fs::create_dir_all(&project)?;
    Ok(Sandbox {
        _root: root,
        claude,
        project,
    })
}

fn options(
    sandbox: &Sandbox,
    with_project: bool,
    dry_run: bool,
    with_sandbox: bool,
) -> Result<Options, Box<dyn Error>> {
    Ok(Options {
        claude_dir: sandbox.claude.clone(),
        project: with_project.then(|| sandbox.project.clone()),
        dry_run,
        sandbox: with_sandbox,
        binary: BinaryPath::new(Path::new("/opt/bin/bushido"))?,
        stamp: "t0".into(),
    })
}

fn install(options: &Options) -> Result<String, Box<dyn Error>> {
    let mut out = Vec::new();
    run(options, &mut out)?;
    Ok(String::from_utf8(out)?)
}

fn settings(sandbox: &Sandbox) -> Result<Value, Box<dyn Error>> {
    Ok(serde_json::from_str(&std::fs::read_to_string(
        sandbox.claude.join("settings.json"),
    )?)?)
}

fn tree(dir: &Path) -> Result<Vec<PathBuf>, Box<dyn Error>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            found.extend(tree(&path)?);
        } else {
            found.push(path);
        }
    }
    found.sort();
    Ok(found)
}

#[test]
fn a_dry_run_reports_and_writes_nothing() -> Test {
    let s = sandbox()?;
    let out = install(&options(&s, true, true, false)?)?;
    assert!(out.contains("would write"));
    assert!(out.contains("would change"));
    assert!(out.contains("+++ merged"), "the diff is shown: {out}");
    assert!(tree(&s.claude)?.is_empty() && tree(&s.project)?.is_empty());
    Ok(())
}

#[test]
fn a_fresh_install_lays_down_both_layers() -> Test {
    let s = sandbox()?;
    install(&options(&s, true, false, false)?)?;
    for file in [
        "rules/bushido.md",
        "agents/reviewer.md",
        "skills/adr/SKILL.md",
        "skills/test/SKILL.md",
        "skills/test/references/rust.md",
        "CLAUDE.md",
    ] {
        assert!(s.claude.join(file).is_file(), "{file}");
    }
    for file in [
        "AGENTS.md",
        "CLAUDE.md",
        "justfile",
        ".claude/settings.json",
        ".claude/rules/tests.md",
        ".claude/invariants.md",
        ".claude/oracle-paths.example",
        "docs/adr/.gitkeep",
    ] {
        assert!(s.project.join(file).is_file(), "{file}");
    }
    let gitignore = std::fs::read_to_string(s.project.join(".gitignore"))?;
    assert!(
        gitignore.lines().any(|l| l == "CLAUDE.local.md")
            && gitignore
                .lines()
                .any(|l| l == ".claude/settings.local.json")
    );
    let project_settings: Value = serde_json::from_str(&std::fs::read_to_string(
        s.project.join(".claude/settings.json"),
    )?)?;
    assert!(
        project_settings["permissions"]["allow"]
            .as_array()
            .is_some_and(|a| a.contains(&json!("Bash(just *)")))
    );
    assert!(
        settings(&s)?["permissions"].get("allow").is_none(),
        "no global allow list (ADR 0008)"
    );
    assert!(
        !s.claude.join("backups").exists(),
        "nothing existed to back up"
    );
    Ok(())
}

#[test]
fn a_fresh_install_registers_every_hook_once() -> Test {
    let s = sandbox()?;
    install(&options(&s, false, false, false)?)?;
    let merged = settings(&s)?;
    let mut commands = Vec::new();
    for groups in merged["hooks"]
        .as_object()
        .ok_or("hooks is an object")?
        .values()
    {
        for group in groups.as_array().ok_or("an event holds groups")? {
            for hook in group["hooks"].as_array().ok_or("a group holds hooks")? {
                commands.push(
                    hook["command"]
                        .as_str()
                        .ok_or("a hook has a command")?
                        .to_owned(),
                );
            }
        }
    }
    for hook in bushido::hook::Hook::ALL {
        let command = format!("\"/opt/bin/bushido\" hook {}", hook.name());
        assert_eq!(
            commands.iter().filter(|c| **c == command).count(),
            1,
            "{}",
            hook.name()
        );
    }
    Ok(())
}

#[test]
fn a_second_run_changes_nothing_and_writes_no_backup() -> Test {
    let s = sandbox()?;
    install(&options(&s, true, false, false)?)?;
    let before = tree(&s.claude)?;
    let out = install(&options(&s, true, false, false)?)?;
    assert!(out.contains("(unchanged)"), "{out}");
    assert_eq!(tree(&s.claude)?, before);
    Ok(())
}

#[test]
fn the_users_settings_survive_and_the_old_file_is_backed_up() -> Test {
    let s = sandbox()?;
    let mine = r#"{"model":"mine","permissions":{"deny":["Read(~/x)"]}}"#;
    std::fs::write(s.claude.join("settings.json"), mine)?;
    install(&options(&s, false, false, false)?)?;
    let merged = settings(&s)?;
    assert_eq!(merged["model"], "mine");
    assert_eq!(merged["permissions"]["deny"][0], "Read(~/x)");
    assert_eq!(
        std::fs::read_to_string(s.claude.join("backups/bushido-t0/settings.json"))?,
        mine
    );
    Ok(())
}

#[test]
fn the_users_own_claude_md_is_kept_and_reported() -> Test {
    let s = sandbox()?;
    std::fs::write(s.claude.join("CLAUDE.md"), "mine")?;
    let out = install(&options(&s, false, false, false)?)?;
    assert_eq!(std::fs::read_to_string(s.claude.join("CLAUDE.md"))?, "mine");
    assert!(out.contains("kept your"), "{out}");
    Ok(())
}

#[test]
fn existing_project_files_are_never_overwritten_and_placeholders_are_reported() -> Test {
    let s = sandbox()?;
    std::fs::write(s.project.join("AGENTS.md"), "# <Project>\n")?;
    let out = install(&options(&s, true, false, false)?)?;
    assert_eq!(
        std::fs::read_to_string(s.project.join("AGENTS.md"))?,
        "# <Project>\n"
    );
    assert!(out.contains("kept existing: AGENTS.md"), "{out}");
    assert!(
        out.contains("AGENTS.md still has template placeholders"),
        "{out}"
    );
    assert!(
        out.contains(".claude/invariants.md still has template placeholders"),
        "{out}"
    );
    Ok(())
}

#[test]
fn an_adr_directory_with_records_gets_no_placeholder() -> Test {
    let s = sandbox()?;
    std::fs::create_dir_all(s.project.join("docs/adr"))?;
    std::fs::write(s.project.join("docs/adr/0001-x.md"), "# x")?;
    install(&options(&s, true, false, false)?)?;
    assert!(!s.project.join("docs/adr/.gitkeep").exists());
    Ok(())
}

#[test]
fn a_gitignore_without_a_trailing_newline_is_extended_on_new_lines() -> Test {
    let s = sandbox()?;
    std::fs::write(s.project.join(".gitignore"), "target")?;
    install(&options(&s, true, false, false)?)?;
    let text = std::fs::read_to_string(s.project.join(".gitignore"))?;
    assert_eq!(
        text.lines().collect::<Vec<_>>(),
        ["target", "CLAUDE.local.md", ".claude/settings.local.json"]
    );
    Ok(())
}

#[test]
fn a_project_without_a_check_recipe_is_an_error_that_says_how_to_fix_it() -> Test {
    let s = sandbox()?;
    std::fs::write(s.project.join("justfile"), "build:\n    @true\n")?;
    let error = install(&options(&s, true, false, false)?).expect_err("no check recipe");
    assert!(error.to_string().contains("no `check` recipe"), "{error}");
    assert!(matches!(
        error.downcast_ref::<InstallError>(),
        Some(InstallError::NoCheckRecipe(_))
    ));
    Ok(())
}

#[test]
fn a_project_argument_that_is_not_a_directory_is_refused() -> Test {
    let s = sandbox()?;
    let mut opts = options(&s, true, false, false)?;
    opts.project = Some(s.project.join("missing"));
    let error = install(&opts).expect_err("not a directory");
    assert!(error.to_string().contains("is not a directory"), "{error}");
    Ok(())
}

#[test]
fn scripts_from_an_earlier_version_are_reported_as_obsolete() -> Test {
    let s = sandbox()?;
    std::fs::create_dir_all(s.claude.join("hooks"))?;
    std::fs::write(s.claude.join("hooks/guard-bash.sh"), "#!/bin/sh\n")?;
    let out = install(&options(&s, false, false, false)?)?;
    assert!(out.contains("guard-bash.sh is obsolete"), "{out}");
    Ok(())
}

#[test]
fn the_sandbox_is_off_unless_asked_for() -> Test {
    let s = sandbox()?;
    std::fs::write(
        s.claude.join("settings.json"),
        r#"{"autoMode":{"environment":["**Host containment**: None configured"]}}"#,
    )?;
    install(&options(&s, false, false, false)?)?;
    let plain = settings(&s)?;
    assert!(plain.get("sandbox").is_none());
    assert_eq!(
        plain["autoMode"]["environment"][0],
        "**Host containment**: None configured"
    );

    install(&options(&s, false, false, true)?)?;
    let with = settings(&s)?;
    assert_eq!(with["sandbox"]["enabled"], true);
    assert_eq!(
        with["sandbox"]["filesystem"]["allowWrite"],
        json!(["~/.cargo"])
    );
    assert_eq!(with["sandbox"]["excludedCommands"], json!(["gh *"]));
    assert!(
        with["sandbox"]["network"]["allowedDomains"]
            .as_array()
            .is_some_and(|d| d.contains(&json!("api.github.com")))
    );
    assert!(
        with["autoMode"]["environment"][0]
            .as_str()
            .is_some_and(|l| l.contains("sandbox enabled"))
    );
    Ok(())
}

#[test]
fn a_binary_in_a_build_directory_is_warned_about() -> Test {
    let s = sandbox()?;
    let mut opts = options(&s, false, true, false)?;
    opts.binary = BinaryPath::new(Path::new("/code/bushido/target/debug/bushido"))?;
    assert!(install(&opts)?.contains("cargo install --path crates/bushido"));
    assert!(!install(&options(&s, false, true, false)?)?.contains("cargo install"));
    Ok(())
}

#[test]
fn the_cli_installs_into_home_and_a_dry_run_leaves_it_empty() -> Test {
    let home = tempfile::tempdir()?;
    let bin = env!("CARGO_BIN_EXE_bushido");
    let dry = std::process::Command::new(bin)
        .args(["install", "--dry-run"])
        .env("HOME", home.path())
        .output()?;
    assert!(
        dry.status.success(),
        "{}",
        String::from_utf8_lossy(&dry.stderr)
    );
    assert!(!home.path().join(".claude").exists());
    let real = std::process::Command::new(bin)
        .arg("install")
        .env("HOME", home.path())
        .output()?;
    assert!(
        real.status.success(),
        "{}",
        String::from_utf8_lossy(&real.stderr)
    );
    assert!(
        std::fs::read_to_string(home.path().join(".claude/settings.json"))?
            .contains("hook guard-bash")
    );
    Ok(())
}
