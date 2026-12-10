use super::schemes::Target;
use std::time::Duration;

const MS_TOKEN_RESOURCE: &str = "https://cognitiveservices.azure.com";

pub fn send(t: &Target, timeout: u64) -> Result<String, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(timeout)))
        .build()
        .into();
    let body = serde_json::to_string(&t.body).map_err(|e| e.to_string())?;
    let mut resp = agent
        .post(&t.url)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .header(t.auth_header.0, &t.auth_header.1)
        .send(body)
        // 接続エラー文言に認証情報は含まれないが、念のため URL もヘッダも出さない。
        .map_err(|e| format!("request failed: {}", scrub(&e.to_string(), t)))?;
    let status = resp.status().as_u16();
    let text = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("cannot read response: {e}"))?;
    if (200..300).contains(&status) {
        Ok(text)
    } else {
        Err(format!("HTTP {status}: {}", scrub(&text, t)))
    }
}

fn scrub(text: &str, t: &Target) -> String {
    let secret = t.auth_header.1.trim_start_matches("Bearer ");
    if secret.is_empty() {
        text.to_string()
    } else {
        text.replace(secret, "[REDACTED]")
    }
}

/// `az` でトークンを取る（トークンは約1時間で切れる）。
pub fn az_entra_token() -> Result<String, String> {
    let out = std::process::Command::new("az")
        .args([
            "account",
            "get-access-token",
            "--resource",
            MS_TOKEN_RESOURCE,
            "--query",
            "accessToken",
            "-o",
            "tsv",
        ])
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("AZURE_ENTRA_TOKEN is not set and az could not run: {e}"))?;
    let token = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if !out.status.success() || token.is_empty() {
        return Err(
            "AZURE_ENTRA_TOKEN is not set and `az account get-access-token` failed (az login?)"
                .into(),
        );
    }
    Ok(token)
}
