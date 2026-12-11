use std::fs;
use std::path::Path;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

// Returns the MIME type for an icon that is an image file path, or None for names and emoji.
pub fn image_mime(icon: &str) -> Option<&'static str> {
    let extension = Path::new(icon).extension()?.to_str()?.to_ascii_lowercase();
    match extension.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "svg" => Some("image/svg+xml"),
        "ico" => Some("image/x-icon"),
        _ => None,
    }
}

// Relative icon paths resolve from the config's folder; absolute paths replace it.
pub fn data_url(base_dir: &Path, icon: &str) -> Result<String, String> {
    let mime = image_mime(icon).ok_or_else(|| format!("not an image path: {icon}"))?;
    let path = base_dir.join(icon);
    let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}

// Runs off the main thread, since reading a large image can take a while.
#[tauri::command]
pub async fn read_icon(base_dir: String, icon: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || data_url(Path::new(&base_dir), &icon))
        .await
        .unwrap_or_else(|e| Err(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("guise-icons-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn mime_types_for_image_extensions() {
        assert_eq!(image_mime("a.png"), Some("image/png"));
        assert_eq!(image_mime("icons/a.JPG"), Some("image/jpeg"));
        assert_eq!(image_mime("a.jpeg"), Some("image/jpeg"));
        assert_eq!(image_mime("a.webp"), Some("image/webp"));
        assert_eq!(image_mime("a.svg"), Some("image/svg+xml"));
        assert_eq!(image_mime("a.ico"), Some("image/x-icon"));
    }

    #[test]
    fn names_and_emoji_are_not_images() {
        assert_eq!(image_mime("terminal"), None);
        assert_eq!(image_mime("🚀"), None);
        assert_eq!(image_mime("a.txt"), None);
    }

    #[test]
    fn data_url_encodes_file_relative_to_base() {
        let dir = temp_dir("encode");
        fs::write(dir.join("dot.svg"), b"<svg/>").unwrap();
        let url = data_url(&dir, "dot.svg").unwrap();
        assert_eq!(url, format!("data:image/svg+xml;base64,{}", STANDARD.encode(b"<svg/>")));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn missing_file_reports_path() {
        let dir = temp_dir("missing");
        let error = data_url(&dir, "nope.png").unwrap_err();
        assert!(error.contains("nope.png"), "{error}");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn non_image_is_rejected_before_reading() {
        let error = data_url(Path::new("."), "terminal").unwrap_err();
        assert!(error.contains("not an image path"), "{error}");
    }
}
