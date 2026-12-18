use std::fmt;
use std::io;
use std::path::PathBuf;

#[derive(Debug)]
pub enum HardwareError {
    NotFound(PathBuf),
    PermissionDenied(PathBuf),
    InvalidInput(String),
    UnsafeOperation(String),
    Io { path: PathBuf, source: io::Error },
    Parse { path: PathBuf, value: String },
    CommandFailed { command: String, message: String },
}

impl HardwareError {
    pub fn from_io(path: PathBuf, source: io::Error) -> Self {
        match source.kind() {
            io::ErrorKind::NotFound => Self::NotFound(path),
            io::ErrorKind::PermissionDenied => Self::PermissionDenied(path),
            _ => Self::Io { path, source },
        }
    }
}

impl fmt::Display for HardwareError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(path) => {
                write!(f, "hardware path not found: {}", path.display())
            }
            Self::PermissionDenied(path) => write!(
                f,
                "permission denied accessing {} (check udev rules)",
                path.display()
            ),
            Self::Io { path, source } => write!(f, "I/O error on {}: {}", path.display(), source),
            Self::Parse { path, value } => {
                write!(f, "unexpected value '{}' in {}", value, path.display())
            }
            Self::InvalidInput(msg) => write!(f, "invalid input: {msg}"),
            Self::UnsafeOperation(msg) => write!(f, "unsafe operation blocked: {msg}"),
            Self::CommandFailed { command, message } => {
                write!(f, "command '{command}' failed: {message}")
            }
        }
    }
}

impl std::error::Error for HardwareError {}
