use serde_json::{json, Value};
use std::path::Path;

const MESSAGE: &str = "Direct Git branch/worktree creation is disallowed by the default Hermes policy. Use `wt switch --create <branch> --no-cd` instead. No branch naming or base rule is implied.";
const PARSE_FAILURE: &str =
    "Git branch policy hook failed while parsing the terminal command; blocked fail-closed.";
const INPUT_FAILURE: &str = "Git branch policy hook could not parse its input.";
const WRAPPERS: &[&str] = &["env", "command", "builtin", "sudo", "doas", "nohup"];
const WRAPPER_VALUE_OPTIONS: &[&str] = &["-u", "--user", "-g", "--group", "-C", "--chdir"];
const GIT_VALUE_OPTIONS: &[&str] = &[
    "-C",
    "-c",
    "--git-dir",
    "--work-tree",
    "--namespace",
    "--config-env",
    "--exec-path",
];
const GIT_EQUALS_OPTIONS: &[&str] = &[
    "--git-dir",
    "--work-tree",
    "--namespace",
    "--config-env",
    "--exec-path",
];
const BRANCH_READ_OPTIONS: &[&str] = &[
    "-l",
    "--list",
    "--show-current",
    "--contains",
    "--no-contains",
    "--merged",
    "--no-merged",
    "--remotes",
    "--all",
    "-r",
    "-a",
    "-v",
    "-vv",
    "--verbose",
    "--format",
    "--sort",
    "--column",
    "--color",
    "--no-color",
];
const BRANCH_COPY_OPTIONS: &[&str] = &["-c", "-C", "--copy", "--force-copy"];
const BRANCH_DELETE_OPTIONS: &[&str] = &["-d", "-D", "--delete"];
const SHELLS: &[&str] = &["sh", "bash", "dash", "zsh", "ksh"];

#[derive(Clone, Debug, PartialEq, Eq)]
enum Lexeme {
    Word(String),
    Break,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ParseError {
    UnterminatedQuote,
    DanglingEscape,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Lexer {
    lexemes: Vec<Lexeme>,
    token: String,
    quote: Option<char>,
    active: bool,
    comment: bool,
    escaped: bool,
}

/// Tokenizes the supported shell syntax into words and command separators.
fn lex(command: &str) -> Result<Vec<Lexeme>, ParseError> {
    let mut state = command.chars().fold(Lexer::default(), step);
    if state.escaped {
        return Err(ParseError::DanglingEscape);
    }
    if state.quote.is_some() {
        return Err(ParseError::UnterminatedQuote);
    }
    state = flush_word(state);
    Ok(state.lexemes)
}

/// Advances the shell-lite tokenizer by one character.
fn step(mut state: Lexer, ch: char) -> Lexer {
    if state.comment {
        if ch == '\n' {
            state.comment = false;
            state = flush_word(state);
            state.lexemes.push(Lexeme::Break);
        }
        return state;
    }
    if state.escaped {
        state.token.push(ch);
        state.active = true;
        state.escaped = false;
        return state;
    }
    if let Some(quote) = state.quote {
        if ch == quote {
            state.quote = None;
        } else if ch == '\\' && quote == '"' {
            state.escaped = true;
        } else {
            state.token.push(ch);
        }
        state.active = true;
        return state;
    }
    match ch {
        '\'' | '"' => {
            state.quote = Some(ch);
            state.active = true;
        }
        '\\' => state.escaped = true,
        '#' if !state.active => state.comment = true,
        ' ' | '\t' | '\r' => state = flush_word(state),
        ';' | '&' | '|' | '(' | ')' | '\n' => {
            state = flush_word(state);
            state.lexemes.push(Lexeme::Break);
        }
        _ => {
            state.token.push(ch);
            state.active = true;
        }
    }
    state
}

/// Emits an active token without emitting empty words.
fn flush_word(mut state: Lexer) -> Lexer {
    if state.active {
        state
            .lexemes
            .push(Lexeme::Word(std::mem::take(&mut state.token)));
        state.active = false;
    }
    state
}

/// Splits lexer output on separators and drops empty command segments.
fn segments(command: &str) -> Result<Vec<Vec<String>>, ParseError> {
    let lexemes = lex(command)?;
    let split = lexemes
        .into_iter()
        .fold(vec![Vec::new()], |mut parts, lexeme| {
            match lexeme {
                Lexeme::Word(word) => parts.last_mut().expect("one segment exists").push(word),
                Lexeme::Break => parts.push(Vec::new()),
            }
            parts
        });
    Ok(split.into_iter().filter(|part| !part.is_empty()).collect())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reason {
    Switch,
    Checkout,
    Worktree,
    BranchCopy,
    BranchMutation,
    AmbiguousBranch,
}

impl Reason {
    fn message(self) -> &'static str {
        match self {
            Self::Switch => "git switch branch creation",
            Self::Checkout => "git checkout branch creation",
            Self::Worktree => "git worktree add",
            Self::BranchCopy => "git branch creation/copy",
            Self::BranchMutation => "git branch creation or mutation",
            Self::AmbiguousBranch => "mutating or ambiguous git branch operation",
        }
    }
}

/// Skips environment assignments and supported command wrappers.
pub(crate) fn skip_prefix(tokens: &[String]) -> usize {
    let assignment_count = tokens.iter().take_while(|token| assignment(token)).count();
    assignment_count + skip_wrappers(&tokens[assignment_count..])
}

fn skip_wrappers(tokens: &[String]) -> usize {
    let Some((wrapper, rest)) = tokens.split_first() else {
        return 0;
    };
    if !WRAPPERS.contains(&basename(wrapper)) {
        return 0;
    }
    let option_count = skip_wrapper_options(rest);
    let after_options = &rest[option_count..];
    let assignment_count = after_options
        .iter()
        .take_while(|token| assignment(token))
        .count();
    1 + option_count + assignment_count + skip_wrappers(&after_options[assignment_count..])
}

fn skip_wrapper_options(tokens: &[String]) -> usize {
    let Some((option, rest)) = tokens.split_first() else {
        return 0;
    };
    if !option.starts_with('-') {
        return 0;
    }
    let value_count =
        usize::from(WRAPPER_VALUE_OPTIONS.contains(&option.as_str()) && !rest.is_empty());
    1 + value_count + skip_wrapper_options(&rest[value_count..])
}

pub(crate) fn basename(word: &str) -> &str {
    Path::new(word)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(word)
}

/// Returns the command string passed to a supported shell's `-c` option.
fn shell_dash_c_payload(tokens: &[String], index: usize) -> Option<&str> {
    tokens[index + 1..]
        .iter()
        .position(|argument| argument == "-c")
        .and_then(|position| tokens.get(index + position + 2))
        .map(String::as_str)
}

/// Finds the Git subcommand after global Git options.
pub(crate) fn git_subcommand(args: &[String]) -> Option<(&str, &[String])> {
    let (argument, tail) = args.split_first()?;
    let value = argument.as_str();
    if value == "--" {
        let (subcommand, rest) = tail.split_first()?;
        return Some((subcommand, rest));
    }
    if GIT_VALUE_OPTIONS.contains(&value) {
        return git_subcommand(tail.get(1..)?);
    }
    if GIT_EQUALS_OPTIONS
        .iter()
        .any(|option| value.starts_with(&format!("{option}=")))
        || value.starts_with('-')
    {
        return git_subcommand(tail);
    }
    Some((value, tail))
}

/// Classifies branch-creating or mutating Git commands.
fn classify_git(subcommand: &str, rest: &[String]) -> Option<Reason> {
    match subcommand {
        "switch"
            if rest.iter().any(|arg| {
                ["-c", "-C", "--create", "--force-create", "--orphan"].contains(&arg.as_str())
                    || arg.starts_with("-c")
                    || arg.starts_with("-C")
                    || arg.starts_with("--create=")
                    || arg.starts_with("--force-create=")
            }) =>
        {
            Some(Reason::Switch)
        }
        "checkout"
            if rest.iter().any(|arg| {
                ["-b", "-B", "--orphan"].contains(&arg.as_str())
                    || arg.starts_with("-b")
                    || arg.starts_with("-B")
            }) =>
        {
            Some(Reason::Checkout)
        }
        "worktree" if rest.first().is_some_and(|arg| arg == "add") => Some(Reason::Worktree),
        "branch" => classify_branch(rest),
        _ => None,
    }
}

fn classify_branch(rest: &[String]) -> Option<Reason> {
    let flags: Vec<&str> = rest
        .iter()
        .filter(|argument| argument.starts_with('-'))
        .map(String::as_str)
        .collect();
    let copies = flags.iter().any(|flag| {
        BRANCH_COPY_OPTIONS.contains(flag) || flag.starts_with("-c") || flag.starts_with("-C")
    });
    let deletes = flags
        .iter()
        .any(|flag| BRANCH_DELETE_OPTIONS.contains(flag));
    let readonly = flags.iter().any(|flag| BRANCH_READ_OPTIONS.contains(flag));
    if deletes && !copies {
        return None;
    }
    if copies {
        return Some(Reason::BranchCopy);
    }
    if rest.is_empty() || rest.iter().all(|arg| arg.starts_with('-') || arg == "HEAD") {
        return None;
    }
    if !readonly {
        return Some(Reason::BranchMutation);
    }
    flags
        .iter()
        .any(|flag| !BRANCH_READ_OPTIONS.contains(flag))
        .then_some(Reason::AmbiguousBranch)
}

/// Inspects a command recursively through shell `-c` payloads, up to depth three.
fn inspect(tokens: &[String], depth: usize) -> Result<Option<Reason>, ParseError> {
    if depth > 3 {
        return Ok(None);
    }
    let index = skip_prefix(tokens);
    let Some(executable) = tokens.get(index) else {
        return Ok(None);
    };
    let exe = basename(executable).to_ascii_lowercase();
    if SHELLS.contains(&exe.as_str()) {
        return shell_dash_c_payload(tokens, index)
            .map(segments)
            .transpose()?
            .unwrap_or_default()
            .iter()
            .try_fold(None, |found, part| {
                found.map_or_else(|| inspect(part, depth + 1), |reason| Ok(Some(reason)))
            });
    }
    if exe != "git" && exe != "git.exe" {
        return Ok(None);
    }
    Ok(git_subcommand(&tokens[index + 1..]).and_then(|(sub, rest)| classify_git(sub, rest)))
}

fn assignment(value: &str) -> bool {
    let Some((name, _)) = value.split_once('=') else {
        return false;
    };
    !name.is_empty()
        && name.chars().enumerate().all(|(index, character)| {
            character == '_'
                || character.is_ascii_alphanumeric() && (index > 0 || !character.is_ascii_digit())
        })
}

#[derive(Debug, PartialEq, Eq)]
enum Decision {
    Allow,
    Block(String),
}

/// Splits a command into simple command segments; `None` when it cannot be parsed.
pub(crate) fn command_segments(command: &str) -> Option<Vec<Vec<String>>> {
    segments(command).ok()
}

/// Decides whether a terminal command violates the branch-creation policy.
fn decide(payload: &Value) -> Decision {
    let profile = payload.get("profile");
    if (profile.is_some() && profile.and_then(Value::as_str) != Some("default"))
        || payload.get("tool_name").and_then(Value::as_str) != Some("terminal")
    {
        return Decision::Allow;
    }
    let input = payload.get("tool_input").or_else(|| payload.get("args"));
    let Some(command) = input
        .and_then(|value| value.get("command"))
        .and_then(Value::as_str)
    else {
        return Decision::Block(INPUT_FAILURE.to_owned());
    };
    match segments(command).and_then(|parts| {
        parts.iter().try_fold(None, |found, part| {
            found.map_or_else(|| inspect(part, 0), |reason| Ok(Some(reason)))
        })
    }) {
        Ok(Some(reason)) => Decision::Block(format!("{MESSAGE} Detected: {}.", reason.message())),
        Ok(None) => Decision::Allow,
        Err(ParseError::UnterminatedQuote | ParseError::DanglingEscape) => {
            Decision::Block(PARSE_FAILURE.to_owned())
        }
    }
}

/// Prints the policy decision using the hook's stable JSON protocol.
pub fn run(payload: &Value) {
    match decide(payload) {
        Decision::Allow => println!("{{}}"),
        Decision::Block(message) => println!("{}", json!({"action":"block","message":message})),
    }
}
