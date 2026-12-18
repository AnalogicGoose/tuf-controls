use std::io;
use std::process::Command;

use crate::error::HardwareError;

pub fn reboot() -> Result<(), HardwareError> {
    try_commands(&[("systemctl", &["reboot"]), ("loginctl", &["reboot"])])
}

fn try_commands(candidates: &[(&str, &[&str])]) -> Result<(), HardwareError> {
    let mut tried = Vec::new();

    for &(program, args) in candidates {
        let cmd_str = format!("{program} {}", args.join(" "));
        tried.push(cmd_str.clone());

        match Command::new(program).args(args).output() {
            Ok(output) if output.status.success() => return Ok(()),
            Ok(output) => {
                let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
                let message = if stderr.is_empty() {
                    format!("exited with status {}", output.status)
                } else {
                    stderr
                };
                return Err(HardwareError::CommandFailed {
                    command: cmd_str,
                    message,
                });
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => continue,
            Err(err) => {
                return Err(HardwareError::CommandFailed {
                    command: cmd_str,
                    message: err.to_string(),
                });
            }
        }
    }

    Err(HardwareError::CommandFailed {
        command: tried.join(" / "),
        message: "no supported reboot command found on this system".to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falls_back_when_first_command_is_missing() {
        let result = try_commands(&[("definitely_missing_bin_1", &[]), ("true", &[])]);
        assert!(result.is_ok());
    }

    #[test]
    fn errors_when_no_candidate_exists() {
        let result = try_commands(&[
            ("definitely_missing_bin_1", &[]),
            ("definitely_missing_bin_2", &[]),
        ]);
        assert!(matches!(result, Err(HardwareError::CommandFailed { .. })));
    }
}
