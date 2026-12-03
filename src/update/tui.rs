use std::{
    fs,
    io::{Read, Write},
    path::Path,
};

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

pub(super) fn configure_tui_interface(home: &Path) -> Result<(), String> {
    let manual_home = if home.is_absolute() {
        home.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|error| format!("could not resolve Hermes home for manual command: {error}"))?
            .join(home)
    };
    let manual_command = format!(
        "HERMES_HOME={} hermes config set display.interface tui",
        shell_quote(&manual_home.to_string_lossy())
    );
    let mut tty = match fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/tty")
    {
        Ok(tty) => tty,
        Err(_) => {
            println!("Hermes TUI setup was skipped because no controlling terminal is available. Run this command to enable it:\n{manual_command}");
            return Ok(());
        }
    };
    loop {
        write!(tty, "Set Hermes display.interface to tui? [Y/n] ")
            .and_then(|()| tty.flush())
            .map_err(|error| format!("could not write Hermes TUI prompt: {error}"))?;
        let mut answer = Vec::new();
        let mut byte = [0_u8; 1];
        let mut received_newline = false;
        loop {
            match tty.read(&mut byte) {
                Ok(0) => break,
                Ok(_) if byte[0] == b'\n' => {
                    received_newline = true;
                    break;
                }
                Ok(_) if answer.len() < 4096 => answer.push(byte[0]),
                Ok(_) => {}
                Err(error) => {
                    return Err(format!("could not read Hermes TUI prompt: {error}"));
                }
            }
        }
        if !received_newline {
            writeln!(tty, "\nNo answer was received. Run this command to enable Hermes TUI:\n{manual_command}")
                .map_err(|error| format!("could not write Hermes TUI instructions: {error}"))?;
            return Ok(());
        }
        match answer.as_slice() {
            b"" | b"y" | b"Y" => {
                let status = std::process::Command::new("hermes")
                    .args(["config", "set", "display.interface", "tui"])
                    .env("HERMES_HOME", home)
                    .status()
                    .map_err(|error| {
                        format!("could not run Hermes config set display.interface tui: {error}")
                    })?;
                return if status.success() {
                    writeln!(tty, "Hermes display.interface is set to tui.").map_err(|error| {
                        format!("could not write Hermes TUI confirmation: {error}")
                    })?;
                    Ok(())
                } else {
                    Err(format!(
                        "Hermes config set display.interface tui failed with status {status}"
                    ))
                };
            }
            b"n" | b"N" => {
                writeln!(tty, "Hermes display.interface was left unchanged. Foundation TUI widgets require the Hermes TUI interface.")
                    .map_err(|error| format!("could not write Hermes TUI instructions: {error}"))?;
                return Ok(());
            }
            _ => writeln!(tty, "Please answer y or n.")
                .and_then(|()| tty.flush())
                .map_err(|error| format!("could not write Hermes TUI prompt: {error}"))?,
        }
    }
}
