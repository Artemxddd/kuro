//! Протокол stream:// — отдаёт звук плееру частями (Range) и с заголовком CORS.
//!
//! Зачем: эквалайзер и спектр работают через Web Audio, а Web Audio выдаёт тишину для звука
//! с чужих адресов без CORS. Поэтому и локальные файлы, и потоки Яндекса идут через ядро:
//!   stream://localhost/f:<путь к файлу>   — файл с диска
//!   stream://localhost/u:<адрес>          — поток из интернета (Яндекс Музыка)
//!   stream://localhost/h:<base64 адреса>  — манифест HLS (SoundCloud)
//!   stream://localhost/s:<base64 адреса>  — сегмент HLS
//! На Windows WebView2 видит это как http://stream.localhost/...

use crate::proxy;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use percent_encoding::percent_decode_str;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use tauri::http::{header, Request, Response, StatusCode};
use url::Url;

/// Сколько байт отдавать за один запрос: браузер сам догрузит следующие куски
const CHUNK: u64 = 1024 * 1024;

fn mime(path: &str) -> &'static str {
    let p = path.to_ascii_lowercase();
    if p.ends_with(".mp3") {
        "audio/mpeg"
    } else if p.ends_with(".flac") {
        "audio/flac"
    } else if p.ends_with(".ogg") || p.ends_with(".opus") {
        "audio/ogg"
    } else if p.ends_with(".m4a") || p.ends_with(".aac") || p.ends_with(".mp4") {
        "audio/mp4"
    } else if p.ends_with(".wav") {
        "audio/wav"
    } else {
        "application/octet-stream"
    }
}

/// "bytes=100-" → (100, None); "bytes=100-200" → (100, Some(200))
fn parse_range(req: &Request<Vec<u8>>) -> Option<(u64, Option<u64>)> {
    let v = req.headers().get(header::RANGE)?.to_str().ok()?;
    let r = v.strip_prefix("bytes=")?.split(',').next()?;
    let (a, b) = r.split_once('-')?;
    let start = a.trim().parse().ok()?;
    let end = b.trim().parse().ok();
    Some((start, end))
}

fn base(status: StatusCode) -> tauri::http::response::Builder {
    Response::builder()
        .status(status)
        .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
        .header(
            header::ACCESS_CONTROL_EXPOSE_HEADERS,
            "Content-Range, Content-Length, Accept-Ranges",
        )
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CACHE_CONTROL, "no-store")
}

fn error(status: StatusCode, msg: &str) -> Response<Vec<u8>> {
    base(status).body(msg.as_bytes().to_vec()).unwrap()
}

fn serve_file(path: &str, range: Option<(u64, Option<u64>)>) -> Response<Vec<u8>> {
    let Ok(mut f) = File::open(path) else {
        return error(StatusCode::NOT_FOUND, "file not found");
    };
    let total = f.metadata().map(|m| m.len()).unwrap_or(0);
    if total == 0 {
        return error(StatusCode::NOT_FOUND, "empty file");
    }
    let (start, end) = match range {
        Some((s, e)) => (
            s.min(total - 1),
            e.unwrap_or(total - 1).min(total - 1).min(s + CHUNK - 1),
        ),
        None => (0, (CHUNK - 1).min(total - 1)),
    };
    let len = end - start + 1;
    let mut buf = vec![0u8; len as usize];
    if f.seek(SeekFrom::Start(start)).is_err() || f.read_exact(&mut buf).is_err() {
        return error(StatusCode::INTERNAL_SERVER_ERROR, "read error");
    }
    base(StatusCode::PARTIAL_CONTENT)
        .header(header::CONTENT_TYPE, mime(path))
        .header(
            header::CONTENT_RANGE,
            format!("bytes {start}-{end}/{total}"),
        )
        .header(header::CONTENT_LENGTH, len.to_string())
        .body(buf)
        .unwrap()
}

fn serve_remote(url: &str, range: Option<(u64, Option<u64>)>) -> Response<Vec<u8>> {
    let (start, end) = match range {
        Some((s, Some(e))) => (s, e.min(s + CHUNK - 1)),
        Some((s, None)) => (s, s + CHUNK - 1),
        None => (0, CHUNK - 1),
    };
    let agent: ureq::Agent = proxy::agent(30);
    let resp = agent
        .get(url)
        .header("Range", &format!("bytes={start}-{end}"))
        .call();
    let mut resp = match resp {
        Ok(r) => r,
        Err(e) => return error(StatusCode::BAD_GATEWAY, &e.to_string()),
    };
    let status = resp.status();
    let headers = resp.headers().clone();
    let mut body = Vec::new();
    if resp
        .body_mut()
        .as_reader()
        .take(CHUNK + 1024)
        .read_to_end(&mut body)
        .is_err()
    {
        return error(StatusCode::BAD_GATEWAY, "stream interrupted");
    }
    let mut b = base(StatusCode::from_u16(status.as_u16()).unwrap_or(StatusCode::OK));
    for h in [header::CONTENT_TYPE, header::CONTENT_RANGE] {
        if let Some(v) = headers.get(&h).and_then(|v| v.to_str().ok()) {
            b = b.header(h, v);
        }
    }
    b.header(header::CONTENT_LENGTH, body.len().to_string())
        .body(body)
        .unwrap()
}

/// Убирает из пути префикс «./» и ведущий слэш
fn strip_prefix(spec: &str) -> &str {
    spec.trim_start_matches("./").trim_start_matches('/')
}

/// Обработчик протокола (вызывается в отдельном потоке, чтобы не держать интерфейс)
pub fn handle(request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    if request.method() == "OPTIONS" {
        return base(StatusCode::NO_CONTENT)
            .header(header::ACCESS_CONTROL_ALLOW_HEADERS, "Range")
            .body(Vec::new())
            .unwrap();
    }
    let raw = request.uri().path().trim_start_matches('/');
    // Плеер (hls.js) может оставить в адресе префикс «./» — отбрасываем его,
    // иначе путь не совпадёт ни с одним префиксом и запрос уйдёт в ошибку
    let spec = percent_decode_str(raw).decode_utf8_lossy();
    let spec = strip_prefix(&spec);
    let range = parse_range(&request);
    if let Some(path) = spec.strip_prefix("f:") {
        serve_file(path, range)
    } else if let Some(url) = spec.strip_prefix("u:") {
        if !url.starts_with("https://") {
            return error(StatusCode::FORBIDDEN, "only https");
        }
        serve_remote(url, range)
    } else if let Some(enc) = spec.strip_prefix("h:") {
        serve_hls(enc)
    } else if let Some(enc) = spec.strip_prefix("s:") {
        serve_segment(enc, range)
    } else {
        error(StatusCode::BAD_REQUEST, "bad stream path")
    }
}

// ---------------- HLS ----------------

const HLS_UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";

fn decode_b64(s: &str) -> Option<String> {
    String::from_utf8(URL_SAFE_NO_PAD.decode(s.as_bytes()).ok()?).ok()
}

/// Отдельный клиент для HLS: у CDN свой User-Agent и подписанные ссылки
fn hls_agent() -> ureq::Agent {
    proxy::agent(30)
}

/// Манифест HLS: скачиваем и переписываем адреса сегментов на наш прокси,
/// чтобы браузер получал их с CORS-заголовками (у CDN их нет)
fn serve_hls(encoded: &str) -> Response<Vec<u8>> {
    let Some(url) = decode_b64(encoded) else {
        return error(StatusCode::BAD_REQUEST, "bad hls path");
    };
    if !url.starts_with("https://") {
        return error(StatusCode::FORBIDDEN, "only https");
    }
    let agent = hls_agent();
    let Ok(mut r) = agent.get(&url).header("User-Agent", HLS_UA).call() else {
        return error(StatusCode::BAD_GATEWAY, "hls manifest unavailable");
    };
    if !r.status().is_success() {
        return error(StatusCode::BAD_GATEWAY, "hls manifest error");
    }
    let Ok(text) = r.body_mut().read_to_string() else {
        return error(StatusCode::BAD_GATEWAY, "hls manifest broken");
    };
    let base_url = Url::parse(&url).ok();
    let out = rewrite_manifest(&text, base_url.as_ref());

    base(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/vnd.apple.mpegurl")
        .header(header::CONTENT_LENGTH, out.len().to_string())
        .body(out.into_bytes())
        .unwrap()
}

/// Переписывает адреса в манифесте HLS на наш прокси:
/// сегменты → ./s:<адрес>, вложенные плейлисты → ./h:<адрес>
///
/// Перед префиксом ставится «./»: иначе «s:…» выглядит для браузера как
/// адрес с однобуквенной схемой (буква диска Windows) и вместо нашего прокси
/// он идёт в file:///S:/… — плеер получает ошибку загрузки фрагмента.
fn rewrite_manifest(text: &str, base_url: Option<&Url>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut variant_next = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix('#') {
            // Внутри атрибутов URI="…" тоже нужно переписать адрес
            if rest.starts_with("EXT-X-MAP")
                || rest.starts_with("EXT-X-KEY")
                || rest.starts_with("EXT-X-MEDIA")
            {
                out.push_str(&rewrite_attrs(trimmed, base_url));
            } else {
                out.push_str(trimmed);
            }
            out.push('\n');
            variant_next = rest.starts_with("EXT-X-STREAM-INF");
            continue;
        }
        // Обычная строка — адрес: вложенный плейлист или сегмент
        let abs = base_url
            .and_then(|b| b.join(trimmed).ok())
            .map(|u| u.to_string())
            .unwrap_or_else(|| trimmed.to_string());
        let prefix = if variant_next { "h:" } else { "s:" };
        out.push_str("./");
        out.push_str(prefix);
        out.push_str(&URL_SAFE_NO_PAD.encode(abs.as_bytes()));
        out.push('\n');
        variant_next = false;
    }
    out
}

/// Переписывает URI="…" внутри строки манифеста
fn rewrite_attrs(line: &str, base_url: Option<&Url>) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(p) = rest.find("URI=\"") {
        out.push_str(&rest[..p + 5]);
        let tail = &rest[p + 5..];
        let Some(end) = tail.find('"') else {
            out.push_str(tail);
            return out;
        };
        let raw = &tail[..end];
        let abs = base_url
            .and_then(|b| b.join(raw).ok())
            .map(|u| u.to_string())
            .unwrap_or_else(|| raw.to_string());
        // Внутри атрибута тоже нужен префикс сегмента: иначе адрес не опознаётся
        out.push_str("./s:");
        out.push_str(&URL_SAFE_NO_PAD.encode(abs.as_bytes()));
        out.push('"');
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    out
}

/// Сегмент потока: отдаём как есть, с поддержкой Range
fn serve_segment(encoded: &str, range: Option<(u64, Option<u64>)>) -> Response<Vec<u8>> {
    let Some(url) = decode_b64(encoded) else {
        return error(StatusCode::BAD_REQUEST, "bad segment path");
    };
    if !url.starts_with("https://") {
        return error(StatusCode::FORBIDDEN, "only https");
    }
    let (start, end) = match range {
        Some((s, Some(e))) => (s, e.min(s + CHUNK - 1)),
        Some((s, None)) => (s, s + CHUNK - 1),
        None => (0, CHUNK - 1),
    };
    let agent = hls_agent();
    let Ok(mut resp) = agent
        .get(&url)
        .header("User-Agent", HLS_UA)
        .header("Range", &format!("bytes={start}-{end}"))
        .call()
    else {
        return error(StatusCode::BAD_GATEWAY, "segment unavailable");
    };
    let status = resp.status();
    let mut body = Vec::new();
    if resp
        .body_mut()
        .as_reader()
        .take(CHUNK + 1024)
        .read_to_end(&mut body)
        .is_err()
    {
        return error(StatusCode::BAD_GATEWAY, "segment interrupted");
    }
    let mut b = base(StatusCode::from_u16(status.as_u16()).unwrap_or(StatusCode::OK));
    if let Some(v) = resp
        .headers()
        .get(&header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
    {
        b = b.header(header::CONTENT_TYPE, v);
    } else {
        b = b.header(header::CONTENT_TYPE, "video/mp4");
    }
    b.header(header::CONTENT_LENGTH, body.len().to_string())
        .body(body)
        .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_rewrites_segments_and_variants() {
        let manifest = "#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-MAP:URI=\"init.mp4\"\n#EXTINF:10.0,\ndata000.m4s\n#EXT-X-STREAM-INF:BANDWIDTH=1\nchild.m3u8\n";
        let base = Url::parse("https://cdn.example.com/audio/aac/stream/playlist.m3u8").unwrap();
        let out = rewrite_manifest(manifest, Some(&base));

        // Сегменты получают префикс s:, вложенный плейлист — h:
        assert!(out.contains("\n./s:"));
        assert!(out.contains("\n./h:"));
        // Адреса становятся абсолютными и кодируются
        assert!(out.contains(
            &URL_SAFE_NO_PAD
                .encode("https://cdn.example.com/audio/aac/stream/data000.m4s".as_bytes())
        ));
        // Инициализационный сегмент переписывается внутри атрибута
        assert!(out.contains(
            &URL_SAFE_NO_PAD.encode("https://cdn.example.com/audio/aac/stream/init.mp4".as_bytes())
        ));
        // Теги сохраняются
        assert!(out.contains("#EXTINF:10.0,"));
    }

    /// Адреса сегментов должны оставаться относительными
    ///
    /// «s:…» без «./» браузер читает как адрес с однобуквенной схемой —
    /// то есть как букву диска Windows, и файл ищется в file:///S:/…
    #[test]
    fn segment_paths_stay_relative() {
        let manifest = "#EXTM3U\n#EXT-X-MAP:URI=\"init.mp4\"\n#EXTINF:10.0,\ndata000.m4s\n";
        let base = Url::parse("https://cdn.example.com/audio/playlist.m3u8").unwrap();
        let out = rewrite_manifest(manifest, Some(&base));
        for line in out.lines() {
            if line.starts_with('#') {
                continue;
            }
            assert!(
                line.starts_with("./"),
                "адрес должен быть относительным: {line}"
            );
            assert!(
                !line.starts_with("//"),
                "адрес не должен быть протокол-относительным: {line}"
            );
        }
        assert!(out.contains("URI=\"./s:"));
        // Инициализационный сегмент тоже получает префикс сегмента
        assert!(out.contains(&format!(
            "URI=\"./s:{}",
            URL_SAFE_NO_PAD.encode("https://cdn.example.com/audio/init.mp4".as_bytes())
        )));
    }

    /// Плеер может оставить «./» в начале пути — такой запрос надо обслужить
    #[test]
    fn accepts_paths_with_dot_slash() {
        assert_eq!(strip_prefix("./s:abc"), "s:abc");
        assert_eq!(strip_prefix("s:abc"), "s:abc");
        assert_eq!(strip_prefix("f:C:/music/a.mp3"), "f:C:/music/a.mp3");
    }

    #[test]
    fn base64_roundtrip() {
        let url = "https://example.com/путь/файл?a=1&b=2";
        let enc = URL_SAFE_NO_PAD.encode(url.as_bytes());
        assert_eq!(decode_b64(&enc).unwrap(), url);
    }
}
