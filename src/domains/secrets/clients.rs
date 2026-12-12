use std::process::{Command, Stdio};

pub fn list_secrets(bws_bin: &str, token: &str) -> Result<String, String> {
    let output = Command::new(bws_bin)
        .args(["secret", "list", "--output", "json"])
        .env("BWS_ACCESS_TOKEN", token)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map_err(|e| format!("could not run {bws_bin}: {e}"))?;
    if !output.status.success() {
        return Err(format!("{bws_bin} exited with {}", output.status));
    }
    String::from_utf8(output.stdout).map_err(|_| "bws output is not UTF-8".to_string())
}
