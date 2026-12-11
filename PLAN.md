# GUIse: code review issues

Found in the full code review of v0.2 (frontend `tsc` clean, clippy clean). Ordered by priority.

## High

- [x] **`cmd /C` quoting.** `shell()` in `src-tauri/src/choice.rs` builds `/C {command}`. A command that starts with a quote and has more than two quotes loses its first and last quote (`"C:\Program Files\x.exe" "arg"` breaks). Affects `when`, background runs, settings `get`/`set`. Fix: `/S /C "{command}"` via `raw_arg`.
- [x] **Errors only go to the console.** `set.errors` and the settings load error use `console.warn` / `eprintln!` (`src/main.ts`, `src/dashboard.ts`, `src-tauri/src/lib.rs`). Release builds have no console, so invalid configs vanish and invalid settings silently reset. Show them in the UI.
- [x] **Terminal sessions never reaped.** In `src-tauri/src/terminal.rs` the exit thread only emits an event, and a `keep` close leaves a detached session in the map forever (PTY master, writer, output thread). Remove the entry when the process exits.
- [x] **Fresh clone cannot build.** `tauri.conf.json` bundles `../configs/`, but `configs/` is untracked. Commit `configs/examples` or make the resource optional.

## Medium

- [x] **Reload storm and repeated `when` runs.** `src-tauri/src/watcher.rs` watches the whole config tree for any file. Every reload redraws the dashboard and re-runs all multi-option `when` commands (`src/dashboard.ts`); a condition that writes into the config folder loops. Filter events to `*.json`. *Partial: events are filtered to `*.json`, but every reload still re-runs `when` commands.*
- [x] **Settings file next to the exe.** `GUIse.settings.json` is written in `exe_dir()`, which fails for MSI installs under Program Files. Use the app-data dir, or fall back to it when not writable.
- [x] **Timeout kills only `cmd.exe`.** `run_shell` in `choice.rs` leaves grandchildren holding the stdout pipe, so the reader thread leaks. Kill the process tree (Job Object or `taskkill /T`).
- [x] **Blocking commands on the main thread.** `terminal_open`, `load_configs`, `read_config`, `save_config`, `save_config_as`, `read_icon` are sync Tauri commands. Make them `async` with `spawn_blocking`.
- [x] **Resizes lost during startup.** `src/terminal.ts` ignores `onResize` until `opened` is set, so the PTY can keep a stale size. Send the current size once after `opened = true`.
- [x] **`set` value ending in `\`.** `set_command` in `src-tauri/src/fields.rs` yields `"C:\dir\"`, which argument parsing reads as an escaped quote. Escape or strip the trailing backslash.
- [x] **Watcher edge cases.** `watch()` fails permanently if the config folder is missing at startup, and events between the first `loadConfigs()` and `listen("configs-changed")` in `src/main.ts` can be missed. Retry the watch; register the listener before the first load.

## Low and hardening

- [x] **IPC surface.** `read_field`, `write_field`, `choose_option`, `run_background`, `terminal_open`, `read_icon` accept any command, folder, or path from the webview (`read_icon` reads any image-extension file, absolute paths included). `csp` is `null` and `withGlobalTauri` is `true`. No injection path found today; set a CSP and drop `withGlobalTauri` if unused. *Done: CSP set and `withGlobalTauri` is `false`. Partial: `read_icon` still accepts absolute paths.*
- [x] **Unused opener plugin.** `tauri-plugin-opener` and `opener:default` are registered but never used. Remove them.
- [x] **Unbounded settings.** `maxColumns` has no upper bound and `layout.rs` allocates `vec![None; max]` per row. Clamp it.
- [x] **`choose()` runs every condition** in parallel even when an earlier one is true. Consider sequential short-circuit for side-effecting conditions.
- [x] **Editor saves are not atomic.** `fs::write` truncates then writes, so a watcher reload mid-write can read a partial file. Write a temp file and rename.
- [x] **Tab targeting by title.** `openRun` in `src/tabs.ts` matches an existing tab by `title` only, so it can hit a tab from another source with the same name. *Partial: `run:` tabs are excluded. Title matching is kept because `docs/CONFIGURATION.md` describes targeting an existing tab by name.*
- [x] **Hardcoded terminal theme.** The xterm theme in `src/terminal.ts` ignores the UI color settings.
- [ ] **Missing planned feature.** Settings has a text field for the config folder; the folder picker and "Move configs" action are not implemented.
- [x] **Poisoned-mutex panics.** `settings.lock().unwrap()` in `src-tauri/src/lib.rs` can panic in the watcher thread.
- [x] **`.gitignore` is a Python template.** Replace with entries for this project (`node_modules/`, `dist/`, `src-tauri/target/`, `GUIse.settings.json`) and drop patterns that can hide real folders (`build/`, `lib/`).
