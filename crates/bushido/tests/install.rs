//! `bushido add`, `update`, `remove`, `status`, `diff` and `adopt` against throwaway directories: they never
//! touch the real `~/.claude`.

use std::error::Error;
use std::path::{Path, PathBuf};

use bushido::install::installation::INSTALLATION;
use bushido::install::settings::BinaryPath;
use bushido::install::templates::{self, Template};
use bushido::install::{InstallError, Options, Scope};
use serde_json::{Value, json};

type Test = Result<(), Box<dyn Error>>;

struct Sandbox {
    _root: tempfile::TempDir,
    claude: PathBuf,
    project: PathBuf,
    /// A `PATH` holding only fake `just` and `prek` that report tested versions (ADR 0021).
    tools: PathBuf,
}

/// Writes an executable `name` into `dir` that prints `version_line` for `--version`, and
/// lists recipes as `just --summary` does.
fn fake_tool(dir: &Path, name: &str, version_line: &str) -> Test {
    script(
        &dir.join(name),
        &format!(
            "case \"$1\" in --version) echo '{version_line}';; --summary) echo 'check fix test';; esac"
        ),
    )
}

fn script(path: &Path, body: &str) -> Test {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(path, format!("#!/bin/sh\n{body}\n"))?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    Ok(())
}

/// The `bushido` binary with `home` as its home, tested `just` and `prek` alone on its `PATH`,
/// and a Cargo that refuses, so a command line test never installs anything into the machine
/// running it (ADR 0021).
fn cli(home: &Path) -> Result<std::process::Command, Box<dyn Error>> {
    let tools = home.join("tools");
    std::fs::create_dir_all(&tools)?;
    fake_tool(&tools, "just", "just 1.59.0")?;
    fake_tool(&tools, "prek", "prek 0.5.12")?;
    let cargo = home.join("cargo");
    script(&cargo, "echo 'a test ran cargo; it must not' >&2\nexit 97")?;
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_bushido"));
    command
        .env("HOME", home)
        .env("PATH", &tools)
        .env("CARGO", &cargo)
        .env("CARGO_INSTALL_ROOT", home.join("cargo-root"));
    Ok(command)
}

fn sandbox() -> Result<Sandbox, Box<dyn Error>> {
    let root = tempfile::tempdir()?;
    let claude = root.path().join("home/.claude");
    let project = root.path().join("proj");
    let tools = root.path().join("tools");
    std::fs::create_dir_all(&claude)?;
    std::fs::create_dir_all(&project)?;
    std::fs::create_dir_all(&tools)?;
    fake_tool(&tools, "just", "just 1.59.0")?;
    fake_tool(&tools, "prek", "prek 0.5.12")?;
    Ok(Sandbox {
        _root: root,
        claude,
        project,
        tools,
    })
}

/// A run of `bushido update --user`, then `bushido add` when it names a project.
struct Run {
    options: Options,
    project: Option<PathBuf>,
}

fn options(
    sandbox: &Sandbox,
    with_project: bool,
    dry_run: bool,
    with_sandbox: bool,
) -> Result<Run, Box<dyn Error>> {
    Ok(Run {
        options: Options {
            claude_dir: sandbox.claude.clone(),
            dry_run,
            sandbox: with_sandbox,
            binary: BinaryPath::new(Path::new("/opt/bin/bushido"))?,
            stamp: "t0".into(),
            path: sandbox.tools.clone().into_os_string(),
            cargo_bin: sandbox.tools.with_file_name("cargo-bin"),
        },
        project: with_project.then(|| sandbox.project.clone()),
    })
}

fn set_up(run: &Run) -> Result<String, Box<dyn Error>> {
    let mut out = Vec::new();
    bushido::install::update(&run.options, &Scope::User, &mut out)?;
    if let Some(project) = &run.project {
        bushido::install::add(&run.options, project, &mut out)?;
    }
    Ok(String::from_utf8(out)?)
}

fn update(run: &Run, scope: &Scope) -> Result<String, Box<dyn Error>> {
    let mut out = Vec::new();
    bushido::install::update(&run.options, scope, &mut out)?;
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
    let out = set_up(&options(&s, false, true, false)?)?;
    assert!(out.contains("would write"));
    assert!(out.contains("would change"));
    assert!(out.contains("+++ merged"), "the diff is shown: {out}");
    assert!(tree(&s.claude)?.is_empty() && tree(&s.project)?.is_empty());
    Ok(())
}

#[test]
fn a_fresh_install_lays_down_both_layers() -> Test {
    let s = sandbox()?;
    set_up(&options(&s, true, false, false)?)?;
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
    set_up(&options(&s, false, false, false)?)?;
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
    set_up(&options(&s, true, false, false)?)?;
    let before = tree(&s.claude)?;
    let out = set_up(&options(&s, true, false, false)?)?;
    assert!(out.contains("(unchanged)"), "{out}");
    assert_eq!(tree(&s.claude)?, before);
    Ok(())
}

#[test]
fn the_users_settings_survive_and_the_old_file_is_backed_up() -> Test {
    let s = sandbox()?;
    let mine = r#"{"model":"mine","permissions":{"deny":["Read(~/x)"]}}"#;
    std::fs::write(s.claude.join("settings.json"), mine)?;
    set_up(&options(&s, false, false, false)?)?;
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
    let out = set_up(&options(&s, false, false, false)?)?;
    assert_eq!(std::fs::read_to_string(s.claude.join("CLAUDE.md"))?, "mine");
    assert!(out.contains("kept your"), "{out}");
    Ok(())
}

#[test]
fn existing_project_files_are_never_overwritten_and_placeholders_are_reported() -> Test {
    let s = sandbox()?;
    std::fs::write(s.project.join("AGENTS.md"), "# <Project>\n")?;
    let out = set_up(&options(&s, true, false, false)?)?;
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
    set_up(&options(&s, true, false, false)?)?;
    assert!(!s.project.join("docs/adr/.gitkeep").exists());
    Ok(())
}

#[test]
fn a_gitignore_without_a_trailing_newline_is_extended_on_new_lines() -> Test {
    let s = sandbox()?;
    std::fs::write(s.project.join(".gitignore"), "target")?;
    set_up(&options(&s, true, false, false)?)?;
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
    let error = set_up(&options(&s, true, false, false)?).expect_err("no check recipe");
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
    let error = set_up(&opts).expect_err("not a directory");
    assert!(error.to_string().contains("is not a directory"), "{error}");
    Ok(())
}

#[test]
fn scripts_from_an_earlier_version_are_reported_as_obsolete() -> Test {
    let s = sandbox()?;
    std::fs::create_dir_all(s.claude.join("hooks"))?;
    std::fs::write(s.claude.join("hooks/guard-bash.sh"), "#!/bin/sh\n")?;
    let out = set_up(&options(&s, false, false, false)?)?;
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
    set_up(&options(&s, false, false, false)?)?;
    let plain = settings(&s)?;
    assert!(plain.get("sandbox").is_none());
    assert_eq!(
        plain["autoMode"]["environment"][0],
        "**Host containment**: None configured"
    );

    set_up(&options(&s, false, false, true)?)?;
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
    opts.options.binary = BinaryPath::new(Path::new("/code/bushido/target/debug/bushido"))?;
    assert!(set_up(&opts)?.contains("cargo install bushido --locked"));
    assert!(!set_up(&options(&s, false, true, false)?)?.contains("cargo install"));
    Ok(())
}

#[test]
fn the_cli_installs_into_home_and_a_dry_run_leaves_it_empty() -> Test {
    let home = tempfile::tempdir()?;
    let dry = cli(home.path())?.args(["update", "--dry-run"]).output()?;
    assert!(
        dry.status.success(),
        "{}",
        String::from_utf8_lossy(&dry.stderr)
    );
    assert!(!home.path().join(".claude").exists());
    let real = cli(home.path())?
        .args(["update", "--no-upgrade"])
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

fn status(project: &Path) -> Result<String, Box<dyn Error>> {
    let mut out = Vec::new();
    templates::status(project, &mut out)?;
    Ok(String::from_utf8(out)?)
}

fn diff(project: &Path) -> Result<String, Box<dyn Error>> {
    let mut out = Vec::new();
    templates::diff(project, &[], &mut out)?;
    Ok(String::from_utf8(out)?)
}

fn state_of(report: &str, template: &str) -> Option<String> {
    report.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        let state = words.next()?;
        (words.next()? == template).then(|| state.to_owned())
    })
}

/// Rewrites the adoption record as if `template` had been adopted with `text`.
fn pretend_adopted(project: &Path, template: &str, text: &str) -> Test {
    let path = project.join(templates::ADOPTED);
    let mut record: Value = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
    record["templates"][template] = json!(text);
    std::fs::write(&path, serde_json::to_string_pretty(&record)?)?;
    Ok(())
}

#[test]
fn a_fresh_install_records_every_template_as_adopted_and_current() -> Test {
    let s = sandbox()?;
    set_up(&options(&s, true, false, false)?)?;
    let report = status(&s.project)?;
    for template in Template::ALL {
        assert_eq!(
            state_of(&report, template.path()).as_deref(),
            Some("current"),
            "{report}"
        );
    }
    assert!(!report.contains("bushido diff"), "{report}");
    assert_eq!(diff(&s.project)?, "");
    let out = set_up(&options(&s, true, false, false)?)?;
    assert!(
        !out.contains(templates::ADOPTED),
        "a re-run rewrites nothing: {out}"
    );
    assert!(!out.contains("no adoption recorded"), "{out}");
    Ok(())
}

#[test]
fn a_dry_run_says_it_would_record_the_adoption() -> Test {
    let s = sandbox()?;
    set_up(&options(&s, false, false, false)?)?;
    let out = set_up(&options(&s, true, true, false)?)?;
    assert!(
        out.contains(&format!("would write {}", templates::ADOPTED)),
        "{out}"
    );
    assert!(!s.project.join(templates::ADOPTED).exists());
    Ok(())
}

#[test]
fn an_edited_file_whose_template_has_not_changed_shows_no_drift() -> Test {
    let s = sandbox()?;
    set_up(&options(&s, true, false, false)?)?;
    std::fs::write(s.project.join("AGENTS.md"), "# Mine\n")?;
    let report = status(&s.project)?;
    assert_eq!(state_of(&report, "AGENTS.md").as_deref(), Some("edited"));
    assert_eq!(diff(&s.project)?, "");
    Ok(())
}

#[test]
fn a_template_that_changed_since_adoption_is_behind_and_its_change_is_shown() -> Test {
    let s = sandbox()?;
    set_up(&options(&s, true, false, false)?)?;
    let old = "check:\n    @true\n";
    std::fs::write(s.project.join("justfile"), old)?;
    pretend_adopted(&s.project, "justfile", old)?;

    let report = status(&s.project)?;
    assert_eq!(state_of(&report, "justfile").as_deref(), Some("behind"));
    assert!(
        report.contains("bushido adopt"),
        "the next step is named: {report}"
    );
    assert!(
        report.contains("`bushido update` replaces it"),
        "how to take it: {report}"
    );
    let shown = diff(&s.project)?;
    assert!(
        shown.contains("# justfile is behind: from the text you adopted to the template"),
        "{shown}"
    );
    assert!(shown.contains("--- a/justfile\n+++ b/justfile"), "{shown}");
    assert!(shown.contains("-    @true"), "{shown}");
    assert!(shown.contains("+    prek run --all-files"), "{shown}");

    let out = set_up(&options(&s, true, false, false)?)?;
    assert!(out.contains("justfile is behind"), "{out}");
    assert_eq!(
        std::fs::read_to_string(s.project.join("justfile"))?,
        old,
        "install never overwrites a project file (ADR 0007)"
    );
    Ok(())
}

#[test]
fn a_file_and_template_that_both_changed_have_diverged() -> Test {
    let s = sandbox()?;
    set_up(&options(&s, true, false, false)?)?;
    std::fs::write(s.project.join("CLAUDE.md"), "@AGENTS.md\n\nmine\n")?;
    pretend_adopted(&s.project, "CLAUDE.md", "@AGENTS.md\n")?;
    assert_eq!(
        state_of(&status(&s.project)?, "CLAUDE.md").as_deref(),
        Some("diverged")
    );
    let shown = diff(&s.project)?;
    assert!(
        shown.contains("# CLAUDE.md is diverged: from the text you adopted"),
        "{shown}"
    );
    assert!(
        !shown.contains("mine"),
        "the template's change, not yours: {shown}"
    );
    assert!(set_up(&options(&s, true, false, false)?)?.contains("CLAUDE.md is diverged"));
    Ok(())
}

#[test]
fn a_file_kept_before_any_record_is_untracked_until_adopted() -> Test {
    let s = sandbox()?;
    std::fs::write(s.project.join("justfile"), "check:\n    @true\n")?;
    set_up(&options(&s, true, false, false)?)?;
    assert_eq!(
        state_of(&status(&s.project)?, "justfile").as_deref(),
        Some("untracked")
    );
    let shown = diff(&s.project)?;
    assert!(
        shown.contains("# justfile is untracked: from your file"),
        "{shown}"
    );
    let out = set_up(&options(&s, true, false, false)?)?;
    assert!(
        out.contains("1 template(s) differ with no adoption recorded"),
        "{out}"
    );

    let mut out = Vec::new();
    templates::adopt(&s.project, &[Template::Justfile], &mut out)?;
    assert!(String::from_utf8(out)?.contains("adopted justfile"));
    assert_eq!(
        state_of(&status(&s.project)?, "justfile").as_deref(),
        Some("edited")
    );
    assert_eq!(diff(&s.project)?, "");
    Ok(())
}

#[test]
fn adopting_a_missing_template_is_refused_with_a_fix() -> Test {
    let s = sandbox()?;
    std::fs::write(s.project.join("justfile"), "check:\n")?;
    let error = templates::adopt(
        &s.project,
        &[Template::Justfile, Template::Agents],
        &mut Vec::new(),
    )
    .expect_err("AGENTS.md is missing");
    assert!(error.to_string().contains("bushido add"), "{error}");
    assert!(
        !s.project.join(templates::ADOPTED).exists(),
        "nothing is recorded unless everything is"
    );
    Ok(())
}

#[test]
fn a_corrupt_record_is_an_error_that_names_the_file() -> Test {
    let s = sandbox()?;
    std::fs::create_dir_all(s.project.join(".claude"))?;
    std::fs::write(s.project.join(templates::ADOPTED), "{")?;
    let error = status(&s.project).expect_err("not JSON");
    assert!(
        error.to_string().contains("bushido-adopted.json"),
        "{error}"
    );
    Ok(())
}

#[test]
fn obsolete_scripts_are_backed_up_and_deleted_and_an_empty_hooks_directory_goes() -> Test {
    let s = sandbox()?;
    let hooks = s.claude.join("hooks");
    std::fs::create_dir_all(&hooks)?;
    std::fs::write(hooks.join("stop-gate.sh"), "#!/bin/sh\n")?;

    let dry = set_up(&options(&s, false, true, false)?)?;
    assert!(
        dry.contains("stop-gate.sh is obsolete: would delete it"),
        "{dry}"
    );
    assert!(dry.contains("hooks (empty)"), "{dry}");
    assert!(hooks.join("stop-gate.sh").exists());

    set_up(&options(&s, false, false, false)?)?;
    assert!(!hooks.exists());
    assert_eq!(
        std::fs::read_to_string(s.claude.join("backups/bushido-t0/hooks/stop-gate.sh"))?,
        "#!/bin/sh\n"
    );
    Ok(())
}

#[test]
fn the_users_own_hook_scripts_are_kept() -> Test {
    let s = sandbox()?;
    let hooks = s.claude.join("hooks");
    std::fs::create_dir_all(&hooks)?;
    std::fs::write(hooks.join("guard-bash.sh"), "#!/bin/sh\n")?;
    std::fs::write(hooks.join("mine.sh"), "#!/bin/sh\n")?;
    set_up(&options(&s, false, false, false)?)?;
    assert!(!hooks.join("guard-bash.sh").exists());
    assert!(hooks.join("mine.sh").exists());
    Ok(())
}

#[test]
fn the_cli_reports_status_and_refuses_an_unknown_template() -> Test {
    let project = tempfile::tempdir()?;
    let home = tempfile::tempdir()?;
    let shown = cli(home.path())?
        .arg("status")
        .current_dir(project.path())
        .output()?;
    assert!(
        shown.status.success(),
        "{}",
        String::from_utf8_lossy(&shown.stderr)
    );
    assert!(String::from_utf8(shown.stdout)?.contains("missing   justfile"));
    let refused = cli(home.path())?
        .args(["adopt", ".", "README.md"])
        .current_dir(project.path())
        .output()?;
    assert!(!refused.status.success());
    assert!(
        String::from_utf8(refused.stderr)?.contains("AGENTS.md"),
        "lists the templates"
    );
    let missing = cli(home.path())?
        .args(["adopt", ".", "AGENTS.md"])
        .current_dir(project.path())
        .output()?;
    assert!(!missing.status.success());
    assert!(String::from_utf8(missing.stderr)?.contains("bushido add"));
    Ok(())
}

#[test]
fn a_behind_template_is_taken_by_piping_its_diff_to_git_apply() -> Test {
    let s = sandbox()?;
    set_up(&options(&s, true, false, false)?)?;
    let old = "check:\n    @true\n";
    std::fs::write(s.project.join("justfile"), old)?;
    pretend_adopted(&s.project, "justfile", old)?;
    std::fs::write(s.project.join("AGENTS.md"), "# Mine\n")?;
    pretend_adopted(&s.project, "AGENTS.md", "# Old\n")?;

    let mut patch = Vec::new();
    templates::diff(&s.project, &[Template::Justfile], &mut patch)?;
    assert!(
        !String::from_utf8(patch.clone())?.contains("AGENTS.md"),
        "only the named template"
    );
    let mut apply = std::process::Command::new("git")
        .args(["apply", "-"])
        .current_dir(&s.project)
        .stdin(std::process::Stdio::piped())
        .spawn()?;
    std::io::Write::write_all(apply.stdin.as_mut().ok_or("stdin")?, &patch)?;
    assert!(apply.wait()?.success());
    assert_eq!(
        state_of(&status(&s.project)?, "justfile").as_deref(),
        Some("current")
    );
    Ok(())
}

#[test]
fn a_record_from_a_newer_bushido_is_refused_with_a_fix() -> Test {
    let s = sandbox()?;
    std::fs::create_dir_all(s.project.join(".claude"))?;
    std::fs::write(
        s.project.join(templates::ADOPTED),
        r#"{"format":2,"templates":{}}"#,
    )?;
    let error = status(&s.project).expect_err("format 2 is newer");
    assert!(error.to_string().contains("Upgrade bushido"), "{error}");
    Ok(())
}

#[test]
fn an_empty_hooks_directory_is_kept_when_nothing_was_deleted_from_it() -> Test {
    let s = sandbox()?;
    std::fs::create_dir_all(s.claude.join("hooks"))?;
    set_up(&options(&s, false, false, false)?)?;
    assert!(s.claude.join("hooks").is_dir());
    Ok(())
}

#[cfg(unix)]
#[test]
fn a_hooks_directory_that_is_a_symbolic_link_is_kept() -> Test {
    let s = sandbox()?;
    let real = s.claude.with_file_name("dotfiles-hooks");
    std::fs::create_dir_all(&real)?;
    std::fs::write(real.join("guard-bash.sh"), "#!/bin/sh\n")?;
    std::os::unix::fs::symlink(&real, s.claude.join("hooks"))?;
    set_up(&options(&s, false, false, false)?)?;
    assert!(!real.join("guard-bash.sh").exists());
    assert!(s.claude.join("hooks").is_symlink());
    Ok(())
}

/// A second project beside the sandbox's, set up with the project layer.
fn another_project(s: &Sandbox, name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let dir = s.project.with_file_name(name);
    std::fs::create_dir_all(&dir)?;
    let run = options(s, false, false, false)?;
    bushido::install::add(&run.options, &dir, &mut Vec::new())?;
    Ok(dir.canonicalize()?)
}

/// Makes `justfile` in `project` an unedited copy of an older template.
fn make_behind(project: &Path) -> Result<&'static str, Box<dyn Error>> {
    let old = "check:\n    @true\n";
    std::fs::write(project.join("justfile"), old)?;
    pretend_adopted(project, "justfile", old)?;
    Ok(old)
}

fn template(name: Template) -> Result<String, Box<dyn Error>> {
    Ok(name.text()?)
}

#[test]
fn install_lists_no_projects_and_add_lists_each_once() -> Test {
    let s = sandbox()?;
    set_up(&options(&s, false, false, false)?)?;
    let listed = || -> Result<Value, Box<dyn Error>> {
        Ok(serde_json::from_str(&std::fs::read_to_string(
            s.claude.join(INSTALLATION),
        )?)?)
    };
    assert_eq!(listed()?["projects"], json!([]));
    set_up(&options(&s, true, false, false)?)?;
    let again = set_up(&options(&s, true, false, false)?)?;
    assert!(again.contains("was already added"), "{again}");
    assert_eq!(
        listed()?["projects"],
        json!([s.project.canonicalize()?.display().to_string()])
    );
    Ok(())
}

#[test]
fn update_replaces_each_behind_file_after_a_backup_and_leaves_a_diverged_one() -> Test {
    let s = sandbox()?;
    set_up(&options(&s, true, false, false)?)?;
    let other = another_project(&s, "other")?;
    let old = make_behind(&s.project)?;
    make_behind(&other)?;
    std::fs::write(other.join("CLAUDE.md"), "mine\n")?;
    pretend_adopted(&other, "CLAUDE.md", "old\n")?;

    let dry = update(&options(&s, false, true, false)?, &Scope::Everything)?;
    assert!(dry.contains("would update justfile (behind)"), "{dry}");
    assert_eq!(std::fs::read_to_string(s.project.join("justfile"))?, old);

    let out = update(&options(&s, false, false, false)?, &Scope::Everything)?;
    for project in [&s.project, &other] {
        assert_eq!(
            std::fs::read_to_string(project.join("justfile"))?,
            template(Template::Justfile)?
        );
        assert_eq!(
            state_of(&status(project)?, "justfile").as_deref(),
            Some("current"),
            "the new template is recorded as adopted"
        );
    }
    let backup = s
        .claude
        .join("backups/bushido-t0/projects")
        .join(s.project.canonicalize()?.strip_prefix("/")?)
        .join("justfile");
    assert_eq!(std::fs::read_to_string(backup)?, old);
    assert_eq!(std::fs::read_to_string(other.join("CLAUDE.md"))?, "mine\n");
    assert!(out.contains("CLAUDE.md is diverged"), "{out}");
    assert!(
        !out.contains("kept existing"),
        "an update does not repeat it: {out}"
    );
    Ok(())
}

#[test]
fn update_user_leaves_the_projects_alone() -> Test {
    let s = sandbox()?;
    set_up(&options(&s, true, false, false)?)?;
    let old = make_behind(&s.project)?;
    std::fs::remove_file(s.claude.join("rules/bushido.md"))?;
    update(&options(&s, false, false, false)?, &Scope::User)?;
    assert!(s.claude.join("rules/bushido.md").is_file());
    assert_eq!(std::fs::read_to_string(s.project.join("justfile"))?, old);
    Ok(())
}

#[test]
fn update_project_touches_only_the_named_project_and_not_the_user_layer() -> Test {
    let s = sandbox()?;
    set_up(&options(&s, true, false, false)?)?;
    let other = another_project(&s, "other")?;
    let old = make_behind(&s.project)?;
    make_behind(&other)?;
    std::fs::remove_file(s.claude.join("rules/bushido.md"))?;

    update(
        &options(&s, false, false, false)?,
        &Scope::Project("other".into()),
    )?;
    assert_eq!(
        std::fs::read_to_string(other.join("justfile"))?,
        template(Template::Justfile)?
    );
    assert_eq!(std::fs::read_to_string(s.project.join("justfile"))?, old);
    assert!(!s.claude.join("rules/bushido.md").exists());

    let stranger = s.project.with_file_name("stranger");
    std::fs::create_dir_all(&stranger)?;
    let error = update(
        &options(&s, false, false, false)?,
        &Scope::Project(stranger.display().to_string()),
    )
    .expect_err("never added");
    assert!(error.to_string().contains("bushido add"), "{error}");
    Ok(())
}

#[test]
fn a_failing_project_is_reported_and_the_rest_still_update() -> Test {
    let s = sandbox()?;
    set_up(&options(&s, true, false, false)?)?;
    let other = another_project(&s, "other")?;
    std::fs::write(s.project.join("justfile"), "build:\n    @true\n")?;
    make_behind(&other)?;

    let mut out = Vec::new();
    let error = bushido::install::update(
        &options(&s, false, false, false)?.options,
        &Scope::Everything,
        &mut out,
    )
    .expect_err("one project has no check recipe");
    let failed = s.project.canonicalize()?.display().to_string();
    assert!(
        matches!(&error, InstallError::UpdateFailed(projects) if *projects == failed),
        "the error names the project that failed: {error}"
    );
    assert!(String::from_utf8(out)?.contains("no `check` recipe"));
    assert_eq!(
        std::fs::read_to_string(other.join("justfile"))?,
        template(Template::Justfile)?
    );
    Ok(())
}

#[test]
fn a_listed_project_that_is_gone_is_skipped_and_remove_takes_it_off() -> Test {
    let s = sandbox()?;
    set_up(&options(&s, false, false, false)?)?;
    let gone = another_project(&s, "gone")?;
    std::fs::remove_dir_all(&gone)?;
    let out = update(&options(&s, false, false, false)?, &Scope::Everything)?;
    assert!(out.contains("no longer exists"), "{out}");
    assert!(out.contains("bushido remove"), "{out}");

    let run = options(&s, false, false, false)?;
    bushido::install::remove(&run.options, &gone.display().to_string(), &mut Vec::new())?;
    let out = update(&run, &Scope::Everything)?;
    assert!(!out.contains("no longer exists"), "{out}");
    assert!(out.contains("no projects are listed"), "{out}");
    Ok(())
}

#[test]
fn remove_leaves_the_files_and_update_then_skips_the_project() -> Test {
    let s = sandbox()?;
    set_up(&options(&s, true, false, false)?)?;
    let old = make_behind(&s.project)?;
    let run = options(&s, false, false, false)?;
    bushido::install::remove(&run.options, "proj", &mut Vec::new())?;
    update(&run, &Scope::Everything)?;
    assert_eq!(std::fs::read_to_string(s.project.join("justfile"))?, old);
    Ok(())
}

/// Every file under `dir` with its contents.
type Snapshot = Vec<(PathBuf, Vec<u8>)>;

fn snapshot(dir: &Path) -> Result<Snapshot, Box<dyn Error>> {
    tree(dir)?
        .into_iter()
        .map(|path| Ok((path.clone(), std::fs::read(&path)?)))
        .collect()
}

#[test]
fn a_dry_run_update_writes_nothing_anywhere() -> Test {
    let s = sandbox()?;
    set_up(&options(&s, true, false, false)?)?;
    make_behind(&s.project)?;
    std::fs::remove_file(s.claude.join("rules/bushido.md"))?;
    let (claude, project) = (snapshot(&s.claude)?, snapshot(&s.project)?);
    let out = update(&options(&s, false, true, false)?, &Scope::Everything)?;
    assert!(out.contains("would update justfile (behind)"), "{out}");
    assert_eq!(snapshot(&s.claude)?, claude);
    assert_eq!(snapshot(&s.project)?, project);
    Ok(())
}

#[test]
fn a_dry_run_add_works_before_install_and_writes_no_list() -> Test {
    let s = sandbox()?;
    let run = options(&s, false, true, false)?;
    let mut out = Vec::new();
    bushido::install::add(&run.options, &s.project, &mut out)?;
    let out = String::from_utf8(out)?;
    assert!(out.contains("would add justfile"), "{out}");
    assert!(
        out.contains(&format!("would write {}", templates::ADOPTED)),
        "{out}"
    );
    assert!(!s.claude.join(INSTALLATION).exists());
    assert_eq!(tree(&s.project)?, Vec::<PathBuf>::new());
    Ok(())
}

#[test]
fn update_does_not_bring_back_a_template_the_project_deleted() -> Test {
    let s = sandbox()?;
    set_up(&options(&s, true, false, false)?)?;
    std::fs::remove_file(s.project.join(".claude/oracle-paths.example"))?;
    let record = std::fs::read(s.project.join(templates::ADOPTED))?;
    update(&options(&s, false, false, false)?, &Scope::Everything)?;
    assert!(!s.project.join(".claude/oracle-paths.example").exists());
    assert_eq!(std::fs::read(s.project.join(templates::ADOPTED))?, record);
    Ok(())
}

#[test]
fn update_project_on_a_project_that_is_gone_names_the_fix() -> Test {
    let s = sandbox()?;
    set_up(&options(&s, false, false, false)?)?;
    let gone = another_project(&s, "gone")?;
    std::fs::remove_dir_all(&gone)?;
    let error = update(
        &options(&s, false, false, false)?,
        &Scope::Project("gone".into()),
    )
    .expect_err("its directory is gone");
    assert!(error.to_string().contains("bushido remove"), "{error}");
    Ok(())
}

#[test]
fn update_project_accepts_any_path_to_a_listed_directory() -> Test {
    let s = sandbox()?;
    set_up(&options(&s, true, false, false)?)?;
    let old = make_behind(&s.project)?;
    let roundabout = s.project.join("..").join("proj");
    update(
        &options(&s, false, false, false)?,
        &Scope::Project(roundabout.display().to_string()),
    )?;
    assert_ne!(std::fs::read_to_string(s.project.join("justfile"))?, old);
    Ok(())
}

#[test]
fn update_user_and_remove_say_only_what_applies() -> Test {
    let s = sandbox()?;
    let installed = set_up(&options(&s, false, false, false)?)?;
    assert!(
        installed.contains("==> Done. Next: review each project's changes with `git status`."),
        "{installed}"
    );
    let out = update(&options(&s, false, false, false)?, &Scope::User)?;
    assert!(!out.contains("no projects are listed"), "{out}");
    set_up(&options(&s, true, false, false)?)?;
    let mut out = Vec::new();
    bushido::install::remove(&options(&s, false, false, false)?.options, "proj", &mut out)?;
    let out = String::from_utf8(out)?;
    assert!(out.ends_with("==> Done.\n"), "{out}");
    Ok(())
}

#[test]
fn a_corrupt_newer_or_relative_list_is_refused_with_a_fix() -> Test {
    let s = sandbox()?;
    let run = options(&s, false, false, false)?;
    for (text, expected) in [
        ("{", "bushido.json is not a valid record"),
        (r#"{"format":2,"projects":[]}"#, "Upgrade bushido"),
        (
            r#"{"format":1,"projects":["code/api"]}"#,
            "not an absolute path",
        ),
    ] {
        std::fs::write(s.claude.join(INSTALLATION), text)?;
        let error = update(&run, &Scope::Everything).expect_err(text);
        assert!(error.to_string().contains(expected), "{text}: {error}");
    }
    Ok(())
}

#[test]
fn a_listed_name_wins_over_an_unrelated_directory_of_the_same_name() -> Test {
    let home = tempfile::tempdir()?;
    let elsewhere = tempfile::tempdir()?;
    let bushido = |args: &[&str], dir: &Path| -> Result<std::process::Output, Box<dyn Error>> {
        Ok(cli(home.path())?.args(args).current_dir(dir).output()?)
    };
    let api = elsewhere.path().join("code/api");
    let cwd = elsewhere.path().join("work");
    std::fs::create_dir_all(&api)?;
    std::fs::create_dir_all(cwd.join("api"))?;
    assert!(bushido(&["update", "--no-upgrade"], &cwd)?.status.success());
    assert!(bushido(&["add"], &api)?.status.success());
    let updated = bushido(&["update", "--project", "api"], &cwd)?;
    assert!(
        updated.status.success(),
        "{}",
        String::from_utf8_lossy(&updated.stderr)
    );
    assert!(
        String::from_utf8(updated.stdout)?.contains(&api.canonicalize()?.display().to_string())
    );
    Ok(())
}

/// Drops `template` from the record, as if this version had added it since the adoption.
fn forget_adopted(project: &Path, template: &str) -> Test {
    let path = project.join(templates::ADOPTED);
    let mut record: Value = serde_json::from_str(&std::fs::read_to_string(&path)?)?;
    record["templates"]
        .as_object_mut()
        .ok_or("templates is an object")?
        .remove(template);
    std::fs::write(&path, serde_json::to_string_pretty(&record)?)?;
    Ok(())
}

#[test]
fn update_adds_a_template_the_project_never_adopted() -> Test {
    let s = sandbox()?;
    set_up(&options(&s, true, false, false)?)?;
    std::fs::remove_file(s.project.join(".claude/rules/tests.md"))?;
    forget_adopted(&s.project, ".claude/rules/tests.md")?;
    update(&options(&s, false, false, false)?, &Scope::Everything)?;
    assert!(s.project.join(".claude/rules/tests.md").is_file());
    Ok(())
}

#[test]
fn a_deleted_file_keeps_the_text_it_was_adopted_with() -> Test {
    let s = sandbox()?;
    set_up(&options(&s, true, false, false)?)?;
    std::fs::remove_file(s.project.join("CLAUDE.md"))?;
    pretend_adopted(&s.project, "CLAUDE.md", "old\n")?;
    update(&options(&s, false, false, false)?, &Scope::Everything)?;
    let record: Value = serde_json::from_str(&std::fs::read_to_string(
        s.project.join(templates::ADOPTED),
    )?)?;
    assert_eq!(record["templates"]["CLAUDE.md"], "old\n");
    assert!(!s.project.join("CLAUDE.md").exists());
    Ok(())
}

fn installation(s: &Sandbox) -> Result<Value, Box<dyn Error>> {
    Ok(serde_json::from_str(&std::fs::read_to_string(
        s.claude.join(INSTALLATION),
    )?)?)
}

fn record(project: &Path) -> Result<Value, Box<dyn Error>> {
    Ok(serde_json::from_str(&std::fs::read_to_string(
        project.join(templates::ADOPTED),
    )?)?)
}

const THIS: &str = env!("CARGO_PKG_VERSION");

#[test]
fn update_on_a_fresh_machine_sets_up_the_user_layer_and_records_its_version() -> Test {
    let s = sandbox()?;
    update(&options(&s, false, false, false)?, &Scope::Everything)?;
    assert!(s.claude.join("rules/bushido.md").is_file());
    assert_eq!(installation(&s)?["version"], THIS);
    assert_eq!(installation(&s)?["projects"], json!([]));
    Ok(())
}

#[test]
fn add_on_a_fresh_machine_sets_up_both_layers_and_otherwise_leaves_the_user_layer() -> Test {
    let s = sandbox()?;
    let run = options(&s, false, false, false)?;
    bushido::install::add(&run.options, &s.project, &mut Vec::new())?;
    assert!(s.claude.join("rules/bushido.md").is_file());
    assert!(s.project.join("justfile").is_file());
    assert_eq!(installation(&s)?["version"], THIS);

    std::fs::remove_file(s.claude.join("rules/bushido.md"))?;
    let other = s.project.with_file_name("other");
    std::fs::create_dir_all(&other)?;
    bushido::install::add(&run.options, &other, &mut Vec::new())?;
    assert!(
        !s.claude.join("rules/bushido.md").exists(),
        "add sets up only a missing user layer"
    );
    Ok(())
}

#[test]
fn an_older_bushido_refuses_to_put_older_files_back() -> Test {
    let s = sandbox()?;
    set_up(&options(&s, true, false, false)?)?;
    let path = s.claude.join(INSTALLATION);
    let mut newer = installation(&s)?;
    newer["version"] = json!("99.0.0");
    std::fs::write(&path, serde_json::to_string(&newer)?)?;
    let (claude, project) = (snapshot(&s.claude)?, snapshot(&s.project)?);

    let run = options(&s, false, false, false)?;
    let error = update(&run, &Scope::Everything).expect_err("this binary is older");
    assert!(
        error.to_string().contains("from bushido 99.0.0 or later"),
        "{error}"
    );
    let error = bushido::install::add(&run.options, &s.project, &mut Vec::new())
        .expect_err("this binary is older");
    assert!(error.to_string().contains("99.0.0"), "{error}");
    assert_eq!(snapshot(&s.claude)?, claude);
    assert_eq!(snapshot(&s.project)?, project);
    Ok(())
}

#[test]
fn a_project_record_from_a_newer_bushido_is_left_alone() -> Test {
    let s = sandbox()?;
    set_up(&options(&s, true, false, false)?)?;
    make_behind(&s.project)?;
    let mut newer = record(&s.project)?;
    newer["version"] = json!("99.0.0");
    std::fs::write(
        s.project.join(templates::ADOPTED),
        serde_json::to_string(&newer)?,
    )?;
    let project = snapshot(&s.project)?;
    let mut out = Vec::new();
    let error = bushido::install::update(
        &options(&s, false, false, false)?.options,
        &Scope::Everything,
        &mut out,
    )
    .expect_err("the project was last changed by a newer bushido");
    assert!(matches!(error, InstallError::UpdateFailed(_)), "{error}");
    assert!(String::from_utf8(out)?.contains("99.0.0"));
    assert_eq!(snapshot(&s.project)?, project);
    let error = templates::adopt(&s.project, &[Template::Justfile], &mut Vec::new())
        .expect_err("adopt refuses too");
    assert!(error.to_string().contains("99.0.0"), "{error}");
    Ok(())
}

#[test]
fn the_project_record_names_the_version_that_last_changed_it_and_only_then() -> Test {
    let s = sandbox()?;
    set_up(&options(&s, true, false, false)?)?;
    assert_eq!(record(&s.project)?["version"], THIS);
    let mut older = record(&s.project)?;
    older["version"] = json!("0.0.1");
    std::fs::write(
        s.project.join(templates::ADOPTED),
        serde_json::to_string_pretty(&older)?,
    )?;
    let unchanged = std::fs::read(s.project.join(templates::ADOPTED))?;
    update(&options(&s, false, false, false)?, &Scope::Everything)?;
    assert_eq!(
        std::fs::read(s.project.join(templates::ADOPTED))?,
        unchanged,
        "a release that changes no template leaves the record alone"
    );
    Ok(())
}

#[test]
fn status_says_where_the_user_layer_stands_against_this_binary() -> Test {
    let s = sandbox()?;
    let report = |s: &Sandbox| -> Result<String, Box<dyn Error>> {
        let mut out = Vec::new();
        bushido::install::status(
            &options(s, false, false, false)?.options,
            &s.project,
            &mut out,
        )?;
        Ok(String::from_utf8(out)?)
    };
    assert!(report(&s)?.contains("the user layer is not set up"));
    set_up(&options(&s, false, false, false)?)?;
    assert!(!report(&s)?.contains(" ! "), "up to date: {}", report(&s)?);
    for (recorded, expected) in [
        ("0.0.1", "`bushido update` brings it up to date"),
        ("99.0.0", "`cargo install bushido --locked` upgrades it"),
    ] {
        let mut file = installation(&s)?;
        file["version"] = json!(recorded);
        std::fs::write(s.claude.join(INSTALLATION), serde_json::to_string(&file)?)?;
        let shown = report(&s)?;
        assert!(shown.contains(expected), "{recorded}: {shown}");
    }
    Ok(())
}

#[test]
fn add_says_how_to_turn_on_the_commit_check_for_the_prek_configuration_it_finds() -> Test {
    let s = sandbox()?;
    let run = options(&s, false, false, false)?;
    let mut out = Vec::new();
    bushido::install::add(&run.options, &s.project, &mut out)?;
    let shipped = String::from_utf8(out)?;
    assert!(
        shipped.contains("`prek install` in the project"),
        "{shipped}"
    );
    assert!(s.project.join("committed.toml").is_file());

    let own = s.project.with_file_name("own");
    std::fs::create_dir_all(&own)?;
    std::fs::write(own.join(".pre-commit-config.yaml"), "repos: []\n")?;
    let mut out = Vec::new();
    bushido::install::add(&run.options, &own, &mut out)?;
    let kept = String::from_utf8(out)?;
    assert!(
        kept.contains("make sure your prek configuration runs the commit check"),
        "{kept}"
    );
    assert_eq!(
        std::fs::read_to_string(own.join(".pre-commit-config.yaml"))?,
        "repos: []\n"
    );
    Ok(())
}

#[test]
fn status_reports_a_missing_or_too_old_tool() -> Test {
    let s = sandbox()?;
    let report = |s: &Sandbox| -> Result<String, Box<dyn Error>> {
        let mut out = Vec::new();
        bushido::install::status(
            &options(s, false, false, false)?.options,
            &s.project,
            &mut out,
        )?;
        Ok(String::from_utf8(out)?)
    };
    let warnings = |shown: &str| -> Vec<String> {
        shown
            .lines()
            .filter(|line| {
                line.starts_with(" ! ") && (line.contains("just") || line.contains("prek"))
            })
            .map(str::to_owned)
            .collect()
    };
    assert_eq!(
        warnings(&report(&s)?),
        Vec::<String>::new(),
        "tested versions are fine"
    );
    std::fs::remove_file(s.tools.join("just"))?;
    fake_tool(&s.tools, "prek", "prek 0.5.0")?;
    let shown = report(&s)?;
    assert!(shown.contains("just is not installed"), "{shown}");
    assert!(shown.contains("prek 0.5.0"), "{shown}");
    Ok(())
}
