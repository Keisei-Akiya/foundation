use std::process::{Command, Stdio};

pub fn spawn(program: &str, args: &[String]) {
    let _ = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}
