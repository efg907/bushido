//! The simple commands of a shell script, found with a real bash parser (ADR 0013).

use std::io::BufReader;

use brush_parser::ast::{
    AndOrList, Command, CommandPrefixOrSuffixItem, CompoundCommand, CompoundList,
    IoFileRedirectTarget, IoRedirect, Pipeline, Program, RedirectList, SimpleCommand,
    SubshellCommand,
};
use brush_parser::word::{Parameter, ParameterExpr, TildeExpr, WordPiece, WordPieceWithSource};
use brush_parser::{Parser, ParserOptions};

/// How deep scripts may nest through `sh -c`, `eval` and command substitution.
const MAX_DEPTH: usize = 16;

const SHELLS: [&str; 5] = ["sh", "bash", "zsh", "dash", "ksh"];

/// Why a script could not be analysed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ShellError {
    /// The text is not bash that the parser understands.
    #[error("{0}")]
    Parse(String),
    /// Scripts nest deeper than the analysis follows.
    #[error("it nests shells and substitutions more than {MAX_DEPTH} levels deep")]
    TooDeep,
}

/// One piece of a command-line word, after quoting is resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Part {
    Literal(String),
    /// `~` or `$HOME`: the user's home directory.
    Home,
    /// Anything only the shell can resolve at run time.
    Opaque,
}

/// A word of a command line with its quoting resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arg(Vec<Part>);

impl Arg {
    /// The text of the word, when nothing in it is resolved at run time.
    #[must_use]
    pub fn literal(&self) -> Option<String> {
        self.0
            .iter()
            .map(|part| match part {
                Part::Literal(text) => Some(text.as_str()),
                Part::Home | Part::Opaque => None,
            })
            .collect()
    }

    /// Whether the word is the root directory or the user's home, with any trailing slashes.
    #[must_use]
    pub fn names_root_or_home(&self) -> bool {
        let slashes = |text: &str| !text.is_empty() && text.chars().all(|c| c == '/');
        match self.0.as_slice() {
            [Part::Literal(text)] | [Part::Home, Part::Literal(text)] => slashes(text),
            [Part::Home] => true,
            _ => false,
        }
    }
}

/// The argument vectors of every simple command in `script`, including those in pipelines,
/// subshells, command substitutions, and scripts passed to `sh -c` or `eval`.
///
/// # Errors
/// Returns [`ShellError`] when the script cannot be parsed or nests too deeply.
pub fn commands(script: &str) -> Result<Vec<Vec<Arg>>, ShellError> {
    commands_within(script, MAX_DEPTH)
}

fn commands_within(script: &str, max_depth: usize) -> Result<Vec<Vec<Arg>>, ShellError> {
    let mut collector = Collector {
        commands: Vec::new(),
        max_depth,
    };
    collector.script(script, 0)?;
    Ok(collector.commands)
}

struct Collector {
    commands: Vec<Vec<Arg>>,
    max_depth: usize,
}

impl Collector {
    fn script(&mut self, text: &str, depth: usize) -> Result<(), ShellError> {
        if depth > self.max_depth {
            return Err(ShellError::TooDeep);
        }
        let program: Program =
            Parser::new(BufReader::new(text.as_bytes()), &ParserOptions::default())
                .parse_program()
                .map_err(|e| ShellError::Parse(e.to_string()))?;
        for list in &program.complete_commands {
            self.list(list, depth)?;
        }
        Ok(())
    }

    fn list(&mut self, list: &CompoundList, depth: usize) -> Result<(), ShellError> {
        for item in &list.0 {
            self.and_or(&item.0, depth)?;
        }
        Ok(())
    }

    fn and_or(&mut self, list: &AndOrList, depth: usize) -> Result<(), ShellError> {
        self.pipeline(&list.first, depth)?;
        for next in &list.additional {
            match next {
                brush_parser::ast::AndOr::And(pipeline)
                | brush_parser::ast::AndOr::Or(pipeline) => self.pipeline(pipeline, depth)?,
            }
        }
        Ok(())
    }

    fn pipeline(&mut self, pipeline: &Pipeline, depth: usize) -> Result<(), ShellError> {
        pipeline
            .seq
            .iter()
            .try_for_each(|command| self.command(command, depth))
    }

    fn command(&mut self, command: &Command, depth: usize) -> Result<(), ShellError> {
        match command {
            Command::Simple(simple) => self.simple(simple, depth),
            Command::Compound(compound, redirects) => {
                self.compound(compound, depth)?;
                self.redirects(redirects.as_ref(), depth)
            }
            Command::Function(function) => self.compound(&function.body.0, depth),
        }
    }

    fn compound(&mut self, compound: &CompoundCommand, depth: usize) -> Result<(), ShellError> {
        match compound {
            CompoundCommand::BraceGroup(group) => self.list(&group.list, depth),
            CompoundCommand::Subshell(subshell) => self.list(&subshell.list, depth),
            CompoundCommand::ForClause(clause) => {
                for word in clause.values.iter().flatten() {
                    self.arg(&word.value, depth)?;
                }
                self.list(&clause.body.list, depth)
            }
            CompoundCommand::ArithmeticForClause(clause) => self.list(&clause.body.list, depth),
            CompoundCommand::CaseClause(clause) => {
                self.arg(&clause.value.value, depth)?;
                for item in &clause.cases {
                    if let Some(list) = &item.cmd {
                        self.list(list, depth)?;
                    }
                }
                Ok(())
            }
            CompoundCommand::IfClause(clause) => {
                self.list(&clause.condition, depth)?;
                self.list(&clause.then, depth)?;
                for other in clause.elses.iter().flatten() {
                    if let Some(condition) = &other.condition {
                        self.list(condition, depth)?;
                    }
                    self.list(&other.body, depth)?;
                }
                Ok(())
            }
            CompoundCommand::WhileClause(clause) | CompoundCommand::UntilClause(clause) => {
                self.list(&clause.0, depth)?;
                self.list(&clause.1.list, depth)
            }
            CompoundCommand::Coprocess(coprocess) => self.command(&coprocess.body, depth),
            CompoundCommand::Arithmetic(_) | CompoundCommand::ExtendedTest(_) => Ok(()),
        }
    }

    fn simple(&mut self, simple: &SimpleCommand, depth: usize) -> Result<(), ShellError> {
        let mut argv = Vec::new();
        for item in simple.prefix.iter().flat_map(|prefix| &prefix.0) {
            if let Some(arg) = self.item(item, depth)? {
                argv.push(arg);
            }
        }
        if let Some(word) = &simple.word_or_name {
            argv.push(self.arg(&word.value, depth)?);
        }
        for item in simple.suffix.iter().flat_map(|suffix| &suffix.0) {
            if let Some(arg) = self.item(item, depth)? {
                argv.push(arg);
            }
        }
        self.nested_scripts(&argv, depth)?;
        if !argv.is_empty() {
            self.commands.push(argv);
        }
        Ok(())
    }

    /// The word an item contributes to the command line, after following what it embeds.
    fn item(
        &mut self,
        item: &CommandPrefixOrSuffixItem,
        depth: usize,
    ) -> Result<Option<Arg>, ShellError> {
        match item {
            CommandPrefixOrSuffixItem::Word(word) => self.arg(&word.value, depth).map(Some),
            CommandPrefixOrSuffixItem::AssignmentWord(_, word) => {
                self.arg(&word.value, depth).map(Some)
            }
            CommandPrefixOrSuffixItem::IoRedirect(redirect) => {
                self.redirect(redirect, depth).map(|()| None)
            }
            CommandPrefixOrSuffixItem::ProcessSubstitution(_, subshell) => {
                self.subshell(subshell, depth).map(|()| None)
            }
        }
    }

    fn subshell(&mut self, subshell: &SubshellCommand, depth: usize) -> Result<(), ShellError> {
        self.list(&subshell.list, depth)
    }

    fn redirects(
        &mut self,
        redirects: Option<&RedirectList>,
        depth: usize,
    ) -> Result<(), ShellError> {
        redirects
            .iter()
            .flat_map(|list| &list.0)
            .try_for_each(|redirect| self.redirect(redirect, depth))
    }

    fn redirect(&mut self, redirect: &IoRedirect, depth: usize) -> Result<(), ShellError> {
        match redirect {
            IoRedirect::File(
                _,
                _,
                IoFileRedirectTarget::Filename(word) | IoFileRedirectTarget::Duplicate(word),
            )
            | IoRedirect::HereString(_, word)
            | IoRedirect::OutputAndError(word, _) => self.arg(&word.value, depth).map(drop),
            IoRedirect::File(_, _, IoFileRedirectTarget::ProcessSubstitution(_, subshell)) => {
                self.subshell(subshell, depth)
            }
            IoRedirect::File(_, _, IoFileRedirectTarget::Fd(_)) | IoRedirect::HereDocument(..) => {
                Ok(())
            }
        }
    }

    /// `sh -c SCRIPT`, `bash -lc SCRIPT` and `eval ARGS` run text as a script.
    fn nested_scripts(&mut self, argv: &[Arg], depth: usize) -> Result<(), ShellError> {
        let is_command_flag = |arg: &Arg| {
            arg.literal()
                .is_some_and(|f| f.starts_with('-') && !f.starts_with("--") && f.contains('c'))
        };
        let heads = (0..argv.len()).filter_map(|at| argv[at..].split_first());
        for (head, rest) in heads {
            let Some(name) = head.literal() else { continue };
            let name = name.rsplit('/').next().unwrap_or_default();
            if name == "eval" {
                let words: Option<Vec<String>> = rest.iter().map(Arg::literal).collect();
                if let Some(words) = words {
                    self.script(&words.join(" "), depth + 1)?;
                }
                break;
            }
            if SHELLS.contains(&name) {
                let script = rest
                    .iter()
                    .skip_while(|arg| !is_command_flag(arg))
                    .nth(1)
                    .and_then(Arg::literal);
                if let Some(script) = script {
                    self.script(&script, depth + 1)?;
                }
                break;
            }
        }
        Ok(())
    }

    /// Resolves one word's quoting, following any command substitution inside it.
    fn arg(&mut self, word: &str, depth: usize) -> Result<Arg, ShellError> {
        let pieces = brush_parser::word::parse(word, &ParserOptions::default())
            .map_err(|e| ShellError::Parse(e.to_string()))?;
        let mut parts = Vec::new();
        self.parts(&pieces, &mut parts, depth)?;
        Ok(Arg(parts))
    }

    fn parts(
        &mut self,
        pieces: &[WordPieceWithSource],
        out: &mut Vec<Part>,
        depth: usize,
    ) -> Result<(), ShellError> {
        for with_source in pieces {
            match &with_source.piece {
                WordPiece::Text(text)
                | WordPiece::SingleQuotedText(text)
                | WordPiece::AnsiCQuotedText(text) => out.push(Part::Literal(text.clone())),
                WordPiece::EscapeSequence(text) => out.push(Part::Literal(
                    text.strip_prefix('\\').unwrap_or(text).to_owned(),
                )),
                WordPiece::DoubleQuotedSequence(inner)
                | WordPiece::GettextDoubleQuotedSequence(inner) => self.parts(inner, out, depth)?,
                WordPiece::TildeExpansion(TildeExpr::Home) => out.push(Part::Home),
                WordPiece::ParameterExpansion(ParameterExpr::Parameter {
                    parameter: Parameter::Named(name),
                    indirect: false,
                }) if name == "HOME" => {
                    out.push(Part::Home);
                }
                WordPiece::CommandSubstitution(inner)
                | WordPiece::BackquotedCommandSubstitution(inner) => {
                    self.script(inner, depth + 1)?;
                    out.push(Part::Opaque);
                }
                WordPiece::TildeExpansion(_)
                | WordPiece::ParameterExpansion(_)
                | WordPiece::ArithmeticExpression(_) => out.push(Part::Opaque),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrapped(levels: usize) -> String {
        (0..levels).fold("git push -f".to_owned(), |inner, _| {
            format!("sh -c '{}'", inner.replace('\'', "'\\''"))
        })
    }

    #[test]
    fn nested_shells_are_followed_up_to_the_limit_and_refused_beyond_it() {
        assert!(commands_within(&wrapped(2), 2).is_ok());
        assert_eq!(commands_within(&wrapped(3), 2), Err(ShellError::TooDeep));
    }

    #[test]
    fn a_chain_of_evals_costs_one_parse_per_link() {
        let chain = |links: usize| format!("{}git push -f", "eval ".repeat(links));
        assert!(commands(&chain(16)).is_ok());
        assert_eq!(commands(&chain(17)), Err(ShellError::TooDeep));
    }

    #[test]
    fn only_a_literal_word_is_literal() {
        let literal = |script: &str| commands(script).expect("parses")[0][1].literal();
        assert_eq!(literal("echo 'a b'"), Some("a b".to_owned()));
        assert_eq!(literal("echo a\\ b"), Some("a b".to_owned()));
        assert_eq!(literal("echo $X"), None);
        assert_eq!(literal("echo ~"), None);
    }

    #[test]
    fn root_and_home_are_recognised_with_trailing_slashes_only() {
        let names = |script: &str| commands(script).expect("parses")[0][1].names_root_or_home();
        for yes in [
            "echo /",
            "echo //",
            "echo ~",
            "echo ~/",
            "echo $HOME",
            "echo \"${HOME}//\"",
        ] {
            assert!(names(yes), "{yes}");
        }
        for no in [
            "echo /tmp",
            "echo ~/x",
            "echo $HOME/x",
            "echo ~root",
            "echo '$HOME'",
            "echo $OTHER",
            "echo a/",
        ] {
            assert!(!names(no), "{no}");
        }
    }
}
