//! `guard-bash` (ADR 0013): block destructive or gate-bypassing commands.

use super::shell::{self, Arg};

/// Why a command was refused, and what to do instead.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Violation {
    /// `--no-verify`, or `git commit -n`, skips the gate.
    #[error("--no-verify (or `git commit -n`) skips the gate. Fix the failing hook instead.")]
    NoVerify,
    /// `git push -f` or `--force`.
    #[error("Force push. Use --force-with-lease, and only on your own branch.")]
    ForcePush,
    /// `git reset --hard`.
    #[error("git reset --hard discards work. Use git stash or a new branch.")]
    ResetHard,
    /// A recursive `rm` of the root or home directory.
    #[error("Recursive delete of / or home.")]
    RecursiveDelete,
    /// The command is not bash that can be checked.
    #[error(
        "Cannot check this command because it is not bash that bushido can parse ({0}). Write it more simply, or run it yourself."
    )]
    Unparseable(String),
}

/// Checks a command line.
///
/// # Errors
/// Returns the first [`Violation`] found, command by command, in the order `--no-verify`,
/// force push, hard reset, recursive delete. A command that cannot be parsed is refused.
pub fn check(command: &str) -> Result<(), Violation> {
    let commands = shell::commands(command).map_err(|e| Violation::Unparseable(e.to_string()))?;
    commands.iter().try_for_each(|argv| check_command(argv))
}

fn check_command(argv: &[Arg]) -> Result<(), Violation> {
    let items: Vec<(Option<String>, &Arg)> = argv.iter().map(|arg| (arg.literal(), arg)).collect();
    // Every position in the command with the words that follow it.
    let positions = || (0..items.len()).filter_map(|at| items[at..].split_first());
    let says = |item: &(Option<String>, &Arg), text: &str| item.0.as_deref() == Some(text);
    let any_says = |items: &[(Option<String>, &Arg)], wanted: &[&str]| {
        wanted
            .iter()
            .any(|text| items.iter().any(|item| says(item, text)))
    };

    if items.iter().any(|item| says(item, "--no-verify"))
        || positions().any(|(head, after)| says(head, "commit") && commit_skips_hooks(after))
    {
        return Err(Violation::NoVerify);
    }
    if positions().any(|(head, after)| says(head, "push") && any_says(after, &["-f", "--force"])) {
        return Err(Violation::ForcePush);
    }
    if positions().any(|(head, after)| says(head, "reset") && any_says(after, &["--hard"])) {
        return Err(Violation::ResetHard);
    }
    let is_recursive = |flag: &str| {
        flag == "--recursive"
            || (flag.starts_with('-') && !flag.starts_with("--") && flag.contains(['r', 'R']))
    };
    let is_rm = |head: &(Option<String>, &Arg)| {
        head.0
            .as_deref()
            .is_some_and(|word| word.rsplit('/').next() == Some("rm"))
    };
    if positions().any(|(head, after)| {
        is_rm(head)
            && after
                .iter()
                .any(|item| item.0.as_deref().is_some_and(is_recursive))
            && after.iter().any(|item| item.1.names_root_or_home())
    }) {
        return Err(Violation::RecursiveDelete);
    }
    Ok(())
}

/// Whether the words after `commit` hold `-n`, git's short `--no-verify`, alone or in a
/// cluster of short flags. A flag that takes a value ends its cluster, and takes the next word
/// when nothing follows it, so `-m -n` is a message, not the flag.
fn commit_skips_hooks(after: &[(Option<String>, &Arg)]) -> bool {
    const VALUE: [char; 5] = ['m', 'F', 'c', 'C', 't'];
    const OPTIONAL_VALUE: [char; 2] = ['S', 'u'];
    const LONG_WITH_VALUE: [&str; 12] = [
        "--message",
        "--file",
        "--reedit-message",
        "--reuse-message",
        "--template",
        "--author",
        "--date",
        "--cleanup",
        "--fixup",
        "--squash",
        "--trailer",
        "--pathspec-from-file",
    ];
    let mut words = after.iter().map(|item| item.0.as_deref());
    while let Some(word) = words.next() {
        let Some(word) = word else { continue };
        if word == "--" {
            return false;
        }
        if LONG_WITH_VALUE.contains(&word) {
            words.next();
            continue;
        }
        let Some(cluster) = word
            .strip_prefix('-')
            .filter(|rest| !rest.is_empty() && !rest.starts_with('-'))
        else {
            continue;
        };
        for (at, flag) in cluster.char_indices() {
            if flag == 'n' {
                return true;
            }
            if VALUE.contains(&flag) {
                if at + flag.len_utf8() == cluster.len() {
                    words.next();
                }
                break;
            }
            if OPTIONAL_VALUE.contains(&flag) {
                break;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn allows_ordinary_commands() {
        for command in [
            "git push -u origin phase-5",
            "git push --force-with-lease origin phase-5",
            "git reset --soft HEAD~1",
            "rm -rf target",
            "cargo test --all-features",
            "git push -n origin main",
            "git commit -m -n",
            "git commit -mn",
            "git commit -am x",
            "git commit -F -n",
            "git commit --message -n",
            "git commit -m x -- -n",
            "git commit --amend --no-edit",
            "",
        ] {
            assert_eq!(check(command), Ok(()), "{command}");
        }
    }

    #[test]
    fn blocks_each_violation() {
        for (command, violation) in [
            ("git push origin phase-5 --force", Violation::ForcePush),
            ("git push -f", Violation::ForcePush),
            ("git -C . push -f", Violation::ForcePush),
            ("git commit --no-verify -m x", Violation::NoVerify),
            ("git commit -m x --no-verify", Violation::NoVerify),
            ("git commit -n -m x", Violation::NoVerify),
            ("git commit -nm x", Violation::NoVerify),
            ("git commit -an -m x", Violation::NoVerify),
            ("git -C . commit --amend -n", Violation::NoVerify),
            ("git commit -m x -n", Violation::NoVerify),
            ("git reset --hard HEAD~1", Violation::ResetHard),
            ("rm -rf ~", Violation::RecursiveDelete),
            ("rm -rf /", Violation::RecursiveDelete),
            ("rm -rf $HOME/", Violation::RecursiveDelete),
            ("rm -fr ~/", Violation::RecursiveDelete),
            ("rm -R /", Violation::RecursiveDelete),
            ("rm --recursive --force /", Violation::RecursiveDelete),
            ("/bin/rm -rf /", Violation::RecursiveDelete),
        ] {
            assert_eq!(check(command), Err(violation), "{command}");
        }
    }

    #[test]
    fn ignores_text_that_only_mentions_a_flag() {
        for command in [
            r#"git commit -m "mention --no-verify in prose""#,
            "git commit -m 'never --no-verify'",
            "git commit -F - <<'EOF'\nfeat: x\n\nthe hook rejects --no-verify\nEOF",
            r#"echo "git push -f is blocked""#,
            "git commit -m \"first line\nsecond line --no-verify\"",
            "rm -rf '$HOME'",
            r#"echo "rm -rf /""#,
        ] {
            assert_eq!(check(command), Ok(()), "{command}");
        }
    }

    #[test]
    fn finds_a_command_wherever_the_shell_would_run_it() {
        for (command, violation) in [
            ("sudo git push -f", Violation::ForcePush),
            ("cd x && git push -f", Violation::ForcePush),
            ("ls | xargs rm -rf /", Violation::RecursiveDelete),
            ("(git reset --hard)", Violation::ResetHard),
            ("{ git push -f; }", Violation::ForcePush),
            ("if true; then git push -f; fi", Violation::ForcePush),
            (
                "for b in a b; do git push --force origin $b; done",
                Violation::ForcePush,
            ),
            ("f() { git reset --hard; }; f", Violation::ResetHard),
            ("echo $(git push -f)", Violation::ForcePush),
            ("echo `git push -f`", Violation::ForcePush),
            ("echo \"$(git push -f)\"", Violation::ForcePush),
            ("cat <(git reset --hard)", Violation::ResetHard),
            ("X=$(git push -f) true", Violation::ForcePush),
            ("echo hi > $(git push -f)", Violation::ForcePush),
            ("case x in x) git push -f;; esac", Violation::ForcePush),
            ("while git push -f; do :; done", Violation::ForcePush),
        ] {
            assert_eq!(check(command), Err(violation), "{command}");
        }
    }

    #[test]
    fn follows_scripts_passed_to_another_shell() {
        for (command, violation) in [
            (r#"sh -c "git push -f""#, Violation::ForcePush),
            (r"bash -lc 'git reset --hard'", Violation::ResetHard),
            (r#"/bin/zsh -c "rm -rf ~""#, Violation::RecursiveDelete),
            (r#"eval "git push -f""#, Violation::ForcePush),
            (r#"sh -c "sh -c 'git push -f'""#, Violation::ForcePush),
            (r#"echo "$(sh -c 'git push -f')""#, Violation::ForcePush),
        ] {
            assert_eq!(check(command), Err(violation), "{command}");
        }
    }

    #[test]
    fn leaves_alone_what_only_looks_like_a_violation() {
        for command in [
            "foo -f push origin",
            "git -f reset --soft",
            "ls -rf /",
            "rm -r target",
            "rm -f /",
            "rm --force /",
            "xargs -r rm /",
            "sh check.sh \"git push -f\"",
            "bash --rcfile x script.sh",
            "git push; ls -f",
            "echo hi | xargs",
        ] {
            assert_eq!(check(command), Ok(()), "{command}");
        }
    }

    #[test]
    fn follows_a_script_given_after_other_shell_flags() {
        assert_eq!(
            check(r#"bash --login -c "git reset --hard""#),
            Err(Violation::ResetHard)
        );
        assert_eq!(
            check(r#"sh -e -c "git push -f""#),
            Err(Violation::ForcePush)
        );
    }

    #[test]
    fn follows_substitutions_in_assignments_and_redirects() {
        for command in [
            "a=($(git push -f)) true",
            "{ true; } > $(git push -f)",
            "X=$(git push -f)",
            "cat < $(git push -f)",
        ] {
            assert_eq!(check(command), Err(Violation::ForcePush), "{command}");
        }
    }

    #[test]
    fn follows_shells_exactly_as_deep_as_it_promises() {
        let nested =
            |levels: usize| format!("{}git push -f{}", "$(".repeat(levels), ")".repeat(levels));
        assert_eq!(check(&nested(16)), Err(Violation::ForcePush));
        assert!(matches!(check(&nested(17)), Err(Violation::Unparseable(_))));
    }

    #[test]
    fn a_home_that_the_shell_expands_in_double_quotes_is_still_home() {
        assert_eq!(check(r#"rm -rf "$HOME""#), Err(Violation::RecursiveDelete));
        assert_eq!(
            check(r#"rm -rf "${HOME}/""#),
            Err(Violation::RecursiveDelete)
        );
        assert_eq!(check("rm -rf $HOME/project"), Ok(()));
        assert_eq!(check("rm -rf $OTHER"), Ok(()));
    }

    #[test]
    fn commands_that_are_not_checkable_are_refused_with_the_reason() {
        let Err(Violation::Unparseable(reason)) = check("echo \"unterminated") else {
            panic!("must be unparseable")
        };
        assert_ne!(reason, "");
        let nested = |levels: usize| format!("{}echo{}", "$(".repeat(levels), ")".repeat(levels));
        assert!(
            matches!(check(&nested(24)), Err(Violation::Unparseable(why)) if why.contains("levels deep"))
        );
        assert!(
            matches!(check(&nested(40)), Err(Violation::Unparseable(_))),
            "the parser's own limit refuses it too"
        );
    }

    #[test]
    fn everyday_shell_still_parses_and_passes() {
        for command in [
            "cargo test 2>&1 | tail -n 20",
            "ls -la && echo done || echo failed",
            "for f in *.rs; do rustfmt \"$f\"; done",
            "if [[ -f Cargo.toml ]]; then cargo build; fi",
            "git log --oneline -n 5 --format='%h %s'",
            "FOO=bar BAZ=qux ./run.sh --flag",
            "cat <<EOF > out.txt\nhello $USER\nEOF",
            "grep -rn 'git push' src/ | wc -l",
            "x=$(date +%s); echo \"$x\"",
            "mkdir -p a/b && cd a/b && pwd",
            "diff <(ls a) <(ls b)",
            "git commit -m \"$(cat <<'EOF'\nfeat: x\n\nbody\nEOF\n)\"",
        ] {
            assert_eq!(check(command), Ok(()), "{command}");
        }
    }

    proptest! {
        #[test]
        fn any_command_is_checked_without_panicking(command in "\\PC*") {
            let _ = check(&command);
        }

        #[test]
        fn quoted_text_never_triggers_a_block(payload in "[^\"\\\\$`\\n]*") {
            prop_assert_eq!(check(&format!("echo \"{payload}\"")), Ok(()));
        }

        #[test]
        fn a_trailing_no_verify_always_blocks(prefix in "x[a-z ]*") {
            prop_assert_eq!(check(&format!("{prefix} --no-verify")), Err(Violation::NoVerify));
        }
    }
}
