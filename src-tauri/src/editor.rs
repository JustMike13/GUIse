use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use crate::config::{self, SECTIONS_FILE};

// The editor only touches files under the config folder.
fn inside_root(root: &Path, path: &Path) -> Result<(), String> {
    let root = root.canonicalize().map_err(|e| format!("cannot open config folder: {e}"))?;
    let path = path.canonicalize().map_err(|e| format!("cannot open {}: {e}", path.display()))?;
    if path.starts_with(&root) {
        Ok(())
    } else {
        Err(format!("{} is outside the config folder", path.display()))
    }
}

pub fn read(root: &Path, file: &Path) -> Result<String, String> {
    inside_root(root, file)?;
    fs::read_to_string(file).map_err(|e| format!("cannot read file: {e}"))
}

pub fn save(root: &Path, file: &Path, text: &str) -> Result<(), String> {
    config::parse_config(text)?;
    inside_root(root, file)?;
    write_atomic(file, text)
}

// Writes a temp file beside the target and renames it over, so a reader never sees a partial file.
fn write_atomic(file: &Path, text: &str) -> Result<(), String> {
    let tmp = file.with_extension("json.tmp");
    fs::write(&tmp, text).map_err(|e| format!("cannot write file: {e}"))?;
    fs::rename(&tmp, file).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("cannot write file: {e}")
    })
}

// Creates a new config in `dir`. An existing file is never replaced.
pub fn save_as(root: &Path, dir: &Path, name: &str, text: &str) -> Result<PathBuf, String> {
    let file_name = file_name_for(name)?;
    config::parse_config(text)?;
    inside_root(root, dir)?;
    let file = dir.join(&file_name);
    let mut out = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&file)
        .map_err(|e| match e.kind() {
            ErrorKind::AlreadyExists => format!("{file_name} already exists"),
            _ => format!("cannot create file: {e}"),
        })?;
    if let Err(e) = out.write_all(text.as_bytes()) {
        let _ = fs::remove_file(&file);
        return Err(format!("cannot write file: {e}"));
    }
    Ok(file)
}

// Adds `.json` unless present. Names must be a plain file name.
fn file_name_for(name: &str) -> Result<String, String> {
    let base = name.trim();
    if base.is_empty() {
        return Err("enter a file name".into());
    }
    let invalid = |c: char| matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control();
    if base.chars().any(invalid) {
        return Err("file name must not contain path or reserved characters".into());
    }
    let file_name = if base.to_ascii_lowercase().ends_with(".json") {
        base.to_string()
    } else {
        format!("{base}.json")
    };
    if file_name.eq_ignore_ascii_case(SECTIONS_FILE) {
        return Err(format!("{SECTIONS_FILE} is reserved"));
    }
    Ok(file_name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    const BUTTON: &str = r#"{ "name": "Web", "run": { "command": "npm run dev" } }"#;

    fn temp_root() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("guise-editor-{}-{n}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn file_name_appends_json_and_rejects_paths() {
        assert_eq!(file_name_for(" web ").unwrap(), "web.json");
        assert_eq!(file_name_for("web.JSON").unwrap(), "web.JSON");
        assert!(file_name_for("  ").is_err());
        assert!(file_name_for("a/b").is_err());
        assert!(file_name_for("..\\x").is_err());
        assert!(file_name_for("guise.sections").is_err());
    }

    #[test]
    fn save_as_never_overwrites_and_rejects_invalid_configs() {
        let root = temp_root();
        fs::write(root.join("web.json"), BUTTON).unwrap();
        assert!(save_as(&root, &root, "web", BUTTON).is_err());
        assert!(save_as(&root, &root, "copy", r#"{ "name": "x" }"#).is_err());
        let saved = save_as(&root, &root, "copy", BUTTON).unwrap();
        assert_eq!(fs::read_to_string(&saved).unwrap(), BUTTON);
        assert_eq!(fs::read_to_string(root.join("web.json")).unwrap(), BUTTON);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn save_replaces_the_file_and_leaves_no_temp_file() {
        let root = temp_root();
        let file = root.join("web.json");
        fs::write(&file, BUTTON).unwrap();
        let updated = BUTTON.replace("Web", "Site");
        save(&root, &file, &updated).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), updated);
        assert!(!root.join("web.json.tmp").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn files_outside_the_config_folder_are_refused() {
        let root = temp_root();
        let other = temp_root();
        let file = other.join("web.json");
        fs::write(&file, BUTTON).unwrap();
        assert!(read(&root, &file).is_err());
        assert!(save(&root, &file, BUTTON).is_err());
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&other);
    }
}
