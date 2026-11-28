//! Оффлайн-кэш: треки сохраняются на диск, чтобы слушать их без интернета.
//!
//! Как это работает:
//! 1. Сервис отдаёт ссылку на аудио (Яндекс, SoundCloud, Spotify, YouTube Music).
//! 2. Файл скачивается во временный `*.part` и только потом переименовывается в
//!    окончательное имя — прерванная загрузка не оставляет мусора.
//! 3. Список сохранённых треков лежит в `index.json` рядом с файлами и пишется
//!    атомарно: сначала во временный файл, потом переименование.
//!
//! Папка кэша: `app_cache_dir()/offline`, файлы — `offline/audio/*.mp3`,
//! индекс — `offline/index.json`.

use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

/// Максимальный размер одного файла: 200 МБ
const MAX_FILE_SIZE: u64 = 200 * 1024 * 1024;

/// Заголовок браузера — некоторые ссылки без него отдают ошибку
const UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";

/// Индекс читают и пишут разные команды — защищаем общий файл
static INDEX_LOCK: Mutex<()> = Mutex::new(());

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct CacheItem {
    /// "<providerId>:<trackId>"
    pub id: String,
    pub provider_id: String,
    pub track_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
    pub cover: Option<String>,
    /// Абсолютный путь к сохранённому файлу
    pub file: String,
    /// Размер файла в байтах
    pub size: u64,
    /// Момент добавления, мс с начала эпохи
    pub added_at: u64,
}

/// Запрос от интерфейса на сохранение трека
#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CacheRequest {
    pub provider_id: String,
    pub track_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
    pub cover: Option<String>,
}

/// Итог пакетного сохранения
#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct CacheStats {
    pub count: usize,
    pub bytes: u64,
    /// Папка, где лежит кэш (чтобы показать пользователю в настройках)
    pub path: String,
}

/// Итог пакетного сохранения
#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct CacheBatchResult {
    pub added: usize,
    pub skipped: usize,
    pub failed: Vec<String>,
}

// ---------- Пути ----------

/// Папка кэша: `<app_cache>/offline`
fn cache_root(app: &AppHandle) -> Result<PathBuf, String> {
    let base = app
        .path()
        .app_cache_dir()
        .map_err(|e| format!("Не удалось найти папку кэша: {e}"))?;
    Ok(base.join("offline"))
}

/// Папка с самими файлами: `<app_cache>/offline/audio`
fn audio_dir(root: &Path) -> PathBuf {
    root.join("audio")
}

/// Файл индекса: `<app_cache>/offline/index.json`
fn index_path(root: &Path) -> PathBuf {
    root.join("index.json")
}

/// Блокировка индекса. Отравленный mutex не должен ронять приложение —
/// восстанавливаемся и работаем дальше.
fn lock_index() -> std::sync::MutexGuard<'static, ()> {
    INDEX_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

// ---------- Индекс ----------

/// Читает индекс. Нет файла — пустой список, битый JSON — тоже пустой список.
fn read_index(root: &Path) -> Vec<CacheItem> {
    let Ok(text) = std::fs::read_to_string(index_path(root)) else {
        return Vec::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

/// Пишет индекс атомарно: сначала во временный файл, потом переименование.
fn write_index(root: &Path, items: &[CacheItem]) -> Result<(), String> {
    let path = index_path(root);
    let tmp = root.join("index.json.tmp");
    let text = serde_json::to_string_pretty(items)
        .map_err(|e| format!("Не удалось подготовить индекс: {e}"))?;
    std::fs::write(&tmp, text).map_err(|e| format!("Не удалось записать индекс: {e}"))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("Не удалось сохранить индекс: {e}"))?;
    Ok(())
}

// ---------- Имена файлов ----------

/// Расширение аудиофайла по ссылке. Без понятного расширения считаем, что это mp3.
fn extension_for(url: &str) -> &'static str {
    let path = url.split('?').next().unwrap_or("");
    let path = path.split('#').next().unwrap_or(path);
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "mp3" => "mp3",
        "m4a" => "m4a",
        "mp4" => "mp4",
        "opus" => "opus",
        "ogg" => "ogg",
        _ => "mp3",
    }
}

/// Имя файла в кэше: `<provider>-<md5 трека>.<ext>`.
/// Идентификатор трека может содержать `/` и `:`, поэтому его хешируем.
fn safe_name(provider_id: &str, track_id: &str, ext: &str) -> String {
    let provider: String = provider_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let provider = if provider.is_empty() {
        "track".to_string()
    } else {
        provider
    };
    let hash = md5::compute(track_id.as_bytes());
    format!("{provider}-{hash:x}.{ext}")
}

/// Полный идентификатор записи в кэше
fn build_id(provider_id: &str, track_id: &str) -> String {
    format!("{provider_id}:{track_id}")
}

// ---------- Скачивание ----------

/// Скачивает файл по ссылке во временный `.part`, потом переименовывает.
fn download_to(url: &str, part: &Path, final_path: &Path) -> Result<u64, String> {
    let agent = crate::proxy::agent(300);
    let mut resp = agent
        .get(url)
        .header("User-Agent", UA)
        .call()
        .map_err(|e| format!("Не удалось скачать: {}", crate::proxy::describe_error(&e)))?;

    if !resp.status().is_success() {
        return Err(format!("Сервер ответил кодом {}", resp.status().as_u16()));
    }

    // Размер известен заранее — проверяем до скачивания
    if let Some(len) = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok())
    {
        if len > MAX_FILE_SIZE {
            return Err("Слишком большой файл".into());
        }
    }

    let mut reader = resp
        .body_mut()
        .with_config()
        .limit(MAX_FILE_SIZE + 1)
        .reader();
    let mut file =
        std::fs::File::create(part).map_err(|e| format!("Не удалось создать файл кэша: {e}"))?;
    let mut buf = vec![0u8; 64 * 1024];
    let mut total: u64 = 0;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("Ошибка скачивания: {e}"))?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > MAX_FILE_SIZE {
            return Err("Слишком большой файл".into());
        }
        file.write_all(&buf[..n])
            .map_err(|e| format!("Не удалось записать файл: {e}"))?;
    }
    drop(file);

    std::fs::rename(part, final_path).map_err(|e| format!("Не удалось сохранить файл: {e}"))?;
    Ok(total)
}

/// Просит у сервиса ссылку на аудио трека
async fn resolve_url(app: &AppHandle, req: &CacheRequest) -> Result<String, String> {
    match req.provider_id.as_str() {
        "yandex" => crate::yandex::yandex_stream_url(app.clone(), req.track_id.clone()).await,
        "soundcloud" => {
            let s = crate::soundcloud::sc_resolve(app.clone(), req.track_id.clone()).await?;
            if s.kind != "direct" {
                return Err("Поток HLS нельзя сохранить".into());
            }
            Ok(s.url)
        }
        "spotify" => crate::spotify::spotify_preview(app.clone(), req.track_id.clone()).await,
        "ytmusic" => {
            let s = crate::ytmusic::yt_resolve(app.clone(), req.track_id.clone()).await?;
            Ok(s.url)
        }
        other => Err(format!("Сервис «{other}» не умеет сохранять треки офлайн")),
    }
}

/// Текущее время в миллисекундах с начала эпохи
fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Сохраняет трек. Возвращает запись и признак «уже был в кэше».
async fn add_one(app: AppHandle, req: CacheRequest) -> Result<(CacheItem, bool), String> {
    if req.provider_id == "local" {
        return Err("Локальный файл и так на диске".into());
    }
    if req.track_id.trim().is_empty() {
        return Err("Пустой идентификатор трека".into());
    }

    let id = build_id(&req.provider_id, &req.track_id);
    let root = cache_root(&app)?;

    // Уже сохранён — второй раз не качаем
    {
        let _guard = lock_index();
        let items = read_index(&root);
        if let Some(found) = items.iter().find(|i| i.id == id) {
            if Path::new(&found.file).exists() {
                return Ok((found.clone(), true));
            }
        }
    }

    let url = resolve_url(&app, &req).await?;
    let ext = extension_for(&url);
    let name = safe_name(&req.provider_id, &req.track_id, ext);

    let audio = audio_dir(&root);
    std::fs::create_dir_all(&audio).map_err(|e| format!("Не удалось создать папку кэша: {e}"))?;
    let final_path = audio.join(&name);
    let part = audio.join(format!("{name}.part"));

    let dl_url = url.clone();
    let dl_part = part.clone();
    let dl_final = final_path.clone();
    let downloaded =
        tauri::async_runtime::spawn_blocking(move || download_to(&dl_url, &dl_part, &dl_final))
            .await
            .map_err(|e| format!("Ошибка загрузки: {e}"))?;

    let size = match downloaded {
        Ok(size) => size,
        Err(e) => {
            // Недоскачанный файл не оставляем
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
    };

    let item = CacheItem {
        id,
        provider_id: req.provider_id.clone(),
        track_id: req.track_id.clone(),
        title: req.title.clone(),
        artist: req.artist.clone(),
        album: req.album.clone(),
        duration: req.duration,
        cover: req.cover.clone(),
        file: final_path.to_string_lossy().to_string(),
        size,
        added_at: now_ms(),
    };

    {
        let _guard = lock_index();
        let mut items = read_index(&root);
        items.retain(|i| i.id != item.id);
        items.push(item.clone());
        write_index(&root, &items)?;
    }

    Ok((item, false))
}

// ---------- Команды ----------

/// Сохранённые треки
#[tauri::command]
pub fn cache_list(app: AppHandle) -> Vec<CacheItem> {
    let Ok(root) = cache_root(&app) else {
        return Vec::new();
    };
    let _guard = lock_index();
    read_index(&root)
}

/// Скачать один трек. Повторный вызов ничего не делает — отдаёт прежнюю запись.
#[tauri::command]
pub async fn cache_add(app: AppHandle, req: CacheRequest) -> Result<CacheItem, String> {
    let (item, _) = add_one(app, req).await?;
    Ok(item)
}

/// Скачать несколько треков. Ошибка одного не мешает остальным.
#[tauri::command]
pub async fn cache_add_many(app: AppHandle, reqs: Vec<CacheRequest>) -> CacheBatchResult {
    let mut result = CacheBatchResult::default();
    for req in reqs {
        let title = if req.title.trim().is_empty() {
            req.artist.clone()
        } else {
            req.title.clone()
        };
        match add_one(app.clone(), req).await {
            Ok((_, true)) => result.skipped += 1,
            Ok((_, false)) => result.added += 1,
            Err(e) => result.failed.push(format!("{title} — {e}")),
        }
    }
    result
}

/// Удалить один трек из кэша
#[tauri::command]
pub fn cache_remove(app: AppHandle, id: String) -> Result<(), String> {
    let root = cache_root(&app)?;
    let _guard = lock_index();
    let items = read_index(&root);
    let Some(item) = items.iter().find(|i| i.id == id) else {
        return Err("Трек не найден в кэше".into());
    };
    let file = item.file.clone();
    let _ = std::fs::remove_file(&file);
    let rest: Vec<CacheItem> = items.into_iter().filter(|i| i.id != id).collect();
    write_index(&root, &rest)
}

/// Удалить весь кэш: файлы и индекс
#[tauri::command]
pub fn cache_clear(app: AppHandle) -> Result<String, String> {
    let root = cache_root(&app)?;
    let _guard = lock_index();
    let audio = audio_dir(&root);
    let mut busy = 0usize;
    if let Ok(entries) = std::fs::read_dir(&audio) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                // Занятый проигрывателем файл Windows не даст удалить — считаем и предупредим
                if std::fs::remove_file(&path).is_err() {
                    busy += 1;
                }
            }
        }
    }
    let _ = std::fs::remove_file(index_path(&root));
    let _ = std::fs::remove_file(root.join("index.json.tmp"));
    Ok(if busy == 0 {
        "Кэш очищен".to_string()
    } else {
        format!(
            "Кэш очищен. {busy} файл(ов) заняты проигрывателем — они удалятся при следующей очистке."
        )
    })
}

/// Сводка по кэшу
#[tauri::command]
pub fn cache_stats(app: AppHandle) -> CacheStats {
    let Ok(root) = cache_root(&app) else {
        return CacheStats::default();
    };
    let _guard = lock_index();
    let items = read_index(&root);
    let mut bytes = 0u64;
    for item in &items {
        // Размер берём с диска: индекс мог устареть
        bytes += std::fs::metadata(&item.file)
            .map(|m| m.len())
            .unwrap_or(item.size);
    }
    CacheStats {
        count: items.len(),
        bytes,
        path: root.to_string_lossy().to_string(),
    }
}

/// Путь к сохранённому файлу по идентификатору записи
#[tauri::command]
pub fn cache_path(app: AppHandle, id: String) -> Option<String> {
    let root = cache_root(&app).ok()?;
    let _guard = lock_index();
    let items = read_index(&root);
    let item = items.iter().find(|i| i.id == id)?;
    if Path::new(&item.file).exists() {
        Some(item.file.clone())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Папка для теста: уникальная, чтобы тесты не мешали друг другу
    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("kuro-cache-test-{tag}-{nanos}"));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn extension_from_url() {
        assert_eq!(
            extension_for("https://music.example/get-mp3/123/456"),
            "mp3"
        );
        assert_eq!(extension_for("https://cdn.example/track.m4a?x=1"), "m4a");
        assert_eq!(extension_for("https://cdn.example/track.opus#part"), "opus");
        assert_eq!(extension_for("https://cdn.example/track.ogg"), "ogg");
        assert_eq!(extension_for("https://cdn.example/stream.mp4"), "mp4");
        // без расширения — mp3
        assert_eq!(extension_for("https://cdn.example/audio"), "mp3");
        assert_eq!(extension_for(""), "mp3");
    }

    #[test]
    fn file_name_is_safe() {
        let name = safe_name("soundcloud", "abc/def:123", "mp3");
        assert!(name.starts_with("soundcloud-"));
        assert!(name.ends_with(".mp3"));
        assert!(!name.contains('/'));
        assert!(!name.contains(':'));
        assert!(!name.contains('\\'));
        // один и тот же трек — одно и то же имя
        assert_eq!(name, safe_name("soundcloud", "abc/def:123", "mp3"));
        // разные треки — разные имена
        assert_ne!(name, safe_name("soundcloud", "other", "mp3"));
    }

    #[test]
    fn builds_id() {
        assert_eq!(build_id("yandex", "12345"), "yandex:12345");
        assert_eq!(build_id("local", "C:/song.mp3"), "local:C:/song.mp3");
    }

    #[test]
    fn index_round_trip() {
        let dir = temp_dir("index");
        // индекса ещё нет — пустой список
        assert!(read_index(&dir).is_empty());

        let item = CacheItem {
            id: "yandex:1".into(),
            provider_id: "yandex".into(),
            track_id: "1".into(),
            title: "Песня".into(),
            artist: "Исполнитель".into(),
            album: "Альбом".into(),
            duration: 123.5,
            cover: None,
            file: "C:/cache/yandex-1.mp3".into(),
            size: 4096,
            added_at: 1700000000000,
        };
        write_index(&dir, &[item.clone()]).unwrap();

        let items = read_index(&dir);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "yandex:1");
        assert_eq!(items[0].title, "Песня");
        assert_eq!(items[0].size, 4096);
        // временный файл не остался
        assert!(!dir.join("index.json.tmp").exists());

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn broken_index_is_empty() {
        let dir = temp_dir("broken");
        std::fs::write(dir.join("index.json"), "{ это не json").unwrap();
        assert!(read_index(&dir).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
