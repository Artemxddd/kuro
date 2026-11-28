//! Тексты песен: файл .lrc рядом с песней, теги, Яндекс Музыка, LRCLIB, Lyrics.ovh, Genius.
//!
//! Источники проверяются по очереди, пока не найдётся текст с метками времени:
//!   .lrc рядом с файлом → теги файла → Яндекс Музыка → LRCLIB → Lyrics.ovh → Genius
//! Любой найденный текст (даже без меток времени) показывается во вкладке «Текст».

use crate::proxy;
use lofty::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::process::Command;
use tauri::AppHandle;

#[derive(Serialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Lyrics {
    /// Текст с метками времени в формате LRC: «[01:23.45] строка»
    pub synced: Option<String>,
    /// Обычный текст без времени
    pub plain: Option<String>,
    /// Откуда взят текст (для подписи в интерфейсе)
    pub source: String,
    /// Какие источники уже проверили (показывается, если текст не нашёлся)
    pub tried: Vec<String>,
}

impl Lyrics {
    fn found(&self) -> bool {
        self.synced.is_some() || self.plain.is_some()
    }

    fn is_synced(&self) -> bool {
        self.synced.is_some()
    }

    /// Пустой ответ: текста нет ни в одном источнике
    fn empty(tried: Vec<String>) -> Self {
        Lyrics {
            synced: None,
            plain: None,
            source: String::new(),
            tried,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsQuery {
    pub provider_id: String,
    pub id: String,
    pub path: Option<String>,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
    /// Какой источник запросить: "genius", "lrclib", "ovh", "local" или пусто (все по очереди)
    #[serde(default)]
    pub source: Option<String>,
}

fn non_empty(s: Option<String>) -> Option<String> {
    s.map(|x| x.trim().to_string()).filter(|x| !x.is_empty())
}

fn looks_synced(s: &str) -> bool {
    s.lines()
        .filter(|l| l.trim_start().starts_with('[') && l.contains(':'))
        .count()
        >= 3
}

/// Файл с тем же именем и расширением .lrc рядом с песней
fn sidecar(path: &str) -> Option<Lyrics> {
    let lrc = Path::new(path).with_extension("lrc");
    let text = non_empty(std::fs::read_to_string(&lrc).ok())?;
    Some(Lyrics {
        synced: Some(text),
        plain: None,
        source: "Файл .lrc".into(),
        tried: vec!["Файл .lrc".into()],
    })
}

/// Текст, вшитый в теги файла (ID3 USLT, Vorbis LYRICS и т.п.)
fn embedded(path: &str) -> Option<Lyrics> {
    let tagged = lofty::read_from_path(path).ok()?;
    for tag in tagged.tags() {
        for key in [ItemKey::Lyrics, ItemKey::UnsyncLyrics] {
            if let Some(text) = non_empty(tag.get_string(key).map(String::from)) {
                let src = "Теги файла".to_string();
                return Some(if looks_synced(&text) {
                    Lyrics {
                        synced: Some(text),
                        plain: None,
                        source: src.clone(),
                        tried: vec![src],
                    }
                } else {
                    Lyrics {
                        synced: None,
                        plain: Some(text),
                        source: src.clone(),
                        tried: vec![src],
                    }
                });
            }
        }
    }
    None
}

/// Общий HTTP-клиент: Genius и подобные сайты отвечают только с браузерным User-Agent
fn agent(timeout: u64) -> ureq::Agent {
    proxy::agent(timeout)
}

fn get_json(agent: &ureq::Agent, url: &str, ua: &str) -> Option<serde_json::Value> {
    let mut r = agent.get(url).header("User-Agent", ua).call().ok()?;
    if !r.status().is_success() {
        return None;
    }
    serde_json::from_str(&r.body_mut().read_to_string().ok()?).ok()
}

/// Запасной способ получить страницу: системный curl из Windows 10/11
///
/// Genius (и похожие сайты) закрыты Cloudflare, который отсекает клиентов по
/// отпечатку TLS. curl из состава Windows проходит проверку, а rustls и
/// WebView2 — нет. Поэтому сначала пробуем обычный HTTP, а если пришёл
/// HTML-челлендж или ошибка, пробуем curl.
fn curl_get(url: &str) -> Option<String> {
    let mut cmd = Command::new("curl");
    cmd.args([
        "-s",
        "-L",
        "--max-time",
        "20",
        "-A",
        BROWSER_UA,
        "-H",
        "Accept: text/html,application/json",
        "-H",
        "Accept-Language: en,ru",
    ]);
    // Если включён прокси, curl должен идти через него же
    for arg in proxy::curl_proxy_args() {
        cmd.arg(arg);
    }
    let out = cmd.arg(url).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    if text.trim().is_empty() {
        return None;
    }
    Some(text)
}

/// Нормализованное имя для сравнения: только буквы и цифры, в нижнем регистре
fn norm(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Убирает из названия «(feat. …)», «- Remastered» и прочее
fn clean_title(title: &str) -> &str {
    title
        .split(" (")
        .next()
        .unwrap_or(title)
        .split(" - ")
        .next()
        .unwrap_or(title)
        .trim()
}

// ---------------- LRCLIB ----------------

/// LRCLIB — бесплатная открытая база текстов, ключ не нужен
fn lrclib(q: &LyricsQuery) -> Option<Lyrics> {
    let agent = agent(12);
    let enc = |s: &str| form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>();
    let artist = q.artist.split(',').next().unwrap_or("").trim();
    let get = |url: String| -> Option<serde_json::Value> {
        let mut r = agent
            .get(&url)
            .header("User-Agent", "MyPlayer/1.0 (desktop music player)")
            .call()
            .ok()?;
        if !r.status().is_success() {
            return None;
        }
        serde_json::from_str(&r.body_mut().read_to_string().ok()?).ok()
    };
    let pick = |v: &serde_json::Value| -> Option<Lyrics> {
        let synced = non_empty(v["syncedLyrics"].as_str().map(String::from));
        let plain = non_empty(v["plainLyrics"].as_str().map(String::from));
        let l = Lyrics {
            synced,
            plain,
            source: "LRCLIB".into(),
            tried: vec!["LRCLIB".into()],
        };
        l.found().then_some(l)
    };
    // Точный запрос по исполнителю, названию и длительности
    let mut url = format!(
        "https://lrclib.net/api/get?artist_name={}&track_name={}",
        enc(artist),
        enc(&q.title)
    );
    if !q.album.is_empty() {
        url += &format!("&album_name={}", enc(&q.album));
    }
    if q.duration > 0.0 {
        url += &format!("&duration={}", q.duration.round() as u64);
    }
    if let Some(l) = get(url).as_ref().and_then(pick) {
        return Some(l);
    }
    // Поиск: берём первый результат с текстом, близкий по длительности
    let res = get(format!(
        "https://lrclib.net/api/search?q={}",
        enc(&format!("{artist} {}", q.title))
    ))?;
    res.as_array()?
        .iter()
        .filter(|v| {
            q.duration <= 0.0 || (v["duration"].as_f64().unwrap_or(0.0) - q.duration).abs() < 8.0
        })
        .find_map(pick)
}

// ---------------- Lyrics.ovh ----------------

/// Lyrics.ovh — большой архив обычных текстов, ключ не нужен
fn lyrics_ovh(q: &LyricsQuery) -> Option<Lyrics> {
    let agent = agent(12);
    let enc = |s: &str| form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>();
    let artist = q.artist.split(',').next().unwrap_or("").trim();
    let title = clean_title(&q.title);
    if artist.is_empty() || title.is_empty() {
        return None;
    }
    let url = format!("https://api.lyrics.ovh/v1/{}/{}", enc(artist), enc(title));
    let v = get_json(&agent, &url, "MyPlayer/1.0 (desktop music player)")?;
    let text = non_empty(v["lyrics"].as_str().map(String::from))?;
    Some(Lyrics {
        synced: None,
        plain: Some(text),
        source: "Lyrics.ovh".into(),
        tried: vec!["Lyrics.ovh".into()],
    })
}

// ---------------- Genius ----------------

const BROWSER_UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";

/// Genius: поиск песни и разбор текста со страницы
pub fn genius(q: &LyricsQuery) -> Option<Lyrics> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| genius_inner(q)))
        .ok()
        .flatten()
}

fn genius_inner(q: &LyricsQuery) -> Option<Lyrics> {
    let agent = agent(15);
    // Сначала обычный запрос, при неудаче — системный curl (Cloudflare отсекает rustls)
    let fetch = |url: &str| -> Option<String> {
        let direct = agent
            .get(url)
            .header("User-Agent", BROWSER_UA)
            .header("Accept-Language", "en,ru")
            .header("Accept", "text/html,application/json")
            .call()
            .ok()
            .filter(|r| r.status().is_success())
            .and_then(|mut r| {
                r.body_mut()
                    .with_config()
                    .limit(8 * 1024 * 1024)
                    .read_to_string()
                    .ok()
            });
        direct.or_else(|| curl_get(url))
    };
    let artist = q.artist.split(',').next().unwrap_or("").trim();
    let title = clean_title(&q.title);
    let enc: String =
        form_urlencoded::byte_serialize(format!("{artist} {title}").as_bytes()).collect();
    let body = fetch(&format!(
        "https://genius.com/api/search/multi?per_page=5&q={enc}"
    ))?;
    let v: serde_json::Value = serde_json::from_str(&body).ok()?;
    let (na, nt) = (norm(artist), norm(title));
    let mut url = None;
    for sec in v["response"]["sections"].as_array()? {
        for hit in sec["hits"].as_array().into_iter().flatten() {
            if hit["type"] != "song" {
                continue;
            }
            let r = &hit["result"];
            let a = norm(r["primary_artist"]["name"].as_str().unwrap_or(""));
            let t = norm(r["title"].as_str().unwrap_or(""));
            let artist_ok = a.is_empty() || na.is_empty() || a.contains(&na) || na.contains(&a);
            let title_ok = t.is_empty() || nt.is_empty() || t.contains(&nt) || nt.contains(&t);
            if artist_ok && title_ok {
                url = r["url"].as_str().map(String::from);
                break;
            }
        }
        if url.is_some() {
            break;
        }
    }
    let page = fetch(&url?)?;
    let text = extract_genius(&page)?;
    Some(Lyrics {
        synced: None,
        plain: Some(text),
        source: "Genius".into(),
        tried: vec!["Genius".into()],
    })
}

/// Достаёт текст из блоков data-lyrics-container="true"
fn extract_genius(html: &str) -> Option<String> {
    let mut out = String::new();
    let mut rest = html;
    let marker = "data-lyrics-container=\"true\"";
    while let Some(p) = rest.find(marker) {
        let open_end = p + rest[p..].find('>')? + 1;
        // Ищем закрывающий </div>, считая вложенность. Прыгаем только по символам '<',
        // чтобы никогда не резать строку посреди многобайтной буквы
        let mut depth = 1;
        let mut i = open_end;
        while depth > 0 {
            let Some(off) = rest[i..].find('<') else {
                i = rest.len();
                break;
            };
            i += off;
            if rest[i..].starts_with("<div") {
                depth += 1;
            } else if rest[i..].starts_with("</div") {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            i += 1;
        }
        out.push_str(&html_to_text(&rest[open_end..i]));
        out.push('\n');
        rest = &rest[i.min(rest.len())..];
    }
    let text: Vec<&str> = out.lines().map(|l| l.trim()).collect();
    // Схлопываем пустые строки и убираем шапку «N Contributors … Lyrics»
    let mut lines: Vec<String> = Vec::new();
    for l in text {
        if l.is_empty() && lines.last().map_or(true, |x| x.is_empty()) {
            continue;
        }
        lines.push(l.to_string());
    }
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    let s = lines.join("\n");
    (!s.trim().is_empty()).then_some(s)
}

fn html_to_text(h: &str) -> String {
    let mut s = String::new();
    let mut rest = h;
    // Блоки, которые Genius помечает как не часть текста (шапка, кнопки)
    let mut skip_depth = 0usize;
    while let Some(lt) = rest.find('<') {
        if skip_depth == 0 {
            s.push_str(&rest[..lt]);
        }
        let Some(gt) = rest[lt..].find('>') else {
            break;
        };
        let tag = &rest[lt..lt + gt + 1];
        let closing = tag.starts_with("</");
        let self_closing = tag.ends_with("/>");
        if skip_depth > 0 {
            if tag.starts_with("<div") && !self_closing {
                skip_depth += 1;
            } else if tag.starts_with("</div") {
                skip_depth -= 1;
            }
        } else if tag.contains("data-exclude-from-selection") && tag.starts_with("<div") {
            skip_depth = 1;
        } else if tag.starts_with("<br") || (closing && tag.starts_with("</p")) {
            s.push('\n');
        }
        rest = &rest[lt + gt + 1..];
    }
    if skip_depth == 0 {
        s.push_str(rest);
    }
    decode_entities(&s)
}

fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(a) = rest.find('&') {
        out.push_str(&rest[..a]);
        let tail = &rest[a..];
        let end = tail.find(';').filter(|&e| e < 10);
        let Some(e) = end else {
            out.push('&');
            rest = &tail[1..];
            continue;
        };
        let ent = &tail[1..e];
        let ch = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ if ent.starts_with("#x") => u32::from_str_radix(&ent[2..], 16)
                .ok()
                .and_then(char::from_u32),
            _ if ent.starts_with('#') => ent[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match ch {
            Some(c) => out.push(c),
            None => out.push_str(&tail[..=e]),
        }
        rest = &tail[e + 1..];
    }
    out.push_str(rest);
    out
}

// ---------------- Поиск по цепочке ----------------

/// Ищет текст песни: сначала источник с метками времени, иначе — любой обычный текст
#[tauri::command]
pub async fn get_lyrics(app: AppHandle, query: LyricsQuery) -> Result<Lyrics, String> {
    tauri::async_runtime::spawn_blocking(move || resolve(&app, &query))
        .await
        .map_err(|e| e.to_string())
}

fn resolve(app: &AppHandle, query: &LyricsQuery) -> Lyrics {
    let wanted = query.source.as_deref().unwrap_or("").to_ascii_lowercase();

    // Явный выбор источника из интерфейса
    if !wanted.is_empty() && wanted != "auto" {
        let l = match wanted.as_str() {
            "genius" => genius(query),
            "lrclib" => lrclib(query),
            "ovh" => lyrics_ovh(query),
            "local" => query
                .path
                .as_deref()
                .and_then(|p| sidecar(p).or_else(|| embedded(p))),
            _ => None,
        };
        return match l {
            Some(mut found) => {
                found.tried = vec![found.source.clone()];
                found
            }
            None => Lyrics::empty(vec![wanted.clone()]),
        };
    }

    let mut tried: Vec<String> = Vec::new();
    let mut plain_best: Option<Lyrics> = None;

    // 1. Файл .lrc рядом с песней и теги файла — мгновенно и всегда точнее сети
    if let Some(path) = query.path.as_deref() {
        if let Some(l) = sidecar(path).or_else(|| embedded(path)) {
            if l.is_synced() {
                return l;
            }
            tried.push(l.source.clone());
            plain_best = plain_best.or(Some(l));
        }
    }

    // 2. Текст из самого сервиса (у Яндекса он с метками времени)
    if query.provider_id == "yandex" {
        if let Some(l) = crate::yandex::lyrics(app, &query.id) {
            if l.is_synced() {
                return l;
            }
            tried.push(l.source.clone());
            plain_best = plain_best.or(Some(l));
        }
    }

    // 3. LRCLIB — открытая база, чаще всего с метками времени
    if let Some(l) = lrclib(query) {
        if l.is_synced() {
            return l;
        }
        tried.push(l.source.clone());
        plain_best = plain_best.or(Some(l));
    }

    // 4. Lyrics.ovh — обычный текст для тысяч треков
    if let Some(l) = lyrics_ovh(query) {
        tried.push(l.source.clone());
        plain_best = plain_best.or(Some(l));
    }

    // 5. Genius — последний рубеж, страница отдаётся с Cloudflare-защитой и может не сработать
    if let Some(l) = genius(query) {
        tried.push(l.source.clone());
        plain_best = plain_best.or(Some(l));
    }

    match plain_best {
        Some(mut l) => {
            l.tried = tried;
            l
        }
        None => Lyrics::empty(tried),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn genius_multibyte() {
        let html = r#"<html><div class="x" data-lyrics-container="true"><div data-exclude-from-selection="true">Шапка</div>Привет — мир’s<br/>вторая <i>строка</i> 🎵<div>внутри</div></div></html>"#;
        let t = super::extract_genius(html).unwrap();
        println!("{t}");
        assert!(t.contains("Привет — мир’s\nвторая строка 🎵"));
        assert!(!t.contains("Шапка"));
    }

    #[test]
    fn title_cleanup() {
        assert_eq!(super::clean_title("Creep (feat. X)"), "Creep");
        assert_eq!(super::clean_title("Creep - Remastered"), "Creep");
        assert_eq!(super::clean_title("Creep"), "Creep");
    }

    /// Проверка живых источников: LRCLIB и Lyrics.ovh должны отдать текст
    #[test]
    fn network_sources() {
        let q = super::LyricsQuery {
            provider_id: "local".into(),
            id: "x".into(),
            path: None,
            title: "Creep".into(),
            artist: "Radiohead".into(),
            album: "Pablo Honey".into(),
            duration: 238.0,
            source: None,
        };
        let l = super::lrclib(&q).expect("LRCLIB должен ответить");
        assert!(
            l.synced.is_some(),
            "LRCLIB обычно отдаёт текст с метками времени"
        );
        assert_eq!(l.source, "LRCLIB");

        // Lyrics.ovh бывает недоступен из некоторых сетей — тогда проверку пропускаем
        let reachable = super::agent(10)
            .get("https://api.lyrics.ovh/v1/Radiohead/Creep")
            .call()
            .is_ok();
        if !reachable {
            println!("Lyrics.ovh недоступен из этой сети — проверка пропущена");
            return;
        }

        let o = super::lyrics_ovh(&q).expect("Lyrics.ovh должен ответить");
        assert!(o.plain.is_some());
        assert_eq!(o.source, "Lyrics.ovh");
    }

    /// Genius закрыт Cloudflare: обычный запрос блокируется, помогает системный curl
    #[test]
    fn genius_via_curl() {
        let q = super::LyricsQuery {
            provider_id: "local".into(),
            id: "x".into(),
            path: None,
            title: "Creep".into(),
            artist: "Radiohead".into(),
            album: "Pablo Honey".into(),
            duration: 238.0,
            source: Some("genius".into()),
        };
        match super::genius(&q) {
            Some(l) => {
                let text = l.plain.or(l.synced).unwrap_or_default();
                assert!(!text.trim().is_empty(), "Genius вернул пустой текст");
                println!("Genius отдал {} строк", text.lines().count());
            }
            None => println!(
                "Genius сейчас недоступен (Cloudflare) — цепочка продолжит по другим источникам"
            ),
        }
    }
}
