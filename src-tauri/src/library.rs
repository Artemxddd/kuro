//! Локальная музыкальная библиотека: поиск файлов в папке и чтение тегов.

use base64::Engine;
use lofty::prelude::*;
use serde::Serialize;
use std::path::{Path, PathBuf};

const AUDIO_EXT: &[&str] = &["mp3", "flac", "ogg", "opus", "m4a", "aac", "wav", "wma"];

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TrackInfo {
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Длительность в секундах
    pub duration: f64,
}

fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| AUDIO_EXT.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>, depth: u32) {
    if depth > 12 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out, depth + 1);
        } else if is_audio(&path) {
            out.push(path);
        }
    }
}

fn read_track(path: &Path) -> TrackInfo {
    let file_stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();

    let mut info = TrackInfo {
        path: path.to_string_lossy().to_string(),
        title: file_stem.clone(),
        artist: String::new(),
        album: String::new(),
        duration: 0.0,
    };

    if let Ok(tagged) = lofty::read_from_path(path) {
        info.duration = tagged.properties().duration().as_secs_f64();
        if let Some(tag) = tagged.primary_tag().or_else(|| tagged.first_tag()) {
            if let Some(t) = tag.title() {
                if !t.trim().is_empty() {
                    info.title = t.to_string();
                }
            }
            if let Some(a) = tag.artist() {
                info.artist = a.to_string();
            }
            if let Some(al) = tag.album() {
                info.album = al.to_string();
            }
        }
    }

    // Нет тега исполнителя: пробуем разобрать имя файла "Исполнитель - Название"
    if info.artist.is_empty() && info.title == file_stem {
        if let Some((a, t)) = file_stem.split_once(" - ") {
            info.artist = a.trim().to_string();
            info.title = t.trim().to_string();
        }
    }
    info
}

/// Рекурсивно сканирует папку и возвращает найденные треки.
#[tauri::command]
pub async fn scan_folder(path: String) -> Result<Vec<TrackInfo>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = PathBuf::from(&path);
        if !root.is_dir() {
            return Err(format!("Папка не найдена: {path}"));
        }
        let mut files = Vec::new();
        collect(&root, &mut files, 0);
        files.sort();
        Ok(files.iter().map(|p| read_track(p)).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Возвращает обложку трека как data-URL, если она вшита в файл.
#[tauri::command]
pub async fn get_cover(path: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let tagged = lofty::read_from_path(&path).ok()?;
        let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
        let pic = tag.pictures().first()?;
        let mime = pic
            .mime_type()
            .map(|m| m.as_str().to_string())
            .unwrap_or_else(|| "image/jpeg".to_string());
        let b64 = base64::engine::general_purpose::STANDARD.encode(pic.data());
        Some(format!("data:{mime};base64,{b64}"))
    })
    .await
    .ok()
    .flatten()
}
