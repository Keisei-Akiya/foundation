use serde_json::Value;

pub type Pair = (String, String);

pub fn parse_manifest(text: &str) -> Result<Vec<Pair>, String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| match line.split_once('=') {
            Some((env, key)) if !env.trim().is_empty() && !key.trim().is_empty() => {
                Ok((env.trim().to_string(), key.trim().to_string()))
            }
            _ => Err(format!("invalid manifest line: {line}")),
        })
        .collect()
}

pub fn resolve(manifest: &[Pair], bws_json: &str) -> Result<Vec<Pair>, String> {
    let parsed: Value =
        serde_json::from_str(bws_json).map_err(|_| "bws output is not valid JSON".to_string())?;
    let secrets = parsed
        .as_array()
        .ok_or_else(|| "bws output is not a JSON array".to_string())?;
    manifest
        .iter()
        .map(|(env, key)| {
            let mut matches = secrets
                .iter()
                .filter(|s| s.get("key").and_then(Value::as_str) == Some(key));
            match (matches.next(), matches.next()) {
                (Some(_), Some(_)) => Err(format!("duplicate secret in bws: {key}")),
                (Some(s), None) => s
                    .get("value")
                    .and_then(Value::as_str)
                    .map(|value| (env.clone(), value.to_string()))
                    .ok_or_else(|| format!("secret has no value in bws: {key}")),
                _ => Err(format!("secret not found in bws: {key}")),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_manifest_skipping_comments_and_blanks() {
        let got = parse_manifest("# c\n\nSAKURA_AI_API_KEY = SAKURA_AI_API_KEY\nA=b\n").unwrap();
        assert_eq!(
            got,
            vec![
                ("SAKURA_AI_API_KEY".into(), "SAKURA_AI_API_KEY".into()),
                ("A".into(), "b".into())
            ]
        );
    }

    #[test]
    fn rejects_malformed_manifest_line() {
        assert!(parse_manifest("novalue\n").is_err());
        assert!(parse_manifest("=x\n").is_err());
    }

    #[test]
    fn resolves_by_key() {
        let m = vec![("ENV_A".to_string(), "key-a".to_string())];
        let json = r#"[{"key":"other","value":"x"},{"key":"key-a","value":"v1"}]"#;
        assert_eq!(
            resolve(&m, json).unwrap(),
            vec![("ENV_A".into(), "v1".into())]
        );
    }

    #[test]
    fn duplicate_key_errors() {
        let m = vec![("E".to_string(), "k".to_string())];
        let json = r#"[{"key":"k","value":"a"},{"key":"k","value":"b"}]"#;
        assert!(resolve(&m, json).unwrap_err().contains("duplicate"));
    }

    #[test]
    fn missing_secret_errors_without_leaking_values() {
        let m = vec![("E".to_string(), "nope".to_string())];
        let err = resolve(&m, r#"[{"key":"k","value":"SECRETVALUE"}]"#).unwrap_err();
        assert!(err.contains("nope") && !err.contains("SECRETVALUE"));
    }
}
