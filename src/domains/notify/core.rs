fn apple_quote(value: &str) -> String {
    value
        .replace('\\', "")
        .replace('"', "“")
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

fn powershell_quote(value: &str) -> String {
    value.replace('\'', "''")
}

/// Return executable and argv for tests and callers; never invokes the command.
pub fn command_for(os: &str, is_wsl: bool) -> Option<(String, Vec<String>)> {
    const TITLE: &str = "Claude Code";
    const BODY: &str = "Task completed"; // Never copy conversation text into notifications.
    match os {
        "macos" => Some((
            "osascript".into(),
            vec![
                "-e".into(),
                format!(
                    "display notification \"{}\" with title \"{}\"",
                    apple_quote(BODY),
                    apple_quote(TITLE)
                ),
            ],
        )),
        "linux" if is_wsl => Some((
            "powershell.exe".into(),
            vec![
                "-Command".into(),
                format!(
                    "Import-Module BurntToast; New-BurntToastNotification -Text '{}', '{}'",
                    powershell_quote(TITLE),
                    powershell_quote(BODY)
                ),
            ],
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::command_for;

    #[test]
    fn assembles_platform_commands_without_executing_them() {
        let (program, args) = command_for("macos", false).unwrap();
        assert_eq!(program, "osascript");
        assert!(args.join(" ").contains("Task completed"));
        let (program, args) = command_for("linux", true).unwrap();
        assert_eq!(program, "powershell.exe");
        assert!(args.join(" ").contains("BurntToast"));
        assert!(command_for("linux", false).is_none());
    }

    #[test]
    fn command_text_is_constant_and_does_not_include_user_content() {
        let (_, args) = command_for("macos", false).unwrap();
        assert!(!args.join(" ").contains("assistant_response"));
    }
}
