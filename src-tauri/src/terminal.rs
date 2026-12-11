use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::thread;

use portable_pty::{Child, ChildKiller, CommandBuilder, MasterPty, PtySize, native_pty_system};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::config::{OnClose, Run};
use crate::runner;

pub const OUTPUT_EVENT: &str = "terminal-output";
pub const EXIT_EVENT: &str = "terminal-exit";

#[derive(Clone, Serialize)]
pub struct OutputEvent {
    pub id: String,
    pub data: String,
}

#[derive(Clone, Serialize)]
pub struct ExitEvent {
    pub id: String,
    pub code: Option<u32>,
}

struct Session {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    on_close: OnClose,
    // False after a "keep" close: the process runs on, but no tab accepts input.
    attached: bool,
}

struct Pty {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    reader: Box<dyn Read + Send>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    child: Box<dyn Child + Send + Sync>,
}

#[derive(Default)]
pub struct Terminals {
    sessions: Mutex<HashMap<String, Session>>,
}

impl Terminals {
    pub fn open(
        &self,
        app: AppHandle,
        id: String,
        run: &Run,
        base: &Path,
        cols: u16,
        rows: u16,
    ) -> Result<(), String> {
        let mut sessions = lock(&self.sessions)?;
        if sessions.contains_key(&id) {
            return Err(format!("terminal '{id}' already exists"));
        }
        let cmd = runner::shell_command(run, base)?;
        let Pty {
            master,
            mut writer,
            reader,
            mut killer,
            child,
        } = spawn_pty(cmd, cols, rows)?;
        if let Err(e) = send(writer.as_mut(), &runner::input_line(run)) {
            let _ = killer.kill();
            return Err(e.to_string());
        }
        spawn_output_thread(app.clone(), id.clone(), reader);
        spawn_exit_thread(app, id.clone(), child);
        sessions.insert(
            id,
            Session {
                master,
                writer,
                killer,
                on_close: run.on_close,
                attached: true,
            },
        );
        Ok(())
    }

    pub fn write(&self, id: &str, data: &str) -> Result<(), String> {
        let mut sessions = lock(&self.sessions)?;
        let session = attached(&mut sessions, id)?;
        send(session.writer.as_mut(), data).map_err(|e| e.to_string())
    }

    pub fn resize(&self, id: &str, cols: u16, rows: u16) -> Result<(), String> {
        let mut sessions = lock(&self.sessions)?;
        let session = attached(&mut sessions, id)?;
        session
            .master
            .resize(pty_size(cols, rows))
            .map_err(|e| e.to_string())
    }

    /// Closes the tab. "kill" ends the process; "keep" leaves it running detached.
    pub fn close(&self, id: &str) -> Result<(), String> {
        let mut sessions = lock(&self.sessions)?;
        let policy = sessions
            .get(id)
            .ok_or_else(|| format!("no terminal '{id}'"))?
            .on_close;
        match policy {
            OnClose::Kill => {
                if let Some(mut session) = sessions.remove(id) {
                    let _ = session.killer.kill();
                }
            }
            OnClose::Keep => {
                if let Some(session) = sessions.get_mut(id) {
                    session.attached = false;
                }
            }
        }
        Ok(())
    }

    /// Ends the process regardless of its close policy.
    pub fn kill(&self, id: &str) -> Result<(), String> {
        let mut sessions = lock(&self.sessions)?;
        let mut session = sessions
            .remove(id)
            .ok_or_else(|| format!("no terminal '{id}'"))?;
        session.killer.kill().map_err(|e| e.to_string())
    }

    /// Drops a session whose process has exited, which closes its PTY.
    fn forget(&self, id: &str) {
        let _ = self.sessions.lock().ok().and_then(|mut sessions| sessions.remove(id));
    }
}

// Spawning the PTY can take a moment, so it runs off the main thread.
#[tauri::command]
pub async fn terminal_open(
    app: AppHandle,
    id: String,
    run: Run,
    base_dir: String,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let terminals = app.state::<Terminals>();
        terminals.open(app.clone(), id, &run, Path::new(&base_dir), cols, rows)
    })
    .await
    .unwrap_or_else(|e| Err(e.to_string()))
}

#[tauri::command]
pub fn terminal_write(terminals: State<Terminals>, id: String, data: String) -> Result<(), String> {
    terminals.write(&id, &data)
}

#[tauri::command]
pub fn terminal_resize(
    terminals: State<Terminals>,
    id: String,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    terminals.resize(&id, cols, rows)
}

#[tauri::command]
pub fn terminal_close(terminals: State<Terminals>, id: String) -> Result<(), String> {
    terminals.close(&id)
}

#[tauri::command]
pub fn terminal_kill(terminals: State<Terminals>, id: String) -> Result<(), String> {
    terminals.kill(&id)
}

fn lock(
    sessions: &Mutex<HashMap<String, Session>>,
) -> Result<MutexGuard<'_, HashMap<String, Session>>, String> {
    sessions.lock().map_err(|e| e.to_string())
}

fn attached<'a>(
    sessions: &'a mut HashMap<String, Session>,
    id: &str,
) -> Result<&'a mut Session, String> {
    let session = sessions
        .get_mut(id)
        .ok_or_else(|| format!("no terminal '{id}'"))?;
    if !session.attached {
        return Err(format!("terminal '{id}' is detached"));
    }
    Ok(session)
}

fn pty_size(cols: u16, rows: u16) -> PtySize {
    PtySize {
        rows,
        cols,
        pixel_width: 0,
        pixel_height: 0,
    }
}

fn send(writer: &mut dyn Write, text: &str) -> std::io::Result<()> {
    writer.write_all(text.as_bytes())?;
    writer.flush()
}

fn spawn_pty(cmd: CommandBuilder, cols: u16, rows: u16) -> Result<Pty, String> {
    let pair = native_pty_system()
        .openpty(pty_size(cols, rows))
        .map_err(|e| e.to_string())?;
    let child = pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
    // The slave must be closed in this process so the reader sees EOF when the child exits.
    drop(pair.slave);
    Ok(Pty {
        reader: pair.master.try_clone_reader().map_err(|e| e.to_string())?,
        writer: pair.master.take_writer().map_err(|e| e.to_string())?,
        killer: child.clone_killer(),
        child,
        master: pair.master,
    })
}

fn spawn_output_thread(app: AppHandle, id: String, mut reader: Box<dyn Read + Send>) {
    thread::spawn(move || {
        let mut buf = [0u8; 8192];
        let mut pending = Vec::new();
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => {
                    pending.extend_from_slice(&buf[..n]);
                    let data = take_text(&mut pending);
                    if !data.is_empty() {
                        let _ = app.emit(
                            OUTPUT_EVENT,
                            OutputEvent {
                                id: id.clone(),
                                data,
                            },
                        );
                    }
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(_) => break,
            }
        }
    });
}

fn spawn_exit_thread(app: AppHandle, id: String, mut child: Box<dyn Child + Send + Sync>) {
    thread::spawn(move || {
        let code = child.wait().ok().map(|status| status.exit_code());
        let _ = app.emit(EXIT_EVENT, ExitEvent { id: id.clone(), code });
        app.state::<Terminals>().forget(&id);
    });
}

/// Decodes as much UTF-8 as possible. An incomplete sequence at the end stays in `pending` for the next read.
fn take_text(pending: &mut Vec<u8>) -> String {
    let mut out = String::new();
    loop {
        match std::str::from_utf8(pending) {
            Ok(text) => {
                out.push_str(text);
                pending.clear();
                break;
            }
            Err(e) => {
                let valid = e.valid_up_to();
                out.push_str(std::str::from_utf8(&pending[..valid]).unwrap_or_default());
                match e.error_len() {
                    None => {
                        pending.drain(..valid);
                        break;
                    }
                    Some(len) => {
                        out.push('\u{FFFD}');
                        pending.drain(..valid + len);
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::io::Read;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use super::*;

    #[test]
    fn take_text_keeps_split_utf8_for_next_read() {
        let mut pending = vec![0xE2, 0x82];
        assert_eq!(take_text(&mut pending), "");
        pending.push(0xAC);
        assert_eq!(take_text(&mut pending), "€");
        assert!(pending.is_empty());
    }

    #[test]
    fn take_text_replaces_invalid_bytes() {
        let mut pending = b"a\xFFb".to_vec();
        assert_eq!(take_text(&mut pending), "a\u{FFFD}b");
    }

    // Runs the real ConPTY shell. The caret keeps the typed line from matching the output.
    #[cfg(windows)]
    #[test]
    fn shell_runs_command_and_reports_output() {
        let run = Run {
            command: "echo mark^er_ok".into(),
            name: None,
            cwd: None,
            env: BTreeMap::new(),
            target: None,
            on_close: OnClose::Kill,
            background: false,
        };
        let base = Path::new(env!("CARGO_MANIFEST_DIR"));
        let cmd = runner::shell_command(&run, base).unwrap();
        let mut pty = spawn_pty(cmd, 80, 24).unwrap();
        send(pty.writer.as_mut(), &runner::input_line(&run)).unwrap();

        let (tx, rx) = mpsc::channel::<Vec<u8>>();
        let mut reader = pty.reader;
        thread::spawn(move || {
            let mut buf = [0u8; 4096];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 || tx.send(buf[..n].to_vec()).is_err() {
                    break;
                }
            }
        });

        let deadline = Instant::now() + Duration::from_secs(15);
        let mut text = String::new();
        let mut answered = false;
        while !text.contains("marker_ok") {
            let left = deadline.saturating_duration_since(Instant::now());
            let chunk = match rx.recv_timeout(left) {
                Ok(chunk) => chunk,
                Err(_) => panic!("no marker before timeout, output: {text:?}"),
            };
            text.push_str(&String::from_utf8_lossy(&chunk));
            // ConPTY asks for the cursor position and waits; xterm.js answers this in the app.
            if !answered && text.contains("\u{1b}[6n") {
                send(pty.writer.as_mut(), "\u{1b}[1;1R").unwrap();
                answered = true;
            }
        }
        let _ = pty.killer.kill();
    }
}
