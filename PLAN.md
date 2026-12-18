# GUIse: code review issues

Found in the full code review of v0.4. Ordered by priority. The v0.2 review is fully fixed and is no longer tracked here, apart from the open items carried over at the end.

## High

- [x] **User configs live in the install folder and are lost on upgrade.** The default `configFolder` is `configs` next to the exe (`src-tauri/src/settings.rs`, `src-tauri/tauri.conf.json`). Installers overwrite it on every upgrade, and an MSI install under Program Files cannot save edits there. `README.md` only documents setting `configFolder` by hand. Fix: default to `%APPDATA%\com.guise.app\configs`, seed it from the bundled examples on first run, and never overwrite it afterwards. *Done: an empty `configFolder` (or the old default `configs`) now means `%APPDATA%\com.guise.app\configs`, seeded from the exe's `configs` folder only when it is missing. Other relative paths still resolve from the exe folder.*

## Medium

- [x] **A `when` or `get` command that starts a background process hangs forever.** In `run_shell` (`src-tauri/src/choice.rs`), once `cmd` exits, `reader.join()` waits until every holder of the stdout pipe closes it. `start /b server` or a launched daemon never closes it, so the 5 s timeout never fires; the tile stays `pending` and a settings field never loads. Fix: read stdout through a channel with a timeout, or run `kill_tree` before the join. *Done: stdout is buffered on a reader thread; once the shell exits, output is taken at the timeout at the latest, and the call returns it instead of blocking.*
- [x] **Closing a tab while its terminal is still starting leaks the process.** `TerminalPane.dispose()` (`src/terminal.ts`) only calls `terminal_close` when `opened` is true. If `terminal_open` is still in flight, the PTY is created afterwards and never closed (a dev server keeps running with no tab). Fix: keep the `start()` promise and await it in `dispose()`. *Done: `TerminalPane` stores the start promise, and `dispose()` awaits it before closing.*
- [x] **Settings fields re-run every `get` command on each config reload.** The `configs-changed` handler in `src/main.ts` calls `renderSettings` even when the Settings view is hidden, and the rebuild discards a field being edited unless it is already dirty. A `get` that writes into the config folder would loop. Fix: re-render only when the settings view is visible. *Done: `configs-changed` rebuilds the settings page only when `isShown("settings")`.*
- [x] **A config that fails validation cannot be edited in the app.** Errors show in the notices box but no tile exists, so there is no Edit menu. Fix: add an Edit link on each notice (`openEditor` already takes a file). *Done: notices for `.json` error paths get an Edit button; `openEditor` now takes the file path.*
- [x] **A subtab `ref` by path fails for configs with an explicit `id`.** The `index` in `load_folder` (`src-tauri/src/config.rs`) is keyed only by `id`, yet the error says "matches any config id or path". `findConfig` in `src/configs.ts` has the same limit. Fix: also index by relative path and reject ambiguous matches. *Done: the index holds ids and relative paths; a key shared by two configs is rejected as ambiguous. `findConfig` matches the same way.*
- [x] **`panic = "abort"` in the release profile makes the panic handling dead code** (`src-tauri/Cargo.toml`). The `PoisonError::into_inner` handling and the `JoinError` fallbacks in `src-tauri/src/lib.rs` never run, and any panic in a worker or watcher thread closes the app. Fix: use the default unwind in release, or drop the dead handling. *Done: removed `panic = "abort"` from `[profile.release]`; the default unwind is used.*

## Low

- [ ] **Terminal exit message order.** The output and exit threads in `src-tauri/src/terminal.rs` are independent, so `[process exited]` can print before the last output chunk. Fix: join the output thread before emitting the exit event.
- [ ] **Slow session start blocks other terminals.** `Terminals::open` holds the session lock while the PTY spawns, stalling writes and resizes elsewhere.
- [ ] **Terminal IDs restart after a webview reload** while backend sessions persist, so opening a terminal fails with "already exists".
- [ ] **Symlink loops.** `collect_json` follows symlinked directories and would recurse without limit.
- [ ] **Unchecked config typos.** `RawButton` and `RawTab` flatten `Common`, so unknown top-level keys such as `colour` are silently ignored while nested structs reject them.
- [ ] **`save_config` target.** It accepts any file inside the config folder, not only `.json` files.
- [ ] **`run_shell` stdout is unbounded.**
- [ ] **Slow sequential `choose`.** Worst case is about 5 s per option before the tile becomes active.
- [ ] **Stale event order.** `configs-changed` results can overwrite a newer `loadConfigs` result; there is no sequence check.
- [ ] **Startup errors are swallowed.** `void start()` in `src/main.ts` shows nothing when the first load fails.
- [ ] **Dead code and cosmetics.** `tabEntries` in `src/configs.ts` is unused. The Max columns input has no `max=12` (`src/settings.ts`). The xterm cursor and selection colors ignore the UI colors.
- [ ] **Reload flicker.** Each reload redraws the whole dashboard and reloads every icon.
- [ ] **Stale docs.** `README.md` still lists `GUIse_0.1.0_*` installer names.
- [ ] **Bundle identifier ends in `.app`.** Tauri warns about `com.guise.app`. Changing it moves the app-config folder, so existing settings would be orphaned.
- [ ] **Watcher stops if the config folder is deleted after startup** and does not resume when the folder returns.

## Carried over from the v0.2 review

- [ ] **`read_icon` still accepts absolute paths** (it reads any image-extension file the webview names).
- [ ] **`when` commands re-run on every reload** (the reload storm fix only filters events to `*.json`).
- [ ] **Tab targeting matches by title.** `run:` tabs are excluded; kept because `docs/CONFIGURATION.md` describes targeting an existing tab by name.
- [ ] **Missing planned feature.** Settings has a text field for the config folder; the folder picker and "Move configs" action are not implemented. Related to the High item above.
