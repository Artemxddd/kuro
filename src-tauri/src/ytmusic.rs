//! YouTube Music: поиск, плейлисты и воспроизведение.
//!
//! Каталог берём со страницы сайта: сервер отдаёт её уже с готовыми
//! результатами поиска (в HTML лежит JSON в initialData), поэтому поиск
//! работает даже там, где внутренний API InnerTube отвечает пустотой.
//! Запасной путь — InnerTube, то же, что у веб-версии YouTube Music.
//!
//! Ссылку на аудио отдаёт эндпоинт player. YouTube часто требует подтверждение
//! «я не робот», поэтому перебираются разные клиенты, а если не вышло —
//! утилита yt-dlp, если она установлена в системе.
//!
//! Аккаунт подключается как в Яндекс Музыке: открывается окно со страницей
//! YouTube Music, пользователь входит в Google, а приложение забирает cookie
//! сессии из окна. С ними запросы идут от имени пользователя — и проверка
//! «я не робот» больше не срабатывает.

use crate::proxy;
use serde::Serialize;
use serde_json::Value;
use sha1::{Digest, Sha1};
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, Url, WebviewUrl, WebviewWindowBuilder};

const KEY: &str = "AIzaSyC9XL3ZjWddXya6X74dJoCTL-WEYFDNX30";
const BASE: &str = "https://music.youtube.com/youtubei/v1";
const SITE: &str = "https://music.youtube.com";
/// Обычный YouTube: его каталог открывается там, где YouTube Music закрыт
const YT_SITE: &str = "https://www.youtube.com";
const YT_BASE: &str = "https://www.youtube.com/youtubei/v1";
const BROWSER_UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/157.0.0.0 Safari/537.36";

/// Cookie согласия с cookies.google.com
///
/// Без него Google вставляет баннер согласия в ответы, а часть запросов
/// уходит на страницу consent.youtube.com вместо нужной страницы.
const CONSENT_COOKIE: &str = "SOCS=CAI; CONSENT=YES+cb";

/// Актуальная версия клиента YouTube Music
///
/// Версия меняется часто, а старая вызывает у InnerTube пустые ответы,
/// поэтому она читается из страницы сайта и запоминается на час.
static CLIENT_VERSION: Mutex<Option<(String, u64)>> = Mutex::new(None);

/// Клиенты InnerTube, которые пробуем при запросе аудио
///
/// Один клиент может отвечать «войдите, чтобы подтвердить, что вы не робот»,
/// тогда как другой в тот же момент отдаёт ссылку на трек, поэтому идём
/// по списку по очереди.
const PLAYER_CLIENTS: &[(&str, &str, &str)] = &[
    ("WEB", "1.20261104.00.00", "1"),
    ("WEB_REMIX", "1.20261104.00.00", "67"),
    ("TVHTML5", "7.20260101.18.00", "7"),
    ("ANDROID_VR", "1.60.19", "28"),
    ("IOS", "19.45.4", "5"),
    ("MWEB", "2.20261104.00.00", "2"),
];

/// Трек YouTube Music
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct YtTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Длительность в секундах
    pub duration: f64,
    pub cover: Option<String>,
    /// Ссылка на трек в YouTube Music
    pub permalink: String,
}

/// Готовая ссылка для воспроизведения
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct YtStream {
    pub url: String,
    /// Откуда получили ссылку: "innertube" или "yt-dlp"
    pub via: String,
}

/// Плейлист аккаунта YouTube Music
#[derive(Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct YtPlaylist {
    /// Идентификатор плейлиста (без префикса VL)
    pub id: String,
    /// Название плейлиста
    pub title: String,
    /// Сколько в нём треков
    pub count: usize,
}

fn agent() -> ureq::Agent {
    proxy::agent(20)
}

/// Скачивает страницу сайта как текст
fn fetch_page(url: &str) -> Option<String> {
    let agent = agent();
    let mut r = agent
        .get(url)
        .header("User-Agent", BROWSER_UA)
        .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
        .header("Cookie", cookie_header())
        .call()
        .ok()?;
    if !r.status().is_success() {
        return None;
    }
    r.body_mut().read_to_string().ok()
}

/// Вырезает JSON-объект из строки, начиная с первой открывающей скобки
///
/// Внутри строковых литералов скобки не считаются, поэтому JSON вида
/// `{"a":"}"}` вырезается целиком.
fn slice_json_object(src: &str, from: usize) -> Option<String> {
    let bytes = src.as_bytes();
    let mut depth = 0usize;
    let mut in_str = false;
    let mut escaped = false;
    for (i, &b) in bytes.iter().enumerate().skip(from) {
        if in_str {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_str = false;
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'{' => depth += 1,
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(src[from..=i].to_string());
                }
            }
            _ => {}
        }
    }
    None
}

/// Достаёт из HTML ответ плеера (ytInitialPlayerResponse)
///
/// Страница просмотра отдаёт готовое описание потока. Оно нужно там, где
/// внутренний API отвечает «подтвердите, что вы не робот».
fn player_response_from_html(html: &str) -> Option<Value> {
    for marker in ["ytInitialPlayerResponse = ", "\"ytInitialPlayerResponse\":"] {
        let mut from = 0usize;
        while let Some(p) = html[from..].find(marker) {
            let start = from + p + marker.len();
            if let Some(obj) = slice_json_object(html, start) {
                if let Ok(v) = serde_json::from_str::<Value>(&obj) {
                    return Some(v);
                }
            }
            from = start;
        }
    }
    None
}

/// Ссылка на аудио из ответа плеера
///
/// Берутся только форматы с готовой ссылкой: те, где адрес зашифрован
/// подписью, без расшифровки в браузере не поедут.
fn audio_url_from_player(v: &Value) -> Option<String> {
    let mut formats: Vec<&Value> = Vec::new();
    if let Some(arr) = v["streamingData"]["adaptiveFormats"].as_array() {
        formats.extend(arr.iter());
    }
    if let Some(arr) = v["streamingData"]["formats"].as_array() {
        formats.extend(arr.iter());
    }
    let mut audio: Vec<&&Value> = formats
        .iter()
        .filter(|f| f["mimeType"].as_str().unwrap_or("").starts_with("audio/"))
        .collect();
    // Сначала форматы получше: у opus битрейт выше при том же качестве
    audio.sort_by_key(|f| f["bitrate"].as_u64().unwrap_or(0));
    for f in audio.iter().rev() {
        if let Some(u) = f["url"].as_str() {
            if !u.is_empty() {
                return Some(u.to_string());
            }
        }
    }
    None
}

/// Раскрывает экранированную строку из JS-литерала
///
/// В странице YouTube Music данные лежат в строке вида
/// `data: '\x7b\x22responseContext\x22...'` — фигурные скобки и кавычки
/// записаны escape-последовательностями. Здесь они превращаются в обычные
/// символы, чтобы получился обычный JSON.
fn unescape_js_literal(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        let c = bytes[i];
        if c != b'\\' {
            out.push(c);
            i += 1;
            continue;
        }
        let next = bytes.get(i + 1).copied().unwrap_or(b'\\');
        match next {
            b'x' if i + 4 <= bytes.len() => match u8::from_str_radix(&src[i + 2..i + 4], 16) {
                Ok(v) => {
                    out.push(v);
                    i += 4;
                }
                Err(_) => {
                    out.push(next);
                    i += 2;
                }
            },
            b'u' if i + 6 <= bytes.len() => {
                match u32::from_str_radix(&src[i + 2..i + 6], 16)
                    .ok()
                    .and_then(char::from_u32)
                {
                    Some(ch) => {
                        let mut buf = [0u8; 4];
                        out.extend_from_slice(ch.encode_utf8(&mut buf).as_bytes());
                        i += 6;
                    }
                    None => {
                        out.push(next);
                        i += 2;
                    }
                }
            }
            b'n' => {
                out.push(b'\n');
                i += 2;
            }
            b'r' => {
                out.push(b'\r');
                i += 2;
            }
            b't' => {
                out.push(b'\t');
                i += 2;
            }
            b'b' => {
                out.push(0x08);
                i += 2;
            }
            b'f' => {
                out.push(0x0c);
                i += 2;
            }
            b'v' => {
                out.push(0x0b);
                i += 2;
            }
            b'0' => {
                out.push(0);
                i += 2;
            }
            other => {
                out.push(other);
                i += 2;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

/// Читает строковый литерал в одинарных кавычках, начиная с позиции
///
/// Возвращает раскрытое содержимое литерала (без кавычек) и позицию сразу
/// после закрывающей кавычки.
fn read_js_literal(src: &str, from: usize) -> Option<(String, usize)> {
    let bytes = src.as_bytes();
    let mut i = from;
    let mut out = String::new();
    while i < bytes.len() {
        let c = bytes[i];
        if c == b'\\' {
            // Собираем escape-последовательность целиком
            let mut seq = String::new();
            seq.push('\\');
            let n = bytes.get(i + 1).copied().unwrap_or(b'\\');
            seq.push(n as char);
            let skip = match n {
                b'x' => 4,
                b'u' => 6,
                _ => 2,
            };
            let end = (i + skip).min(bytes.len());
            seq.push_str(&src[i + 2..end]);
            out.push_str(&unescape_js_literal(&seq));
            i = end;
            continue;
        }
        if c == b'\'' {
            return Some((out, i + 1));
        }
        // Копируем символ целиком (UTF-8)
        let ch = src[i..].chars().next()?;
        out.push(ch);
        i += ch.len_utf8();
    }
    None
}

/// Совпадают ли пути страницы
///
/// Сравнивается последний кусок пути: страница может отдавать путь как
/// `/search`, `search` или `\/search`.
fn same_path(path: &str, want: &str) -> bool {
    fn last(s: &str) -> &str {
        let s = s.split('?').next().unwrap_or(s);
        let s = s.trim().trim_matches('\\').trim_end_matches('/');
        match s.rfind('/') {
            Some(i) => &s[i + 1..],
            None => s,
        }
    }
    last(path).eq_ignore_ascii_case(last(want))
}

/// Достаёт из страницы данные initialData для нужного пути
///
/// Страница содержит вызовы вида
/// `initialData.push({path: '\/search', params: ..., data: '<JSON>'})`,
/// где JSON записан escape-последовательностями. Возвращает разобранный JSON.
fn extract_initial_data(html: &str, want_path: &str) -> Option<Value> {
    let marker = "initialData.push({path:";
    let mut from = 0usize;
    while let Some(p) = html[from..].find(marker) {
        let start = from + p + marker.len();
        let rest = &html[start..];
        // Путь: строка в одинарных или двойных кавычках
        let quote = rest.find('\'').or_else(|| rest.find('"'))?;
        let q = rest.as_bytes()[quote] as char;
        let after_quote = &rest[quote + 1..];
        let end = after_quote.find(q)?;
        let path = unescape_js_literal(&after_quote[..end]);
        let after_path = start + quote + 1 + end + 1;

        if same_path(&path, want_path) {
            // Данные: data: '<JSON>'
            let tail = &html[after_path..];
            if let Some(d) = tail.find("data: '") {
                let data_at = after_path + d + "data: '".len();
                if let Some((json, _)) = read_js_literal(&html, data_at) {
                    if let Ok(v) = serde_json::from_str::<Value>(&json) {
                        return Some(v);
                    }
                }
            }
        }
        from = start;
    }
    None
}

/// Актуальная версия клиента YouTube Music (с сайта, кэш на час)
fn client_version() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(guard) = CLIENT_VERSION.lock() {
        if let Some((v, at)) = guard.as_ref() {
            if now.saturating_sub(*at) < 3600 {
                return v.clone();
            }
        }
    }
    let mut version = "1.20261104.00.00".to_string();
    if let Some(html) = fetch_page(&format!("{SITE}/")) {
        if let Some(i) = html.find("\"INNERTUBE_CLIENT_VERSION\":\"") {
            let rest = &html[i + 27..];
            if let Some(end) = rest.find('"') {
                let v = rest[..end].to_string();
                if !v.is_empty() {
                    version = v;
                }
            }
        }
    }
    if let Ok(mut guard) = CLIENT_VERSION.lock() {
        *guard = Some((version.clone(), now));
    }
    version
}

/// Актуальная версия клиента обычного YouTube (с сайта, кэш на час)
///
/// Нужна запасному пути поиска: страница YouTube Music бывает закрыта для
/// адреса, а обычный YouTube с тем же запросом отдаёт полный список.
static WEB_CLIENT_VERSION: Mutex<Option<(String, u64)>> = Mutex::new(None);

fn web_client_version() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(guard) = WEB_CLIENT_VERSION.lock() {
        if let Some((v, at)) = guard.as_ref() {
            if now.saturating_sub(*at) < 3600 {
                return v.clone();
            }
        }
    }
    let mut version = "2.20261104.00.00".to_string();
    if let Some(html) = fetch_page(&format!("{YT_SITE}/")) {
        if let Some(i) = html.find("\"INNERTUBE_CLIENT_VERSION\":\"") {
            let rest = &html[i + 27..];
            if let Some(end) = rest.find('"') {
                let v = rest[..end].to_string();
                if !v.is_empty() {
                    version = v;
                }
            }
        }
    }
    if let Ok(mut guard) = WEB_CLIENT_VERSION.lock() {
        *guard = Some((version.clone(), now));
    }
    version
}

/// Запрос к внутреннему API обычного YouTube
fn youtube_api(path: &str, body: Value) -> Result<Value, String> {
    let agent = agent();
    let url = format!("{YT_BASE}/{path}?prettyPrint=false");
    let mut req = agent
        .post(&url)
        .header("Content-Type", "application/json")
        .header("User-Agent", BROWSER_UA)
        .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
        .header("Origin", YT_SITE)
        .header("Referer", format!("{YT_SITE}/"))
        .header("Cookie", cookie_header());
    if let Some(auth) = sapisid_auth() {
        req = req.header("Authorization", auth);
    }
    let mut r = req
        .send(serde_json::to_string(&body).unwrap_or_default().as_bytes())
        .map_err(|e| format!("Сеть недоступна: {e}"))?;
    if !r.status().is_success() {
        return Err(format!("YouTube ответил кодом {}", r.status().as_u16()));
    }
    let text = r.body_mut().read_to_string().map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

/// Собирает в ответе все элементы с заданным именем
fn collect_named(v: &Value, name: &str, out: &mut Vec<Value>) {
    match v {
        Value::Object(map) => {
            for (k, val) in map {
                if k == name {
                    out.push(val.clone());
                } else {
                    collect_named(val, name, out);
                }
            }
        }
        Value::Array(items) => {
            for i in items {
                collect_named(i, name, out);
            }
        }
        _ => {}
    }
}

/// Трек из результатов обычного YouTube
///
/// Элементы приходят как videoRenderer: название в title.runs, канал
/// в ownerText.runs, длительность в lengthText.
fn to_track_video(item: &Value) -> Option<YtTrack> {
    let id = item["videoId"].as_str()?.trim().to_string();
    if id.is_empty() {
        return None;
    }
    let text_of = |key: &str| -> String {
        item[key]["runs"]
            .as_array()
            .map(|runs| {
                runs.iter()
                    .filter_map(|r| r["text"].as_str())
                    .collect::<Vec<&str>>()
                    .join("")
            })
            .unwrap_or_default()
    };
    let title = text_of("title");
    let mut artist = text_of("ownerText");
    if artist.is_empty() {
        artist = text_of("longBylineText");
    }
    let duration = item["lengthText"]["simpleText"]
        .as_str()
        .map(parse_duration)
        .unwrap_or(0.0);
    let cover = item["thumbnail"]["thumbnails"]
        .as_array()
        .and_then(|a| a.last())
        .and_then(|i| i["url"].as_str())
        .map(String::from);

    Some(YtTrack {
        id: id.clone(),
        title,
        artist,
        album: String::new(),
        duration,
        cover,
        permalink: format!("https://music.youtube.com/watch?v={id}"),
    })
}

/// Поиск по каталогу обычного YouTube — запасной путь
///
/// YouTube Music бывает закрыт для адреса («сервис недоступен в вашем
/// регионе»), а обычный YouTube с тем же запросом отдаёт полный список
/// роликов с исполнителем и длительностью.
fn youtube_search(query: &str, limit: usize) -> Option<Vec<YtTrack>> {
    let payload = serde_json::json!({
        "context": {
            "client": {
                "clientName": "WEB",
                "clientVersion": web_client_version(),
                "hl": "ru",
                "gl": "RU"
            }
        },
        "query": query,
    });
    let v = youtube_api("search", payload).ok()?;
    let mut items = Vec::new();
    collect_named(&v, "videoRenderer", &mut items);
    let tracks: Vec<YtTrack> = items
        .iter()
        .filter_map(to_track_video)
        .take(limit)
        .collect();
    if tracks.is_empty() {
        None
    } else {
        Some(tracks)
    }
}

/// Контекст клиента WEB_REMIX — он ходит в каталог без входа
fn context() -> Value {
    serde_json::json!({
        "context": {
            "client": {
                "clientName": "WEB_REMIX",
                "clientVersion": client_version(),
                "hl": "ru",
                "gl": "RU"
            },
            "user": { "lockedSafetyMode": false }
        }
    })
}

/// Добавляет контекст клиента, если его ещё нет
///
/// InnerTube отвечает кодом 400, если в теле запроса нет блока context,
/// поэтому подстановка должна быть точной: context целиком, а не его поля.
fn with_context(mut payload: Value) -> Value {
    if payload.get("context").is_some() {
        return payload;
    }
    if let Some(obj) = payload.as_object_mut() {
        if let Some(ctx) = context().get("context") {
            obj.insert("context".to_string(), ctx.clone());
        }
    }
    payload
}

/// Запрос к InnerTube
fn innertube(path: &str, body: Value) -> Result<Value, String> {
    let agent = agent();
    let payload = with_context(body);
    let url = format!("{BASE}/{path}?key={KEY}");
    let mut req = agent
        .post(&url)
        .header("Content-Type", "application/json")
        .header("User-Agent", BROWSER_UA)
        .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
        .header("Cookie", cookie_header());
    if let Some(auth) = sapisid_auth() {
        req = req.header("Authorization", auth);
    }
    let mut r = req
        .send(
            serde_json::to_string(&payload)
                .unwrap_or_default()
                .as_bytes(),
        )
        .map_err(|e| format!("Сеть недоступна: {e}"))?;
    if !r.status().is_success() {
        return Err(format!(
            "YouTube Music ответил кодом {}",
            r.status().as_u16()
        ));
    }
    let text = r.body_mut().read_to_string().map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

/// Запрос эндпоинта player с конкретным клиентом
fn innertube_player(video_id: &str, client: (&str, &str, &str)) -> Result<Value, String> {
    let (name, version, id) = client;
    let agent = agent();
    let payload = serde_json::json!({
        "context": {
            "client": {
                "clientName": name,
                "clientVersion": version,
                "hl": "ru",
                "gl": "RU"
            },
            "user": { "lockedSafetyMode": false }
        },
        "videoId": video_id,
        "contentCheckOk": true,
        "racyCheckOk": true
    });
    let url = format!("{BASE}/player?key={KEY}&prettyPrint=false");
    let mut req = agent
        .post(&url)
        .header("Content-Type", "application/json")
        .header("User-Agent", BROWSER_UA)
        .header("Accept-Language", "ru-RU,ru;q=0.9,en;q=0.8")
        .header("Origin", SITE)
        .header("Referer", format!("{SITE}/"))
        .header("Cookie", cookie_header())
        .header("X-Youtube-Client-Name", id)
        .header("X-Youtube-Client-Version", version);
    if let Some(auth) = sapisid_auth() {
        req = req.header("Authorization", auth);
    }
    let mut r = req
        .send(
            serde_json::to_string(&payload)
                .unwrap_or_default()
                .as_bytes(),
        )
        .map_err(|e| format!("Сеть недоступна: {e}"))?;
    if !r.status().is_success() {
        return Err(format!("YouTube ответил кодом {}", r.status().as_u16()));
    }
    let text = r.body_mut().read_to_string().map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

/// Ищет в ответе все элементы треков
fn collect_items(v: &Value, out: &mut Vec<Value>) {
    match v {
        Value::Object(map) => {
            for (k, val) in map {
                if k == "musicResponsiveListItemRenderer" {
                    out.push(val.clone());
                } else {
                    collect_items(val, out);
                }
            }
        }
        Value::Array(items) => {
            for i in items {
                collect_items(i, out);
            }
        }
        _ => {}
    }
}

/// «4:25» → 265 секунд
fn parse_duration(s: &str) -> f64 {
    let parts: Vec<&str> = s.split(':').collect();
    let mut total = 0.0;
    for p in parts {
        let v = p.trim().parse::<f64>().unwrap_or(0.0);
        total = total * 60.0 + v;
    }
    total
}

/// Подписи типов в ответе YouTube Music: первый элемент подписи — это вид
/// («Композиция», «Song», «Titel»), а не исполнитель
///
/// Язык подписи зависит от настроек страницы, поэтому в списке есть русские,
/// английские и немецкие варианты.
const KIND_LABELS: &[&str] = &[
    "Композиция",
    "Трек",
    "Песня",
    "Сингл",
    "EP",
    "Альбом",
    "Плейлист",
    "Видео",
    "Подкаст",
    "Клип",
    "Song",
    "Track",
    "Single",
    "Album",
    "Playlist",
    "Video",
    "Podcast",
    "Clip",
    "Titel",
    "Lied",
    "Album",
];

/// «5:38» → 338 секунд
fn is_duration(text: &str) -> bool {
    let parts: Vec<&str> = text.split(':').collect();
    (2..=3).contains(&parts.len()) && parts.iter().all(|p| p.trim().parse::<f64>().is_ok())
}

/// Год: четыре цифры
fn is_year(text: &str) -> bool {
    text.len() == 4 && text.chars().all(|c| c.is_ascii_digit())
}

/// Разбирает подпись результата поиска: исполнитель, альбом, год, длительность
///
/// Ответ YouTube Music выглядит так: «Композиция • Daft Punk • 2013» или
/// «Композиция • Daft Punk , Pharrell Williams и Nile Rodgers». Раньше первый
/// элемент подписи считался исполнителем, но это вид записи, а из-за этого
/// в плеере показывалось «Композиция» вместо настоящего имени.
fn parse_subtitle(runs: &[Value]) -> (String, String, f64) {
    // Делим подпись на группы по разделителю «•»
    let mut groups: Vec<Vec<String>> = vec![Vec::new()];
    for r in runs {
        let text = r["text"].as_str().unwrap_or("");
        if text.trim() == "•" {
            groups.push(Vec::new());
            continue;
        }
        if text.trim().is_empty() {
            continue;
        }
        groups.last_mut().unwrap().push(text.to_string());
    }

    // Первый элемент может быть видом записи — убираем его
    if let Some(first) = groups.first() {
        if let Some(head) = first.first() {
            if KIND_LABELS
                .iter()
                .any(|k| k.eq_ignore_ascii_case(head.trim()))
            {
                groups.remove(0);
            }
        }
    }

    // Исполнитель: первая группа, её части соединяем как есть («Исполнитель, и Исполнитель»)
    let mut artist = String::new();
    let mut album = String::new();
    let mut duration = 0.0;
    for (gi, group) in groups.iter().enumerate() {
        let joined = group.concat().trim().to_string();
        if joined.is_empty() {
            continue;
        }
        if is_duration(&joined) {
            if duration == 0.0 {
                duration = parse_duration(&joined);
            }
            continue;
        }
        if is_year(&joined) {
            continue;
        }
        if gi == 0 && artist.is_empty() {
            // В первой группе могут быть годы и длительность — их убираем
            let mut s = String::new();
            for part in group {
                let t = part.trim();
                if t.is_empty() || is_year(t) || is_duration(t) {
                    continue;
                }
                s.push_str(part);
            }
            artist = s.trim().to_string();
            continue;
        }
        if album.is_empty() {
            album = joined;
        }
    }
    (artist, album, duration)
}

/// Исполнитель из подписи кнопки воспроизведения
///
/// У части строк подпись ответа содержит только вид записи и длительность
/// («Композиция • 5:38»), но имя исполнителя остаётся в подписи для доступности:
/// «Aerodynamic - Daft Punk – воспроизвести».
///
/// Иногда подпись повторяет название сокращённо («Lose Yourself to Dance
/// (Drumless Edition) - Daft Punk», а в названии ещё есть «(feat. …)»), поэтому
/// если точного совпадения нет, исполнитель берётся из части после последнего
/// « - ».
fn artist_from_overlay(item: &Value, title: &str) -> Option<String> {
    let label = item["overlay"]["musicItemThumbnailOverlayRenderer"]["content"]
        ["musicPlayButtonRenderer"]["accessibilityPlayData"]["accessibilityData"]["label"]
        .as_str()?;
    let mut s = label.trim();
    for suffix in [
        "– приостановить воспроизведение",
        "– воспроизвести",
        " - приостановить воспроизведение",
        " - воспроизвести",
    ] {
        if let Some(rest) = s.strip_suffix(suffix) {
            s = rest.trim_end();
        }
    }
    // Точное совпадение: «Aerodynamic - Daft Punk»
    if let Some(rest) = s.strip_prefix(title) {
        let artist = rest.trim_start().trim_start_matches("- ").trim();
        if !artist.is_empty() {
            return Some(artist.to_string());
        }
    }
    // Название в подписи может быть сокращено — берём хвост после « - »
    let artist = s
        .rsplit_once(" - ")
        .map(|(_, a)| a.trim())
        .unwrap_or("")
        .trim_matches('-')
        .trim();
    if artist.is_empty() {
        None
    } else {
        Some(artist.to_string())
    }
}

/// Идентификатор трека в элементе ответа
///
/// В разных ответах он лежит в разных местах: у песен из списка — в
/// playlistItemData, у отдельных карточек — в watchEndpoint.
fn item_video_id(item: &Value) -> Option<String> {
    let candidates = [
        &item["playlistItemData"]["videoId"],
        &item["navigationEndpoint"]["watchEndpoint"]["videoId"],
        &item["overlay"]["musicItemThumbnailOverlayRenderer"]["content"]["musicPlayButtonRenderer"]
            ["playNavigationEndpoint"]["watchEndpoint"]["videoId"],
    ];
    candidates
        .iter()
        .find_map(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(String::from)
}

/// Превращает элемент ответа в трек
fn to_track(item: &Value) -> Option<YtTrack> {
    let id = item_video_id(item)?;
    let columns = item["flexColumns"].as_array()?;
    let first = &columns[0]["musicResponsiveListItemFlexColumnRenderer"]["text"]["runs"];
    let title = first
        .as_array()
        .and_then(|r| r.first())
        .and_then(|x| x["text"].as_str())
        .unwrap_or("")
        .to_string();

    // Вторая колонка: исполнитель, альбом, год, длительность
    let (mut artist, album, duration) = match columns.get(1) {
        Some(second) => {
            let runs = second["musicResponsiveListItemFlexColumnRenderer"]["text"]["runs"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            parse_subtitle(&runs)
        }
        None => (String::new(), String::new(), 0.0),
    };
    // Если в подписи исполнителя нет, берём его из подписи кнопки воспроизведения
    if artist.is_empty() {
        if let Some(a) = artist_from_overlay(item, &title) {
            artist = a;
        }
    }
    let cover = item["thumbnail"]["musicThumbnailRenderer"]["thumbnail"]["thumbnails"]
        .as_array()
        .and_then(|a| a.last())
        .and_then(|i| i["url"].as_str())
        .map(String::from);

    Some(YtTrack {
        id: id.clone(),
        title,
        artist,
        album,
        duration,
        cover,
        permalink: format!("https://music.youtube.com/watch?v={id}"),
    })
}

/// Треки со страницы сайта (серверная отрисовка)
///
/// Страница поиска уже содержит готовые результаты, поэтому парсим её как
/// есть. Если страница не отдалась (сеть, согласие, изменение вёрстки) —
/// возвращаем None, и тогда включается запасной путь через InnerTube.
fn tracks_from_page(url: &str, paths: &[&str], limit: usize) -> Option<Vec<YtTrack>> {
    let html = fetch_page(url)?;
    let mut data = None;
    for p in paths {
        if let Some(v) = extract_initial_data(&html, p) {
            data = Some(v);
            break;
        }
    }
    let data = data?;
    let mut items = Vec::new();
    collect_items(&data, &mut items);
    let tracks: Vec<YtTrack> = items.iter().filter_map(to_track).take(limit).collect();
    if tracks.is_empty() {
        None
    } else {
        Some(tracks)
    }
}

/// Поиск по каталогу YouTube Music
#[tauri::command]
pub async fn yt_search(
    _app: AppHandle,
    query: String,
    limit: Option<u32>,
) -> Result<Vec<YtTrack>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let n = limit.unwrap_or(25).clamp(1, 50) as usize;
        let q = crate::soundcloud::urlenc(&query);

        // Основной путь: страница сайта с готовыми результатами
        if let Some(tracks) =
            tracks_from_page(&format!("{SITE}/search?q={q}"), &["/search"], n)
        {
            return Ok(tracks);
        }

        // Запасной путь: внутренний API YouTube Music
        let body = serde_json::json!({ "query": query });
        if let Ok(v) = innertube("search", body) {
            let mut items = Vec::new();
            collect_items(&v, &mut items);
            let tracks: Vec<YtTrack> = items.iter().filter_map(to_track).take(n).collect();
            if !tracks.is_empty() {
                return Ok(tracks);
            }
        }

        // Второй запасной: каталог обычного YouTube. Он открывается там,
        // где страница YouTube Music отвечает «сервис недоступен в вашем
        // регионе», и отдаёт те же треки с исполнителем и длительностью.
        if let Some(tracks) = youtube_search(&query, n) {
            return Ok(tracks);
        }

        Err("YouTube Music не нашёл ни одного трека: сервис закрыт для этого адреса. Включи VPN с домашним адресом или укажи прокси в настройках.".into())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Треки публичного плейлиста YouTube Music
#[tauri::command]
pub async fn yt_playlist(_app: AppHandle, list_id: String) -> Result<Vec<YtTrack>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let id = crate::soundcloud::urlenc(&list_id);

        // Страница плейлиста: путь в initialData может быть разным
        if let Some(tracks) = tracks_from_page(
            &format!("{SITE}/playlist?list={id}"),
            &["/playlist", "/browse"],
            200,
        ) {
            return Ok(tracks);
        }

        let body = serde_json::json!({ "browseId": format!("VL{list_id}") });
        let v = innertube("browse", body)?;
        let mut items = Vec::new();
        collect_items(&v, &mut items);
        let tracks: Vec<YtTrack> = items.iter().filter_map(to_track).collect();
        if tracks.is_empty() {
            return Err("Плейлист YouTube Music пуст или недоступен".into());
        }
        Ok(tracks)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Пробует получить ссылку на аудио средствами InnerTube
///
/// Перебираются разные клиенты: YouTube с незнакомого адреса часто
/// отвечает «подтвердите, что вы не робот», но один из клиентов может
/// отдать ссылку на трек.
fn innertube_stream(video_id: &str) -> Option<String> {
    let version = client_version();
    let mut clients: Vec<(&str, &str, &str)> = Vec::new();
    for (name, ver, id) in PLAYER_CLIENTS.iter().copied() {
        let ver = if name == "WEB" || name == "WEB_REMIX" || name == "MWEB" {
            version.as_str()
        } else {
            ver
        };
        clients.push((name, ver, id));
    }
    for client in clients {
        let Ok(v) = innertube_player(video_id, client) else {
            continue;
        };
        let status = v["playabilityStatus"]["status"].as_str().unwrap_or("");
        if status != "OK" {
            continue;
        }
        if let Some(url) = audio_url_from_player(&v) {
            return Some(url);
        }
    }
    None
}

/// Ссылка на аудио со страницы просмотра YouTube
///
/// Внутренний API с этого адреса отвечает «подтвердите, что вы не робот»,
/// а страница просмотра в это же время отдаёт готовое описание потока.
fn watch_page_stream(video_id: &str) -> Option<String> {
    let html = fetch_page(&format!("{YT_SITE}/watch?v={video_id}"))?;
    let v = player_response_from_html(&html)?;
    if v["playabilityStatus"]["status"].as_str().unwrap_or("") != "OK" {
        return None;
    }
    audio_url_from_player(&v)
}

/// Путь к файлу cookies (cookies.txt) для YouTube
///
/// Файл выгружается из браузера расширением «Get cookies.txt LOCALLY».
/// С ним YouTube перестаёт просить подтверждение «я не робот», потому что
/// запрос идёт от имени вошедшего пользователя.
static COOKIES: OnceLock<Mutex<Option<String>>> = OnceLock::new();

fn cookies_cell() -> &'static Mutex<Option<String>> {
    COOKIES.get_or_init(|| Mutex::new(None))
}

/// Задаёт файл cookies для YouTube
#[tauri::command]
pub fn yt_cookies_set(path: Option<String>) {
    let value = path.map(|p| p.trim().to_string()).filter(|p| !p.is_empty());
    if let Ok(mut guard) = cookies_cell().lock() {
        *guard = value;
    }
}

/// Текущий файл cookies
fn cookies_path() -> Option<String> {
    cookies_cell().lock().ok().and_then(|g| g.clone())
}

/// Аргументы cookies для yt-dlp
///
/// Файл сессии подключённого аккаунта важнее того, что вписали в настройках:
/// с ним запросы идут от имени пользователя, и YouTube не требует подтверждение.
fn ytdlp_cookie_args() -> Vec<String> {
    if let Some(s) = session() {
        if let Some(file) = s.file {
            if std::path::Path::new(&file).is_file() {
                return vec!["--cookies".to_string(), file];
            }
        }
    }
    match cookies_path() {
        Some(p) if std::path::Path::new(&p).is_file() => vec!["--cookies".to_string(), p],
        _ => Vec::new(),
    }
}

/// Клиенты yt-dlp, которые пробуем по очереди
///
/// Разные клиенты по-разному проходят проверку «я не робот», поэтому
/// перебираются все основные.
const YTDLP_CLIENTS: &[&str] = &[
    "default",
    "tv",
    "web_safari",
    "mweb",
    "android_vr",
    "web_creator",
];

/// Аккаунт YouTube Music
#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct YtAccount {
    /// Подключён ли аккаунт
    pub connected: bool,
    /// Имя аккаунта: почта или имя
    pub name: String,
    /// Аватар
    pub avatar: Option<String>,
}

/// Сессия аккаунта
#[derive(Clone, Default)]
struct Session {
    /// Cookie для запросов: «SID=…; SSID=…»
    header: String,
    /// SAPISID — им подписываются запросы от имени аккаунта
    sapisid: String,
    /// Файл cookies.txt для yt-dlp
    file: Option<String>,
}

/// Текущая сессия аккаунта
static SESSION: OnceLock<Mutex<Option<Session>>> = OnceLock::new();

/// Текущий аккаунт
static ACCOUNT: OnceLock<Mutex<Option<YtAccount>>> = OnceLock::new();

fn session_cell() -> &'static Mutex<Option<Session>> {
    SESSION.get_or_init(|| Mutex::new(None))
}

fn account_cell() -> &'static Mutex<Option<YtAccount>> {
    ACCOUNT.get_or_init(|| Mutex::new(None))
}

/// Сессия аккаунта, если он подключён
fn session() -> Option<Session> {
    session_cell().lock().ok().and_then(|g| g.clone())
}

/// Cookie для запросов: согласие плюс сессия аккаунта
fn cookie_header() -> String {
    let mut c = CONSENT_COOKIE.to_string();
    if let Some(s) = session() {
        if !s.header.is_empty() {
            c.push_str("; ");
            c.push_str(&s.header);
        }
    }
    c
}

/// Подпись запроса от имени аккаунта
///
/// YouTube проверяет такие запросы по подписи SAPISIDHASH: это SHA-1 от
/// строки «время SAPISID SAPISID», а в заголовке — «SAPISIDHASH время_хэш».
fn sapisid_auth() -> Option<String> {
    let s = session()?;
    if s.sapisid.is_empty() {
        return None;
    }
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut hasher = Sha1::new();
    hasher.update(format!("{ts} {} {}", s.sapisid, s.sapisid).as_bytes());
    let hex: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    Some(format!("SAPISIDHASH {ts}_{hex}"))
}

/// Ищет в ответе первое строковое значение по одному из ключей
fn find_text(v: &Value, keys: &[&str]) -> Option<String> {
    match v {
        Value::Object(map) => {
            for (k, val) in map {
                if keys.contains(&k.as_str()) {
                    if let Some(s) = val.as_str() {
                        if !s.is_empty() {
                            return Some(s.to_string());
                        }
                    }
                }
                if let Some(found) = find_text(val, keys) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(items) => items.iter().find_map(|i| find_text(i, keys)),
        _ => None,
    }
}

/// Ищет в ответе адрес картинки
fn find_image(v: &Value) -> Option<String> {
    match v {
        Value::Object(map) => {
            for (k, val) in map {
                if (k == "url" || k == "src")
                    && val.as_str().map(|s| s.starts_with("http")).unwrap_or(false)
                {
                    return val.as_str().map(String::from);
                }
                if let Some(found) = find_image(val) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(items) => items.iter().find_map(|i| find_image(i)),
        _ => None,
    }
}

/// Забирает имя и почту аккаунта
fn fetch_account() -> Option<YtAccount> {
    let agent = agent();
    let mut r = agent
        .get("https://www.youtube.com/account/account_info?prettyPrint=false")
        .header("User-Agent", BROWSER_UA)
        .header("Cookie", cookie_header())
        .call()
        .ok()?;
    let text = r.body_mut().read_to_string().ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let info = &v["accountInfo"];
    let name = info["accountName"]
        .as_str()
        .or(info["email"].as_str())
        .map(String::from)
        .or_else(|| find_text(&v, &["accountName", "email"]))?;
    Some(YtAccount {
        connected: true,
        name,
        avatar: find_image(&v),
    })
}

/// Cookie окна входа: имя, значение, домен, флаги
#[derive(Clone, Debug)]
struct CookieRow {
    name: String,
    value: String,
    domain: String,
    secure: bool,
    http_only: bool,
}

/// Сохраняет cookie в формате cookies.txt (его понимает yt-dlp)
fn write_cookies_txt(rows: &[CookieRow], path: &std::path::Path) -> std::io::Result<()> {
    let mut out = String::from(
        "# Netscape HTTP Cookie File\n# Сессия YouTube Music, сохранена приложением KURO\n",
    );
    for r in rows {
        let domain = if r.http_only {
            format!("#HttpOnly_{}", r.domain)
        } else {
            r.domain.clone()
        };
        out.push_str(&format!(
            "{}\tTRUE\t{}\t{}\t{}\t{}\n",
            domain,
            if r.secure { "TRUE" } else { "FALSE" },
            2_147_483_647u32,
            r.name,
            r.value
        ));
    }
    std::fs::write(path, out)
}

/// Путь к файлу cookies.txt приложения
fn cookies_file_path(app: &AppHandle) -> Option<std::path::PathBuf> {
    let dir = app.path().app_data_dir().ok()?;
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("youtube.cookies.txt"))
}

/// Читает cookie из файла Netscape
///
/// Файл пишется при входе, поэтому его можно перечитать после перезапуска
/// приложения — тогда вход в аккаунт не приходится повторять.
fn read_cookies_txt(path: &std::path::Path) -> Vec<CookieRow> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        // Комментарии пропускаем, но не строки вида «#HttpOnly_.youtube.com»:
        // это cookie, а не комментарий
        if line.starts_with('#') && !line.starts_with("#HttpOnly_") {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        // Формат Netscape: домен, флаг, путь, secure, срок, имя, значение.
        // Приложение пишет короткий вариант: домен, secure, срок, имя, значение.
        let (name, value) = if parts.len() >= 7 {
            (parts[5], parts[6])
        } else if parts.len() >= 5 {
            (parts[3], parts[4])
        } else {
            continue;
        };
        let domain = parts[0].trim_start_matches("#HttpOnly_").to_string();
        rows.push(CookieRow {
            name: name.to_string(),
            value: value.to_string(),
            domain,
            secure: parts[1].eq_ignore_ascii_case("true"),
            http_only: line.starts_with("#HttpOnly_"),
        });
    }
    rows
}

/// Восстанавливает сессию аккаунта из сохранённого файла cookie
///
/// Вызывается при запуске приложения: если вход был раньше, аккаунт
/// подхватывается сразу, без нового окна входа.
pub fn restore_session(app: &AppHandle) {
    let Some(path) = cookies_file_path(app) else {
        return;
    };
    let rows = read_cookies_txt(&path);
    if rows.is_empty() {
        return;
    }
    let mut header: Vec<String> = Vec::new();
    let mut sapisid = String::new();
    let mut signed_in = false;
    for r in &rows {
        if r.name == "LOGIN_INFO" || (r.name == "SID" && r.value.len() > 20) {
            signed_in = true;
        }
        if r.name == "SAPISID" && sapisid.is_empty() {
            sapisid = r.value.clone();
        }
        if !r.value.is_empty() {
            header.push(format!("{}={}", r.name, r.value));
        }
    }
    if !signed_in || header.is_empty() {
        return;
    }
    set_session(Some(Session {
        header: header.join("; "),
        sapisid,
        file: Some(path.to_string_lossy().to_string()),
    }));
    // Имя аккаунта запрашиваем уже с сессией
    if let Some(account) = fetch_account() {
        set_account(Some(account.clone()));
        let _ = app.emit_to("main", "ytmusic-account", account);
    }
}

/// Вход по cookie из браузера
///
/// На телефоне окна входа нет, поэтому сессия задаётся строкой cookie,
/// скопированной из браузера: «SID=…; SSID=…; SAPISID=…». Нужен именно
/// вход в аккаунт — сам поиск и воспроизведение в YouTube Music работают и без него.
#[tauri::command]
pub async fn ytmusic_set_cookies(app: AppHandle, cookies: String) -> Result<YtAccount, String> {
    let raw = cookies.trim();
    let raw = raw.strip_prefix("Cookie:").unwrap_or(raw).trim();
    if raw.is_empty() {
        return Err("Пустая строка cookie".into());
    }

    let mut header: Vec<String> = Vec::new();
    let mut sapisid = String::new();
    let mut signed_in = false;
    for part in raw.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some((name, value)) = part.split_once('=') else {
            continue;
        };
        let name = name.trim();
        let value = value.trim();
        if name == "LOGIN_INFO" || (name == "SID" && value.len() > 20) {
            signed_in = true;
        }
        if name == "SAPISID" && sapisid.is_empty() {
            sapisid = value.to_string();
        }
        header.push(format!("{name}={value}"));
    }
    if !signed_in {
        return Err(
            "В строке нет cookie входа в Google (SID). Скопируй все cookie для music.youtube.com."
                .into(),
        );
    }

    set_session(Some(Session {
        header: header.join("; "),
        sapisid,
        file: None,
    }));

    let account = fetch_account().ok_or("YouTube Music не принял эту сессию")?;
    set_account(Some(account.clone()));
    let _ = app.emit_to("main", "ytmusic-account", account.clone());
    Ok(account)
}

/// Открывает окно входа в YouTube Music
///
/// Вход идёт на странице Google: пароль приложению не попадает. После входа
/// приложение забирает cookie сессии из окна — с ними запросы идут от имени
/// пользователя, и проверка «я не робот» больше не срабатывает.
/// На телефоне окон нет — там cookie вставляются руками, см. `ytmusic_set_cookies`.
#[cfg(desktop)]
#[tauri::command]
pub async fn ytmusic_login(app: AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("ytm-auth") {
        let _ = w.set_focus();
        return Ok(());
    }
    let url = Url::parse(SITE).map_err(|e| e.to_string())?;

    // Cookie согласия выставляем в общем профиле WebView2 — до открытия окна.
    // Иначе Google показывает страницу согласия и вход в Google с неё
    // не начинается. Перезагружать уже открытую страницу не нужно: профиль
    // у всех окон приложения один.
    if let Some(main) = app.get_webview_window("main") {
        for (name, value) in [("SOCS", "CAI"), ("CONSENT", "YES+cb")] {
            let c = tauri::webview::cookie::Cookie::build((name, value))
                .domain("music.youtube.com")
                .path("/")
                .build();
            let _ = main.set_cookie(c);
        }
    }

    let window = WebviewWindowBuilder::new(&app, "ytm-auth", WebviewUrl::External(url))
        .title("Вход в YouTube Music — войдите в Google")
        .inner_size(1000.0, 780.0)
        .center()
        .build()
        .map_err(|e| e.to_string())?;
    let _ = &window;

    // Следим за cookie сессии: как только она появилась — забираем и закрываем окно.
    // Отдельный поток, а не асинхронная команда: на Windows чтение cookie
    // из вебвью внутри команды приводит к зависанию.
    let handle = app.clone();
    std::thread::spawn(move || {
        let deadline = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
            + 900;
        loop {
            std::thread::sleep(Duration::from_secs(2));
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            if now > deadline {
                let _ = handle.emit_to("main", "ytmusic-account", YtAccount::default());
                return;
            }
            let Some(w) = handle.get_webview_window("ytm-auth") else {
                return;
            };
            // Страница могла не открыться — направим её ещё раз
            if let Ok(u) = w.url() {
                if u.as_str() == "about:blank" {
                    let _ = w.eval("location.href='https://music.youtube.com/'");
                }
            }
            let Ok(all) = w.cookies() else { continue };

            let mut rows: Vec<CookieRow> = Vec::new();
            let mut header: Vec<String> = Vec::new();
            let mut sapisid = String::new();
            let mut signed_in = false;
            for c in &all {
                let domain = c.domain().unwrap_or_default().to_string();
                if !domain.contains("youtube.com") && !domain.contains("google.com") {
                    continue;
                }
                let name = c.name().to_string();
                let value = c.value().to_string();
                if name == "LOGIN_INFO" || (name == "SID" && value.len() > 20) {
                    signed_in = true;
                }
                if name == "SAPISID" && sapisid.is_empty() {
                    sapisid = value.clone();
                }
                if !value.is_empty() {
                    header.push(format!("{name}={value}"));
                }
                rows.push(CookieRow {
                    name,
                    value,
                    domain,
                    secure: c.secure().unwrap_or(false),
                    http_only: c.http_only().unwrap_or(false),
                });
            }
            if !signed_in || header.is_empty() {
                continue;
            }

            // Файл cookie для yt-dlp: с ним ссылка на аудио ищется от имени аккаунта
            let mut file = None;
            if let Some(path) = cookies_file_path(&handle) {
                if write_cookies_txt(&rows, &path).is_ok() {
                    file = Some(path.to_string_lossy().to_string());
                }
            }
            set_session(Some(Session {
                header: header.join("; "),
                sapisid,
                file,
            }));

            // Имя аккаунта запрашиваем уже с сессией
            let account = fetch_account().unwrap_or(YtAccount {
                connected: true,
                name: "Аккаунт Google".into(),
                avatar: None,
            });
            set_account(Some(account.clone()));
            let _ = handle.emit_to("main", "ytmusic-account", account);
            let _ = handle.get_webview_window("ytm-auth").map(|w| w.close());
            return;
        }
    });
    Ok(())
}

/// На телефоне окна входа нет
///
/// Сессия задаётся строкой cookie из браузера — см. `ytmusic_set_cookies`.
#[cfg(not(desktop))]
#[tauri::command]
pub async fn ytmusic_login(_app: AppHandle) -> Result<(), String> {
    Err("На телефоне вход в YouTube Music идёт по cookie: скопируйте их из браузера".into())
}

/// Подключённый аккаунт
#[tauri::command]
pub fn ytmusic_account() -> Option<YtAccount> {
    account_cell().lock().ok().and_then(|g| g.clone())
}

/// Состояние входа: что происходит с окном
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YtLoginInfo {
    /// Открыто ли окно входа
    pub open: bool,
    /// Сколько cookie в окне
    pub cookies: usize,
    /// Видна ли сессия входа
    pub session: bool,
    /// Подключён ли аккаунт
    pub connected: bool,
}

/// Диагностика входа: сколько cookie в окне и найдена ли сессия
///
/// Показывает, если вход «не сработал»: пустое окно означает, что страница не
/// открылась, а нулевое число cookie — что чтение из вебвью не удалось.
#[tauri::command]
pub async fn ytmusic_login_info(app: AppHandle) -> YtLoginInfo {
    let connected = account_cell().lock().ok().and_then(|g| g.clone()).is_some();
    let Some(w) = app.get_webview_window("ytm-auth") else {
        return YtLoginInfo {
            open: false,
            cookies: 0,
            session: false,
            connected,
        };
    };
    let (cookies, session) = tauri::async_runtime::spawn_blocking(move || {
        let Ok(all) = w.cookies() else {
            return (0usize, false);
        };
        let mut session = false;
        for c in &all {
            let name = c.name();
            if name == "LOGIN_INFO" || (name == "SID" && c.value().len() > 20) {
                session = true;
            }
        }
        (all.len(), session)
    })
    .await
    .unwrap_or((0, false));
    YtLoginInfo {
        open: true,
        cookies,
        session,
        connected,
    }
}

fn set_account(a: Option<YtAccount>) {
    if let Ok(mut g) = account_cell().lock() {
        *g = a;
    }
}

fn set_session(s: Option<Session>) {
    if let Ok(mut g) = session_cell().lock() {
        *g = s;
    }
}

/// Отключает аккаунт: стирает сессию и файл cookie
#[tauri::command]
pub fn ytmusic_logout(app: AppHandle) {
    if let Some(s) = session() {
        if let Some(path) = s.file {
            let _ = std::fs::remove_file(path);
        }
    }
    set_session(None);
    set_account(None);
    let _ = app.emit_to("main", "ytmusic-account", YtAccount::default());
}

/// Треки «Мне нравится» из аккаунта
#[tauri::command]
pub async fn ytmusic_liked(_app: AppHandle, limit: Option<u32>) -> Result<Vec<YtTrack>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let n = limit.unwrap_or(50).clamp(1, 200) as usize;
        if session().is_none() {
            return Err("Сначала войдите в аккаунт YouTube Music".into());
        }
        let agent = agent();
        let payload = serde_json::json!({
            "context": { "client": {
                "clientName": "WEB_REMIX",
                "clientVersion": client_version(),
                "hl": "ru",
                "gl": "RU"
            } },
            "browseId": "FEmusic_liked_songs"
        });
        let mut req = agent
            .post(&format!("{BASE}/browse?key={KEY}&prettyPrint=false"))
            .header("Content-Type", "application/json")
            .header("User-Agent", BROWSER_UA)
            .header("Origin", SITE)
            .header("Referer", format!("{SITE}/"))
            .header("Cookie", cookie_header());
        if let Some(auth) = sapisid_auth() {
            req = req.header("Authorization", auth);
        }
        let mut r = req
            .send(
                serde_json::to_string(&payload)
                    .unwrap_or_default()
                    .as_bytes(),
            )
            .map_err(|e| format!("Сеть недоступна: {e}"))?;
        if !r.status().is_success() {
            return Err("YouTube Music не отдал список треков".into());
        }
        let text = r.body_mut().read_to_string().map_err(|e| e.to_string())?;
        let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        let mut items = Vec::new();
        collect_items(&v, &mut items);
        let tracks: Vec<YtTrack> = items.iter().filter_map(to_track).take(n).collect();
        if tracks.is_empty() {
            return Err("Список «Мне нравится» пуст или недоступен".into());
        }
        Ok(tracks)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Собирает плейлисты из ответа InnerTube или страницы библиотеки
///
/// В ответах встречаются разные узлы: musicPlaylistRenderer — сетка
/// плейлистов, musicTwoRowItemRenderer — строки списка. Id и название лежат
/// у них в разных местах, поэтому берём их по очереди.
fn collect_playlists(v: &Value, out: &mut Vec<YtPlaylist>) {
    match v {
        Value::Object(map) => {
            for (k, val) in map {
                if k == "musicPlaylistRenderer" || k == "musicTwoRowItemRenderer" {
                    if let Some(pl) = playlist_from_node(val) {
                        if !out.iter().any(|p| p.id == pl.id) {
                            out.push(pl);
                        }
                        continue;
                    }
                }
                collect_playlists(val, out);
            }
        }
        Value::Array(items) => {
            for i in items {
                collect_playlists(i, out);
            }
        }
        _ => {}
    }
}

/// Достаёт id, название и число треков из узла ответа
fn playlist_from_node(v: &Value) -> Option<YtPlaylist> {
    let id = v
        .get("playlistId")
        .and_then(|x| x.as_str())
        .map(String::from)
        .or_else(|| {
            v.get("navigationEndpoint")?
                .get("browseEndpoint")?
                .get("browseId")?
                .as_str()
                .map(|s| s.trim_start_matches("VL").to_string())
        })?;
    let title = v
        .get("title")
        .and_then(|t| {
            t.get("runs")
                .and_then(|r| r.get(0))
                .and_then(|r| r.get("text"))
                .and_then(|s| s.as_str())
                .or_else(|| t.as_str())
        })?
        .trim()
        .to_string();
    if title.is_empty() {
        return None;
    }
    let count = v
        .get("subtitle")
        .and_then(|t| {
            t.get("runs")
                .and_then(|r| r.get(0))
                .and_then(|r| r.get("text"))
                .and_then(|s| s.as_str())
                .or_else(|| t.as_str())
        })
        .and_then(count_from_text)
        .unwrap_or(0);
    Some(YtPlaylist { id, title, count })
}

/// «3 трека» → 3
fn count_from_text(text: &str) -> Option<usize> {
    let first = text.split_whitespace().next()?;
    let digits: String = first.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        None
    } else {
        digits.parse().ok()
    }
}

/// Плейлисты аккаунта YouTube Music
#[tauri::command]
pub async fn ytmusic_playlists(_app: AppHandle) -> Result<Vec<YtPlaylist>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        if session().is_none() {
            return Err("Сначала войдите в аккаунт YouTube Music".into());
        }
        let mut found: Vec<YtPlaylist> = Vec::new();

        // Основной путь: внутренний API, библиотека аккаунта
        for id in [
            "FEmusic_user_playlists",
            "FEmusic_library_playlists",
            "FEmusic_playlists",
        ] {
            if let Ok(v) = innertube("browse", serde_json::json!({ "browseId": id })) {
                collect_playlists(&v, &mut found);
                if !found.is_empty() {
                    break;
                }
            }
        }

        // Запасной путь: страница библиотеки на сайте
        if found.is_empty() {
            if let Some(html) = fetch_page("https://music.youtube.com/library") {
                if let Some(data) = extract_initial_data(&html, "/library") {
                    collect_playlists(&data, &mut found);
                }
            }
        }

        if found.is_empty() {
            return Err("YouTube Music не отдал список плейлистов аккаунта".into());
        }
        Ok(found)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Ставит или снимает «Мне нравится» в аккаунте
#[tauri::command]
pub async fn ytmusic_like(_app: AppHandle, video_id: String, like: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        if session().is_none() {
            return Err("Сначала войдите в аккаунт YouTube Music".into());
        }
        let path = if like {
            "like/like"
        } else {
            "like/removallike"
        };
        let body = serde_json::json!({ "target": { "videoId": video_id } });
        let v = innertube(path, body)?;
        if let Some(msg) = v
            .get("error")
            .and_then(|e| e.get("message"))
            .and_then(|m| m.as_str())
        {
            return Err(msg.to_string());
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Пробует получить ссылку через yt-dlp (если она установлена)
fn ytdlp_stream(video_id: &str) -> Option<String> {
    let url = format!("https://music.youtube.com/watch?v={video_id}");
    let proxy_args = proxy::yt_dlp_proxy_args();
    let cookie_args = ytdlp_cookie_args();

    // Общие части команды: сам yt-dlp и запуск через python -m
    let bases: Vec<Vec<String>> = vec![
        vec!["yt-dlp".into()],
        vec!["python".into(), "-m".into(), "yt_dlp".into()],
    ];

    for client in YTDLP_CLIENTS.iter() {
        for base in &bases {
            let mut args: Vec<String> = base.clone();
            args.push("-g".into());
            args.push("-f".into());
            args.push("bestaudio".into());
            args.push("--no-playlist".into());
            args.push("--no-warnings".into());
            // Для расшифровки подписи YouTube нужен JS-рантайм: подсказываем node
            args.push("--js-runtimes".into());
            args.push("node".into());
            args.push("--extractor-args".into());
            args.push(format!("youtube:player_client={client}"));
            args.extend(proxy_args.iter().cloned());
            args.extend(cookie_args.iter().cloned());
            args.push(url.clone());

            let Ok(out) = Command::new(&args[0]).args(&args[1..]).output() else {
                continue;
            };
            if !out.status.success() {
                continue;
            }
            let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if text.starts_with("http") {
                return Some(text.lines().next().unwrap_or("").to_string());
            }
        }
    }
    None
}

/// Ссылка на аудио для воспроизведения
#[tauri::command]
pub async fn yt_resolve(_app: AppHandle, video_id: String) -> Result<YtStream, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(url) = innertube_stream(&video_id) {
            return Ok(YtStream { url, via: "innertube".into() });
        }
        if let Some(url) = watch_page_stream(&video_id) {
            return Ok(YtStream { url, via: "страница".into() });
        }
        if let Some(url) = ytdlp_stream(&video_id) {
            return Ok(YtStream { url, via: "yt-dlp".into() });
        }
        Err("YouTube не отдал ссылку на аудио: с этого адреса он требует подтверждение «я не робот» — даже обычный браузер с того же адреса показывает это сообщение. Что помогает: домашний адрес (VPN без дата-центра), вход в Google и файл cookies (Настройки → Сеть → «Файл cookies для YouTube»), либо yt-dlp с cookies.".into())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Внешние инструменты для воспроизведения
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YtTools {
    /// Найден ли yt-dlp: без него YouTube Music не сможет играть треки
    pub ytdlp: bool,
}

/// Проверка YouTube Music для раздела «Сеть» в настройках
///
/// Проверяются две вещи по отдельности: отдаёт ли каталог треки и отдаёт ли
/// плеер ссылку на аудио. Они могут отвечать по-разному — каталог открыт,
/// а воспроизведение отбито проверкой «я не робот», и наоборот. Поэтому в
/// отчёте говорится точно, что именно не работает.
pub fn net_status() -> crate::proxy::NetStatus {
    let mut notes: Vec<String> = Vec::new();
    let mut ok = true;

    // Каталог: страница YouTube Music, а если она закрыта — обычный YouTube
    let catalog = tracks_from_page(&format!("{SITE}/search?q=test"), &["/search"], 1);
    let catalog = match catalog {
        Some(_) => {
            notes.push("Каталог доступен".to_string());
            true
        }
        None => match youtube_search("test", 1) {
            Some(_) => {
                notes.push("Каталог доступен через YouTube".to_string());
                true
            }
            None => {
                notes.push("Каталог закрыт для этого адреса".to_string());
                false
            }
        },
    };
    ok = ok && catalog;

    // Воспроизведение: пробуем два клиента, чтобы проверка была быстрой
    let playback = playback_available();
    if playback {
        notes.push("Воспроизведение доступно".to_string());
    } else {
        notes.push(
            "Воспроизведение заблокировано: YouTube требует подтверждение «я не робот» с этого адреса"
                .to_string(),
        );
    }
    ok = ok && playback;

    crate::proxy::NetStatus {
        service: "YouTube Music".into(),
        ok,
        note: notes.join(". "),
    }
}

/// Отдаёт ли плеер ссылку на аудио (проверка для настроек)
///
/// Проверяются настоящие треки из каталога: если ссылка есть хотя бы у
/// одного из них, воспроизведение работает. Ролик из запасного списка —
/// только на случай, когда каталог пуст.
fn playback_available() -> bool {
    match youtube_search("test", 3) {
        Some(tracks) => {
            // Каталог открыт — проверяем на настоящих треках из него
            tracks.iter().any(|t| player_ok(&t.id))
        }
        // Каталог закрыт: проверяем на заведомо открытом ролике
        None => player_ok("dQw4w9WgXcQ"),
    }
}

/// Отдаёт ли плеер ссылку на аудио для конкретного ролика
fn player_ok(video_id: &str) -> bool {
    let agent = agent();
    for client in [
        ("ANDROID_VR", "1.60.19", "28"),
        ("WEB", "2.20261104.00.00", "1"),
    ] {
        let (name, version, id) = client;
        let payload = serde_json::json!({
            "context": {
                "client": {
                    "clientName": name,
                    "clientVersion": version,
                    "androidSdkVersion": 32,
                    "osName": "Android",
                    "osVersion": "12",
                    "hl": "ru",
                    "gl": "RU"
                },
                "user": { "lockedSafetyMode": false }
            },
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true
        });
        let url = format!("{BASE}/player?key={KEY}&prettyPrint=false");
        let Ok(mut r) = agent
            .post(&url)
            .header("Content-Type", "application/json")
            .header("User-Agent", BROWSER_UA)
            .header("Origin", SITE)
            .header("Referer", format!("{SITE}/"))
            .header("Cookie", cookie_header())
            .header("X-Youtube-Client-Name", id)
            .header("X-Youtube-Client-Version", version)
            .send(
                serde_json::to_string(&payload)
                    .unwrap_or_default()
                    .as_bytes(),
            )
        else {
            continue;
        };
        let Ok(text) = r.body_mut().read_to_string() else {
            continue;
        };
        let Ok(v) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        if v["playabilityStatus"]["status"].as_str() == Some("OK")
            && audio_url_from_player(&v).is_some()
        {
            return true;
        }
    }
    false
}

/// Проверяет, есть ли yt-dlp в системе
#[tauri::command]
pub fn yt_tools() -> YtTools {
    YtTools {
        ytdlp: ytdlp_installed(),
    }
}

/// Ищет исполняемый файл в PATH
fn in_path(name: &str) -> bool {
    let Ok(path) = std::env::var("PATH") else {
        return false;
    };
    let exts: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd", ".bat", ""]
    } else {
        &[""]
    };
    for dir in path.split(';') {
        for ext in exts {
            let p = std::path::Path::new(dir).join(format!("{name}{ext}"));
            if p.is_file() {
                return true;
            }
        }
    }
    false
}

/// yt-dlp установлен как программа или как модуль python
fn ytdlp_installed() -> bool {
    if in_path("yt-dlp") {
        return true;
    }
    Command::new("python")
        .args(["-c", "import yt_dlp"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Контекст должен попадать в тело запроса целиком: иначе InnerTube отвечает 400
    #[test]
    fn context_is_inserted_as_block() {
        let payload = with_context(serde_json::json!({ "query": "daft punk" }));
        let ctx = payload.get("context").expect("context должен быть");
        assert!(ctx.get("client").is_some(), "в context должен быть client");
        assert_eq!(ctx["client"]["clientName"], "WEB_REMIX");
        assert_eq!(payload["query"], "daft punk");
        // поля контекста не должны попасть в корень запроса
        assert!(payload.get("client").is_none());
    }

    /// Готовый контекст не перетирается
    #[test]
    fn existing_context_is_kept() {
        let payload = with_context(
            serde_json::json!({ "context": { "client": { "clientName": "ANDROID" } } }),
        );
        assert_eq!(payload["context"]["client"]["clientName"], "ANDROID");
    }

    fn runs(list: &[&str]) -> Vec<Value> {
        list.iter()
            .map(|s| serde_json::json!({ "text": s }))
            .collect()
    }

    /// Новый формат подписи: первым идёт вид записи, потом исполнитель
    #[test]
    fn parses_song_subtitle() {
        let (artist, album, duration) =
            parse_subtitle(&runs(&["Композиция", " • ", "Daft Punk", " • ", "2013"]));
        assert_eq!(artist, "Daft Punk");
        assert_eq!(album, "");
        assert_eq!(duration, 0.0);
    }

    /// Исполнитель с несколькими артистами
    #[test]
    fn parses_multiple_artists() {
        let (artist, _, _) = parse_subtitle(&runs(&[
            "Композиция",
            " • ",
            "Daft Punk",
            ", ",
            "Pharrell Williams",
            " и ",
            "Nile Rodgers",
        ]));
        assert_eq!(artist, "Daft Punk, Pharrell Williams и Nile Rodgers");
    }

    /// Альбом и длительность
    #[test]
    fn parses_album_and_duration() {
        let (artist, album, duration) = parse_subtitle(&runs(&[
            "Композиция",
            " • ",
            "Daft Punk",
            " • ",
            "Discovery",
            " • ",
            "5:38",
        ]));
        assert_eq!(artist, "Daft Punk");
        assert_eq!(album, "Discovery");
        assert_eq!(duration, 338.0);
    }

    /// Старый формат: исполнитель сразу, без вида записи
    #[test]
    fn parses_legacy_subtitle() {
        let (artist, album, duration) =
            parse_subtitle(&runs(&["Radiohead", " • ", "OK Computer", " • ", "3:55"]));
        assert_eq!(artist, "Radiohead");
        assert_eq!(album, "OK Computer");
        assert_eq!(duration, 235.0);
    }

    /// Подпись без исполнителя: только вид записи и длительность
    #[test]
    fn parses_subtitle_without_artist() {
        let (artist, _, duration) = parse_subtitle(&runs(&["Композиция", " • ", "5:38"]));
        assert_eq!(artist, "");
        assert_eq!(duration, 338.0);
    }

    /// Исполнитель из подписи кнопки воспроизведения
    #[test]
    fn takes_artist_from_overlay() {
        let item = serde_json::json!({
            "overlay": { "musicItemThumbnailOverlayRenderer": { "content": { "musicPlayButtonRenderer": {
                "accessibilityPlayData": { "accessibilityData": { "label": "Aerodynamic - Daft Punk – воспроизвести" } }
            } } } }
        });
        assert_eq!(
            artist_from_overlay(&item, "Aerodynamic").as_deref(),
            Some("Daft Punk")
        );
        // если в подписи нет разделителя — исполнителя не выдумываем
        assert_eq!(
            artist_from_overlay(&item, "Другое").as_deref(),
            Some("Daft Punk")
        );
    }

    /// Подпись может повторять название сокращённо — исполнитель всё равно найдётся
    #[test]
    fn takes_artist_from_shortened_label() {
        let item = serde_json::json!({
            "overlay": { "musicItemThumbnailOverlayRenderer": { "content": { "musicPlayButtonRenderer": {
                "accessibilityPlayData": { "accessibilityData": { "label": "Lose Yourself to Dance (Drumless Edition) - Daft Punk – воспроизвести" } }
            } } } }
        });
        assert_eq!(
            artist_from_overlay(
                &item,
                "Lose Yourself to Dance (Drumless Edition) (feat. Pharrell Williams)"
            )
            .as_deref(),
            Some("Daft Punk")
        );
    }

    /// Если в подписи вовсе нет исполнителя — пусто
    #[test]
    fn artist_absent_without_separator() {
        let item = serde_json::json!({
            "overlay": { "musicItemThumbnailOverlayRenderer": { "content": { "musicPlayButtonRenderer": {
                "accessibilityPlayData": { "accessibilityData": { "label": "Aerodynamic – воспроизвести" } }
            } } } }
        });
        assert_eq!(artist_from_overlay(&item, "Aerodynamic"), None);
    }

    /// Escape-последовательности из строкового литерала страницы
    #[test]
    fn unescapes_js_literal() {
        assert_eq!(unescape_js_literal(r#"{"a":"b"}"#), r#"{"a":"b"}"#);
        assert_eq!(unescape_js_literal(r#"\x7b\x22a\x22\x7d"#), r#"{"a"}"#);
        assert_eq!(
            unescape_js_literal(r#"\u041f\u0440\u0438\u0432\u0435\u0442"#),
            "Привет"
        );
        assert_eq!(unescape_js_literal(r#"a\/b"#), "a/b");
        assert_eq!(unescape_js_literal(r#"q\'q"#), "q'q");
        assert_eq!(unescape_js_literal(r#"n\nt"#), "n\nt");
    }

    /// Чтение литерала в одинарных кавычках
    #[test]
    fn reads_js_literal() {
        let src = r#"'\x7b\x22a\x22\x7d' остальное"#;
        let (value, end) = read_js_literal(src, 1).expect("литерал должен читаться");
        assert_eq!(value, r#"{"a"}"#);
        assert_eq!(&src[end - 1..end], "'");
    }

    /// Данные initialData достаются из страницы и разбираются в JSON
    #[test]
    fn extracts_initial_data() {
        let html = r#"<script>initialData.push({path: '\/search', params: JSON.parse('\x7b\x7d'), data: '\x7b\x22contents\x22\x3a\x5b\x5d\x7d'});</script>"#;
        let data = extract_initial_data(html, "/search").expect("данные должны достаться");
        assert_eq!(data["contents"], serde_json::json!([]));
        // чужой путь не подходит
        assert!(extract_initial_data(html, "/playlist").is_none());
    }

    /// Пути страницы сравниваются по последнему куску
    #[test]
    fn compares_paths_loosely() {
        assert!(same_path("/search", "/search"));
        assert!(same_path("search", "/search"));
        assert!(same_path("\\/search", "/search"));
        assert!(same_path("/browse?x=1", "browse"));
        assert!(!same_path("/playlist", "/search"));
    }

    /// Подписи вида записи понимаются на разных языках
    #[test]
    fn knows_kind_labels_in_several_languages() {
        for label in ["Композиция", "Song", "Titel", "Album"] {
            assert!(
                KIND_LABELS.iter().any(|k| k.eq_ignore_ascii_case(label)),
                "подпись «{label}» должна считаться видом записи"
            );
        }
    }

    /// Идентификатор трека берётся из разных мест ответа
    #[test]
    fn finds_video_id_in_variants() {
        let a = serde_json::json!({ "playlistItemData": { "videoId": "AAA" } });
        assert_eq!(item_video_id(&a).as_deref(), Some("AAA"));
        let b =
            serde_json::json!({ "navigationEndpoint": { "watchEndpoint": { "videoId": "BBB" } } });
        assert_eq!(item_video_id(&b).as_deref(), Some("BBB"));
        let c = serde_json::json!({ "flexColumns": [] });
        assert_eq!(item_video_id(&c), None);
    }

    /// Клиенты для player-endpoint: есть и имя, и версия, и числовой код
    #[test]
    fn player_clients_are_complete() {
        for (name, version, id) in PLAYER_CLIENTS {
            assert!(!name.is_empty());
            assert!(
                version.contains('.'),
                "версия должна быть похожа на дату: {version}"
            );
            assert!(
                id.parse::<u32>().is_ok(),
                "код клиента должен быть числом: {id}"
            );
        }
    }

    /// Вырезается ровно один JSON-объект
    #[test]
    fn slices_json_object() {
        let src = r#"prefix {"a":{"b":1}} suffix"#;
        let obj = slice_json_object(src, src.find('{').unwrap()).unwrap();
        assert_eq!(obj, r#"{"a":{"b":1}}"#);
    }

    /// Скобки внутри строк не влияют на вырезание
    #[test]
    fn slices_json_object_with_braces_in_string() {
        let src = r#"{"a":"}"} rest"#;
        let obj = slice_json_object(src, 0).unwrap();
        assert_eq!(obj, r#"{"a":"}"}"#);
    }

    /// Ответ плеера достаётся из страницы просмотра
    #[test]
    fn reads_player_response_from_html() {
        let html = r#"var ytInitialPlayerResponse = {"playabilityStatus":{"status":"OK"},"streamingData":{"adaptiveFormats":[{"mimeType":"audio/mp4","bitrate":130000,"url":"https://x/a.m4a"}]}};var other=1;"#;
        let v = player_response_from_html(html).expect("ответ должен найтись");
        assert_eq!(v["playabilityStatus"]["status"], "OK");
        assert_eq!(
            audio_url_from_player(&v).as_deref(),
            Some("https://x/a.m4a")
        );
    }

    /// Из форматов выбирается аудио, а не видео
    #[test]
    fn picks_audio_format_only() {
        let v = serde_json::json!({
            "streamingData": {
                "adaptiveFormats": [
                    { "mimeType": "video/mp4", "bitrate": 4000000, "url": "https://x/v.mp4" },
                    { "mimeType": "audio/mp4", "bitrate": 130000, "url": "https://x/a.m4a" }
                ]
            }
        });
        assert_eq!(
            audio_url_from_player(&v).as_deref(),
            Some("https://x/a.m4a")
        );
    }

    /// Формат с зашифрованной подписью не берётся: без браузера он не поедет
    #[test]
    fn skips_ciphered_formats() {
        let v = serde_json::json!({
            "streamingData": {
                "adaptiveFormats": [
                    { "mimeType": "audio/mp4", "signatureCipher": "s=abc" }
                ]
            }
        });
        assert!(audio_url_from_player(&v).is_none());
    }

    /// Трек из результатов YouTube: название, канал и длительность
    #[test]
    fn parses_video_renderer() {
        let item = serde_json::json!({
            "videoId": "a5uQMwRMHcs",
            "title": { "runs": [{ "text": "Instant Crush" }] },
            "ownerText": { "runs": [{ "text": "Daft Punk" }] },
            "lengthText": { "simpleText": "5:38" },
            "thumbnail": { "thumbnails": [{ "url": "https://i/1.jpg" }, { "url": "https://i/2.jpg" }] }
        });
        let t = to_track_video(&item).expect("трек должен получиться");
        assert_eq!(t.id, "a5uQMwRMHcs");
        assert_eq!(t.title, "Instant Crush");
        assert_eq!(t.artist, "Daft Punk");
        assert_eq!(t.duration, 338.0);
        assert_eq!(t.cover.as_deref(), Some("https://i/2.jpg"));
        assert!(t.permalink.contains("a5uQMwRMHcs"));
    }

    /// Без идентификатора трека не будет
    #[test]
    fn video_without_id_is_skipped() {
        let item = serde_json::json!({ "title": { "runs": [{ "text": "x" }] } });
        assert!(to_track_video(&item).is_none());
    }

    /// Собираются все элементы ответа с нужным именем
    #[test]
    fn collects_named_items() {
        let v = serde_json::json!({
            "contents": [
                { "videoRenderer": { "videoId": "AAA" } },
                { "videoRenderer": { "videoId": "BBB" } },
                { "other": 1 }
            ]
        });
        let mut out = Vec::new();
        collect_named(&v, "videoRenderer", &mut out);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0]["videoId"], "AAA");
    }

    /// Живая проверка запасного каталога: запускается по требованию
    #[test]
    #[ignore]
    fn live_youtube_search() {
        let tracks = youtube_search("daft punk", 5).expect("поиск должен что-то найти");
        for t in &tracks {
            println!("{} | {} | {} c | {}", t.title, t.artist, t.duration, t.id);
        }
        assert!(!tracks.is_empty());
    }

    /// Живая проверка воспроизведения: запускается по требованию
    #[test]
    #[ignore]
    fn live_playback() {
        println!("плеер: {}", playback_available());
    }

    /// Файл cookie пишется в формате, который понимает yt-dlp
    #[test]
    fn writes_cookies_txt() {
        let rows = vec![
            CookieRow {
                name: "SID".into(),
                value: "abc".into(),
                domain: ".youtube.com".into(),
                secure: true,
                http_only: true,
            },
            CookieRow {
                name: "SOCS".into(),
                value: "CAI".into(),
                domain: ".google.com".into(),
                secure: false,
                http_only: false,
            },
        ];
        let path = std::env::temp_dir().join("kuro-test-cookies.txt");
        write_cookies_txt(&rows, &path).expect("файл должен записаться");
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let _ = std::fs::remove_file(&path);
        assert!(
            text.contains("#HttpOnly_.youtube.com\tTRUE\tTRUE\t"),
            "нет строки с cookie: {text}"
        );
        assert!(text.contains("\tSID\tabc"), "нет пары имя-значение: {text}");
        assert!(
            text.contains(".google.com\tTRUE\tFALSE\t"),
            "нет обычной cookie: {text}"
        );
    }

    /// Имя аккаунта ищется в любом месте ответа
    #[test]
    fn finds_account_name_in_response() {
        let v = serde_json::json!({
            "accountInfo": { "email": "user@example.com", "nested": { "accountName": "Пользователь" } }
        });
        assert_eq!(
            find_text(&v, &["accountName"]).as_deref(),
            Some("Пользователь")
        );
        assert_eq!(
            find_text(&v, &["email"]).as_deref(),
            Some("user@example.com")
        );
        assert!(find_text(&v, &["missing"]).is_none());
    }

    /// Аватар ищется по ссылке на картинку
    #[test]
    fn finds_avatar_in_response() {
        let v = serde_json::json!({ "photo": { "thumbnails": [{ "url": "https://i/a.jpg", "width": 64 }] } });
        assert_eq!(find_image(&v).as_deref(), Some("https://i/a.jpg"));
        assert!(find_image(&serde_json::json!({ "a": 1 })).is_none());
    }

    /// Без сессии в cookie только согласие
    #[test]
    fn cookie_header_without_account() {
        set_session(None);
        let h = cookie_header();
        assert!(h.contains("CONSENT=YES+cb"));
    }

    /// С подключённым аккаунтом в cookie попадает сессия
    #[test]
    fn cookie_header_with_account() {
        set_session(Some(Session {
            header: "SID=abc; SSID=def".into(),
            sapisid: "sapi".into(),
            file: None,
        }));
        let h = cookie_header();
        assert!(h.contains("SID=abc"), "в cookie нет сессии: {h}");
        set_session(None);
    }

    /// Подпись аккаунта имеет вид SAPISIDHASH время_хэш
    #[test]
    fn sapisid_signature() {
        set_session(Some(Session {
            header: "SID=abc".into(),
            sapisid: "sapi".into(),
            file: None,
        }));
        let a = sapisid_auth().expect("подпись должна быть");
        assert!(a.starts_with("SAPISIDHASH "), "неверный вид подписи: {a}");
        assert!(a.contains('_'), "в подписи нет разделителя: {a}");
        set_session(None);
        assert!(
            sapisid_auth().is_none(),
            "без сессии подписи быть не должно"
        );
    }

    /// Плейлист собирается из узла сетки
    #[test]
    fn reads_playlist_from_grid_node() {
        let v = serde_json::json!({
            "musicPlaylistRenderer": {
                "playlistId": "PL123",
                "title": { "runs": [{ "text": "Мой плейлист" }] },
                "subtitle": { "runs": [{ "text": "7 треков" }] }
            }
        });
        let mut out = Vec::new();
        collect_playlists(&v, &mut out);
        assert_eq!(out.len(), 1, "плейлист не найден");
        assert_eq!(out[0].id, "PL123");
        assert_eq!(out[0].title, "Мой плейлист");
        assert_eq!(out[0].count, 7);
    }

    /// Плейлист собирается из узла списка, где id лежит в ссылке
    #[test]
    fn reads_playlist_from_list_node() {
        let v = serde_json::json!({
            "musicTwoRowItemRenderer": {
                "title": { "runs": [{ "text": "Дорога" }] },
                "navigationEndpoint": {
                    "browseEndpoint": { "browseId": "VLOLAKD5u8" }
                }
            }
        });
        let mut out = Vec::new();
        collect_playlists(&v, &mut out);
        assert_eq!(out.len(), 1, "плейлист не найден");
        assert_eq!(out[0].id, "OLAKD5u8", "префикс VL не срезан");
        assert_eq!(out[0].title, "Дорога");
    }

    /// Один и тот же плейлист не попадает в список дважды
    #[test]
    fn skips_duplicate_playlists() {
        let v = serde_json::json!({
            "a": { "musicPlaylistRenderer": { "playlistId": "PL1", "title": { "runs": [{ "text": "Раз" }] } } },
            "b": { "musicPlaylistRenderer": { "playlistId": "PL1", "title": { "runs": [{ "text": "Раз" }] } } }
        });
        let mut out = Vec::new();
        collect_playlists(&v, &mut out);
        assert_eq!(out.len(), 1, "дубликат не убран");
    }

    /// Число треков читается из подписи
    #[test]
    fn counts_tracks_in_subtitle() {
        assert_eq!(count_from_text("42 трека"), Some(42));
        assert_eq!(count_from_text("1 трек"), Some(1));
        assert_eq!(count_from_text("много"), None);
    }

    /// Cookie читаются из файла Netscape, который пишется при входе
    #[test]
    fn reads_cookies_from_file() {
        let dir = std::env::temp_dir().join("kuro-cookies-test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cookies.txt");
        std::fs::write(
            &path,
            "# Netscape HTTP Cookie File\n\
             #HttpOnly_.youtube.com\tTRUE\t2147483647\tLOGIN_INFO\tYWJj\n\
             .youtube.com\tTRUE\t2147483647\tSID\tsid-value-long-enough\n\
             .google.com\tFALSE\t0\tSAPISID\tsapi-value\n",
        )
        .unwrap();
        let rows = read_cookies_txt(&path);
        assert_eq!(rows.len(), 3, "прочитано не всё: {rows:?}");
        assert_eq!(rows[0].name, "LOGIN_INFO");
        assert!(rows[0].http_only, "у HttpOnly-cookie нет признака");
        assert_eq!(rows[1].value, "sid-value-long-enough");
        assert_eq!(rows[2].name, "SAPISID");
        let _ = std::fs::remove_file(&path);
    }
}
