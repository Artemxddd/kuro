//! SoundCloud: поиск треков, воспроизведение и вход в аккаунт.
//!
//! Неофициальное API: публичный client_id берётся из собственного JS-бандла сайта
//! (он периодически меняется, поэтому ищем его заново при ошибке 401).
//! Звук отдаётся потоком HLS (fMP4) — проигрывает его hls.js в интерфейсе,
//! а манифест и сегменты проходят через наш прокси stream:// с CORS-заголовками.
//!
//! Аккаунт подключается как в Яндекс Музыке: открывается окно со страницей
//! авторизации SoundCloud, пользователь входит, а код из адреса перенаправления
//! приложение меняет на токен. С токеном доступны «Мне нравится», плейлисты
//! аккаунта и лайк, который уходит в сам SoundCloud.

use crate::proxy;
use serde::Serialize;
use serde_json::Value;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, Url, WebviewUrl, WebviewWindowBuilder};

const BROWSER_UA: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";
const API: &str = "https://api-v2.soundcloud.com";
/// Страница авторизации SoundCloud
const AUTH: &str = "https://secure.soundcloud.com/authorize";
/// Страница обмена кода на токен
const TOKEN_URL: &str = "https://secure.soundcloud.com/oauth/token";
/// Адрес, на который SoundCloud возвращает код входа
const REDIRECT: &str = "http://127.0.0.1:8899/callback";
/// Порт локального слушателя, который забирает код входа
const CALLBACK_PORT: u16 = 8899;

/// Запасной публичный ключ доступа.
///
/// Ключ обычно берётся из JS-бандла сайта, но сам сайт soundcloud.com бывает
/// недоступен из сети (например, закрыт провайдером или реестром). Каталог на
/// api-v2 при этом работает, поэтому в such случаях берём ключ из этого списка.
const FALLBACK_CLIENT_IDS: &[&str] = &[
    "0cee5ACoYsXOCiDf1bzxpXPKpZmof2hI",
    "39AVoiZVrdvJEMFLH8T0c5WGshQaAPRJ",
];

/// Найденный client_id и время, когда он был получен
#[derive(Default)]
pub struct SoundCloudState {
    client_id: Mutex<Option<(String, u64)>>,
    /// Ключ, который реально сработал на api-v2 (проверен запросом)
    verified: Mutex<Option<(String, u64)>>,
    /// Токен входа в аккаунт
    token: Mutex<Option<String>>,
    /// Подключённый аккаунт
    account: Mutex<Option<ScAccount>>,
}

/// Аккаунт SoundCloud
#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct ScAccount {
    /// Подключён ли аккаунт
    pub connected: bool,
    /// Идентификатор пользователя
    pub id: String,
    /// Имя пользователя
    pub username: String,
    /// Ссылка на профиль
    pub permalink: String,
    /// Аватар
    pub avatar: Option<String>,
}

/// Плейлист аккаунта SoundCloud
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ScPlaylist {
    pub id: String,
    pub title: String,
    /// Сколько в нём треков
    pub count: usize,
    pub cover: Option<String>,
}

/// Трек SoundCloud в общем виде
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ScTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Длительность в секундах
    pub duration: f64,
    pub cover: Option<String>,
    pub permalink: String,
    /// Можно ли включить трек
    pub playable: bool,
}

/// Что и как играть: обычный файл или поток HLS
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ScStream {
    /// "direct" — обычный файл, "hls" — поток с манифестом
    pub kind: String,
    pub url: String,
}

fn agent(timeout: u64) -> ureq::Agent {
    proxy::agent(timeout)
}

fn fetch_text(agent: &ureq::Agent, url: &str) -> Option<String> {
    let mut r = agent
        .get(url)
        .header("User-Agent", BROWSER_UA)
        .call()
        .ok()?;
    if !r.status().is_success() {
        return None;
    }
    r.body_mut().read_to_string().ok()
}

fn fetch_json(agent: &ureq::Agent, url: &str) -> Option<Value> {
    let text = fetch_text(agent, url)?;
    serde_json::from_str(&text).ok()
}

/// Вытаскивает значение, идущее сразу за подстрокой: client_id":"abcdef…"
fn grab_after(hay: &str, needle: &str, min_len: usize, max_len: usize) -> Option<String> {
    let mut from = 0usize;
    while let Some(p) = hay[from..].find(needle) {
        let mut i = from + p + needle.len();
        let bytes = hay.as_bytes();
        // Пропускаем разделители: пробелы, двоеточие, знак равенства, кавычки
        while i < bytes.len()
            && matches!(bytes[i], b' ' | b'\t' | b':' | b'=' | b'"' | b'\'' | b'`')
        {
            i += 1;
        }
        let beg = i;
        while i < bytes.len() && bytes[i].is_ascii_alphanumeric() {
            i += 1;
        }
        let s = &hay[beg..i];
        if s.len() >= min_len && s.len() <= max_len {
            return Some(s.to_string());
        }
        from = from + p + needle.len();
    }
    None
}

/// Адреса JS-бандлов SoundCloud со страницы
///
/// Раньше здесь искалась подстрока ".js\" и последний перед ней "https://",
/// но на странице есть и встроенный код со строками вида ".js\" — из-за
/// этого адрес получался с мусором, и бандл с ключом доступа пропускался.
/// Теперь перебираем все ссылки и берём те, что оканчиваются на ".js".
fn script_urls(html: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut from = 0usize;
    while let Some(p) = html[from..].find("https://") {
        let start = from + p;
        let rest = &html[start..];
        let end = rest
            .find(|c: char| {
                c == '"'
                    || c == '\''
                    || c == ' '
                    || c == '\t'
                    || c == '\n'
                    || c == '\r'
                    || c == '<'
                    || c == '>'
                    || c == ')'
                    || c == ','
                    || c == ';'
                    || c == '\\'
            })
            .unwrap_or(rest.len());
        let url = &rest[..end];
        if url.contains("/assets/") && url.ends_with(".js") && !out.iter().any(|x| x == url) {
            out.push(url.to_string());
        }
        from = start + "https://".len();
    }
    out
}

/// Ищет актуальный client_id в бандлах сайта
fn discover_client_id(agent: &ureq::Agent) -> Option<String> {
    let html = fetch_text(agent, "https://soundcloud.com/")?;
    for url in script_urls(&html) {
        let Some(js) = fetch_text(agent, &url) else {
            continue;
        };
        if let Some(id) = grab_after(&js, "client_id", 20, 64) {
            return Some(id);
        }
    }
    None
}

/// Актуальный client_id: из кэша или ищем заново
///
/// Если сайт недоступен, отдаём None — тогда возьмётся запасной ключ.
fn client_id(state: &SoundCloudState, force: bool) -> Option<String> {
    if let Ok(guard) = state.client_id.lock() {
        if !force {
            if let Some((id, at)) = guard.as_ref() {
                // Кэш живёт час: client_id устаревает, но не каждый час
                if now_secs().saturating_sub(*at) < 3600 {
                    return Some(id.clone());
                }
            }
        }
    }
    let agent = agent(20);
    let id = discover_client_id(&agent)?;
    if let Ok(mut guard) = state.client_id.lock() {
        *guard = Some((id.clone(), now_secs()));
    }
    Some(id)
}

/// Все ключи, которые можно попробовать: проверенный, найденный на сайте и запасные
fn client_ids(state: &SoundCloudState) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    // Ключ, который уже сработал на api-v2, — самый надёжный
    if let Ok(guard) = state.verified.lock() {
        if let Some((id, at)) = guard.as_ref() {
            if now_secs().saturating_sub(*at) < 3600 {
                ids.push(id.clone());
            }
        }
    }
    if let Some(id) = client_id(state, false) {
        if !ids.iter().any(|x| x == &id) {
            ids.push(id);
        }
    }
    for id in FALLBACK_CLIENT_IDS {
        if !ids.iter().any(|x| x == id) {
            ids.push((*id).to_string());
        }
    }
    ids
}

/// Запоминает ключ, который реально сработал
fn remember_verified(state: &SoundCloudState, id: &str) {
    if let Ok(mut guard) = state.verified.lock() {
        *guard = Some((id.to_string(), now_secs()));
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Адрес запроса к api-v2 с ключом доступа
///
/// Разделитель выбирается по наличию параметров в пути: без них нужен «?»,
/// с ними — «&». Это же правило используется для медиа-ссылок.
fn api_url(path: &str, cid: &str) -> String {
    let sep = if path.contains('?') { '&' } else { '?' };
    format!("{API}{path}{sep}client_id={cid}")
}

/// Запрос к api-v2 с client_id; при 401 пробуем следующий ключ
///
/// Ключ добавляется к адресу знаком «?», если в пути ещё нет параметров,
/// и знаком «&», если параметры уже есть. Раньше здесь всегда ставился «&»,
/// из-за чего запросы вида /tracks/{id} (без параметров) уходили на сервер
/// с адресом «/tracks/{id}&client_id=…» и тот отвечал 401.
fn api_get(app: &AppHandle, path: &str) -> Result<Value, String> {
    let state = app.state::<SoundCloudState>();
    let agent = agent(20);
    let ids = client_ids(&state);
    if ids.is_empty() {
        return Err("Нет ключа доступа SoundCloud".into());
    }
    for cid in ids {
        let url = api_url(path, &cid);
        match agent.get(&url).header("User-Agent", BROWSER_UA).call() {
            Ok(mut r) if r.status().is_success() => {
                let text = r.body_mut().read_to_string().map_err(|e| e.to_string())?;
                let v = serde_json::from_str(&text).map_err(|e| e.to_string())?;
                remember_verified(&state, &cid);
                return Ok(v);
            }
            Ok(r) if r.status().as_u16() == 401 || r.status().as_u16() == 403 => continue,
            Ok(r) => return Err(format!("SoundCloud ответил кодом {}", r.status().as_u16())),
            Err(e) => return Err(format!("Сеть недоступна: {e}")),
        }
    }
    Err("SoundCloud отклонил ключ доступа — обнови приложение".into())
}

/// Приводит трек из API к общему виду
fn to_track(v: &Value) -> Option<ScTrack> {
    let id = v["id"].as_u64()?;
    let title = v["title"].as_str().unwrap_or("Без названия").to_string();
    let artist = v["user"]["username"].as_str().unwrap_or("").to_string();
    let duration = v["duration"].as_f64().unwrap_or(0.0) / 1000.0;
    let permalink = format!(
        "https://soundcloud.com{}",
        v["permalink_url"].as_str().unwrap_or("")
    );
    let cover = v["artwork_url"]
        .as_str()
        .map(|c| c.replace("-large", "-t500x500"));
    let playable = !v["policy"].as_str().unwrap_or("ALLOW").eq("SNIP");
    Some(ScTrack {
        id: id.to_string(),
        title,
        artist,
        album: v["genre"].as_str().unwrap_or("").to_string(),
        duration,
        cover,
        permalink,
        playable,
    })
}

/// Текущий client_id (для медиа-ссылок)
pub fn sc_client_id(app: &AppHandle) -> Option<String> {
    let state = app.state::<SoundCloudState>();
    client_ids(&state).into_iter().next()
}

/// Поиск треков в каталоге SoundCloud
#[tauri::command]
pub async fn sc_search(
    app: AppHandle,
    query: String,
    limit: Option<u32>,
) -> Result<Vec<ScTrack>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let q = urlenc(&query);
        let n = limit.unwrap_or(30).clamp(1, 50);
        let v = api_get(&app, &format!("/search/tracks?q={q}&limit={n}"))?;
        let items = v["collection"].as_array().cloned().unwrap_or_default();
        Ok(items.iter().filter_map(to_track).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Подробности трека
#[tauri::command]
pub async fn sc_track(app: AppHandle, id: String) -> Result<ScTrack, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let v = api_get(&app, &format!("/tracks/{id}"))?;
        to_track(&v).ok_or_else(|| "SoundCloud не вернул трек".to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Готовая ссылка для воспроизведения: обычный файл или HLS-манифест
#[tauri::command]
pub async fn sc_resolve(app: AppHandle, id: String) -> Result<ScStream, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let v = api_get(&app, &format!("/tracks/{id}"))?;
        let transcodings = v["media"]["transcodings"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if transcodings.is_empty() {
            return Err("У трека нет доступных потоков".into());
        }
        let cid = sc_client_id(&app).ok_or("Нет ключа доступа SoundCloud")?;

        // 1. Обычный файл — лучший вариант, играет без hls.js
        for t in &transcodings {
            if t["format"]["protocol"].as_str() == Some("progressive") {
                if let Some(url) = t["url"].as_str() {
                    let sep = if url.contains('?') { '&' } else { '?' };
                    return Ok(ScStream {
                        kind: "direct".into(),
                        url: format!("{url}{sep}client_id={cid}"),
                    });
                }
            }
        }

        // 2. HLS: media-endpoint отдаёт подписанный адрес манифеста
        for t in &transcodings {
            if t["format"]["protocol"].as_str() == Some("hls") {
                let Some(url) = t["url"].as_str() else {
                    continue;
                };
                let sep = if url.contains('?') { '&' } else { '?' };
                let agent = agent(20);
                let j = fetch_json(&agent, &format!("{url}{sep}client_id={cid}"))
                    .ok_or("SoundCloud не отдал адрес потока")?;
                let manifest = j["url"].as_str().ok_or("Пустой адрес потока")?.to_string();
                return Ok(ScStream {
                    kind: "hls".into(),
                    url: manifest,
                });
            }
        }

        Err("У трека нет доступных потоков".into())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Кодирование строки для подстановки в запрос
pub fn urlenc(s: &str) -> String {
    form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

// ---------- Аккаунт ----------

/// Токен входа, если аккаунт подключён
fn token(state: &SoundCloudState) -> Option<String> {
    state.token.lock().ok().and_then(|g| g.clone())
}

fn set_token(state: &SoundCloudState, value: Option<String>) {
    if let Ok(mut g) = state.token.lock() {
        *g = value;
    }
}

fn account_of(state: &SoundCloudState) -> Option<ScAccount> {
    state.account.lock().ok().and_then(|g| g.clone())
}

fn set_account(state: &SoundCloudState, value: Option<ScAccount>) {
    if let Ok(mut g) = state.account.lock() {
        *g = value;
    }
}

/// Запрос к api-v2 от имени аккаунта
fn api_get_auth(app: &AppHandle, path: &str, token: &str) -> Result<Value, String> {
    let state = app.state::<SoundCloudState>();
    let agent = agent(20);
    let ids = client_ids(&state);
    if ids.is_empty() {
        return Err("Нет ключа доступа SoundCloud".into());
    }
    let mut last = String::new();
    for cid in ids {
        let url = api_url(path, &cid);
        match agent
            .get(&url)
            .header("User-Agent", BROWSER_UA)
            .header("Authorization", format!("OAuth {token}"))
            .call()
        {
            Ok(mut r) if r.status().is_success() => {
                let text = r.body_mut().read_to_string().map_err(|e| e.to_string())?;
                let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
                remember_verified(&state, &cid);
                return Ok(v);
            }
            Ok(mut r) => {
                let body = r.body_mut().read_to_string().unwrap_or_default();
                last = format!(
                    "SoundCloud ответил кодом {}: {}",
                    r.status().as_u16(),
                    body.trim()
                );
            }
            Err(e) => return Err(format!("Сеть недоступна: {e}")),
        }
    }
    Err(if last.is_empty() {
        "SoundCloud отклонил ключ доступа — обнови приложение".into()
    } else {
        last
    })
}

/// Меняет код входа на токен
fn exchange_code(app: &AppHandle, code: &str) -> Result<String, String> {
    let state = app.state::<SoundCloudState>();
    let cid = client_id(&state, false).ok_or("Нет ключа доступа SoundCloud")?;
    let agent = agent(20);
    let body = format!(
        "client_id={}&grant_type=authorization_code&code={}&redirect_uri={}",
        urlenc(&cid),
        urlenc(code),
        urlenc(REDIRECT)
    );
    let mut r = agent
        .post(TOKEN_URL)
        .header("User-Agent", BROWSER_UA)
        .header(
            "Content-Type",
            "application/x-www-form-urlencoded; charset=UTF-8",
        )
        .send(body.as_bytes())
        .map_err(|e| format!("Сеть недоступна: {e}"))?;
    let text = r.body_mut().read_to_string().unwrap_or_default();
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if let Some(t) = v["access_token"].as_str() {
        if !t.is_empty() {
            return Ok(t.to_string());
        }
    }
    let err = v["error"].as_str().unwrap_or("").to_string();
    let desc = v["error_description"].as_str().unwrap_or("").to_string();
    Err(match (err.as_str(), desc.as_str()) {
        ("", "") => format!(
            "SoundCloud не принял код входа: {}",
            text.trim().chars().take(120).collect::<String>()
        ),
        ("invalid_grant", _) => "SoundCloud отклонил код входа. Попробуй войти ещё раз.".into(),
        ("invalid_request", _) => {
            "SoundCloud не принял запрос обмена кода. Попробуй войти ещё раз.".into()
        }
        (e, d) => format!("SoundCloud: {e} {d}").trim().to_string(),
    })
}

/// Подключённый аккаунт
#[tauri::command]
pub fn sc_account(app: AppHandle) -> Option<ScAccount> {
    account_of(&app.state::<SoundCloudState>())
}

/// Отключает аккаунт
#[tauri::command]
pub fn sc_logout(app: AppHandle) {
    let state = app.state::<SoundCloudState>();
    set_token(&state, None);
    set_account(&state, None);
    let _ = app.emit_to("main", "sc-account", ScAccount::default());
}

/// Ссылка для входа в SoundCloud
///
/// На телефоне окна входа нет, поэтому ссылку открывают в системном браузере,
/// а код из адреса страницы вставляют вручную — см. `sc_use_code`.
#[tauri::command]
pub async fn sc_login_url(app: AppHandle) -> Result<String, String> {
    let state = app.state::<SoundCloudState>();
    let cid = client_id(&state, false).ok_or("Нет ключа доступа SoundCloud: сайт не отдал его")?;
    Ok(format!(
        "{AUTH}?client_id={}&response_type=code&redirect_uri={}&scope=non-expiring",
        urlenc(&cid),
        urlenc(REDIRECT)
    ))
}

/// Открывает окно входа в SoundCloud
///
/// Код входа SoundCloud возвращает на локальный адрес, поэтому приложение
/// поднимает слушатель на этом порту и забирает код из запроса браузера.
/// На телефоне окон нет — там вход идёт по коду, см. `sc_use_code`.
#[cfg(desktop)]
#[tauri::command]
pub async fn sc_login(app: AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("sc-auth") {
        let _ = w.set_focus();
        return Ok(());
    }
    let state = app.state::<SoundCloudState>();
    let cid = client_id(&state, false).ok_or("Нет ключа доступа SoundCloud: сайт не отдал его")?;
    drop(state);
    let url = format!(
        "{AUTH}?client_id={}&response_type=code&redirect_uri={}&scope=non-expiring",
        urlenc(&cid),
        urlenc(REDIRECT)
    );
    let parsed = Url::parse(&url).map_err(|e| e.to_string())?;

    let listener = TcpListener::bind(("127.0.0.1", CALLBACK_PORT))
        .map_err(|e| format!("Не получилось занять порт {CALLBACK_PORT} для входа: {e}"))?;
    listener.set_nonblocking(true).ok();

    let window = WebviewWindowBuilder::new(&app, "sc-auth", WebviewUrl::External(parsed))
        .title("Вход в SoundCloud — войдите в аккаунт")
        .inner_size(1000.0, 780.0)
        .center()
        .build()
        .map_err(|e| e.to_string())?;
    let _ = &window;

    // Слушаем локальный адрес: туда браузер придёт с кодом входа
    let handle = app.clone();
    std::thread::spawn(move || {
        let deadline = std::time::Instant::now() + Duration::from_secs(900);
        let code = loop {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    stream.set_nonblocking(false).ok();
                    let mut buf = [0u8; 4096];
                    let n = stream.read(&mut buf).unwrap_or(0);
                    let text = String::from_utf8_lossy(&buf[..n]).to_string();
                    let code = code_from_request(&text);
                    let body = match code {
                        Some(_) => "<meta charset=\"utf-8\"><body style=\"font-family:sans-serif;background:#0b0b0c;color:#eee;padding:40px\"><h2>Вход выполнен</h2><p>Можно вернуться в плеер.</p></body>",
                        None => "<meta charset=\"utf-8\"><body style=\"font-family:sans-serif;background:#0b0b0c;color:#eee;padding:40px\"><h2>Вход не выполнен</h2><p>Вернитесь в плеер и попробуйте ещё раз.</p></body>",
                    };
                    let _ = stream.write_all(
                        format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                            body.len(),
                            body
                        )
                        .as_bytes(),
                    );
                    let _ = stream.flush();
                    break code;
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    if handle.get_webview_window("sc-auth").is_none() {
                        // Окно закрыли, не войдя
                        let _ = handle.emit_to("main", "sc-account", ScAccount::default());
                        return;
                    }
                    if std::time::Instant::now() > deadline {
                        let _ = handle.emit_to("main", "sc-account", ScAccount::default());
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(400));
                }
                Err(_) => {
                    let _ = handle.emit_to("main", "sc-account", ScAccount::default());
                    return;
                }
            }
        };

        let Some(code) = code else {
            let _ = handle.emit_to("main", "sc-account", ScAccount::default());
            return;
        };
        let _ = handle.get_webview_window("sc-auth").map(|w| w.close());

        match finish_login(&handle, &code) {
            Ok(account) => {
                let _ = handle.emit_to("main", "sc-account", account);
            }
            Err(e) => {
                let _ = handle.emit_to("main", "sc-login-error", e);
                let _ = handle.emit_to("main", "sc-account", ScAccount::default());
            }
        }
    });
    Ok(())
}

/// На телефоне окна входа нет
///
/// Отдельное окно в браузере на Android не работает, поэтому вход идёт
/// через системный браузер и код вставляется руками — см. `sc_login_url`
/// и `sc_use_code`.
#[cfg(not(desktop))]
#[tauri::command]
pub async fn sc_login(_app: AppHandle) -> Result<(), String> {
    Err("На телефоне вход в SoundCloud идёт по коду: откройте ссылку в браузере и вставьте код из адреса".into())
}

/// Достаёт код входа из запроса браузера
fn code_from_request(request: &str) -> Option<String> {
    let first = request.lines().next()?;
    let path = first.split_whitespace().nth(1)?;
    let query = path.split('?').nth(1)?;
    for pair in query.split('&') {
        let mut kv = pair.splitn(2, '=');
        if kv.next()? == "code" {
            let v = kv.next()?;
            if !v.is_empty() {
                return Some(v.to_string());
            }
        }
    }
    None
}

/// Меняет код на токен и забирает профиль аккаунта
fn finish_login(app: &AppHandle, code: &str) -> Result<ScAccount, String> {
    let state = app.state::<SoundCloudState>();
    let token = exchange_code(app, code)?;
    let me = api_get_auth(app, "/me", &token)?;
    let account = ScAccount {
        connected: true,
        id: me["id"].as_u64().map(|v| v.to_string()).unwrap_or_default(),
        username: me["username"]
            .as_str()
            .unwrap_or("Аккаунт SoundCloud")
            .to_string(),
        permalink: me["permalink_url"].as_str().unwrap_or("").to_string(),
        avatar: me["avatar_url"].as_str().map(String::from),
    };
    set_token(&state, Some(token));
    set_account(&state, Some(account.clone()));
    Ok(account)
}

/// Вход по коду из адреса — запасной способ, если порт занят
#[tauri::command]
pub async fn sc_use_code(app: AppHandle, code: String) -> Result<ScAccount, String> {
    let code = code.trim().trim_start_matches("code=").to_string();
    if code.is_empty() {
        return Err("Пустой код входа".into());
    }
    tauri::async_runtime::spawn_blocking(move || finish_login(&app, &code))
        .await
        .map_err(|e| e.to_string())?
}

/// Треки «Мне нравится» из аккаунта
#[tauri::command]
pub async fn sc_liked(app: AppHandle, limit: Option<u32>) -> Result<Vec<ScTrack>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<SoundCloudState>();
        let token = token(&state).ok_or("Сначала войдите в аккаунт SoundCloud")?;
        let n = limit.unwrap_or(200).clamp(1, 500);
        let v = api_get_auth(&app, &format!("/me/likes/tracks?limit={n}"), &token)?;
        let items = v["collection"].as_array().cloned().unwrap_or_default();
        Ok(items.iter().filter_map(to_track).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Плейлисты аккаунта
#[tauri::command]
pub async fn sc_playlists(app: AppHandle) -> Result<Vec<ScPlaylist>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<SoundCloudState>();
        let token = token(&state).ok_or("Сначала войдите в аккаунт SoundCloud")?;
        let v = api_get_auth(&app, "/me/playlists?limit=200", &token)?;
        let items = v["collection"].as_array().cloned().unwrap_or_default();
        Ok(items
            .iter()
            .filter_map(|p| {
                let id = p["id"].as_u64()?.to_string();
                let title = p["title"].as_str().unwrap_or("Без названия").to_string();
                let count = p["track_count"].as_u64().unwrap_or(0) as usize;
                let cover = p["artwork_url"]
                    .as_str()
                    .map(|c| c.replace("-large", "-t500x500"));
                Some(ScPlaylist {
                    id,
                    title,
                    count,
                    cover,
                })
            })
            .collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Треки плейлиста SoundCloud
///
/// Список плейлистов отдаётся без треков, а для мобильной версии нужно уметь
/// открыть плейлист и показать его содержимое.
#[tauri::command]
pub async fn sc_playlist_tracks(app: AppHandle, id: String) -> Result<Vec<ScTrack>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<SoundCloudState>();
        let token = token(&state).ok_or("Сначала войдите в аккаунт SoundCloud")?;
        let v = api_get_auth(&app, &format!("/playlists/{id}/tracks?limit=200"), &token)?;
        let items = v["collection"].as_array().cloned().unwrap_or_default();
        Ok(items.iter().filter_map(to_track).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Ставит или снимает «Мне нравится» в аккаунте
#[tauri::command]
pub async fn sc_like(app: AppHandle, id: String, like: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<SoundCloudState>();
        let token = token(&state).ok_or("Сначала войдите в аккаунт SoundCloud")?;
        let cid = client_id(&state, false).ok_or("Нет ключа доступа SoundCloud")?;
        let agent = agent(20);
        let url = api_url(&format!("/tracks/{id}/likes"), &cid);
        // У ureq тела запроса требует PUT, а DELETE отправляется без него
        let code = if like {
            agent
                .put(&url)
                .header("User-Agent", BROWSER_UA)
                .header("Authorization", format!("OAuth {token}"))
                .send(b"")
                .map(|r| r.status().as_u16())
        } else {
            agent
                .delete(&url)
                .header("User-Agent", BROWSER_UA)
                .header("Authorization", format!("OAuth {token}"))
                .call()
                .map(|r| r.status().as_u16())
        }
        .map_err(|e| format!("Сеть недоступна: {e}"))?;
        if !(200..300).contains(&code) {
            return Err(format!("SoundCloud не принял отметку: код {code}"));
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Страница SoundCloud: ссылки на бандлы в атрибутах src и встроенный код со строками ".js"
    #[test]
    fn script_urls_skips_garbage() {
        let html = r#"<html><script>var a = "https://example.com/x.js"; var b = "some .js" text;</script>
<script crossorigin src="https://a-v2.sndcdn.com/assets/57-9dd8e5ef.js"></script>
<script crossorigin src="https://a-v2.sndcdn.com/assets/55-9bfd359c.js"></script>
<img src="https://a-v2.sndcdn.com/assets/images/logo.png"></html>"#;
        let urls = script_urls(html);
        assert_eq!(urls.len(), 2, "лишние ссылки: {urls:?}");
        assert!(urls[0].ends_with("/57-9dd8e5ef.js"));
        assert!(urls[1].ends_with("/55-9bfd359c.js"));
        assert!(
            urls.iter().all(|u| u.ends_with(".js")),
            "мусор в адресе: {urls:?}"
        );
    }

    /// Ключ доступа лежит в бандле рядом с другими строками
    #[test]
    fn grabs_client_id_from_bundle() {
        let js = r#"x.client_id:"39AVoiZVrdvJEMFLH8T0c5WGshQaAPRJ",client_id:"984739005367.apps.googleusercontent.co""#;
        assert_eq!(
            grab_after(js, "client_id", 20, 64).as_deref(),
            Some("39AVoiZVrdvJEMFLH8T0c5WGshQaAPRJ")
        );
    }

    /// Путь без параметров — ключ добавляется через «?», иначе api-v2 отвечает 401
    #[test]
    fn api_url_uses_question_mark_without_params() {
        assert_eq!(
            api_url("/tracks/2427716250", "KEY"),
            "https://api-v2.soundcloud.com/tracks/2427716250?client_id=KEY"
        );
    }

    /// Путь с параметрами — ключ добавляется через «&»
    #[test]
    fn api_url_uses_amp_with_params() {
        assert_eq!(
            api_url("/search/tracks?q=test&limit=5", "KEY"),
            "https://api-v2.soundcloud.com/search/tracks?q=test&limit=5&client_id=KEY"
        );
    }

    /// Код входа приходит в адресе перенаправления
    #[test]
    fn reads_code_from_request() {
        let req = "GET /callback?code=abc123&state=xy HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n";
        assert_eq!(code_from_request(req).as_deref(), Some("abc123"));
        let no_code = "GET /callback?error=access_denied HTTP/1.1\r\n\r\n";
        assert!(code_from_request(no_code).is_none(), "код выдуман");
    }

    /// Адрес авторизации собирается с кодом и перенаправлением
    #[test]
    fn builds_authorize_url() {
        let url = format!(
            "{AUTH}?client_id={}&response_type=code&redirect_uri={}&scope=non-expiring",
            urlenc("CID"),
            urlenc(REDIRECT)
        );
        assert!(url.contains("client_id=CID"));
        assert!(url.contains("response_type=code"));
        assert!(url.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A8899%2Fcallback"));
    }
}
