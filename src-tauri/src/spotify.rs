//! Spotify: вход по OAuth 2.0 (PKCE), библиотека, плейлисты и поиск.
//!
//! Важное ограничение: официальный Web API не отдаёт адреса аудиопотоков.
//! Без подписки Spotify доступны только 30-секундные отрывки (preview_url),
//! которые и играет плеер. С подпиской треки видны целиком, но сам звук
//! по-прежнему приходит только отрывками — полное воспроизведение Spotify
//! возможно лишь в её собственном плеере.

use crate::proxy;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::Duration;
use tauri::http::Uri;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use url::Url;

const AUTH: &str = "https://accounts.spotify.com/authorize";
const TOKEN: &str = "https://accounts.spotify.com/api/token";
const API: &str = "https://api.spotify.com/v1";
const REDIRECT: &str = "http://127.0.0.1:8898/callback";
/// Порт локального адреса, на который Spotify возвращает код входа
const CALLBACK_PORT: u16 = 8898;

/// Ключ из примеров Spotify: с February 2026 Spotify проверяет ключи приложений,
/// и этот ключ часто отклоняется («client_id: Invalid»). Поэтому свой Client ID
/// можно вписать в настройках — тогда вход работает надёжно.
const DEFAULT_CLIENT_ID: &str = "5fe01282e44241328a84e7c5cc169165";

/// Токен доступа и обновления
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct SpotifyToken {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: u64,
}

impl SpotifyToken {}

/// Данные входа и незавершённый обмен кода
#[derive(Default)]
pub struct SpotifyState {
    pub token: std::sync::Mutex<SpotifyToken>,
    /// (code_verifier, state) — на время ожидания ответа от Spotify
    pub pending: std::sync::Mutex<Option<(String, String)>>,
    /// Свой client_id, если пользователь поменял его в настройках
    pub client_id: std::sync::Mutex<Option<String>>,
}

/// Аккаунт Spotify
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SpotifyAccount {
    pub id: String,
    pub name: String,
    pub email: String,
    /// "premium" или "free"
    pub product: String,
    pub image: Option<String>,
}

/// Трек Spotify
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SpotifyTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
    pub cover: Option<String>,
    /// Ссылка на 30-секундный отрывок
    pub preview: Option<String>,
    pub uri: String,
}

/// Плейлист Spotify
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SpotifyPlaylist {
    pub id: String,
    pub name: String,
    pub owner: String,
    pub tracks: u32,
    pub image: Option<String>,
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn agent() -> ureq::Agent {
    proxy::agent(20)
}

/// Случайная строка для state и code_verifier
fn random_str(len: usize) -> String {
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine;
    let mut bytes = vec![0u8; len];
    // Простой источник случайности: время и адрес процесса
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0)
        ^ (std::process::id() as u64) << 17;
    let mut x = seed | 1;
    for b in bytes.iter_mut() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *b = (x & 0xff) as u8;
    }
    URL_SAFE_NO_PAD.encode(bytes)
}

/// code_challenge для PKCE: base64url(sha256(verifier))
fn code_challenge(verifier: &str) -> String {
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;
    use base64::Engine;
    let hash = Sha256::digest(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(hash)
}

/// client_id: свой (из настроек), из переменной окружения или встроенный
fn client_id(app: &AppHandle) -> String {
    let own = app
        .state::<SpotifyState>()
        .client_id
        .lock()
        .ok()
        .and_then(|c| c.clone())
        .filter(|c| !c.trim().is_empty());
    if let Some(c) = own {
        return c;
    }
    std::env::var("SPOTIFY_CLIENT_ID").unwrap_or_else(|_| DEFAULT_CLIENT_ID.to_string())
}

/// Свой client_id Spotify (пустая строка — вернуть встроенный)
#[tauri::command]
pub fn spotify_set_client_id(app: AppHandle, client_id: String) {
    let value = if client_id.trim().is_empty() {
        None
    } else {
        Some(client_id.trim().to_string())
    };
    if let Ok(mut c) = app.state::<SpotifyState>().client_id.lock() {
        *c = value;
    }
}

/// Похожие фразы, которыми Spotify сообщает об отказе в ключе
///
/// Проверять нужно именно их: на странице входа полно посторонних слов с
/// «invalid» — `aria-invalid` у полей формы, `errorInvalidCredentials` в
/// переводах, — и общий поиск слова давал ложный отказ рабочему ключу.
const REJECTED_CLIENT_ID: &[&str] = &[
    "client_id: invalid",
    "client_id:invalid",
    "client_id = invalid",
    "invalid client_id",
    "invalid_client_id",
];

/// Признаки того, что Spotify заблокировал запрос с этого адреса
///
/// Spotify не пускает адреса VPN и дата-центров: на обмен кода такой адрес
/// получает 403 «Your client does not have permission to get URL /api/token».
/// Это не поломка ключа и не вина приложения — вход с такого адреса невозможен.
const BLOCKED_MARKERS: &[&str] = &[
    "your client does not have permission",
    "does not have permission to get url",
    "access denied",
    "403 forbidden",
    "request from this client has been blocked",
];

/// Отвергнут ли ключ по тексту страницы
fn client_id_rejected_text(text: &str) -> bool {
    let lower = text.to_lowercase();
    REJECTED_CLIENT_ID.iter().any(|m| lower.contains(m))
}

/// Заблокирован ли адрес по тексту ответа
fn blocked_text(text: &str) -> bool {
    let lower = text.to_lowercase();
    BLOCKED_MARKERS.iter().any(|m| lower.contains(m))
}

/// Подсказка для пользователя, когда Spotify не пускает этот адрес
const BLOCKED_ADVICE: &str =
    "Spotify не пускает запросы с этого адреса — обычно это VPN или сервер в дата-центре. \
     Вход отсюда невозможен: отключи VPN (или выбери домашний узел) и попробуй снова. \
     Через прокси в «Настройках» → «Сеть» вход тоже заработает.";

/// Итог проверки страницы входа Spotify
enum PageCheck {
    /// Страница входа открывается нормально
    Ok,
    /// Spotify отверг ключ приложения
    Rejected,
    /// Spotify заблокировал адрес (VPN, дата-центр)
    Blocked,
    /// Страница недоступна по сети
    Unreachable(String),
}

/// Проверяет, что скажет Spotify на странице входа
///
/// Страница входа отвечает кодом 200 и на ней может быть надпись
/// «client_id: Invalid» — без проверки пользователь увидит пустое окно
/// и не поймёт, что делать. Отдельно распознаётся блокировка адреса:
/// на ней Spotify отвечает «Access Denied» и кодом 403.
fn check_client_id(url: &str) -> Option<String> {
    match probe_login_page(url) {
        PageCheck::Ok => None,
        PageCheck::Rejected => Some(
            "Spotify не принимает этот ключ приложения. Встроенный ключ больше не работает — укажите свой Client ID в «Сервисах» → Spotify → «Настроить ключ».".into(),
        ),
        PageCheck::Blocked => Some(BLOCKED_ADVICE.into()),
        PageCheck::Unreachable(e) => Some(format!("Страница входа Spotify недоступна: {e}")),
    }
}

/// Запрашивает страницу входа и разбирает ответ
fn probe_login_page(url: &str) -> PageCheck {
    let agent = agent();
    let mut resp = match agent
        .get(url)
        .header(
            "User-Agent",
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/157.0.0.0 Safari/537.36",
        )
        .call()
    {
        Ok(r) => r,
        Err(e) => return PageCheck::Unreachable(proxy::describe_error(&e)),
    };
    let status = resp.status().as_u16();
    let text = resp.body_mut().read_to_string().unwrap_or_default();
    if blocked_text(&text) || status == 403 {
        return PageCheck::Blocked;
    }
    if client_id_rejected_text(&text) {
        return PageCheck::Rejected;
    }
    PageCheck::Ok
}

/// Отвергает ли Spotify текущий ключ приложения
///
/// Используется проверкой доступности сервисов: если ключ мёртв, честнее
/// сказать об этом, чем писать «вход доступен».
pub fn client_id_rejected(app: &AppHandle) -> Option<String> {
    let cid = client_id(app);
    let url = format!(
        "{AUTH}?response_type=code&client_id={}&redirect_uri={}",
        form_urlencoded::byte_serialize(cid.as_bytes()).collect::<String>(),
        form_urlencoded::byte_serialize(REDIRECT.as_bytes()).collect::<String>()
    );
    check_client_id(&url)
}

/// Диагностика входа в Spotify: что именно мешает
///
/// Возвращает три вещи: открывается ли страница входа, признаёт ли Spotify
/// ключ приложения и не заблокирован ли адрес. С этим набором вход можно
/// починить, не гадая, в чём дело.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotifyDiag {
    /// Открывается ли страница входа
    pub page_ok: bool,
    /// Признаёт ли Spotify ключ приложения
    pub client_id_ok: bool,
    /// Задан ли свой ключ (не встроенный)
    pub own_client_id: bool,
    /// Блокирует ли Spotify этот адрес
    pub blocked: bool,
    /// Что делать пользователю
    pub advice: String,
}

#[tauri::command]
pub async fn spotify_diagnose(app: AppHandle) -> Result<SpotifyDiag, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let cid = client_id(&app);
        let own = app
            .state::<SpotifyState>()
            .client_id
            .lock()
            .ok()
            .and_then(|c| c.clone())
            .map(|c| !c.trim().is_empty())
            .unwrap_or(false);
        let url = format!(
            "{AUTH}?response_type=code&client_id={}&redirect_uri={}",
            form_urlencoded::byte_serialize(cid.as_bytes()).collect::<String>(),
            form_urlencoded::byte_serialize(REDIRECT.as_bytes()).collect::<String>()
        );
        match probe_login_page(&url) {
            PageCheck::Blocked => SpotifyDiag {
                page_ok: false,
                client_id_ok: false,
                own_client_id: own,
                blocked: true,
                advice: BLOCKED_ADVICE.into(),
            },
            PageCheck::Rejected => SpotifyDiag {
                page_ok: true,
                client_id_ok: false,
                own_client_id: own,
                blocked: false,
                advice: "Spotify не признаёт ключ приложения. Укажи свой Client ID в «Сервисах» → Spotify → «Настроить ключ»: встроенный ключ больше не работает.".into(),
            },
            PageCheck::Unreachable(e) => SpotifyDiag {
                page_ok: false,
                client_id_ok: false,
                own_client_id: own,
                blocked: false,
                advice: format!(
                    "Страница входа Spotify недоступна: {e}. Проверь прокси в «Настройках» → «Сеть»."
                ),
            },
            PageCheck::Ok => SpotifyDiag {
                page_ok: true,
                client_id_ok: true,
                own_client_id: own,
                blocked: false,
                advice: if own {
                    "Страница входа открывается, ключ приложения принят. Если вход всё равно не идёт — проверь адрес перенаправления в «Настроить ключ».".into()
                } else {
                    "Страница входа открывается. Ключ встроенный — если обмен кода отклонится, укажи свой Client ID в «Настроить ключ».".into()
                },
            },
        }
    })
    .await
    .map_err(|e| e.to_string())
}

/// Токен доступа (при необходимости обновляется)
fn access_token(app: &AppHandle) -> Result<String, String> {
    let snap: SpotifyToken = app
        .state::<SpotifyState>()
        .token
        .lock()
        .map_err(|_| "токен недоступен")?
        .clone();
    if !snap.access_token.is_empty() && now_secs() < snap.expires_at.saturating_sub(30) {
        return Ok(snap.access_token);
    }
    if snap.refresh_token.is_empty() {
        return Err("Сначала войди в Spotify".into());
    }
    // Обновляем токен
    let body = format!(
        "grant_type=refresh_token&refresh_token={}&client_id={}",
        form_urlencoded::byte_serialize(snap.refresh_token.as_bytes()).collect::<String>(),
        form_urlencoded::byte_serialize(client_id(app).as_bytes()).collect::<String>()
    );
    let agent = agent();
    let mut r = agent
        .post(TOKEN)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .send(body.as_bytes())
        .map_err(|e| format!("Сеть недоступна: {e}"))?;
    if !r.status().is_success() {
        return Err(format!("Spotify не обновил токен: {}", r.status().as_u16()));
    }
    let v: Value = serde_json::from_str(&r.body_mut().read_to_string().map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let new_access = v["access_token"].as_str().unwrap_or("").to_string();
    let expires_in = v["expires_in"].as_u64().unwrap_or(3600);
    let new_refresh = v["refresh_token"].as_str().unwrap_or("").to_string();
    let refreshed = SpotifyToken {
        access_token: new_access.clone(),
        refresh_token: if new_refresh.is_empty() {
            snap.refresh_token.clone()
        } else {
            new_refresh
        },
        expires_at: now_secs() + expires_in,
    };
    app.state::<SpotifyState>()
        .token
        .lock()
        .map_err(|_| "токен недоступен")?
        .clone_from(&refreshed);
    Ok(new_access)
}

/// Запрос к Web API
fn api_get(app: &AppHandle, path: &str) -> Result<Value, String> {
    let token = access_token(app)?;
    let agent = agent();
    let url = format!("{API}{path}");
    let mut r = agent
        .get(&url)
        .header("Authorization", &format!("Bearer {token}"))
        .call()
        .map_err(|e| format!("Сеть недоступна: {e}"))?;
    if r.status().as_u16() == 401 {
        // Токен протух — сбрасываем и пробуем ещё раз
        if let Ok(mut t) = app.state::<SpotifyState>().token.lock() {
            t.expires_at = 0;
        }
        return api_get(app, path);
    }
    if !r.status().is_success() {
        return Err(format!("Spotify ответил кодом {}", r.status().as_u16()));
    }
    let text = r.body_mut().read_to_string().map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

fn api_send(
    app: &AppHandle,
    method: &str,
    path: &str,
    body: Option<&str>,
) -> Result<Value, String> {
    let token = access_token(app)?;
    let agent = agent();
    let url = format!("{API}{path}");
    let auth = format!("Bearer {token}");
    let payload = body.unwrap_or("{}").as_bytes().to_vec();
    let resp = match method {
        "PUT" => agent.put(&url).header("Authorization", &auth).send(payload),
        "POST" => agent
            .post(&url)
            .header("Authorization", &auth)
            .send(payload),
        "DELETE" => agent.delete(&url).header("Authorization", &auth).call(),
        _ => return Err(format!("Неподдерживаемый метод {method}")),
    };
    let mut r = resp.map_err(|e| format!("Сеть недоступна: {e}"))?;
    let status = r.status();
    let text = r.body_mut().read_to_string().unwrap_or_default();
    if !status.is_success() {
        return Err(format!("Spotify ответил кодом {}", status.as_u16()));
    }
    Ok(serde_json::from_str(&text).unwrap_or(Value::Null))
}

/// Адрес страницы входа с параметрами PKCE
fn auth_url(cid: &str, challenge: &str, state_str: &str) -> String {
    format!(
        "{AUTH}?response_type=code&client_id={}&redirect_uri={}&code_challenge_method=S256&code_challenge={}&state={}&scope={}",
        form_urlencoded::byte_serialize(cid.as_bytes()).collect::<String>(),
        form_urlencoded::byte_serialize(REDIRECT.as_bytes()).collect::<String>(),
        form_urlencoded::byte_serialize(challenge.as_bytes()).collect::<String>(),
        form_urlencoded::byte_serialize(state_str.as_bytes()).collect::<String>(),
        form_urlencoded::byte_serialize(
            "playlist-read-private playlist-read-collaborative playlist-modify-private playlist-modify-public user-library-read user-library-modify user-read-email user-read-private".as_bytes()
        ).collect::<String>()
    )
}

/// Ищет параметр в строке запроса браузера
fn query_param(request: &str, name: &str) -> Option<String> {
    let first = request.lines().next()?;
    let path = first.split_whitespace().nth(1)?;
    let query = path.split('?').nth(1)?;
    form_urlencoded::parse(query.as_bytes())
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.into_owned())
        .filter(|v| !v.is_empty())
}

/// Есть ли уже токен — значит, вход состоялся
fn has_token(app: &AppHandle) -> bool {
    app.state::<SpotifyState>()
        .token
        .lock()
        .map(|t| !t.access_token.is_empty())
        .unwrap_or(false)
}

/// Слушает локальный адрес и забирает код входа
///
/// Spotify возвращает код на `http://127.0.0.1:8898/callback`. Если человек
/// входит в обычном браузере, этот запрос приходит сюда, и приложение само
/// меняет код на токен — копировать адрес страницы руками не нужно. Слушатель
/// поднимается один раз при запуске и работает, пока работает плеер.
pub fn start_callback_listener(app: AppHandle) {
    let listener = match TcpListener::bind(("127.0.0.1", CALLBACK_PORT)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("Spotify: порт {CALLBACK_PORT} занят, вход по ссылке придётся завершать вручную: {e}");
            return;
        }
    };
    listener.set_nonblocking(true).ok();
    std::thread::spawn(move || loop {
        match listener.accept() {
            Ok((mut stream, _)) => {
                stream.set_nonblocking(false).ok();
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let text = String::from_utf8_lossy(&buf[..n]).to_string();
                let code = query_param(&text, "code");
                let error = query_param(&text, "error");
                let state = query_param(&text, "state");

                let body = if code.is_some() {
                    "<meta charset=\"utf-8\"><body style=\"font-family:sans-serif;background:#121212;color:#eee;padding:40px\"><h2>Вход выполнен</h2><p>Вернитесь в плеер: аккаунт уже подключён.</p></body>"
                } else {
                    "<meta charset=\"utf-8\"><body style=\"font-family:sans-serif;background:#121212;color:#eee;padding:40px\"><h2>Вход не выполнен</h2><p>Вернитесь в плеер и попробуйте ещё раз.</p></body>"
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

                let h = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Some(code) = code {
                        match exchange_code(&h, code, state).await {
                            Ok(token) => {
                                let _ = h.emit_to("main", "spotify-connected", token);
                                if let Some(w) = h.get_webview_window("spotify-auth") {
                                    let _ = w.close();
                                }
                            }
                            Err(e) => {
                                // Если вход уже состоялся, ошибку показывать не нужно
                                if !has_token(&h) {
                                    let _ = h.emit_to("main", "spotify-login-error", e);
                                }
                            }
                        }
                    } else if let Some(err) = error {
                        if !has_token(&h) {
                            let _ = h.emit_to(
                                "main",
                                "spotify-login-error",
                                format!("Spotify отклонил вход: {err}"),
                            );
                        }
                    }
                });
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(300));
            }
            Err(_) => break,
        }
    });
}

/// Готовит адрес входа: запоминает PKCE-данные и проверяет ключ
fn prepare_login(app: &AppHandle) -> Result<String, String> {
    let verifier = random_str(48);
    let state_str = random_str(16);
    let challenge = code_challenge(&verifier);
    let cid = client_id(app);
    app.state::<SpotifyState>()
        .pending
        .lock()
        .map_err(|_| "состояние недоступно")?
        .clone_from(&Some((verifier, state_str.clone())));
    let url = auth_url(&cid, &challenge, &state_str);
    // Ключ мог быть отвергнут Spotify — тогда лучше сказать об этом сразу,
    // чем открыть пустую страницу входа
    if let Some(err) = check_client_id(&url) {
        return Err(err);
    }
    Ok(url)
}

/// Открывает вход Spotify в обычном браузере
///
/// Встроенное окно плеера Spotify не принимает: со встроенным ключом сервис
/// отвечает «client_id: Invalid», хотя в обычном браузере страница входа
/// открывается нормально. Поэтому вход идёт в браузере пользователя, а код
/// забирает локальный слушатель приложения — копировать адрес не нужно.
#[tauri::command]
pub async fn spotify_login(app: AppHandle) -> Result<(), String> {
    let url = prepare_login(&app)?;
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

/// Открывает окно входа Spotify внутри плеера
///
/// Запасной способ: если обычный браузер недоступен из сети, страница входа
/// открывается во встроенном окне. На телефоне встроенных окон нет — там
/// вход идёт через системный браузер, см. `spotify_manual_url`.
#[cfg(desktop)]
#[tauri::command]
pub async fn spotify_login_window(app: AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("spotify-auth") {
        let _ = w.set_focus();
        return Ok(());
    }
    let url = prepare_login(&app)?;
    let parsed = Url::parse(&url).map_err(|e| e.to_string())?;
    let handle = app.clone();
    let mut builder = WebviewWindowBuilder::new(&app, "spotify-auth", WebviewUrl::External(parsed))
        .title("Вход в Spotify")
        .inner_size(480.0, 680.0)
        .center()
        .on_navigation(move |url: &Url| {
            // Spotify из некоторых стран не пускает на страницу входа —
            // сообщаем об этом приложению, чтобы показать понятную подсказку
            if url.as_str().contains("why-not-available") {
                let h = handle.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = h.emit_to("main", "spotify-login-blocked", ());
                    if let Some(w) = h.get_webview_window("spotify-auth") {
                        let _ = w.close();
                    }
                });
                return false;
            }
            let uri: Uri = url.as_str().parse().unwrap_or_default();
            let query = uri.query().unwrap_or("");
            // Spotify может отклонить сам адрес перенаправления — тогда нужен свой ключ
            if let Some(err) = form_urlencoded::parse(query.as_bytes())
                .find(|(k, _)| k == "error")
                .map(|(_, v)| v.into_owned())
            {
                let h = handle.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = h.emit_to(
                        "main",
                        "spotify-login-error",
                        format!("Spotify отклонил вход ({err}). Нужен свой Client ID: создай приложение на \
                         https://developer.spotify.com/dashboard и добавь адрес перенаправления \
                         http://127.0.0.1:8898/callback — мастер «Настроить ключ» покажет его."),
                    );
                    if let Some(w) = h.get_webview_window("spotify-auth") {
                        let _ = w.close();
                    }
                });
                return false;
            }
            let code = form_urlencoded::parse(query.as_bytes())
                .find(|(k, _)| k == "code")
                .map(|(_, v)| v.into_owned());
            let got_state = form_urlencoded::parse(query.as_bytes())
                .find(|(k, _)| k == "state")
                .map(|(_, v)| v.into_owned());
            let Some(code) = code else { return true };
            let h = handle.clone();
            tauri::async_runtime::spawn(async move {
                match exchange_code(&h, code, got_state).await {
                    Ok(token) => {
                        let _ = h.emit_to("main", "spotify-connected", token);
                    }
                    Err(e) => {
                        // Чаще всего это «неверный адрес перенаправления»: значит,
                        // встроенный ключ не подходит и нужен свой client_id
                        if !has_token(&h) {
                            let _ = h.emit_to("main", "spotify-login-error", e);
                        }
                    }
                }
                if let Some(w) = h.get_webview_window("spotify-auth") {
                    let _ = w.close();
                }
            });
            false
        });
    // Окно входа должно ходить в интернет так же, как браузер: с прокси, если он включён
    if let Some(proxy) = proxy::current() {
        builder = builder.additional_browser_args(&format!("--proxy-server={proxy}"));
    }
    builder.build().map_err(|e| e.to_string())?;
    Ok(())
}

/// На телефоне встроенного окна нет
///
/// Отдельное окно в браузере на Android не работает, поэтому страница входа
/// открывается в системном браузере, а адрес с кодом вставляется руками —
/// см. `spotify_manual_url` и `spotify_manual_finish`.
#[cfg(not(desktop))]
#[tauri::command]
pub async fn spotify_login_window(_app: AppHandle) -> Result<(), String> {
    Err(
        "На телефоне вход в Spotify идёт через браузер: откройте ссылку и вставьте адрес с кодом"
            .into(),
    )
}

/// Ссылка для входа вручную: когда страница входа недоступна из этой сети,
/// пользователь открывает ссылку у себя и приносит адрес, куда его перенаправило
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualLogin {
    /// Адрес для открытия в браузере
    pub url: String,
    /// Адрес, на который браузер перенаправит после входа
    pub redirect: String,
}

/// Готовит ссылку для ручного входа
#[tauri::command]
pub fn spotify_manual_url(app: AppHandle) -> Result<ManualLogin, String> {
    let verifier = random_str(48);
    let state_str = random_str(16);
    let challenge = code_challenge(&verifier);
    let cid = client_id(&app);
    app.state::<SpotifyState>()
        .pending
        .lock()
        .map_err(|_| "состояние недоступно")?
        .clone_from(&Some((verifier, state_str.clone())));
    let url = auth_url(&cid, &challenge, &state_str);
    if let Some(err) = check_client_id(&url) {
        return Err(err);
    }
    Ok(ManualLogin {
        url,
        redirect: REDIRECT.to_string(),
    })
}

/// Завершает ручной вход: пользователь приносит адрес с кодом
#[tauri::command]
pub async fn spotify_manual_finish(
    app: AppHandle,
    redirect_url: String,
) -> Result<SpotifyToken, String> {
    let code = form_urlencoded::parse(redirect_url.as_bytes())
        .find(|(k, _)| k == "code")
        .map(|(_, v)| v.into_owned());
    let Some(code) = code else {
        return Err("В ссылке нет кода входа. Скопируй адрес страницы целиком.".into());
    };
    let state = form_urlencoded::parse(redirect_url.as_bytes())
        .find(|(k, _)| k == "state")
        .map(|(_, v)| v.into_owned());
    let token = exchange_code(&app, code, state).await?;
    let _ = app.emit_to("main", "spotify-connected", token.clone());
    Ok(token)
}

/// Меняет код на токен
async fn exchange_code(
    app: &AppHandle,
    code: String,
    state: Option<String>,
) -> Result<SpotifyToken, String> {
    let (verifier, expected_state) = app
        .state::<SpotifyState>()
        .pending
        .lock()
        .map_err(|_| "состояние недоступно")?
        .take()
        .ok_or("Нет данных обмена кода")?;
    // Код должен прийти в ответ на наш запрос: иначе это чужой или устаревший код
    if let Some(s) = state.as_deref() {
        if !s.is_empty() && s != expected_state {
            return Err("Код входа не подходит этой сессии. Начни вход заново.".into());
        }
    }
    let cid = client_id(app);
    let body = format!(
        "grant_type=authorization_code&code={}&redirect_uri={}&client_id={}&code_verifier={}",
        form_urlencoded::byte_serialize(code.as_bytes()).collect::<String>(),
        form_urlencoded::byte_serialize(REDIRECT.as_bytes()).collect::<String>(),
        form_urlencoded::byte_serialize(cid.as_bytes()).collect::<String>(),
        form_urlencoded::byte_serialize(verifier.as_bytes()).collect::<String>()
    );
    let agent = agent();
    let mut r = agent
        .post(TOKEN)
        .header("Content-Type", "application/x-www-form-urlencoded")
        .send(body.as_bytes())
        .map_err(|e| format!("Сеть недоступна: {e}"))?;
    let status = r.status();
    let text = r.body_mut().read_to_string().unwrap_or_default();
    if !status.is_success() {
        return Err(token_error(&text, status.as_u16()));
    }
    let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let access = v["access_token"].as_str().unwrap_or("").to_string();
    let refresh = v["refresh_token"].as_str().unwrap_or("").to_string();
    let expires_in = v["expires_in"].as_u64().unwrap_or(3600);
    let fresh = SpotifyToken {
        access_token: access,
        refresh_token: refresh,
        expires_at: now_secs() + expires_in,
    };
    app.state::<SpotifyState>()
        .token
        .lock()
        .map_err(|_| "токен недоступен")?
        .clone_from(&fresh);
    Ok(fresh)
}

/// Переводит ошибку Spotify на русский и объясняет, что делать
fn token_error(body: &str, status: u16) -> String {
    // Блокировка адреса: Spotify не пускает VPN и дата-центры
    if status == 403 || blocked_text(body) {
        return format!("{BLOCKED_ADVICE} (Spotify ответил кодом {status}.)");
    }
    let kind = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v["error"].as_str().map(str::to_string))
        .unwrap_or_default();
    match kind.as_str() {
        "invalid_client" => format!(
            "Spotify не признаёт ключ приложения ({status}). Нужен свой Client ID: открой \
             https://developer.spotify.com/dashboard, создай приложение и добавь адрес перенаправления \
             http://127.0.0.1:8898/callback — его потом вставь в «Сервисы» → Spotify."
        ),
        "invalid_grant" => "Spotify отклонил код входа. Попробуй войти ещё раз.".to_string(),
        "access_denied" => "Вход отменён.".to_string(),
        _ if body.contains("Invalid redirect") => format!(
            "Spotify отклонил адрес перенаправления ({status}). В приложении на developer.spotify.com \
             должен быть адрес http://127.0.0.1:8898/callback — символ в символ."
        ),
        _ => format!("Spotify отклонил код входа ({status})"),
    }
}

/// Данные для настройки входа: адрес перенаправления и страница регистрации
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotifyAuthInfo {
    /// Адрес, который надо добавить в приложение Spotify
    pub redirect: String,
    /// Страница, где создаётся приложение
    pub dashboard: String,
    /// Задан ли свой client_id
    pub own_client_id: bool,
}

#[tauri::command]
pub fn spotify_auth_info(app: AppHandle) -> SpotifyAuthInfo {
    SpotifyAuthInfo {
        redirect: REDIRECT.to_string(),
        dashboard: "https://developer.spotify.com/dashboard".to_string(),
        own_client_id: app
            .state::<SpotifyState>()
            .client_id
            .lock()
            .ok()
            .and_then(|c| c.clone())
            .map(|c| !c.trim().is_empty())
            .unwrap_or(false),
    }
}

/// Выход из аккаунта
#[tauri::command]
pub fn spotify_logout(app: AppHandle) {
    if let Ok(mut t) = app.state::<SpotifyState>().token.lock() {
        *t = SpotifyToken::default();
    }
    if let Ok(mut p) = app.state::<SpotifyState>().pending.lock() {
        *p = None;
    }
}

/// Профиль пользователя
#[tauri::command]
pub async fn spotify_me(app: AppHandle) -> Result<SpotifyAccount, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let v = api_get(&app, "/me")?;
        Ok(SpotifyAccount {
            id: v["id"].as_str().unwrap_or("").to_string(),
            name: v["display_name"].as_str().unwrap_or("").to_string(),
            email: v["email"].as_str().unwrap_or("").to_string(),
            product: v["product"].as_str().unwrap_or("free").to_string(),
            image: v["images"]
                .as_array()
                .and_then(|a| a.first())
                .and_then(|i| i["url"].as_str())
                .map(String::from),
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Превращает трек из API в общий вид
fn to_track(item: &Value) -> Option<SpotifyTrack> {
    let t = item.get("track").unwrap_or(item);
    let id = t["id"].as_str()?.to_string();
    let artist = t["artists"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x["name"].as_str())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    let album = t["album"]["name"].as_str().unwrap_or("").to_string();
    let cover = t["album"]["images"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(|i| i["url"].as_str())
        .map(String::from);
    let preview = t["preview_url"].as_str().map(String::from);
    Some(SpotifyTrack {
        id,
        title: t["name"].as_str().unwrap_or("").to_string(),
        artist,
        album,
        duration: t["duration_ms"].as_f64().unwrap_or(0.0) / 1000.0,
        cover,
        preview,
        uri: t["uri"].as_str().unwrap_or("").to_string(),
    })
}

/// Треки, сохранённые в аккаунте («Моя музыка»)
#[tauri::command]
pub async fn spotify_library(app: AppHandle) -> Result<Vec<SpotifyTrack>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut out = Vec::new();
        let mut url = format!("{API}/me/tracks?limit=50");
        while !out.is_empty() && out.len() < 500 {
            let token = access_token(&app)?;
            let agent = agent();
            let mut r = agent
                .get(&url)
                .header("Authorization", &format!("Bearer {token}"))
                .call()
                .map_err(|e| format!("Сеть недоступна: {e}"))?;
            if !r.status().is_success() {
                break;
            }
            let v: Value = serde_json::from_str(&r.body_mut().read_to_string().unwrap_or_default())
                .unwrap_or(Value::Null);
            let items = v["items"].as_array().cloned().unwrap_or_default();
            if items.is_empty() {
                break;
            }
            for it in &items {
                if let Some(t) = to_track(it) {
                    out.push(t);
                }
            }
            let next = v["next"].as_str().unwrap_or("").to_string();
            if next.is_empty() {
                break;
            }
            url = next;
        }
        Ok(out)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Плейлисты пользователя
#[tauri::command]
pub async fn spotify_playlists(app: AppHandle) -> Result<Vec<SpotifyPlaylist>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let v = api_get(&app, "/me/playlists?limit=50")?;
        let items = v["items"].as_array().cloned().unwrap_or_default();
        Ok(items
            .iter()
            .filter_map(|p| {
                Some(SpotifyPlaylist {
                    id: p["id"].as_str()?.to_string(),
                    name: p["name"].as_str().unwrap_or("").to_string(),
                    owner: p["owner"]["display_name"]
                        .as_str()
                        .unwrap_or("")
                        .to_string(),
                    tracks: p["tracks"]["total"].as_u64().unwrap_or(0) as u32,
                    image: p["images"]
                        .as_array()
                        .and_then(|a| a.first())
                        .and_then(|i| i["url"].as_str())
                        .map(String::from),
                })
            })
            .collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Треки плейлиста
#[tauri::command]
pub async fn spotify_playlist_tracks(
    app: AppHandle,
    id: String,
) -> Result<Vec<SpotifyTrack>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let v = api_get(&app, &format!("/playlists/{id}/tracks?limit=100"))?;
        let items = v["items"].as_array().cloned().unwrap_or_default();
        Ok(items.iter().filter_map(to_track).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Поиск по каталогу Spotify
#[tauri::command]
pub async fn spotify_search(app: AppHandle, query: String) -> Result<Vec<SpotifyTrack>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let q = form_urlencoded::byte_serialize(query.as_bytes()).collect::<String>();
        let v = api_get(&app, &format!("/search?q={q}&type=track&limit=30"))?;
        let items = v["tracks"]["items"].as_array().cloned().unwrap_or_default();
        Ok(items.iter().filter_map(to_track).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Адрес поиска исполнителя по имени
fn artist_search_path(query: &str) -> String {
    let q = form_urlencoded::byte_serialize(query.as_bytes()).collect::<String>();
    format!("/search?q={q}&type=artist&limit=1")
}

/// Имя исполнителя превращается в id: рекомендации Spotify ждут именно id
fn artist_id_by_name(app: &AppHandle, name: &str) -> Option<String> {
    let v = api_get(app, &artist_search_path(name)).ok()?;
    v["artists"]["items"][0]["id"].as_str().map(String::from)
}

/// Жанр для рекомендаций: строчными буквами через дефис
fn genre_seed(genre: &str) -> String {
    genre
        .trim()
        .to_lowercase()
        .replace([' ', '_', '/'], "-")
        .trim_matches('-')
        .to_string()
}

/// Адрес рекомендаций Spotify
fn recommendation_path(seed_artists: &[String], seed_genres: &[String], limit: u32) -> String {
    let mut params = vec![format!("limit={limit}")];
    if !seed_artists.is_empty() {
        params.push(format!("seed_artists={}", seed_artists.join(",")));
    }
    if !seed_genres.is_empty() {
        params.push(format!("seed_genres={}", seed_genres.join(",")));
    }
    format!("/recommendations?{}", params.join("&"))
}

/// Похожие исполнители по имени — Spotify сам знает, кто на кого похож
#[tauri::command]
pub async fn spotify_similar(
    app: AppHandle,
    query: String,
    limit: Option<u32>,
) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let limit = limit.unwrap_or(10).min(50) as usize;
        let v = api_get(&app, &artist_search_path(&query))?;
        let id = match v["artists"]["items"][0]["id"].as_str() {
            Some(id) => id.to_string(),
            None => return Ok(Vec::new()),
        };
        let v = api_get(&app, &format!("/artists/{id}/related-artists"))?;
        let items = v["artists"].as_array().cloned().unwrap_or_default();
        Ok(items
            .iter()
            .filter_map(|a| a["name"].as_str().map(String::from))
            .take(limit)
            .collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Рекомендации Spotify по исполнителям и жанрам
#[tauri::command]
pub async fn spotify_recommend(
    app: AppHandle,
    artists: Vec<String>,
    genres: Vec<String>,
    limit: Option<u32>,
) -> Result<Vec<SpotifyTrack>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let limit = limit.unwrap_or(30).clamp(1, 100);
        let mut seed_artists: Vec<String> = Vec::new();
        for name in artists.iter().take(5) {
            if let Some(id) = artist_id_by_name(&app, name) {
                if !seed_artists.contains(&id) {
                    seed_artists.push(id);
                }
            }
        }
        let mut seed_genres: Vec<String> = Vec::new();
        for g in genres.iter().take(5) {
            let seed = genre_seed(g);
            if !seed.is_empty() && !seed_genres.contains(&seed) {
                seed_genres.push(seed);
            }
        }
        if seed_artists.is_empty() && seed_genres.is_empty() {
            return Ok(Vec::new());
        }
        let v = api_get(
            &app,
            &recommendation_path(&seed_artists, &seed_genres, limit),
        )?;
        let items = v["tracks"].as_array().cloned().unwrap_or_default();
        Ok(items.iter().filter_map(to_track).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Отрывок трека для воспроизведения
#[tauri::command]
pub async fn spotify_preview(app: AppHandle, id: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let v = api_get(&app, &format!("/tracks/{id}"))?;
        v["preview_url"]
            .as_str()
            .map(String::from)
            .ok_or_else(|| "У трека нет доступного отрывка".to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Добавить трек в «Моя музыка»
#[tauri::command]
pub async fn spotify_like(app: AppHandle, id: String, like: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let uri = track_uri(&app, &id)?;
        let body = format!("{{\"ids\":[\"{uri}\"]}}");
        if like {
            api_send(&app, "PUT", "/me/tracks", Some(&body)).map(|_| ())
        } else {
            api_send(&app, "DELETE", "/me/tracks", Some(&body)).map(|_| ())
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// uri трека по его id
fn track_uri(app: &AppHandle, id: &str) -> Result<String, String> {
    let v = api_get(app, &format!("/tracks/{id}"))?;
    v["uri"]
        .as_str()
        .map(String::from)
        .ok_or_else(|| "Spotify не вернул трек".to_string())
}

/// Создать плейлист
#[tauri::command]
pub async fn spotify_create_playlist(
    app: AppHandle,
    name: String,
) -> Result<SpotifyPlaylist, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let body = format!("{{\"name\":\"{}\"}}", name.replace('"', "'"));
        let v = api_send(&app, "POST", "/me/playlists", Some(&body))?;
        Ok(SpotifyPlaylist {
            id: v["id"].as_str().unwrap_or("").to_string(),
            name: v["name"].as_str().unwrap_or(&name).to_string(),
            owner: v["owner"]["display_name"]
                .as_str()
                .unwrap_or("")
                .to_string(),
            tracks: 0,
            image: v["images"]
                .as_array()
                .and_then(|a| a.first())
                .and_then(|i| i["url"].as_str())
                .map(String::from),
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Переименовать плейлист
#[tauri::command]
pub async fn spotify_rename_playlist(
    app: AppHandle,
    id: String,
    name: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let body = format!("{{\"name\":\"{}\"}}", name.replace('"', "'"));
        api_send(&app, "PUT", &format!("/playlists/{id}"), Some(&body)).map(|_| ())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Удалить плейлист (только свой: Spotify не даёт удалять чужие)
#[tauri::command]
pub async fn spotify_delete_playlist(app: AppHandle, id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        api_send(&app, "DELETE", &format!("/playlists/{id}"), None).map(|_| ())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Добавить треки в плейлист
#[tauri::command]
pub async fn spotify_add_to_playlist(
    app: AppHandle,
    id: String,
    track_ids: Vec<String>,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let uris = track_uris(&app, &track_ids)?;
        let list = uris
            .iter()
            .map(|u| format!("\"{u}\""))
            .collect::<Vec<_>>()
            .join(",");
        let body = format!("{{\"uris\":[{list}]}}");
        api_send(
            &app,
            "POST",
            &format!("/playlists/{id}/tracks"),
            Some(&body),
        )
        .map(|_| ())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Убрать треки из плейлиста (Spotify принимает список uri в адресе)
#[tauri::command]
pub async fn spotify_remove_from_playlist(
    app: AppHandle,
    id: String,
    track_ids: Vec<String>,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let uris = track_uris(&app, &track_ids)?;
        let list = uris.join(",");
        let enc = form_urlencoded::byte_serialize(list.as_bytes()).collect::<String>();
        api_send(
            &app,
            "DELETE",
            &format!("/playlists/{id}/tracks?tracks={enc}"),
            None,
        )
        .map(|_| ())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Переводит id треков в uri (Spotify просит uri, а не id)
fn track_uris(app: &AppHandle, ids: &[String]) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for chunk in ids.chunks(50) {
        let list = chunk.join(",");
        let v = api_get(app, &format!("/tracks?ids={list}"))?;
        if let Some(arr) = v["tracks"].as_array() {
            for t in arr {
                if let Some(u) = t["uri"].as_str() {
                    out.push(u.to_string());
                }
            }
        }
    }
    Ok(out)
}

/// Сохранить токен в ядре (после перезапуска приложения)
#[tauri::command]
pub fn spotify_set_token(app: AppHandle, token: SpotifyToken) {
    if let Ok(mut t) = app.state::<SpotifyState>().token.lock() {
        *t = token;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Настоящий отказ Spotify распознаётся
    #[test]
    fn detects_rejected_client_id() {
        assert!(client_id_rejected_text("<p>client_id: Invalid</p>"));
        assert!(client_id_rejected_text("<p>Invalid client_id</p>"));
        assert!(client_id_rejected_text("{\"error\":\"invalid_client_id\"}"));
    }

    /// Обычная страница входа не должна считаться отказом
    ///
    /// На ней слова «invalid» встречаются в разметке полей формы и в
    /// переводах ошибок — раньше из-за этого рабочий ключ объявлялся мёртвым.
    #[test]
    fn login_page_is_not_a_rejection() {
        let page = r#"<input aria-invalid="false" name="login">
            <span id="errorInvalidCredentials">Benutzername oder Passwort ungültig</span>
            <input type="password" name="password">
            <a href="/authorize?client_id=abc&redirect_uri=x">continue</a>"#;
        assert!(!client_id_rejected_text(page));
    }

    /// Код входа приходит в локальный запрос браузера
    #[test]
    fn reads_code_from_callback_request() {
        let req = "GET /callback?code=abc123&state=xy HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n";
        assert_eq!(query_param(req, "code").as_deref(), Some("abc123"));
        assert_eq!(query_param(req, "state").as_deref(), Some("xy"));
        assert!(query_param(req, "error").is_none());
    }

    /// Отказ Spotify читается из того же запроса
    #[test]
    fn reads_error_from_callback_request() {
        let req = "GET /callback?error=access_denied HTTP/1.1\r\n\r\n";
        assert_eq!(query_param(req, "error").as_deref(), Some("access_denied"));
        assert!(query_param(req, "code").is_none());
    }

    /// Блокировка адреса распознаётся по тексту ответа Spotify
    #[test]
    fn detects_blocked_address() {
        assert!(blocked_text(
            "Your client does not have permission to get URL /api/token from this server"
        ));
        assert!(blocked_text("Access Denied"));
        assert!(!blocked_text("client_id: Invalid"));
        assert!(!blocked_text("Вход выполнен"));
    }

    /// Ошибка обмена кода на токен объясняет блокировку адреса
    #[test]
    fn blocked_token_error_mentions_vpn() {
        let e = token_error(
            "Your client does not have permission to get URL /api/token",
            403,
        );
        assert!(e.contains("VPN"), "{e}");
        assert!(e.contains("403"), "{e}");
    }

    /// Жанр для рекомендаций Spotify приводится к виду «rus-rap»
    #[test]
    fn genre_seed_is_normalized() {
        assert_eq!(genre_seed("Рус Рэп"), "рус-рэп");
        assert_eq!(genre_seed("russian_rap"), "russian-rap");
        assert_eq!(genre_seed("  hip hop/rap  "), "hip-hop-rap");
    }

    /// В рекомендации идут и исполнители, и жанры
    #[test]
    fn recommendation_path_has_seeds() {
        let p = recommendation_path(
            &["abc".to_string(), "def".to_string()],
            &["rus-rap".to_string()],
            30,
        );
        assert!(p.starts_with("/recommendations?"), "{p}");
        assert!(p.contains("seed_artists=abc,def"), "{p}");
        assert!(p.contains("seed_genres=rus-rap"), "{p}");
        assert!(p.contains("limit=30"), "{p}");
    }

    /// Пустые опоры — запрос не собираем
    #[test]
    fn recommendation_path_without_seeds() {
        let p = recommendation_path(&[], &[], 20);
        assert!(!p.contains("seed_artists"), "{p}");
        assert!(!p.contains("seed_genres"), "{p}");
    }

    /// Поиск исполнителя идёт отдельным типом
    #[test]
    fn artist_search_path_uses_artist_type() {
        let p = artist_search_path("Miyagi");
        assert!(p.contains("type=artist"), "{p}");
        assert!(p.contains("q=Miyagi"), "{p}");
    }
}
