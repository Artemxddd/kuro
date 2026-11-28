//! Адаптер Яндекс Музыки (неофициальное API, как в открытых библиотеках
//! yandex-music-api / yandex-music-rs). Все запросы идут из Rust, потому что
//! браузерная часть приложения не может обращаться к api.music.yandex.net напрямую (CORS).

use crate::proxy;
use base64::Engine;
use hmac::{Hmac, Mac};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::Sha256;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, Url, WebviewUrl, WebviewWindowBuilder};

const API: &str = "https://api.music.yandex.net";
/// Клиент, от имени которого подписываются запросы ссылок на файлы
const CLIENT: &str = "YandexMusicAndroid/24023621";
const FILE_INFO_KEY: &str = "p93jhgh689SBReK6ghtw62";
const LEGACY_SALT: &str = "XGRlBW9FXlekgbPrRHuSiA";
const AUTH_URL: &str =
    "https://oauth.yandex.ru/authorize?response_type=token&client_id=23cabbbdc6cd418abb4b39c32c41195d";

#[derive(Clone)]
struct Session {
    token: String,
    uid: u64,
}

#[derive(Default)]
pub struct YandexState(Mutex<Option<Session>>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    uid: u64,
    login: String,
    name: String,
    has_plus: bool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct YTrack {
    /// "trackId:albumId": albumId нужен, чтобы менять плейлисты
    id: String,
    title: String,
    artist: String,
    album: String,
    duration: f64,
    cover: Option<String>,
    /// id первого исполнителя и альбома: для карточек исполнителя и страницы альбома
    artist_id: Option<String>,
    album_id: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YPlaylist {
    kind: u64,
    title: String,
    revision: u64,
    tracks: Vec<YTrack>,
}

// ---------- HTTP ----------

fn agent() -> ureq::Agent {
    proxy::agent(30)
}

fn parse(mut resp: ureq::http::Response<ureq::Body>) -> Result<Value, String> {
    let status = resp.status();
    let text = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if !status.is_success() {
        let msg = v["error"]["message"]
            .as_str()
            .or(v["error"]["name"].as_str())
            .map(String::from)
            .unwrap_or_else(|| text.chars().take(200).collect());
        return Err(match status.as_u16() {
            401 | 403 => {
                format!("Яндекс отклонил запрос ({status}): {msg}. Попробуй войти заново.")
            }
            _ => format!("Ошибка Яндекс Музыки ({status}): {msg}"),
        });
    }
    Ok(v["result"].clone())
}

fn get(s: &Session, path: &str) -> Result<Value, String> {
    let resp = agent()
        .get(&format!("{API}{path}"))
        .header("Authorization", &format!("OAuth {}", s.token))
        .header("X-Yandex-Music-Client", CLIENT)
        .call()
        .map_err(|e| format!("Нет связи с Яндекс Музыкой: {e}"))?;
    parse(resp)
}

fn post(s: &Session, path: &str, form: &[(&str, String)]) -> Result<Value, String> {
    let resp = agent()
        .post(&format!("{API}{path}"))
        .header("Authorization", &format!("OAuth {}", s.token))
        .header("X-Yandex-Music-Client", CLIENT)
        .send_form(form.iter().map(|(k, v)| (*k, v.as_str())))
        .map_err(|e| format!("Нет связи с Яндекс Музыкой: {e}"))?;
    parse(resp)
}

fn session(app: &AppHandle) -> Result<Session, String> {
    app.state::<YandexState>()
        .0
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "Яндекс Музыка не подключена".to_string())
}

/// Запускает блокирующую работу в отдельном потоке, чтобы не подвешивать интерфейс
async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())?
}

// ---------- Разбор ответов ----------

fn to_track(t: &Value) -> Option<YTrack> {
    if t["available"] == Value::Bool(false) {
        return None;
    }
    let id = match &t["id"] {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => return None,
    };
    let album = &t["albums"][0];
    let album_id = match &album["id"] {
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        _ => String::new(),
    };
    let artist = t["artists"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x["name"].as_str())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    let cover = t["coverUri"]
        .as_str()
        .or(album["coverUri"].as_str())
        .map(|u| format!("https://{}", u.replace("%%", "400x400")));
    Some(YTrack {
        id: if album_id.is_empty() {
            id
        } else {
            format!("{id}:{album_id}")
        },
        title: t["title"].as_str().unwrap_or("Без названия").to_string(),
        artist,
        album: album["title"].as_str().unwrap_or_default().to_string(),
        duration: t["durationMs"].as_f64().unwrap_or(0.0) / 1000.0,
        cover,
        artist_id: id_str(&t["artists"][0]["id"]),
        album_id: (!album_id.is_empty()).then_some(album_id),
    })
}

fn id_str(v: &Value) -> Option<String> {
    match v {
        Value::Number(n) => Some(n.to_string()),
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        _ => None,
    }
}

fn cover_url(uri: Option<&str>, size: &str) -> Option<String> {
    uri.filter(|u| !u.is_empty())
        .map(|u| format!("https://{}", u.replace("%%", size)))
}

/// Полные данные треков по списку id (запросы пачками)
fn fetch_tracks(s: &Session, ids: &[String]) -> Result<Vec<YTrack>, String> {
    let mut out = Vec::with_capacity(ids.len());
    for chunk in ids.chunks(250) {
        let res = post(
            s,
            "/tracks",
            &[
                ("track-ids", chunk.join(",")),
                ("with-positions", "false".into()),
            ],
        )?;
        if let Some(arr) = res.as_array() {
            out.extend(arr.iter().filter_map(to_track));
        }
    }
    Ok(out)
}

fn playlist_track_ids(pl: &Value) -> Vec<String> {
    pl["tracks"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    let t = if x["track"].is_object() {
                        &x["track"]
                    } else {
                        x
                    };
                    to_track(t).map(|t| t.id)
                })
                .collect()
        })
        .unwrap_or_default()
}

fn split_id(full: &str) -> (String, String) {
    match full.split_once(':') {
        Some((t, a)) => (t.to_string(), a.to_string()),
        None => (full.to_string(), String::new()),
    }
}

fn short(full: &str) -> Value {
    let (id, album) = split_id(full);
    json!({ "id": id, "albumId": album })
}

// ---------- Вход ----------

/// Открывает окно входа Яндекса. Пароль вводится на странице Яндекса,
/// приложение получает только токен из адреса, на который Яндекс перенаправляет после входа.
/// На телефоне окон нет — там токен вставляется руками, см. `yandex_set_token`.
#[cfg(desktop)]
#[tauri::command]
pub async fn yandex_login(app: AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("yandex-auth") {
        let _ = w.set_focus();
        return Ok(());
    }
    let handle = app.clone();
    WebviewWindowBuilder::new(
        &app,
        "yandex-auth",
        WebviewUrl::External(Url::parse(AUTH_URL).unwrap()),
    )
    .title("Вход в Яндекс")
    .inner_size(500.0, 720.0)
    .center()
    .on_navigation(move |url: &Url| {
        let token = url.fragment().and_then(|f| {
            form_urlencoded::parse(f.as_bytes())
                .find(|(k, _)| k == "access_token")
                .map(|(_, v)| v.into_owned())
        });
        match token {
            Some(token) => {
                let _ = handle.emit_to("main", "yandex-token", token);
                let h = handle.clone();
                tauri::async_runtime::spawn(async move {
                    if let Some(w) = h.get_webview_window("yandex-auth") {
                        let _ = w.close();
                    }
                });
                false
            }
            None => true,
        }
    })
    .build()
    .map_err(|e| e.to_string())?;
    Ok(())
}

/// На телефоне окна входа нет
///
/// Страницу входа Яндекса открывают в системном браузере, а токен из адреса
/// вставляют вручную — см. `yandex_set_token`.
#[cfg(not(desktop))]
#[tauri::command]
pub async fn yandex_login(_app: AppHandle) -> Result<(), String> {
    Err("На телефоне вход в Яндекс идёт через браузер: скопируйте адрес с access_token".into())
}

/// Проверяет токен и запоминает сессию
#[tauri::command]
pub async fn yandex_set_token(app: AppHandle, token: String) -> Result<Account, String> {
    let token = token.trim().to_string();
    let probe = Session {
        token: token.clone(),
        uid: 0,
    };
    let res = blocking(move || get(&probe, "/account/status")).await?;
    let acc = &res["account"];
    let uid = acc["uid"]
        .as_u64()
        .ok_or("Токен не подошёл: Яндекс не вернул аккаунт")?;
    *app.state::<YandexState>().0.lock().unwrap() = Some(Session { token, uid });
    Ok(Account {
        uid,
        login: acc["login"].as_str().unwrap_or_default().to_string(),
        name: acc["displayName"]
            .as_str()
            .or(acc["fullName"].as_str())
            .unwrap_or_default()
            .to_string(),
        has_plus: res["plus"]["hasPlus"].as_bool().unwrap_or(false),
    })
}

#[tauri::command]
pub fn yandex_logout(app: AppHandle) {
    *app.state::<YandexState>().0.lock().unwrap() = None;
}

// ---------- Библиотека ----------

/// Треки из «Мне нравится»
#[tauri::command]
pub async fn yandex_liked_tracks(app: AppHandle) -> Result<Vec<YTrack>, String> {
    let s = session(&app)?;
    blocking(move || {
        let res = get(&s, &format!("/users/{}/likes/tracks", s.uid))?;
        let ids: Vec<String> = res["library"]["tracks"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|t| {
                        let id = t["id"]
                            .as_str()
                            .map(String::from)
                            .or(t["id"].as_u64().map(|n| n.to_string()))?;
                        Some(
                            match t["albumId"]
                                .as_str()
                                .map(String::from)
                                .or(t["albumId"].as_u64().map(|n| n.to_string()))
                            {
                                Some(a) => format!("{id}:{a}"),
                                None => id,
                            },
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        fetch_tracks(&s, &ids)
    })
    .await
}

fn load_playlist(s: &Session, kind: u64) -> Result<Value, String> {
    get(
        s,
        &format!("/users/{}/playlists/{}?richTracks=true", s.uid, kind),
    )
}

fn to_playlist(pl: &Value) -> YPlaylist {
    let tracks = pl["tracks"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| {
                    to_track(if x["track"].is_object() {
                        &x["track"]
                    } else {
                        x
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    YPlaylist {
        kind: pl["kind"].as_u64().unwrap_or(0),
        title: pl["title"].as_str().unwrap_or("Без названия").to_string(),
        revision: pl["revision"].as_u64().unwrap_or(0),
        tracks,
    }
}

/// Плейлисты пользователя вместе с треками
#[tauri::command]
pub async fn yandex_playlists(app: AppHandle) -> Result<Vec<YPlaylist>, String> {
    let s = session(&app)?;
    blocking(move || {
        let list = get(&s, &format!("/users/{}/playlists/list", s.uid))?;
        let mut out = Vec::new();
        for pl in list.as_array().cloned().unwrap_or_default() {
            let Some(kind) = pl["kind"].as_u64() else {
                continue;
            };
            out.push(to_playlist(&load_playlist(&s, kind)?));
        }
        Ok(out)
    })
    .await
}

#[tauri::command]
pub async fn yandex_create_playlist(app: AppHandle, title: String) -> Result<YPlaylist, String> {
    let s = session(&app)?;
    blocking(move || {
        let res = post(
            &s,
            &format!("/users/{}/playlists/create", s.uid),
            &[("title", title), ("visibility", "private".into())],
        )?;
        Ok(to_playlist(&res))
    })
    .await
}

#[tauri::command]
pub async fn yandex_rename_playlist(
    app: AppHandle,
    kind: u64,
    title: String,
) -> Result<(), String> {
    let s = session(&app)?;
    blocking(move || {
        post(
            &s,
            &format!("/users/{}/playlists/{}/name", s.uid, kind),
            &[("value", title)],
        )?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn yandex_delete_playlist(app: AppHandle, kind: u64) -> Result<(), String> {
    let s = session(&app)?;
    blocking(move || {
        post(
            &s,
            &format!("/users/{}/playlists/{}/delete", s.uid, kind),
            &[],
        )?;
        Ok(())
    })
    .await
}

fn change(s: &Session, kind: u64, revision: u64, diff: Value) -> Result<u64, String> {
    let res = post(
        s,
        &format!("/users/{}/playlists/{}/change-relative", s.uid, kind),
        &[
            ("diff", diff.to_string()),
            ("revision", revision.to_string()),
        ],
    )?;
    Ok(res["revision"].as_u64().unwrap_or(revision + 1))
}

/// Приводит плейлист в Яндексе к нужному списку треков.
/// Простые случаи (добавить в конец, убрать один) отправляются одной операцией,
/// остальные (перестановка) — полной заменой содержимого.
#[tauri::command]
pub async fn yandex_set_playlist_tracks(
    app: AppHandle,
    kind: u64,
    track_ids: Vec<String>,
) -> Result<(), String> {
    let s = session(&app)?;
    blocking(move || {
        let pl = load_playlist(&s, kind)?;
        let mut revision = pl["revision"].as_u64().unwrap_or(0);
        let old = playlist_track_ids(&pl);
        let new = track_ids;
        let same = |a: &str, b: &str| split_id(a).0 == split_id(b).0;

        if old.len() == new.len() && old.iter().zip(&new).all(|(a, b)| same(a, b)) {
            return Ok(());
        }
        // Добавлены треки в конец
        if new.len() > old.len() && old.iter().zip(&new).all(|(a, b)| same(a, b)) {
            let added: Vec<Value> = new[old.len()..].iter().map(|t| short(t)).collect();
            change(
                &s,
                kind,
                revision,
                json!([{ "op": "insert", "at": old.len(), "tracks": added }]),
            )?;
            return Ok(());
        }
        // Удалён один трек
        if new.len() + 1 == old.len() {
            let i = (0..old.len())
                .find(|&i| i >= new.len() || !same(&old[i], &new[i]))
                .unwrap_or(0);
            let rest_ok = old[i + 1..].iter().zip(&new[i..]).all(|(a, b)| same(a, b));
            if rest_ok {
                change(
                    &s,
                    kind,
                    revision,
                    json!([{ "op": "delete", "from": i, "to": i + 1, "tracks": [short(&old[i])] }]),
                )?;
                return Ok(());
            }
        }
        // Общий случай: очистить и вставить заново
        if !old.is_empty() {
            let all: Vec<Value> = old.iter().map(|t| short(t)).collect();
            revision = change(
                &s,
                kind,
                revision,
                json!([{ "op": "delete", "from": 0, "to": old.len(), "tracks": all }]),
            )?;
        }
        if !new.is_empty() {
            let all: Vec<Value> = new.iter().map(|t| short(t)).collect();
            change(
                &s,
                kind,
                revision,
                json!([{ "op": "insert", "at": 0, "tracks": all }]),
            )?;
        }
        Ok(())
    })
    .await
}

// ---------- Воспроизведение ----------

fn now_ts() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        .to_string()
}

/// Новый способ: get-file-info с подписью HMAC-SHA256
fn file_info_url(s: &Session, track_id: &str) -> Result<String, String> {
    let quality = "nq";
    let codecs = ["mp3", "aac", "he-aac", "aac-mp4", "he-aac-mp4"];
    let transport = "raw";
    let ts = now_ts();
    let mut mac = Hmac::<Sha256>::new_from_slice(FILE_INFO_KEY.as_bytes()).unwrap();
    mac.update(format!("{ts}{track_id}{quality}{}{transport}", codecs.concat()).as_bytes());
    let mut sign = base64::engine::general_purpose::STANDARD.encode(mac.finalize().into_bytes());
    sign.pop(); // как в официальном клиенте: без последнего символа "="

    let query = form_urlencoded::Serializer::new(String::new())
        .append_pair("ts", &ts)
        .append_pair("trackId", track_id)
        .append_pair("quality", quality)
        .append_pair("codecs", &codecs.join(","))
        .append_pair("transports", transport)
        .append_pair("sign", &sign)
        .finish();
    let res = get(s, &format!("/get-file-info?{query}"))?;
    res["downloadInfo"]["url"]
        .as_str()
        .map(String::from)
        .ok_or_else(|| "Яндекс не вернул ссылку на файл".to_string())
}

fn xml_tag(xml: &str, tag: &str) -> Option<String> {
    let start = xml.find(&format!("<{tag}>"))? + tag.len() + 2;
    let end = xml[start..].find(&format!("</{tag}>"))? + start;
    Some(xml[start..end].to_string())
}

/// Старый способ (download-info + md5) на случай, если новый не сработал
fn legacy_url(s: &Session, track_id: &str) -> Result<String, String> {
    let res = get(s, &format!("/tracks/{track_id}/download-info"))?;
    let best = res
        .as_array()
        .and_then(|a| {
            a.iter()
                .filter(|x| x["codec"] == "mp3")
                .max_by_key(|x| x["bitrateInKbps"].as_u64().unwrap_or(0))
                .cloned()
        })
        .ok_or("Нет доступных файлов для трека")?;
    let info_url = best["downloadInfoUrl"]
        .as_str()
        .ok_or("Нет ссылки download-info")?;
    let mut resp = agent().get(info_url).call().map_err(|e| e.to_string())?;
    let xml = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let (host, path, ts, sv) = (
        xml_tag(&xml, "host").ok_or("bad xml")?,
        xml_tag(&xml, "path").ok_or("bad xml")?,
        xml_tag(&xml, "ts").ok_or("bad xml")?,
        xml_tag(&xml, "s").ok_or("bad xml")?,
    );
    let sign = format!(
        "{:x}",
        md5::compute(format!("{LEGACY_SALT}{}{sv}", &path[1..]))
    );
    Ok(format!("https://{host}/get-mp3/{sign}/{ts}{path}"))
}

/// Ссылка на поток для <audio>. Ссылки временные, поэтому запрашиваются перед каждым воспроизведением.
#[tauri::command]
pub async fn yandex_stream_url(app: AppHandle, id: String) -> Result<String, String> {
    let s = session(&app)?;
    blocking(move || {
        let track_id = split_id(&id).0;
        file_info_url(&s, &track_id)
            .or_else(|e1| legacy_url(&s, &track_id).map_err(|e2| format!("{e1}; {e2}")))
    })
    .await
}

// ---------- Лайки ----------

/// Добавить трек в «Мне нравится» или убрать оттуда
#[tauri::command]
pub async fn yandex_like(app: AppHandle, id: String, like: bool) -> Result<(), String> {
    let s = session(&app)?;
    blocking(move || {
        let action = if like { "add-multiple" } else { "remove" };
        post(
            &s,
            &format!("/users/{}/likes/tracks/{action}", s.uid),
            &[("track-ids", id)],
        )?;
        Ok(())
    })
    .await
}

// ---------- Поиск (для импорта списков из других сервисов) ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    query: String,
    /// Лучшие совпадения (до 5), первое — самое вероятное
    tracks: Vec<YTrack>,
}

/// Ищет каждый запрос в каталоге Яндекс Музыки. Запросы идут по очереди
/// с небольшой паузой, чтобы не упереться в ограничения Яндекса.
#[tauri::command]
pub async fn yandex_search_many(
    app: AppHandle,
    queries: Vec<String>,
) -> Result<Vec<SearchHit>, String> {
    let s = session(&app)?;
    blocking(move || {
        let mut out = Vec::with_capacity(queries.len());
        for q in queries {
            let enc: String = form_urlencoded::byte_serialize(q.as_bytes()).collect();
            let res = get(
                &s,
                &format!("/search?text={enc}&type=track&page=0&nocorrect=false"),
            );
            let tracks = match res {
                Ok(v) => v["tracks"]["results"]
                    .as_array()
                    .map(|a| a.iter().take(5).filter_map(to_track).collect())
                    .unwrap_or_default(),
                Err(e) if e.contains("Нет связи") => return Err(e),
                Err(_) => Vec::new(),
            };
            out.push(SearchHit { query: q, tracks });
            std::thread::sleep(Duration::from_millis(120));
        }
        Ok(out)
    })
    .await
}

// ---------- Тексты песен ----------

fn lyrics_url(s: &Session, track_id: &str, format: &str) -> Option<String> {
    let ts = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    let mut mac = Hmac::<Sha256>::new_from_slice(FILE_INFO_KEY.as_bytes()).ok()?;
    mac.update(format!("{track_id}{ts}").as_bytes());
    let sign = base64::engine::general_purpose::STANDARD.encode(mac.finalize().into_bytes());
    let sign: String = form_urlencoded::byte_serialize(sign.as_bytes()).collect();
    let res = get(
        s,
        &format!("/tracks/{track_id}/lyrics?format={format}&timeStamp={ts}&sign={sign}"),
    )
    .ok()?;
    res["downloadUrl"].as_str().map(String::from)
}

fn download_text(url: &str) -> Option<String> {
    let mut r = agent().get(url).call().ok()?;
    if !r.status().is_success() {
        return None;
    }
    let t = r.body_mut().read_to_string().ok()?;
    let t = t.trim().to_string();
    (!t.is_empty()).then_some(t)
}

/// Текст песни из Яндекс Музыки: сначала синхронизированный (LRC), потом обычный
pub fn lyrics(app: &AppHandle, id: &str) -> Option<crate::lyrics::Lyrics> {
    let s = session(app).ok()?;
    let track_id = split_id(id).0;
    if let Some(text) = lyrics_url(&s, &track_id, "LRC").and_then(|u| download_text(&u)) {
        return Some(crate::lyrics::Lyrics {
            synced: Some(text),
            plain: None,
            source: "Яндекс Музыка".into(),
            tried: vec!["Яндекс Музыка".into()],
        });
    }
    let text = lyrics_url(&s, &track_id, "TEXT").and_then(|u| download_text(&u))?;
    Some(crate::lyrics::Lyrics {
        synced: None,
        plain: Some(text),
        source: "Яндекс Музыка".into(),
        tried: vec!["Яндекс Музыка".into()],
    })
}

// ---------- Каталог: поиск, исполнители, альбомы ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YArtist {
    id: String,
    name: String,
    cover: Option<String>,
    genres: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct YAlbum {
    id: String,
    title: String,
    artist: String,
    artist_id: Option<String>,
    year: Option<u64>,
    cover: Option<String>,
    track_count: u64,
    kind: String,
}

fn to_artist(a: &Value) -> Option<YArtist> {
    Some(YArtist {
        id: id_str(&a["id"])?,
        name: a["name"].as_str()?.to_string(),
        cover: cover_url(
            a["cover"]["uri"].as_str().or(a["ogImage"].as_str()),
            "400x400",
        ),
        genres: a["genres"]
            .as_array()
            .map(|g| {
                g.iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default(),
    })
}

fn to_album(a: &Value) -> Option<YAlbum> {
    let artists = a["artists"].as_array();
    Some(YAlbum {
        id: id_str(&a["id"])?,
        title: a["title"].as_str()?.to_string(),
        artist: artists
            .map(|x| {
                x.iter()
                    .filter_map(|v| v["name"].as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default(),
        artist_id: artists
            .and_then(|x| x.first())
            .and_then(|v| id_str(&v["id"])),
        year: a["year"].as_u64(),
        cover: cover_url(a["coverUri"].as_str(), "400x400"),
        track_count: a["trackCount"].as_u64().unwrap_or(0),
        kind: match a["type"].as_str() {
            Some("single") => "Сингл".into(),
            Some("compilation") => "Сборник".into(),
            Some("podcast") => "Подкаст".into(),
            _ => "Альбом".into(),
        },
    })
}

fn list<T>(v: &Value, f: fn(&Value) -> Option<T>) -> Vec<T> {
    v.as_array()
        .map(|a| a.iter().filter_map(f).collect())
        .unwrap_or_default()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogSearch {
    tracks: Vec<YTrack>,
    artists: Vec<YArtist>,
    albums: Vec<YAlbum>,
    /// Лучшее совпадение: "track" | "artist" | "album"
    best_type: Option<String>,
    best_id: Option<String>,
}

/// Поиск по всему каталогу Яндекс Музыки
#[tauri::command]
pub async fn yandex_search(app: AppHandle, text: String) -> Result<CatalogSearch, String> {
    let s = session(&app)?;
    blocking(move || {
        let enc: String = form_urlencoded::byte_serialize(text.as_bytes()).collect();
        let r = get(
            &s,
            &format!("/search?text={enc}&type=all&page=0&nocorrect=false"),
        )?;
        let best = &r["best"];
        Ok(CatalogSearch {
            tracks: list(&r["tracks"]["results"], to_track),
            artists: list(&r["artists"]["results"], to_artist),
            albums: list(&r["albums"]["results"], to_album),
            best_type: best["type"].as_str().map(String::from),
            best_id: id_str(&best["result"]["id"]),
        })
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistPage {
    artist: YArtist,
    description: Option<String>,
    popular: Vec<YTrack>,
    albums: Vec<YAlbum>,
    also: Vec<YAlbum>,
    similar: Vec<YArtist>,
    likes: Option<u64>,
    listeners: Option<u64>,
}

/// Карточка исполнителя: описание, популярные треки, альбомы, похожие
#[tauri::command]
pub async fn yandex_artist(app: AppHandle, id: String) -> Result<ArtistPage, String> {
    let s = session(&app)?;
    blocking(move || {
        let r = get(&s, &format!("/artists/{id}/brief-info"))?;
        let a = &r["artist"];
        Ok(ArtistPage {
            artist: to_artist(a).ok_or("Яндекс не вернул исполнителя")?,
            description: a["description"]["text"]
                .as_str()
                .map(String::from)
                .filter(|d| !d.trim().is_empty()),
            popular: list(&r["popularTracks"], to_track),
            albums: list(&r["albums"], to_album),
            also: list(&r["alsoAlbums"], to_album),
            similar: list(&r["similarArtists"], to_artist),
            likes: a["likesCount"].as_u64(),
            listeners: r["stats"]["lastMonthListeners"].as_u64(),
        })
    })
    .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumPage {
    album: YAlbum,
    tracks: Vec<YTrack>,
    genre: Option<String>,
}

/// Альбом со всеми треками
#[tauri::command]
pub async fn yandex_album(app: AppHandle, id: String) -> Result<AlbumPage, String> {
    let s = session(&app)?;
    blocking(move || {
        let r = get(&s, &format!("/albums/{id}/with-tracks"))?;
        let tracks = r["volumes"]
            .as_array()
            .map(|vols| vols.iter().flat_map(|v| list(v, to_track)).collect())
            .unwrap_or_default();
        Ok(AlbumPage {
            album: to_album(&r).ok_or("Яндекс не вернул альбом")?,
            tracks,
            genre: r["genre"].as_str().map(String::from),
        })
    })
    .await
}
