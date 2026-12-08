use std::path::Path;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use notify::{RecommendedWatcher, RecursiveMode, Watcher};

const DEBOUNCE: Duration = Duration::from_millis(300);

// Returns the watcher; dropping it stops the watch.
pub fn watch<F>(root: &Path, mut on_change: F) -> notify::Result<RecommendedWatcher>
where
    F: FnMut() + Send + 'static,
{
    let (tx, rx) = mpsc::channel::<notify::Result<notify::Event>>();
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        let _ = tx.send(event);
    })?;
    watcher.watch(root, RecursiveMode::Recursive)?;

    thread::spawn(move || {
        while rx.recv().is_ok() {
            // Coalesce a burst of file events into a single reload.
            while rx.recv_timeout(DEBOUNCE).is_ok() {}
            on_change();
        }
    });

    Ok(watcher)
}
