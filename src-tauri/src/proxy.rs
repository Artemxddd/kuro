//! Прокси для сетевых запросов.
//!
//! Браузер ходит в интернет через системный прокси (его включает VPN или
//! корпоративная сеть), а обычный HTTP-клиент — нет. Из-за этого сайты,
//! доступные только через VPN (например, YouTube), выглядят недоступными,
//! хотя в браузере открываются.
//!
//! Здесь прокси хранится один на всё приложение и подставляется во все запросы:
//! в HTTP-клиент ureq, в yt-dlp и в системный curl.

use serde::Serialize;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use ureq::ResponseExt;

/// Текущий прокси: None — прямые соединения
static PROXY: OnceLock<Mutex<Option<String>>> = OnceLock::new();

fn cell() -> &'static Mutex<Option<String>> {
    PROXY.get_or_init(|| Mutex::new(None))
}

/// Приводит адрес к виду со схемой: «127.0.0.1:2080» → «http://127.0.0.1:2080»
pub fn normalize(url: &str) -> Option<String> {
    let u = url.trim();
    if u.is_empty() {
        return None;
    }
    if u.contains("://") {
        Some(u.to_string())
    } else {
        Some(format!("http://{u}"))
    }
}

/// Включает или выключает прокси
pub fn set(url: Option<String>) {
    let value = url.as_deref().and_then(normalize);
    if let Ok(mut guard) = cell().lock() {
        *guard = value;
    }
}

/// Адрес текущего прокси
pub fn current() -> Option<String> {
    cell().lock().ok().and_then(|g| g.clone())
}

/// HTTP-клиент с учётом прокси
pub fn agent(timeout: u64) -> ureq::Agent {
    let mut builder = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(timeout)));
    if let Some(url) = current() {
        match ureq::Proxy::new(&url) {
            Ok(p) => builder = builder.proxy(Some(p)),
            Err(e) => eprintln!("Прокси «{url}» не принят: {e}"),
        }
    }
    builder.build().into()
}

/// Аргументы для системного curl: прокси идёт через «-x»
pub fn curl_proxy_args() -> Vec<String> {
    match current() {
        Some(url) => vec!["-x".to_string(), url],
        None => Vec::new(),
    }
}

/// Прокси из настроек Windows (Internet Settings)
///
/// VPN-программы обычно пишут адрес сюда, даже когда системный прокси выключен:
/// при включённом VPN приложение должно ходить через него.
pub fn detect_system_proxy() -> Option<String> {
    let out = std::process::Command::new("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
            "/v",
            "ProxyServer",
        ])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    parse_proxy_server(&String::from_utf8_lossy(&out.stdout))
}

/// Разбирает значение реестра вида «127.0.0.1:2080» или «http=…;https=…»
pub fn parse_proxy_server(text: &str) -> Option<String> {
    for line in text.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with("ProxyServer") {
            continue;
        }
        let Some((_, value)) = trimmed.split_once("REG_SZ") else {
            continue;
        };
        let mut v = value.trim();
        // Может быть список: «http=127.0.0.1:8080;https=127.0.0.1:8080»
        if let Some((first, _)) = v.split_once(';') {
            v = first;
        }
        v = v.trim();
        // Может быть с префиксом протокола: «socks=127.0.0.1:1080»
        if let Some((proto, host)) = v.split_once('=') {
            let p = proto.trim().to_ascii_lowercase();
            let known = matches!(p.as_str(), "http" | "https" | "socks" | "socks4" | "socks5");
            if known && !host.contains("://") {
                v = host.trim();
            }
        }
        if let Some(url) = normalize(v) {
            return Some(url);
        }
    }
    None
}

/// Включён ли системный прокси в Windows
pub fn system_proxy_enabled() -> bool {
    let out = std::process::Command::new("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
            "/v",
            "ProxyEnable",
        ])
        .output()
        .ok();
    let Some(out) = out else { return false };
    if !out.status.success() {
        return false;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    parse_proxy_enable(&text)
}

/// Разбирает значение реестра ProxyEnable (шестнадцатеричное: «0x0», «0x1»)
pub fn parse_proxy_enable(text: &str) -> bool {
    for line in text.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with("ProxyEnable") {
            continue;
        }
        let Some((_, value)) = trimmed.split_once("REG_DWORD") else {
            continue;
        };
        let hex = value.trim().trim_start_matches("0x").trim();
        return u32::from_str_radix(hex, 16).unwrap_or(0) != 0;
    }
    false
}

/// Результат проверки одного сервиса
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetStatus {
    /// Имя сервиса
    pub service: String,
    /// Отвечает ли сервис
    pub ok: bool,
    /// Пояснение: что именно не так
    pub note: String,
}

/// Описание сетевой ошибки по-человечески, без системных кодов
pub fn describe_error(e: &ureq::Error) -> String {
    match e {
        ureq::Error::Timeout(_) => "не отвечает (превышено время ожидания)".to_string(),
        ureq::Error::ConnectionFailed => "соединение не устанавливается".to_string(),
        ureq::Error::Io(io) => match io.kind() {
            std::io::ErrorKind::ConnectionRefused => {
                "соединение отклонено — прокси или VPN сейчас выключен".to_string()
            }
            std::io::ErrorKind::TimedOut => "не отвечает (превышено время ожидания)".to_string(),
            std::io::ErrorKind::NotFound => "не удалось найти адрес сайта".to_string(),
            _ => io.to_string(),
        },
        other => other.to_string(),
    }
}

/// Отвечает ли прокси по указанному адресу
fn proxy_reachable(url: &str) -> bool {
    let host_port = url
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .trim_start_matches("socks5://")
        .trim_start_matches("socks://");
    let host_port = host_port.split('/').next().unwrap_or(host_port);
    let (host, port) = match host_port.rsplit_once(':') {
        Some((h, p)) => match p.parse::<u16>() {
            Ok(port) => (h, port),
            Err(_) => return false,
        },
        None => (host_port, 80),
    };
    use std::net::ToSocketAddrs;
    let addrs = match (host, port).to_socket_addrs() {
        Ok(a) => a,
        Err(_) => return false,
    };
    for addr in addrs {
        if std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_secs(3)).is_ok() {
            return true;
        }
    }
    false
}

/// Проверяет доступность сервисов: сразу видно, что мешает (сеть, блокировка)
///
/// Проверка настоящая: у YouTube Music смотрим, отдаёт ли страница поиска
/// треки, у SoundCloud — отвечает ли каталог, у Spotify — открывается ли
/// страница входа. Раньше здесь проверялось только «достижим ли сайт»,
/// из-за чего сломанные сервисы выглядели исправными.
#[tauri::command]
pub fn net_check(app: tauri::AppHandle) -> Vec<NetStatus> {
    let agent = agent(15);
    let mut out: Vec<NetStatus> = Vec::new();

    // Прокси: если он задан, но не отвечает, дело в нём, а не в сайтах
    if let Some(url) = current() {
        let alive = proxy_reachable(&url);
        out.push(NetStatus {
            service: "Прокси".into(),
            ok: alive,
            note: if alive {
                format!("{url} отвечает")
            } else {
                format!("{url} не отвечает — включи VPN или укажи другой адрес")
            },
        });
    }

    // YouTube Music: проверку делает сам модуль — он различает закрытый
    // каталог и заблокированное воспроизведение, у них разные причины
    out.push(crate::ytmusic::net_status());

    let ua = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/157.0.0.0 Safari/537.36";

    // SoundCloud: каталог на api-v2 отвечает даже когда сайт недоступен
    let sc = match agent
        .get("https://api-v2.soundcloud.com/search/tracks?q=test&limit=1&client_id=39AVoiZVrdvJEMFLH8T0c5WGshQaAPRJ")
        .header("User-Agent", ua)
        .call()
    {
        Ok(mut r) if r.status().is_success() => {
            let text = r.body_mut().read_to_string().unwrap_or_default();
            let found = text.contains("\"collection\"");
            NetStatus {
                service: "SoundCloud".into(),
                ok: found,
                note: if found {
                    "Каталог доступен".into()
                } else {
                    "Каталог ответил без результатов".into()
                },
            }
        }
        Ok(r) => NetStatus {
            service: "SoundCloud".into(),
            ok: false,
            note: format!("Каталог ответил кодом {}", r.status().as_u16()),
        },
        Err(e) => NetStatus {
            service: "SoundCloud".into(),
            ok: false,
            note: format!("Каталог недоступен: {}", describe_error(&e)),
        },
    };
    out.push(sc);

    // Spotify: ключ приложения мог быть отвергнут — тогда вход невозможен
    let spotify = match crate::spotify::client_id_rejected(&app) {
        Some(err) => NetStatus {
            service: "Spotify".into(),
            ok: false,
            note: err,
        },
        None => match agent
            .get("https://accounts.spotify.com/authorize?response_type=code&client_id=5fe01282e44241328a84e7c5cc169165&redirect_uri=http%3A%2F%2F127.0.0.1%3A8898%2Fcallback")
            .header("User-Agent", ua)
            .call()
        {
            Ok(r) => {
                let url = r.get_uri().to_string();
                if url.contains("why-not-available") {
                    NetStatus {
                        service: "Spotify".into(),
                        ok: false,
                        note: "Страница входа закрыта для этой сети — нужен VPN или прокси".into(),
                    }
                } else if r.status().as_u16() == 303 || url.contains("/login") {
                    NetStatus {
                        service: "Spotify".into(),
                        ok: true,
                        note: "Вход доступен".into(),
                    }
                } else {
                    NetStatus {
                        service: "Spotify".into(),
                        ok: false,
                        note: format!("Страница входа ответила кодом {}", r.status().as_u16()),
                    }
                }
            }
            Err(e) => NetStatus {
                service: "Spotify".into(),
                ok: false,
                note: format!("Вход недоступен: {}", describe_error(&e)),
            },
        },
    };
    out.push(spotify);

    out
}

/// Состояние прокси для интерфейса
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyInfo {
    /// Прокси, который сейчас применяется
    pub url: Option<String>,
    /// Прокси, найденный в настройках Windows
    pub detected: Option<String>,
    /// Отвечает ли найденный прокси
    ///
    /// VPN-программы часто оставляют адрес в настройках Windows, даже когда
    /// прокси выключен. Тогда он не работает, и предлагать его бессмысленно.
    pub detected_alive: bool,
}

/// Текущее состояние прокси
#[tauri::command]
pub fn proxy_info() -> ProxyInfo {
    let detected = detect_system_proxy();
    let alive = detected.as_deref().map(proxy_reachable).unwrap_or(false);
    ProxyInfo {
        url: current(),
        detected,
        detected_alive: alive,
    }
}

/// Включает или выключает прокси (пустая строка — выключить)
#[tauri::command]
pub fn proxy_set(url: Option<String>) {
    set(url);
}

/// Аргументы командной строки для yt-dlp с прокси
pub fn yt_dlp_proxy_args() -> Vec<String> {
    match current() {
        Some(url) => vec!["--proxy".to_string(), url],
        None => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_adds_scheme() {
        assert_eq!(
            normalize("127.0.0.1:2080").as_deref(),
            Some("http://127.0.0.1:2080")
        );
        assert_eq!(
            normalize("socks5://127.0.0.1:1080").as_deref(),
            Some("socks5://127.0.0.1:1080")
        );
        assert_eq!(normalize("   "), None);
    }

    #[test]
    fn parses_registry_value() {
        let text = "HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings\n    ProxyServer    REG_SZ    127.0.0.1:2080\n";
        assert_eq!(
            parse_proxy_server(text).as_deref(),
            Some("http://127.0.0.1:2080")
        );
    }

    #[test]
    fn parses_registry_value_with_protocols() {
        let text = "    ProxyServer    REG_SZ    http=127.0.0.1:8080;https=127.0.0.1:8080\n";
        assert_eq!(
            parse_proxy_server(text).as_deref(),
            Some("http://127.0.0.1:8080")
        );
    }

    #[test]
    fn proxy_can_be_switched() {
        set(None);
        assert!(current().is_none());
        set(Some("127.0.0.1:2080".into()));
        assert_eq!(current().as_deref(), Some("http://127.0.0.1:2080"));
        set(None);
    }

    #[test]
    fn parses_proxy_enable() {
        let off = "    ProxyEnable    REG_DWORD    0x0\n";
        let on = "    ProxyEnable    REG_DWORD    0x1\n";
        assert!(
            !parse_proxy_enable(off),
            "выключенный прокси не должен включаться"
        );
        assert!(
            parse_proxy_enable(on),
            "включённый прокси должен применяться"
        );
    }
}
