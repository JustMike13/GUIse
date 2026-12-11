use std::path::Path;
use std::time::Duration;

use crate::choice::run_shell;

const READ_TIMEOUT: Duration = Duration::from_secs(5);
const WRITE_TIMEOUT: Duration = Duration::from_secs(15);

// Runs a `get` command in `base` and returns its trimmed stdout.
pub fn read(base: &Path, command: &str) -> Result<String, String> {
    match run_shell(command, base, READ_TIMEOUT) {
        Some((Some(0), stdout)) => Ok(stdout.trim().to_string()),
        Some((code, _)) => Err(format!("get failed (exit code {})", describe(code))),
        None => Err("get did not start or timed out".into()),
    }
}

// Runs a `set` command in `base` with the value appended as one quoted argument.
pub fn write(base: &Path, command: &str, value: &str) -> Result<(), String> {
    let full = set_command(command, value)?;
    match run_shell(&full, base, WRITE_TIMEOUT) {
        Some((Some(0), _)) => Ok(()),
        Some((code, _)) => Err(format!("set failed (exit code {})", describe(code))),
        None => Err("set did not start or timed out".into()),
    }
}

// cmd expands %NAME% even inside quotes, so quotes, percent signs and line breaks are refused.
fn set_command(command: &str, value: &str) -> Result<String, String> {
    if value.contains(['"', '%', '\n', '\r']) {
        return Err("value must not contain quotes, % or line breaks".into());
    }
    // A trailing backslash would escape the closing quote for the receiving program.
    if value.ends_with('\\') {
        return Err("value must not end with a backslash".into());
    }
    Ok(format!("{command} \"{value}\""))
}

fn describe(code: Option<i32>) -> String {
    code.map_or_else(|| "none".into(), |code| code.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR"))
    }

    #[test]
    fn value_is_appended_quoted() {
        assert_eq!(set_command("theme set", "dark").unwrap(), "theme set \"dark\"");
    }

    #[test]
    fn unsafe_values_are_refused() {
        assert!(set_command("x", "a\"b").is_err());
        assert!(set_command("x", "%PATH%").is_err());
        assert!(set_command("x", "a\nb").is_err());
        assert!(set_command("x", "C:\\dir\\").is_err());
    }

    #[test]
    fn read_returns_trimmed_output() {
        assert_eq!(read(base(), "echo  ready ").unwrap(), "ready");
    }

    #[test]
    fn failing_read_is_an_error() {
        assert!(read(base(), "exit 3").is_err());
    }
}
