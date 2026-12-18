use std::fs;
use std::path::Path;
use std::str::FromStr;

use crate::error::HardwareError;

pub fn read_trimmed(path: impl AsRef<Path>) -> Result<String, HardwareError> {
    let path = path.as_ref();
    let content =
        fs::read_to_string(path).map_err(|err| HardwareError::from_io(path.to_path_buf(), err))?;
    Ok(content.trim().to_string())
}

pub fn read_parsed<T: FromStr>(path: impl AsRef<Path>) -> Result<T, HardwareError> {
    let path = path.as_ref();
    let raw = read_trimmed(path)?;
    raw.parse::<T>().map_err(|_| HardwareError::Parse {
        path: path.to_path_buf(),
        value: raw,
    })
}

pub fn write_value(path: impl AsRef<Path>, value: &str) -> Result<(), HardwareError> {
    let path = path.as_ref();
    fs::write(path, value).map_err(|err| HardwareError::from_io(path.to_path_buf(), err))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_returns_not_found() {
        let result = read_trimmed("/sys/definitely_does_not_exist_tuf_controls");
        assert!(matches!(result, Err(HardwareError::NotFound(_))));
    }

    #[test]
    fn reads_and_parses_number() {
        let path = std::env::temp_dir().join("tuf_controls_test_valid.txt");
        fs::write(&path, "80\n").unwrap();

        let result = read_parsed::<u8>(&path);
        let _ = fs::remove_file(&path);

        assert_eq!(result.unwrap(), 80);
    }

    #[test]
    fn invalid_number_returns_parse_error() {
        let path = std::env::temp_dir().join("tuf_controls_test_invalid.txt");
        fs::write(&path, "not_a_number\n").unwrap();

        let result = read_parsed::<u8>(&path);
        let _ = fs::remove_file(&path);

        assert!(matches!(result, Err(HardwareError::Parse { .. })));
    }

    #[test]
    fn writes_and_reads_back_value() {
        let path = std::env::temp_dir().join("tuf_controls_test_write.txt");

        write_value(&path, "80").unwrap();
        let read_back = read_parsed::<u8>(&path);
        let _ = fs::remove_file(&path);

        assert_eq!(read_back.unwrap(), 80);
    }
}
