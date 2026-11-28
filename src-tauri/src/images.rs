//! Картинки профиля: аватар выбирается файлом и хранится в самом профиле.
//!
//! Файл читает ядро и отдаёт как data URL — так аватар работает без настройки
//! прав доступа к файловой системе и переживает перенос папки с программой.

use std::path::Path;

/// Максимальный размер файла аватара: 8 МБ
const MAX_SIZE: u64 = 8 * 1024 * 1024;

/// Читает картинку и отдаёт её как data URL
#[tauri::command]
pub fn read_image_data_url(path: String) -> Result<String, String> {
    let p = Path::new(&path);
    let meta = std::fs::metadata(p).map_err(|e| format!("Не удалось прочитать файл: {e}"))?;
    if !meta.is_file() {
        return Err("Это не файл".into());
    }
    if meta.len() > MAX_SIZE {
        return Err("Файл слишком большой: нужно не больше 8 МБ".into());
    }
    let bytes = std::fs::read(p).map_err(|e| format!("Не удалось прочитать файл: {e}"))?;
    let ext = p
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        _ => return Err("Поддерживаются картинки PNG, JPEG, WebP, GIF и BMP".into()),
    };
    use base64::engine::general_purpose::STANDARD;
    use base64::Engine;
    Ok(format!("data:{mime};base64,{}", STANDARD.encode(&bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unknown_extension() {
        let dir = std::env::temp_dir().join("my-player-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("avatar.txt");
        std::fs::write(&file, b"hello").unwrap();
        let err = read_image_data_url(file.to_string_lossy().to_string()).unwrap_err();
        assert!(err.contains("PNG"));
    }

    #[test]
    fn reads_png_data_url() {
        let dir = std::env::temp_dir().join("my-player-tests");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("avatar.png");
        std::fs::write(&file, [0x89u8, b'P', b'N', b'G']).unwrap();
        let url = read_image_data_url(file.to_string_lossy().to_string()).unwrap();
        assert!(url.starts_with("data:image/png;base64,"));
    }
}
