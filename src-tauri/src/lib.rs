mod choice;
mod config;
mod editor;
mod fields;
mod icons;
mod layout;
mod runner;
mod settings;
mod terminal;
mod watcher;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use tauri::{Emitter, Manager, State};

use config::{Condition, ConfigSet, Run};
use settings::{AppSettings, LoadedSettings};

const CONFIGS_CHANGED_EVENT: &str = "configs-changed";

struct AppState {
    settings: Mutex<LoadedSettings>,
    settings_file: PathBuf,
    config_root: PathBuf,
    exe_dir: PathBuf,
    default_folder: PathBuf,
}

impl AppState {
    fn max_columns(&self) -> u32 {
        self.settings.lock().unwrap_or_else(PoisonError::into_inner).settings.max_columns
    }
}

#[tauri::command]
fn get_settings(state: State<AppState>) -> LoadedSettings {
    state.settings.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

// Full path that a configFolder value resolves to, whether or not the folder exists yet.
#[tauri::command]
fn resolve_config_folder(state: State<AppState>, value: String) -> String {
    settings::resolve_folder(&state.exe_dir, &state.default_folder, &value)
        .display()
        .to_string()
}

// Writes GUIse.settings.json and applies the values now. The config folder takes effect after restart.
#[tauri::command]
fn save_app_settings(state: State<AppState>, settings: AppSettings) -> Result<(), String> {
    settings::save(&state.settings_file, &settings)?;
    *state.settings.lock().unwrap_or_else(PoisonError::into_inner) = LoadedSettings { settings, error: None };
    Ok(())
}

// Runs blocking file or process work on a worker thread, keeping the UI thread free.
async fn blocking<T, F>(work: F) -> Result<T, String>
where
    F: FnOnce() -> Result<T, String> + Send + 'static,
    T: Send + 'static,
{
    tauri::async_runtime::spawn_blocking(work)
        .await
        .unwrap_or_else(|e| Err(e.to_string()))
}

#[tauri::command]
async fn load_configs(state: State<'_, AppState>) -> Result<ConfigSet, String> {
    let root = state.config_root.clone();
    let max_columns = state.max_columns();
    blocking(move || Ok(load_set(&root, max_columns))).await
}

// Loads configs and computes the dashboard layout for the current settings.
fn load_set(root: &Path, max_columns: u32) -> ConfigSet {
    let mut set = config::load_folder(root);
    config::add_layout(&mut set, max_columns);
    set
}

#[tauri::command]
async fn read_config(state: State<'_, AppState>, file: String) -> Result<String, String> {
    let root = state.config_root.clone();
    blocking(move || editor::read(&root, Path::new(&file))).await
}

#[tauri::command]
async fn save_config(state: State<'_, AppState>, file: String, text: String) -> Result<(), String> {
    let root = state.config_root.clone();
    blocking(move || editor::save(&root, Path::new(&file), &text)).await
}

#[tauri::command]
async fn save_config_as(state: State<'_, AppState>, dir: String, name: String, text: String) -> Result<String, String> {
    let root = state.config_root.clone();
    blocking(move || {
        editor::save_as(&root, Path::new(&dir), &name, &text).map(|file| file.to_string_lossy().into_owned())
    })
    .await
}

// Runs a settings field's `get` command and returns its output.
#[tauri::command]
async fn read_field(base_dir: String, command: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || fields::read(Path::new(&base_dir), &command))
        .await
        .unwrap_or_else(|e| Err(e.to_string()))
}

// Runs a settings field's `set` command with the new value.
#[tauri::command]
async fn write_field(base_dir: String, command: String, value: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || fields::write(Path::new(&base_dir), &command, &value))
        .await
        .unwrap_or_else(|e| Err(e.to_string()))
}

// Picks the first option whose condition holds; the last option is the fallback.
#[tauri::command]
async fn choose_option(base_dir: String, conditions: Vec<Option<Condition>>) -> usize {
    let fallback = conditions.len().saturating_sub(1);
    tauri::async_runtime::spawn_blocking(move || choice::choose(Path::new(&base_dir), &conditions))
        .await
        .unwrap_or(fallback)
}

// Starts a button's run with no terminal and returns without waiting for it.
#[tauri::command]
fn run_background(run: Run, base_dir: String) -> Result<(), String> {
    runner::spawn_background(&run, Path::new(&base_dir))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(terminal::Terminals::default())
        .setup(|app| {
            let dir = settings::exe_dir();
            // Settings live in the app config folder, which stays writable when the install folder does not.
            // A settings file left next to the exe is still read until the new one exists.
            let settings_file = app.path().app_config_dir()?.join(settings::SETTINGS_FILE);
            let legacy_file = dir.join(settings::SETTINGS_FILE);
            let source = if !settings_file.exists() && legacy_file.exists() {
                &legacy_file
            } else {
                &settings_file
            };
            let mut loaded = settings::load(source);
            if let Some(error) = &loaded.error {
                eprintln!("GUIse settings: {error}");
            }
            // The default configs live in the app data folder, so reinstalling never overwrites them.
            let default_folder = app.path().app_config_dir()?.join(settings::DEFAULT_FOLDER);
            let config_root = settings::resolve_folder(&dir, &default_folder, &loaded.settings.config_folder);
            if config_root == default_folder {
                if let Err(error) = settings::seed_configs(&dir.join(settings::DEFAULT_FOLDER), &default_folder) {
                    eprintln!("GUIse configs: {error}");
                    loaded.error.get_or_insert(error);
                }
            }

            // State is managed before the watcher starts, so its callback can read the current settings.
            app.manage(AppState {
                settings: Mutex::new(loaded),
                settings_file,
                config_root: config_root.clone(),
                exe_dir: dir,
                default_folder,
            });

            let handle = app.handle().clone();
            watcher::watch(config_root, move || {
                let state = handle.state::<AppState>();
                let set = load_set(&state.config_root, state.max_columns());
                let _ = handle.emit(CONFIGS_CHANGED_EVENT, set);
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_app_settings,
            resolve_config_folder,
            load_configs,
            read_field,
            write_field,
            icons::read_icon,
            choose_option,
            run_background,
            read_config,
            save_config,
            save_config_as,
            terminal::terminal_open,
            terminal::terminal_write,
            terminal::terminal_resize,
            terminal::terminal_close,
            terminal::terminal_kill,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
