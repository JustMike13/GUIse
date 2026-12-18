use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const SETTINGS_FILE: &str = "GUIse.settings.json";

// Subfolder of the app data folder that holds the configs by default.
pub const DEFAULT_FOLDER: &str = "configs";

// Upper bound for maxColumns, so a bad value cannot make the layout allocate without limit.
pub const MAX_COLUMNS: u32 = 12;

// Keys of `colors` and the UI colors they set. Other keys are rejected.
pub const COLOR_KEYS: [&str; 7] = ["background", "foreground", "sidebar", "tab", "tabActive", "accent", "muted"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub max_columns: u32,
    pub button_width: u32,
    pub button_height: u32,
    pub gap: u32,
    // Empty means the default folder in the app data folder.
    pub config_folder: String,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub colors: BTreeMap<String, String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            max_columns: 4,
            button_width: 140,
            button_height: 90,
            gap: 8,
            config_folder: String::new(),
            colors: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadedSettings {
    pub settings: AppSettings,
    pub error: Option<String>,
}

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

// A missing file is not an error; an invalid one falls back to defaults and reports why.
pub fn load(path: &Path) -> LoadedSettings {
    match fs::read_to_string(path) {
        Ok(text) => parse(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => LoadedSettings {
            settings: AppSettings::default(),
            error: None,
        },
        Err(e) => LoadedSettings {
            settings: AppSettings::default(),
            error: Some(format!("cannot read {}: {e}", path.display())),
        },
    }
}

pub fn parse(text: &str) -> LoadedSettings {
    let parsed = serde_json::from_str::<AppSettings>(text)
        .map_err(|e| format!("invalid JSON: {e}"))
        .and_then(validate);
    match parsed {
        Ok(settings) => LoadedSettings { settings, error: None },
        Err(error) => LoadedSettings {
            settings: AppSettings::default(),
            error: Some(error),
        },
    }
}

fn validate(settings: AppSettings) -> Result<AppSettings, String> {
    check(&settings)?;
    Ok(settings)
}

// Writes the settings file after checking the values.
pub fn save(path: &Path, settings: &AppSettings) -> Result<(), String> {
    check(settings)?;
    let text = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    }
    fs::write(path, format!("{text}\n")).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

pub fn check(settings: &AppSettings) -> Result<(), String> {
    if settings.max_columns == 0 || settings.max_columns > MAX_COLUMNS {
        return Err(format!("maxColumns must be between 1 and {MAX_COLUMNS}"));
    }
    if settings.button_width == 0 || settings.button_height == 0 {
        return Err("buttonWidth and buttonHeight must be 1 or greater".into());
    }
    for (key, value) in &settings.colors {
        if !COLOR_KEYS.contains(&key.as_str()) {
            return Err(format!("unknown color '{key}'"));
        }
        if !is_hex_color(value) {
            return Err(format!("color '{key}' must be a hex value like #1e1e1e"));
        }
    }
    Ok(())
}

// Accepts #rgb and #rrggbb.
fn is_hex_color(value: &str) -> bool {
    let Some(digits) = value.strip_prefix('#') else {
        return false;
    };
    matches!(digits.len(), 3 | 6) && digits.chars().all(|c| c.is_ascii_hexdigit())
}

// Empty, or the old default "configs", selects `default_dir`. Other relative paths resolve from `base`.
pub fn resolve_folder(base: &Path, default_dir: &Path, config_folder: &str) -> PathBuf {
    let value = config_folder.trim();
    if value.is_empty() || value == DEFAULT_FOLDER {
        return default_dir.to_path_buf();
    }
    let folder = PathBuf::from(value);
    if folder.is_absolute() {
        folder
    } else {
        base.join(folder)
    }
}

// Fills `dest` from `bundled` the first time `dest` is missing. An existing folder is never touched.
pub fn seed_configs(bundled: &Path, dest: &Path) -> Result<(), String> {
    if dest.exists() {
        return Ok(());
    }
    let fail = |e: std::io::Error| format!("cannot create {}: {e}", dest.display());
    // Copy aside and rename, so an interrupted copy is retried instead of leaving a partial folder.
    let staging = dest.with_extension("seeding");
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(fail)?;
    if bundled.is_dir() {
        copy_missing(bundled, &staging).map_err(fail)?;
    }
    fs::rename(&staging, dest).map_err(fail)
}

fn copy_missing(from: &Path, to: &Path) -> std::io::Result<()> {
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            fs::create_dir_all(&target)?;
            copy_missing(&entry.path(), &target)?;
        } else if !target.exists() {
            fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_file_fills_missing_keys_with_defaults() {
        let loaded = parse(r#"{ "maxColumns": 6 }"#);
        assert!(loaded.error.is_none());
        assert_eq!(loaded.settings.max_columns, 6);
        assert_eq!(loaded.settings.config_folder, "");
    }

    #[test]
    fn invalid_values_fall_back_to_defaults_with_error() {
        let loaded = parse(r#"{ "maxColumns": 0 }"#);
        assert!(loaded.error.is_some());
        assert_eq!(loaded.settings, AppSettings::default());
    }

    #[test]
    fn max_columns_is_capped() {
        assert!(parse(r#"{ "maxColumns": 12 }"#).error.is_none());
        assert!(parse(r#"{ "maxColumns": 13 }"#).error.is_some());
    }

    #[test]
    fn colors_accept_known_keys_and_hex_values() {
        let loaded = parse(r##"{ "colors": { "accent": "#396cd8", "muted": "#abc" } }"##);
        assert!(loaded.error.is_none());
        assert_eq!(loaded.settings.colors.get("accent").map(String::as_str), Some("#396cd8"));
    }

    #[test]
    fn unknown_color_key_is_rejected() {
        let loaded = parse(r##"{ "colors": { "border": "#000000" } }"##);
        assert!(loaded.error.is_some());
    }

    #[test]
    fn color_must_be_hex() {
        let mut settings = AppSettings::default();
        settings.colors.insert("accent".into(), "red".into());
        assert!(check(&settings).is_err());
        settings.colors.insert("accent".into(), "#12345".into());
        assert!(check(&settings).is_err());
    }

    #[test]
    fn empty_colors_are_not_written() {
        let text = serde_json::to_string(&AppSettings::default()).unwrap();
        assert!(!text.contains("colors"));
    }

    #[test]
    fn folder_resolves_to_default_or_base() {
        let base = Path::new("C:/app");
        let default = Path::new("C:/data/configs");
        assert_eq!(resolve_folder(base, default, ""), default);
        assert_eq!(resolve_folder(base, default, " configs "), default);
        assert_eq!(resolve_folder(base, default, "mine"), base.join("mine"));
        assert_eq!(resolve_folder(base, default, "D:/my configs"), Path::new("D:/my configs"));
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("guise-settings-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn seed_copies_bundled_configs_once_and_never_overwrites() {
        let root = temp_dir("seed");
        let bundled = root.join("bundled");
        fs::create_dir_all(bundled.join("examples")).unwrap();
        fs::write(bundled.join("examples").join("hello.json"), "original").unwrap();
        let dest = root.join("data").join("configs");
        fs::create_dir_all(dest.parent().unwrap()).unwrap();

        seed_configs(&bundled, &dest).unwrap();
        let copied = dest.join("examples").join("hello.json");
        assert_eq!(fs::read_to_string(&copied).unwrap(), "original");
        assert!(!root.join("data").join("configs.seeding").exists());

        fs::write(&copied, "edited").unwrap();
        fs::write(bundled.join("examples").join("hello.json"), "updated").unwrap();
        seed_configs(&bundled, &dest).unwrap();
        assert_eq!(fs::read_to_string(&copied).unwrap(), "edited");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn seed_creates_an_empty_folder_when_nothing_is_bundled() {
        let root = temp_dir("seed-empty");
        let dest = root.join("configs");
        seed_configs(&root.join("missing"), &dest).unwrap();
        assert!(dest.is_dir());
        let _ = fs::remove_dir_all(&root);
    }
}
