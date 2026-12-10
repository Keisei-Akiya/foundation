use std::path::PathBuf;
use std::process::Command;

/// 指定ディレクトリで `git` を実行する。
pub struct Git {
    pub dir: PathBuf,
}

impl Git {
    pub fn run(&self, args: &[&str]) -> Result<String, String> {
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.dir)
            .args(args)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_EDITOR", "true")
            .env("LC_ALL", "C")
            .output()
            .map_err(|error| format!("git {}: {error}", args.join(" ")))?;
        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned());
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = if stderr.trim().is_empty() {
            stdout
        } else {
            stderr
        };
        Err(format!("git {}: {}", args.join(" "), detail.trim()))
    }

    pub fn ok(&self, args: &[&str]) -> bool {
        self.run(args).is_ok()
    }
}
