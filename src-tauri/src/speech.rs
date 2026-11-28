//! Распознавание речи (транскрибация) через OpenAI-совместимый API.
//!
//! Плеер сам определяет слова песни и их тайминги: аудиофайл из оффлайн-кэша
//! или из папки с музыкой отправляется на сервис распознавания, а ответ
//! приходит с текстом, списком слов и таймингами каждого слова.
//!
//! Формат запроса — тот же, что у OpenAI: `POST {base_url}/audio/transcriptions`
//! с multipart-телом (`model`, `response_format`, `timestamp_granularities[]`
//! и сам файл в поле `file`).

use crate::proxy;
use serde::{Deserialize, Serialize};
use std::path::Path;
use tauri::AppHandle;

/// Максимальный размер аудиофайла, который отправляем на сервис
const MAX_FILE_SIZE: u64 = 24 * 1024 * 1024;

/// Адрес сервиса, если пользователь не задал свой
const DEFAULT_BASE_URL: &str = "https://api.openai.com/v1";

/// Модель распознавания
const MODEL: &str = "whisper-1";

/// Параметры распознавания
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpeechQuery {
    /// Путь к локальному аудиофайлу (из оффлайн-кэша или папки с музыкой)
    pub path: String,
    /// Ключ API
    pub api_key: String,
    /// Адрес сервиса, например «https://api.openai.com/v1»
    pub base_url: String,
    /// Язык записи: «ru»/«en» или пусто — не передавать
    pub language: Option<String>,
    /// Подсказка: название трека, исполнитель или известный текст
    pub prompt: Option<String>,
}

/// Результат распознавания
#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct SpeechResult {
    /// Весь распознанный текст
    pub text: String,
    /// Слова с таймингами
    pub words: Vec<SpeechWord>,
    /// Длительность записи, сек
    pub duration: f64,
}

/// Слово с таймингом
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SpeechWord {
    /// Начало слова, сек
    pub start: f64,
    /// Конец слова, сек
    pub end: f64,
    /// Само слово
    pub text: String,
}

/// Разбирает ответ сервиса в результат распознавания
///
/// Ответ может прийти в разном виде: у OpenAI есть `words`, `text` и
/// `duration`, у совместимых сервисов — только `text`. Отсутствующие поля
/// не считаются ошибкой.
fn parse_transcription(body: &str) -> Result<SpeechResult, String> {
    let value: serde_json::Value = serde_json::from_str(body)
        .map_err(|e| format!("Не удалось разобрать ответ сервиса распознавания: {e}"))?;

    // Слова с таймингами
    let mut words: Vec<SpeechWord> = Vec::new();
    if let Some(list) = value.get("words").and_then(|w| w.as_array()) {
        for item in list {
            let text = item
                .get("word")
                .and_then(|w| w.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if text.is_empty() {
                continue;
            }
            let start = item.get("start").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let end = item.get("end").and_then(|v| v.as_f64()).unwrap_or(start);
            words.push(SpeechWord { start, end, text });
        }
    }

    // Текст: если сервис его не прислал — собираем из слов
    let mut text = value
        .get("text")
        .and_then(|t| t.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if text.is_empty() && !words.is_empty() {
        text = words
            .iter()
            .map(|w| w.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
    }

    // Длительность: число или строка с числом
    let duration = value
        .get("duration")
        .and_then(|d| d.as_f64())
        .or_else(|| {
            value
                .get("duration")
                .and_then(|d| d.as_str())
                .and_then(|s| s.trim().parse::<f64>().ok())
        })
        .unwrap_or(0.0);

    Ok(SpeechResult {
        text,
        words,
        duration,
    })
}

/// MIME-тип аудиофайла по расширению
fn content_type_for(path: &str) -> &'static str {
    let ext = Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "wav" | "wave" => "audio/wav",
        "ogg" | "oga" => "audio/ogg",
        "opus" => "audio/ogg",
        "flac" => "audio/flac",
        "webm" => "audio/webm",
        _ => "audio/mpeg",
    }
}

/// Имя файла в multipart-части: сервис определяет формат по расширению
fn file_name_for(path: &str) -> &'static str {
    let ext = Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "wav" | "wave" => "audio.wav",
        "ogg" | "oga" | "opus" => "audio.ogg",
        "flac" => "audio.flac",
        "webm" => "audio.webm",
        _ => "audio.mp3",
    }
}

/// Граница multipart-тела: делаем её уникальной для каждого запроса
fn make_boundary() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("----KuroBoundary{nanos:x}{:x}", std::process::id())
}

/// Собирает multipart-тело запроса вручную
///
/// В ureq 3 мультипарт живёт за отдельным признаком компиляции, поэтому тело
/// собирается вручную: граница, обычные поля, файл и завершающая граница.
fn build_multipart(
    boundary: &str,
    fields: &[(String, String)],
    file_name: &str,
    file_type: &str,
    file: &[u8],
) -> Vec<u8> {
    let mut body: Vec<u8> = Vec::with_capacity(file.len() + 1024);
    for (name, value) in fields {
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"
            )
            .as_bytes(),
        );
    }
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{file_name}\"\r\nContent-Type: {file_type}\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(file);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

/// Обрезает текст ответа сервиса, чтобы ошибка не была огромной
fn short(text: &str) -> String {
    let clean = text.trim();
    if clean.chars().count() <= 300 {
        return clean.to_string();
    }
    let cut: String = clean.chars().take(300).collect();
    format!("{cut}…")
}

/// Распознаёт речь в аудиофайле
fn transcribe(query: &SpeechQuery) -> Result<SpeechResult, String> {
    // Файл должен существовать
    let path = Path::new(query.path.trim());
    if !path.is_file() {
        return Err("Файл не найден".into());
    }

    // Слишком большой файл сервис не примет
    let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    if size > MAX_FILE_SIZE {
        return Err("Файл слишком большой для распознавания (максимум 25 МБ)".into());
    }

    // Ключ обязателен
    let api_key = query.api_key.trim();
    if api_key.is_empty() {
        return Err("Не указан ключ API".into());
    }

    // Адрес сервиса
    let base = query.base_url.trim();
    let base = if base.is_empty() {
        DEFAULT_BASE_URL
    } else {
        base
    };
    let url = format!("{}/audio/transcriptions", base.trim_end_matches('/'));

    // Читаем файл целиком: multipart-тело собирается в памяти
    let file = std::fs::read(path).map_err(|e| format!("Не удалось прочитать файл: {e}"))?;

    // Поля запроса
    let mut fields: Vec<(String, String)> = vec![
        ("model".into(), MODEL.into()),
        ("response_format".into(), "verbose_json".into()),
        ("timestamp_granularities[]".into(), "word".into()),
    ];
    if let Some(lang) = query.language.as_deref().map(str::trim) {
        if !lang.is_empty() {
            fields.push(("language".into(), lang.to_string()));
        }
    }
    if let Some(prompt) = query.prompt.as_deref().map(str::trim) {
        if !prompt.is_empty() {
            fields.push(("prompt".into(), prompt.to_string()));
        }
    }

    // Собираем и отправляем запрос
    let boundary = make_boundary();
    let body = build_multipart(
        &boundary,
        &fields,
        file_name_for(query.path.trim()),
        content_type_for(query.path.trim()),
        &file,
    );

    let agent = proxy::agent(120);
    let mut response = agent
        .post(&url)
        .header("Authorization", &format!("Bearer {api_key}"))
        .header(
            "Content-Type",
            &format!("multipart/form-data; boundary={boundary}"),
        )
        .send(&body)
        .map_err(|e| {
            format!(
                "Не удалось связаться с сервисом распознавания: {}",
                proxy::describe_error(&e)
            )
        })?;

    let status = response.status();
    let text = response
        .body_mut()
        .with_config()
        .limit(1024 * 1024)
        .read_to_string()
        .unwrap_or_default();

    if !status.is_success() {
        return Err(format!(
            "API вернул ошибку {}: {}",
            status.as_u16(),
            short(&text)
        ));
    }

    parse_transcription(&text)
}

/// Распознаёт речь в аудиофайле: слова песни и их тайминги
///
/// Запрос уходит в отдельном потоке, чтобы интерфейс не замирал.
#[tauri::command]
pub async fn transcribe_speech(app: AppHandle, query: SpeechQuery) -> Result<SpeechResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        // AppHandle здесь не нужен, но команда принимает его, как и остальные
        let _ = &app;
        transcribe(&query)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_verbose_json() {
        let body = r#"{"text":"Hello world","duration":2.5,"words":[{"word":"Hello","start":0.0,"end":0.5},{"word":"world","start":0.5,"end":1.2}]}"#;
        let r = parse_transcription(body).expect("ответ должен разбираться");
        assert_eq!(r.text, "Hello world");
        assert_eq!(r.duration, 2.5);
        assert_eq!(r.words.len(), 2);
        assert_eq!(r.words[0].text, "Hello");
        assert_eq!(r.words[0].start, 0.0);
        assert_eq!(r.words[0].end, 0.5);
        assert_eq!(r.words[1].text, "world");
        assert_eq!(r.words[1].start, 0.5);
        assert_eq!(r.words[1].end, 1.2);
    }

    #[test]
    fn parses_response_without_words() {
        let r =
            parse_transcription(r#"{"text":"просто текст"}"#).expect("ответ должен разбираться");
        assert_eq!(r.text, "просто текст");
        assert!(r.words.is_empty());
        assert_eq!(r.duration, 0.0);
    }

    #[test]
    fn parses_response_without_text() {
        let body = r#"{"words":[{"word":"a","start":1.0,"end":1.5}]}"#;
        let r = parse_transcription(body).expect("ответ должен разбираться");
        assert_eq!(r.text, "a");
        assert_eq!(r.words.len(), 1);
    }

    #[test]
    fn picks_content_type_by_extension() {
        assert_eq!(content_type_for("song.mp3"), "audio/mpeg");
        assert_eq!(content_type_for("song.m4a"), "audio/mpeg");
        assert_eq!(content_type_for("song.aac"), "audio/mpeg");
        assert_eq!(content_type_for("song.wav"), "audio/wav");
        assert_eq!(content_type_for("song.ogg"), "audio/ogg");
        assert_eq!(content_type_for("song.oga"), "audio/ogg");
        assert_eq!(content_type_for("song.opus"), "audio/ogg");
        assert_eq!(content_type_for("song.flac"), "audio/flac");
        assert_eq!(content_type_for("song.webm"), "audio/webm");
        assert_eq!(content_type_for("song.xyz"), "audio/mpeg");
    }

    #[test]
    fn builds_multipart_body() {
        let fields = vec![("model".to_string(), "whisper-1".to_string())];
        let body = build_multipart("BOUND", &fields, "audio.mp3", "audio/mpeg", b"DATA");
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains(
            "--BOUND\r\nContent-Disposition: form-data; name=\"model\"\r\n\r\nwhisper-1\r\n"
        ));
        assert!(text.contains("name=\"file\"; filename=\"audio.mp3\""));
        assert!(text.contains("Content-Type: audio/mpeg"));
        assert!(text.ends_with("\r\n--BOUND--\r\n"));
        assert!(text.contains("DATA"));
    }

    #[test]
    fn truncates_long_error_text() {
        let long = "я".repeat(500);
        let cut = short(&long);
        assert_eq!(cut.chars().count(), 301);
        assert!(cut.ends_with('…'));
    }
}
