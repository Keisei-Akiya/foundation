use serde_json::{json, Value};
use std::path::Path;

const MESSAGE: &str = "Direct Git branch/worktree creation is disallowed by the default Hermes policy. Use `wt switch --create <branch> --no-cd` instead. No branch naming or base rule is implied.";

fn segments(command: &str) -> Result<Vec<Vec<String>>, ()> {
    let mut result = Vec::new();
    let mut current = Vec::new();
    let mut token = String::new();
    let mut quote = None;
    let mut chars = command.chars().peekable();
    let mut active = false;
    while let Some(ch) = chars.next() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            } else if ch == '\\' && q == '"' {
                token.push(chars.next().ok_or(())?);
            } else {
                token.push(ch);
            }
            active = true;
            continue;
        }
        match ch {
            '\'' | '"' => {
                quote = Some(ch);
                active = true;
            }
            '\\' => {
                token.push(chars.next().ok_or(())?);
                active = true;
            }
            '#' if !active => {
                while chars.peek().is_some_and(|c| *c != '\n') {
                    chars.next();
                }
            }
            ' ' | '\t' | '\r' => {
                if active {
                    current.push(std::mem::take(&mut token));
                    active = false;
                }
            }
            ';' | '&' | '|' | '(' | ')' | '\n' => {
                if active {
                    current.push(std::mem::take(&mut token));
                    active = false;
                }
                if !current.is_empty() {
                    result.push(std::mem::take(&mut current));
                }
            }
            _ => {
                token.push(ch);
                active = true;
            }
        }
    }
    if quote.is_some() {
        return Err(());
    }
    if active {
        current.push(token);
    }
    if !current.is_empty() {
        result.push(current);
    }
    Ok(result)
}

fn inspect(tokens: &[String], depth: usize) -> Result<Option<&'static str>, ()> {
    if depth > 3 {
        return Ok(None);
    }
    let mut i = 0;
    while tokens.get(i).is_some_and(|s| assignment(s)) {
        i += 1;
    }
    while let Some(w) = tokens.get(i) {
        let name = Path::new(w)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(w);
        if !["env", "command", "builtin", "sudo", "doas", "nohup"].contains(&name) {
            break;
        }
        i += 1;
        while let Some(opt) = tokens.get(i).filter(|s| s.starts_with('-')) {
            i += 1;
            if ["-u", "--user", "-g", "--group", "-C", "--chdir"].contains(&opt.as_str())
                && i < tokens.len()
            {
                i += 1;
            }
        }
        while tokens.get(i).is_some_and(|s| assignment(s)) {
            i += 1;
        }
    }
    if i >= tokens.len() {
        return Ok(None);
    }
    let exe = Path::new(&tokens[i])
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(&tokens[i])
        .to_ascii_lowercase();
    if ["sh", "bash", "dash", "zsh", "ksh"].contains(&exe.as_str()) {
        if let Some(pos) = tokens[i + 1..].iter().position(|s| s == "-c") {
            if let Some(command) = tokens.get(i + 1 + pos + 1) {
                for part in segments(command)? {
                    if let Some(reason) = inspect(&part, depth + 1)? {
                        return Ok(Some(reason));
                    }
                }
            }
        }
        return Ok(None);
    }
    if exe != "git" && exe != "git.exe" {
        return Ok(None);
    }
    let args = &tokens[i + 1..];
    let mut j = 0;
    while j < args.len() {
        let a = args[j].as_str();
        if a == "--" {
            j += 1;
            break;
        }
        if [
            "-C",
            "-c",
            "--git-dir",
            "--work-tree",
            "--namespace",
            "--config-env",
            "--exec-path",
        ]
        .contains(&a)
        {
            j += 2;
            continue;
        }
        if [
            "--git-dir",
            "--work-tree",
            "--namespace",
            "--config-env",
            "--exec-path",
        ]
        .iter()
        .any(|x| a.starts_with(&format!("{x}=")))
        {
            j += 1;
            continue;
        }
        if a.starts_with('-') {
            j += 1;
            continue;
        }
        break;
    }
    let Some(sub) = args.get(j).map(String::as_str) else {
        return Ok(None);
    };
    let rest = &args[j + 1..];
    if sub == "switch"
        && rest.iter().any(|x| {
            ["-c", "-C", "--create", "--force-create", "--orphan"].contains(&x.as_str())
                || x.starts_with("-c")
                || x.starts_with("-C")
                || x.starts_with("--create=")
                || x.starts_with("--force-create=")
        })
    {
        return Ok(Some("git switch branch creation"));
    }
    if sub == "checkout"
        && rest.iter().any(|x| {
            ["-b", "-B", "--orphan"].contains(&x.as_str())
                || x.starts_with("-b")
                || x.starts_with("-B")
        })
    {
        return Ok(Some("git checkout branch creation"));
    }
    if sub == "worktree" && rest.first().is_some_and(|x| x == "add") {
        return Ok(Some("git worktree add"));
    }
    if sub == "branch" {
        let flags: Vec<&str> = rest
            .iter()
            .filter(|x| x.starts_with('-'))
            .map(String::as_str)
            .collect();
        let reads = [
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
        let copies = flags.iter().any(|x| {
            ["-c", "-C", "--copy", "--force-copy"].contains(x)
                || x.starts_with("-c")
                || x.starts_with("-C")
        });
        let deletes = flags.iter().any(|x| ["-d", "-D", "--delete"].contains(x));
        let readonly = flags.iter().any(|x| reads.contains(x));
        if deletes && !copies {
            return Ok(None);
        }
        if copies {
            return Ok(Some("git branch creation/copy"));
        }
        if rest.is_empty() || rest.iter().all(|x| x.starts_with('-') || x == "HEAD") {
            return Ok(None);
        }
        if !readonly {
            return Ok(Some("git branch creation or mutation"));
        }
        if flags.iter().any(|x| !reads.contains(x)) {
            return Ok(Some("mutating or ambiguous git branch operation"));
        }
    }
    Ok(None)
}
fn assignment(s: &str) -> bool {
    let Some((name, _)) = s.split_once('=') else {
        return false;
    };
    !name.is_empty()
        && name
            .chars()
            .enumerate()
            .all(|(i, c)| c == '_' || c.is_ascii_alphanumeric() && (i > 0 || !c.is_ascii_digit()))
}
fn block(message: String) {
    println!("{}", json!({"action":"block","message":message}));
}
pub fn run(payload: &Value) {
    let profile = payload.get("profile");
    if (profile.is_some() && profile.and_then(Value::as_str) != Some("default"))
        || payload.get("tool_name").and_then(Value::as_str) != Some("terminal")
    {
        println!("{{}}");
        return;
    }
    let input = payload.get("tool_input").or_else(|| payload.get("args"));
    let Some(command) = input.and_then(|v| v.get("command")).and_then(Value::as_str) else {
        block("Git branch policy hook could not parse its input.".into());
        return;
    };
    let outcome = segments(command).and_then(|parts| {
        for p in parts {
            if let Some(reason) = inspect(&p, 0)? {
                return Ok(Some(reason));
            }
        }
        Ok(None)
    });
    match outcome {
        Ok(Some(reason)) => block(format!("{MESSAGE} Detected: {reason}.")),
        Ok(None) => println!("{{}}"),
        Err(()) => block("Git branch policy hook failed while parsing the terminal command; blocked fail-closed.".into()),
    }
}
