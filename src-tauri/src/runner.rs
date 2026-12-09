use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::thread;

use portable_pty::CommandBuilder;

use crate::choice;
use crate::config::Run;

#[cfg(windows)]
const ENTER: &str = "\r";
#[cfg(not(windows))]
const ENTER: &str = "\n";

/// Default shell in the run's working folder with its env applied. The command is typed in with `input_line`.
pub fn shell_command(run: &Run, base: &Path) -> Result<CommandBuilder, String> {
    if run.command.trim().is_empty() {
        return Err("command is empty".into());
    }
    let mut cmd = CommandBuilder::new_default_prog();
    cmd.cwd(working_dir(run, base)?);
    for (key, value) in &run.env {
        cmd.env(key, value);
    }
    Ok(cmd)
}

/// The command followed by Enter, ready to write into the shell.
pub fn input_line(run: &Run) -> String {
    format!("{}{}", run.command, ENTER)
}

/// Starts the command through the system shell with no terminal. Does not wait for it to finish.
pub fn spawn_background(run: &Run, base: &Path) -> Result<(), String> {
    if run.command.trim().is_empty() {
        return Err("command is empty".into());
    }
    let mut child = choice::shell(&run.command)
        .current_dir(working_dir(run, base)?)
        .envs(&run.env)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    // Reaps the child when it exits so it does not linger as a zombie.
    thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

fn working_dir(run: &Run, base: &Path) -> Result<PathBuf, String> {
    let cwd = match &run.cwd {
        Some(dir) => base.join(dir),
        None => base.to_path_buf(),
    };
    if !cwd.is_dir() {
        return Err(format!("working folder not found: {}", cwd.display()));
    }
    Ok(cwd)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    use super::*;
    use crate::config::OnClose;

    fn run(command: &str, cwd: Option<&str>) -> Run {
        Run {
            command: command.into(),
            name: None,
            cwd: cwd.map(String::from),
            env: BTreeMap::new(),
            target: None,
            on_close: OnClose::Kill,
            background: false,
        }
    }

    #[test]
    fn relative_cwd_resolves_from_base() {
        let base = Path::new(env!("CARGO_MANIFEST_DIR"));
        let cmd = shell_command(&run("echo hi", Some("src")), base).unwrap();
        assert_eq!(cmd.get_cwd().map(PathBuf::from), Some(base.join("src")));
    }

    #[test]
    fn missing_folder_is_an_error() {
        let base = Path::new(env!("CARGO_MANIFEST_DIR"));
        assert!(shell_command(&run("echo hi", Some("no_such_folder")), base).is_err());
    }

    #[test]
    fn empty_command_is_an_error() {
        let base = Path::new(env!("CARGO_MANIFEST_DIR"));
        assert!(shell_command(&run("   ", None), base).is_err());
    }

    #[test]
    fn input_line_ends_with_enter() {
        assert_eq!(input_line(&run("dir", None)), format!("dir{ENTER}"));
    }
}
