use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::config::Condition;

pub const TIMEOUT: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(20);

// Evaluates every `when` in parallel and returns the first option that holds. The last option is the fallback.
pub fn choose(base: &Path, conditions: &[Option<Condition>]) -> usize {
    let verdicts: Vec<bool> = thread::scope(|scope| {
        let handles: Vec<_> = conditions
            .iter()
            .map(|when| scope.spawn(move || when.as_ref().is_some_and(|w| holds(w, base, TIMEOUT))))
            .collect();
        handles.into_iter().map(|handle| handle.join().unwrap_or(false)).collect()
    });
    verdicts
        .iter()
        .position(|&ok| ok)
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
pub fn run_shell(command: &str, base: &Path, timeout: Duration) -> Option<(Option<i32>, String)> {
    let mut child = shell(command)
        .current_dir(base)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout.read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    });

    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return reader.join().ok().map(|text| (status.code(), text)),
            Ok(None) => {}
            Err(_) => return None,
        }
        if started.elapsed() >= timeout {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        thread::sleep(POLL);
    }
}

#[cfg(windows)]
pub fn shell(command: &str) -> Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut cmd = Command::new("cmd");
    cmd.raw_arg(format!("/C {command}")).creation_flags(CREATE_NO_WINDOW);
    cmd
}

#[cfg(not(windows))]
pub fn shell(command: &str) -> Command {
    let mut cmd = Command::new("sh");
    cmd.arg("-c").arg(command);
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

    #[test]
    fn slow_command_times_out() {
        #[cfg(windows)]
        let slow = "ping -n 10 127.0.0.1";
        #[cfg(not(windows))]
        let slow = "sleep 10";
        assert!(run_shell(slow, base(), Duration::from_millis(200)).is_none());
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
