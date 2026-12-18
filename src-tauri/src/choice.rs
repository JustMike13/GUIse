use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::config::Condition;

pub const TIMEOUT: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(20);

// Checks `when` conditions in order and stops at the first option that holds, so later commands never run. The last option is the fallback.
pub fn choose(base: &Path, conditions: &[Option<Condition>]) -> usize {
    conditions
        .iter()
        .position(|when| when.as_ref().is_some_and(|w| holds(w, base, TIMEOUT)))
        .unwrap_or(conditions.len().saturating_sub(1))
}

// True when the command finishes in time and its result matches `when`.
pub fn holds(when: &Condition, base: &Path, timeout: Duration) -> bool {
    run_shell(&when.command, base, timeout).is_some_and(|(code, stdout)| matches(when, code, &stdout))
}

// Checks the one matcher set in `when` against the exit code and the trimmed stdout.
pub fn matches(when: &Condition, exit_code: Option<i32>, stdout: &str) -> bool {
    let out = stdout.trim();
    if let Some(expected) = when.exit_code {
        exit_code == Some(expected)
    } else if let Some(expected) = &when.stdout_equals {
        out == expected.trim()
    } else if let Some(needle) = &when.stdout_contains {
        out.contains(needle.as_str())
    } else {
        false
    }
}

// Runs `command` through the system shell in `base`. None if it cannot start or runs past `timeout`.
// After the shell exits, output is taken at the timeout at the latest, so a background child holding the pipe cannot block the call.
pub fn run_shell(command: &str, base: &Path, timeout: Duration) -> Option<(Option<i32>, String)> {
    let mut child = shell(command)
        .current_dir(base)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let output = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&output);
    let (done_tx, done_rx) = mpsc::channel::<()>();
    thread::spawn(move || {
        let mut chunk = [0u8; 4096];
        loop {
            match stdout.read(&mut chunk) {
                Ok(0) | Err(_) => break,
                Ok(n) => sink.lock().unwrap_or_else(PoisonError::into_inner).extend_from_slice(&chunk[..n]),
            }
        }
        let _ = done_tx.send(());
    });

    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let _ = done_rx.recv_timeout(timeout.saturating_sub(started.elapsed()));
                let bytes = output.lock().unwrap_or_else(PoisonError::into_inner).clone();
                return Some((status.code(), String::from_utf8_lossy(&bytes).into_owned()));
            }
            Ok(None) => {}
            Err(_) => return None,
        }
        if started.elapsed() >= timeout {
            kill_tree(&mut child);
            return None;
        }
        thread::sleep(POLL);
    }
}

// Ends the shell and every process it started, so no grandchild keeps the output pipe open.
fn kill_tree(child: &mut Child) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &child.id().to_string()])
            .creation_flags(CREATE_NO_WINDOW)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(not(windows))]
    {
        // The shell leads its own process group (see shell), so a negative pid reaches its children.
        let _ = Command::new("kill").args(["-KILL", "--", &format!("-{}", child.id())]).status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(windows)]
pub fn shell(command: &str) -> Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut cmd = Command::new("cmd");
    // /S keeps a quoted program path intact under cmd's quote stripping.
    cmd.raw_arg(format!("/S /C \"{command}\"")).creation_flags(CREATE_NO_WINDOW);
    cmd
}

#[cfg(not(windows))]
pub fn shell(command: &str) -> Command {
    use std::os::unix::process::CommandExt;
    let mut cmd = Command::new("sh");
    // A group of its own lets a timeout kill the whole tree (see kill_tree).
    cmd.arg("-c").arg(command).process_group(0);
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR"))
    }

    fn when(command: &str) -> Condition {
        Condition {
            command: command.into(),
            exit_code: None,
            stdout_equals: None,
            stdout_contains: None,
        }
    }

    #[test]
    fn exit_code_must_match() {
        let w = Condition { exit_code: Some(0), ..when("x") };
        assert!(matches(&w, Some(0), ""));
        assert!(!matches(&w, Some(1), ""));
        assert!(!matches(&w, None, ""));
    }

    #[test]
    fn stdout_is_trimmed_before_comparing() {
        let w = Condition { stdout_equals: Some("ready".into()), ..when("x") };
        assert!(matches(&w, Some(0), "ready\r\n"));
        assert!(!matches(&w, Some(0), "not ready"));
    }

    #[test]
    fn stdout_contains_finds_substring() {
        let w = Condition { stdout_contains: Some("err".into()), ..when("x") };
        assert!(matches(&w, Some(0), "an error here"));
        assert!(!matches(&w, Some(0), "all good"));
    }

    #[test]
    fn command_output_is_checked() {
        let w = Condition { stdout_equals: Some("ready".into()), ..when("echo ready") };
        assert!(holds(&w, base(), TIMEOUT));
    }

    #[cfg(windows)]
    #[test]
    fn quoted_program_path_runs() {
        let cmd_exe = std::env::var("ComSpec").unwrap_or_else(|_| r"C:\Windows\System32\cmd.exe".into());
        let command = format!("\"{cmd_exe}\" /C \"echo quoted_ok\"");
        let (code, stdout) = run_shell(&command, base(), TIMEOUT).unwrap();
        assert_eq!(code, Some(0));
        assert!(stdout.contains("quoted_ok"), "{stdout}");
    }

    #[test]
    fn slow_command_times_out() {
        #[cfg(windows)]
        let slow = "ping -n 10 127.0.0.1";
        #[cfg(not(windows))]
        let slow = "sleep 10";
        assert!(run_shell(slow, base(), Duration::from_millis(200)).is_none());
    }

    #[test]
    fn background_child_does_not_hang_the_call() {
        #[cfg(windows)]
        let command = "start /b ping -n 10 127.0.0.1 & echo done";
        #[cfg(not(windows))]
        let command = "sleep 10 & echo done";
        let started = Instant::now();
        let (code, stdout) = run_shell(command, base(), Duration::from_secs(2)).expect("shell exits");
        assert_eq!(code, Some(0));
        assert!(stdout.contains("done"), "{stdout}");
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn first_true_option_wins_else_fallback() {
        let no = Condition { stdout_equals: Some("nope".into()), ..when("echo ready") };
        let yes = Condition { stdout_equals: Some("ready".into()), ..when("echo ready") };
        assert_eq!(choose(base(), &[Some(no), Some(yes), None]), 1);

        let never = Condition { exit_code: Some(9), ..when("echo ready") };
        assert_eq!(choose(base(), &[Some(never), None]), 1);
    }
}
