use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use notify::{RecommendedWatcher, RecursiveMode, Watcher};

const DEBOUNCE: Duration = Duration::from_millis(300);
const RETRY: Duration = Duration::from_secs(5);

// Watches `root` for config changes for the app's lifetime. A missing folder is retried every few seconds,
// and `on_change` runs once the watch starts after a retry, so configs that appeared later are loaded.
pub fn watch<F>(root: PathBuf, mut on_change: F)
where
    F: FnMut() + Send + 'static,
{
    thread::spawn(move || {
        let (tx, rx) = mpsc::channel::<notify::Result<notify::Event>>();
        let mut attempts = 0;
        let _watcher = loop {
            match start(&root, tx.clone()) {
                Ok(watcher) => break watcher,
                Err(e) => {
                    if attempts == 0 {
                        eprintln!("config watcher not started, retrying: {e}");
                    }
                    attempts += 1;
                    thread::sleep(RETRY);
                }
            }
        };
        if attempts > 0 {
            on_change();
        }

        while rx.recv().is_ok() {
            // Coalesce a burst of file events into a single reload.
            while rx.recv_timeout(DEBOUNCE).is_ok() {}
            on_change();
        }
    });
}

fn start(root: &Path, tx: mpsc::Sender<notify::Result<notify::Event>>) -> notify::Result<RecommendedWatcher> {
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        // Only config files reload the app. Other writes in the folder, such as temp files, must not cause a loop.
        let relevant = match &event {
            Ok(event) => is_config_event(event),
            Err(_) => true,
        };
        if relevant {
            let _ = tx.send(event);
        }
    })?;
    watcher.watch(root, RecursiveMode::Recursive)?;
    Ok(watcher)
}

fn is_config_event(event: &notify::Event) -> bool {
    event.paths.is_empty() || event.paths.iter().any(|path| is_config_file(path))
}

fn is_config_file(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
}
