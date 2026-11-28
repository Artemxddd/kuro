mod cache;
#[cfg(desktop)]
#[path = "hotkeys.rs"]
mod hotkeys;
#[cfg(not(desktop))]
#[path = "hotkeys_mobile.rs"]
mod hotkeys;
mod images;
mod library;
mod lyrics;
mod proxy;
mod soundcloud;
mod speech;
mod spotify;
mod stream;
#[cfg(desktop)]
#[path = "widget.rs"]
mod widget;
#[cfg(not(desktop))]
#[path = "widget_mobile.rs"]
mod widget;
mod yandex;
mod ytmusic;

use std::collections::HashMap;
use tauri::window::Color;
use tauri::{AppHandle, Manager};

/// Тёмный фон окна: им заливается webview, чтобы по краям не было белой полосы
const WINDOW_BG: Color = Color(11, 11, 19, 255);

fn show_main_window(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        // На телефоне окно не сворачивается — метод есть только у настольных окон
        #[cfg(desktop)]
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

#[tauri::command]
fn show_main(app: AppHandle) {
    show_main_window(&app);
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

/// Сведения о приложении — показываются в «Настройках → О программе»
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    name: String,
    version: String,
    tagline: String,
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        name: "KURO".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        tagline: "Плеер для музыки с компьютера и из сервисов".into(),
    }
}

/// Меняет цвет фона webview под текущую тему — по краям окна не остаётся белой полосы
#[tauri::command]
fn set_window_bg(app: AppHandle, r: u8, g: u8, b: u8) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_background_color(Some(Color(r, g, b, 255)));
    }
}

/// Открывает ссылку в обычном браузере (например, страницу входа в сервис)
#[tauri::command]
fn open_url(app: AppHandle, url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("Нужна ссылка http(s)".into());
    }
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

/// Настройка ядра — одинаковая для компьютера и телефона.
///
/// Плагины и команды, которые есть только на компьютере (трей, виджет,
/// глобальные горячие клавиши, автозапуск), подключаются отдельно.
pub fn configure(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    let mut builder = builder;

    // Только на компьютере: второй экземпляр, автозапуск, размер окна, горячие клавиши
    #[cfg(desktop)]
    {
        builder = builder
            // Должен быть первым: повторный запуск не открывает вторую копию, а показывает уже запущенную
            .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
                show_main_window(app);
            }))
            // Автозапуск вместе с Windows; с флагом --hidden плеер стартует сразу в трей
            .plugin(tauri_plugin_autostart::init(
                tauri_plugin_autostart::MacosLauncher::LaunchAgent,
                Some(vec!["--hidden"]),
            ))
            // Запоминает размер, положение и развёрнутость основного окна
            .plugin(
                tauri_plugin_window_state::Builder::new()
                    .with_denylist(&["widget", "yandex-auth"])
                    // Видимость не запоминаем: её решает запуск (обычный или автозапуск в трей)
                    .with_state_flags(
                        tauri_plugin_window_state::StateFlags::SIZE
                            | tauri_plugin_window_state::StateFlags::POSITION
                            | tauri_plugin_window_state::StateFlags::MAXIMIZED,
                    )
                    .build(),
            )
            .plugin(
                tauri_plugin_global_shortcut::Builder::new()
                    .with_handler(|app, shortcut, event| {
                        hotkeys::on_shortcut(app, shortcut, event.state)
                    })
                    .build(),
            );
    }

    // Выбор папки есть только на компьютере
    #[cfg(desktop)]
    {
        builder = builder.plugin(tauri_plugin_dialog::init());
    }

    builder = builder
        .plugin(tauri_plugin_opener::init())
        // Потоки звука для плеера (файлы и Яндекс) с поддержкой Range и CORS, нужны эквалайзеру
        .register_asynchronous_uri_scheme_protocol("stream", |_ctx, request, responder| {
            std::thread::spawn(move || responder.respond(stream::handle(request)));
        })
        .manage(widget::WidgetState::default())
        .manage(hotkeys::HotkeyState(std::sync::Mutex::new(HashMap::new())))
        .manage(yandex::YandexState::default())
        .manage(soundcloud::SoundCloudState::default())
        .manage(spotify::SpotifyState::default())
        .setup(|app| {
            // Тёмный фон webview: иначе по краям окна видна белая полоса
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_background_color(Some(WINDOW_BG));
            }

            // Если в Windows включён системный прокси (так работает VPN) — подхватываем его
            #[cfg(desktop)]
            if proxy::system_proxy_enabled() {
                if let Some(url) = proxy::detect_system_proxy() {
                    proxy::set(Some(url));
                }
            }

            // Вход в YouTube Music восстанавливается из сохранённых cookie:
            // если вход был раньше, аккаунт подхватывается без нового окна
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                ytmusic::restore_session(&handle);
            });

            #[cfg(desktop)]
            {
                use tauri::menu::{Menu, MenuItem};
                use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

                // Spotify возвращает код входа на локальный адрес — слушатель
                // забирает его сам, копировать адрес страницы не нужно
                spotify::start_callback_listener(app.handle().clone());

                // Значок в трее: плеер продолжает играть, когда окно закрыто
                let show_i = MenuItem::with_id(app, "show", "Открыть KURO", true, None::<&str>)?;
                let widget_i =
                    MenuItem::with_id(app, "widget", "Показать/скрыть виджет", true, None::<&str>)?;
                let quit_i = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
                let menu = Menu::with_items(app, &[&show_i, &widget_i, &quit_i])?;

                let mut tray = TrayIconBuilder::with_id("main-tray")
                    .tooltip("KURO")
                    .menu(&menu)
                    .show_menu_on_left_click(false)
                    .on_menu_event(|app, event| match event.id.as_ref() {
                        "show" => show_main_window(app),
                        "widget" => widget::toggle(app),
                        "quit" => app.exit(0),
                        _ => {}
                    })
                    .on_tray_icon_event(|tray, event| match event {
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } => {
                            if !widget::tray_click(tray.app_handle()) {
                                show_main_window(tray.app_handle());
                            }
                        }
                        TrayIconEvent::Enter { .. } => widget::tray_hover(tray.app_handle()),
                        _ => {}
                    });
                if let Some(icon) = app.default_window_icon() {
                    tray = tray.icon(icon.clone());
                }
                tray.build(app)?;
                widget::start_hover_watch(app.handle().clone());

                // Основное окно создаётся скрытым, чтобы при автозапуске не мелькать на экране
                if !std::env::args().any(|a| a == "--hidden") {
                    show_main_window(app.handle());
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            library::scan_folder,
            library::get_cover,
            widget::apply_widget_config,
            widget::show_widget,
            widget::hide_widget,
            widget::toggle_widget,
            widget::disable_widget,
            widget::set_widget_pinned,
            widget::widget_probe,
            hotkeys::apply_hotkeys,
            yandex::yandex_login,
            yandex::yandex_set_token,
            yandex::yandex_logout,
            yandex::yandex_liked_tracks,
            yandex::yandex_playlists,
            yandex::yandex_create_playlist,
            yandex::yandex_rename_playlist,
            yandex::yandex_delete_playlist,
            yandex::yandex_set_playlist_tracks,
            yandex::yandex_stream_url,
            yandex::yandex_like,
            yandex::yandex_search_many,
            lyrics::get_lyrics,
            speech::transcribe_speech,
            soundcloud::sc_search,
            soundcloud::sc_track,
            soundcloud::sc_resolve,
            soundcloud::sc_login,
            soundcloud::sc_login_url,
            soundcloud::sc_account,
            soundcloud::sc_logout,
            soundcloud::sc_use_code,
            soundcloud::sc_liked,
            soundcloud::sc_playlists,
            soundcloud::sc_playlist_tracks,
            soundcloud::sc_like,
            spotify::spotify_login,
            spotify::spotify_login_window,
            spotify::spotify_logout,
            spotify::spotify_set_token,
            spotify::spotify_me,
            spotify::spotify_library,
            spotify::spotify_playlists,
            spotify::spotify_playlist_tracks,
            spotify::spotify_search,
            spotify::spotify_similar,
            spotify::spotify_recommend,
            spotify::spotify_preview,
            spotify::spotify_like,
            spotify::spotify_create_playlist,
            spotify::spotify_rename_playlist,
            spotify::spotify_delete_playlist,
            spotify::spotify_add_to_playlist,
            spotify::spotify_remove_from_playlist,
            ytmusic::yt_search,
            ytmusic::yt_playlist,
            ytmusic::yt_resolve,
            ytmusic::yt_tools,
            ytmusic::yt_cookies_set,
            ytmusic::ytmusic_login,
            ytmusic::ytmusic_set_cookies,
            ytmusic::ytmusic_account,
            ytmusic::ytmusic_login_info,
            ytmusic::ytmusic_logout,
            ytmusic::ytmusic_liked,
            ytmusic::ytmusic_playlists,
            ytmusic::ytmusic_like,
            spotify::spotify_set_client_id,
            spotify::spotify_diagnose,
            app_info,
            yandex::yandex_search,
            yandex::yandex_artist,
            yandex::yandex_album,
            proxy::net_check,
            proxy::proxy_info,
            proxy::proxy_set,
            spotify::spotify_manual_url,
            spotify::spotify_manual_finish,
            spotify::spotify_auth_info,
            widget::set_player_playing,
            images::read_image_data_url,
            cache::cache_list,
            cache::cache_add,
            cache::cache_add_many,
            cache::cache_remove,
            cache::cache_clear,
            cache::cache_stats,
            cache::cache_path,
            set_window_bg,
            open_url,
            show_main,
            quit_app
        ]);

    #[cfg(desktop)]
    {
        builder = builder.on_window_event(|window, event| {
            // Закрытие основного окна прячет его в трей, музыка не останавливается
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        });
    }

    builder
}

/// Запуск приложения на компьютере
///
/// На телефоне своя точка входа: там свой конфиг и своя иконка, поэтому
/// `generate_context!` из этого модуля не нужен.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub fn run() {
    configure(tauri::Builder::default())
        .run(tauri::generate_context!())
        .expect("ошибка при запуске приложения");
}
