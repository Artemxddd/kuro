/**
 * Проверки ключевых правил интерфейса: node scripts/account-form.test.ts
 * Здесь нет модульных тестов — проверяем исходники, чтобы случайно не сломать
 * важные договорённости (вход в сервисы, оффлайн-кэш, рамка окна).
 */
import { readFileSync, existsSync } from "node:fs";

let failed = 0;

function check(name: string, condition: boolean) {
  if (condition) {
    console.log(`  ok   ${name}`);
  } else {
    failed++;
    console.log(`  FAIL ${name}`);
  }
}

const src = (path: string) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");
const component = (name: string) => src(`src/components/${name}`);
const lib = (name: string) => src(`src/lib/${name}`);

console.log("Проверка интерфейса");

// Локальных аккаунтов больше нет: вход только в сервисы.
{
  check("нет экрана входа", !existsSync(new URL("../src/components/AuthView.svelte", import.meta.url)));
  check("нет меню профиля", !existsSync(new URL("../src/components/ProfileMenu.svelte", import.meta.url)));
  check("нет формы профиля", !existsSync(new URL("../src/components/ProfileDialog.svelte", import.meta.url)));
  check("нет модуля аккаунтов", !existsSync(new URL("../src/lib/accounts.svelte.ts", import.meta.url)));
  check("нет ядра аккаунтов", !existsSync(new URL("../src-tauri/src/accounts.rs", import.meta.url)));

  const app = src("src/App.svelte");
  const libRs = src("src-tauri/src/lib.rs");
  check("приложение не требует входа", !app.includes("AuthView") && !app.includes("needAuth"));
  check("ядро не регистрирует команды аккаунтов", !libRs.includes("accounts::"));

  const storage = lib("storage.ts");
  check("ключи больше не привязаны к профилю", storage.includes("export function storeKey(key: string): string"));
  check("есть перенос старых профилей", storage.includes("migrateLegacyScope"));
  check("приложение зовёт перенос профилей", app.includes("migrateLegacyScope()"));
}

// Страница «Сервисы»: вход в аккаунты и синхронизация, без «проверки связи».
{
  const services = component("ServicesView.svelte");
  check("есть вход в Яндекс", services.includes("yandex.connect()"));
  check("есть синхронизация Яндекса", services.includes('library.refresh("yandex")'));
  check("есть отключение Яндекса", services.includes("disconnectYandex"));
  check("есть вход в Spotify", services.includes("spotify.connect()"));
  check("есть синхронизация Spotify", services.includes('library.refresh("spotify")'));
  check("есть мастер ключа Spotify", services.includes("spotify_auth_info"));
  check("мастер показывает адрес перенаправления", services.includes("authInfo?.redirect"));
  check("проверки связи на странице нет", !services.includes("checkNet"));
  check("есть строка про SoundCloud", services.includes("SoundCloud"));
  check("есть строка про YouTube Music", services.includes("YouTube Music"));

  const net = component("NetworkSettings.svelte");
  check("проверка доступности осталась в настройках сети", net.includes("net_check") || net.includes("Проверить доступность сервисов"));
}

// Оффлайн-кэш.
{
  const cache = lib("cache.svelte.ts");
  check("есть хранилище кэша", cache.includes("cache_list"));
  check("есть сохранение трека", cache.includes("cache_add"));
  check("есть пакетное сохранение", cache.includes("cache_add_many"));
  check("есть удаление трека", cache.includes("cache_remove"));
  check("есть очистка кэша", cache.includes("cache_clear"));
  check("кэш отдаёт ссылку на файл", cache.includes("urlFor"));

  const trackList = component("TrackList.svelte");
  check("у трека есть галочка кэша", trackList.includes("cache.has(t)"));
  check("галочка в меню трека", trackList.includes("Сохранить для офлайна"));
  check("галочка красится цветом темы", trackList.includes(".icon-btn.cached"));

  const player = lib("player.svelte.ts");
  check("плеер сначала берёт файл из кэша", player.includes("cache.urlFor(track)"));
  check("лайк убирает трек из кэша", player.includes("cache.remove(track)"));

  const cacheSettings = component("CacheSettings.svelte");
  check("в настройках есть очистка кэша", cacheSettings.includes("cache.clear()"));
  check("в настройках есть автосохранение любимых", cacheSettings.includes("settings.cacheLikes"));

  const playlist = component("PlaylistView.svelte");
  check("плейлист можно сохранить целиком", playlist.includes("cache.addMany(tracks)"));

  const settings = lib("settings.svelte.ts");
  check("в настройках есть ключ cacheLikes", settings.includes("cacheLikes"));
}

// Виджет не вылезает при наведении на паузе и пока открыто окно приложения.
{
  const widgetRs = src("src-tauri/src/widget.rs");
  const player = lib("player.svelte.ts");
  const widgetSettings = component("WidgetSettings.svelte");
  const types = lib("types.ts");
  check("ядро знает про «только когда играет»", widgetRs.includes("hover_only_when_playing"));
  check("на паузе виджет не показывается", widgetRs.includes("cfg.hover_only_when_playing && !playing"));
  check("плеер сообщает ядру о состоянии", player.includes("set_player_playing"));
  check("в настройках виджета есть переключатель", widgetSettings.includes("hoverOnlyWhenPlaying"));

  check("ядро знает про «не вылезать в приложении»", widgetRs.includes("hide_when_app_open"));
  check("виджет не показывается, пока открыто окно", widgetRs.includes("cfg.hide_when_app_open && app_is_open"));
  check("ядро умеет проверять окно приложения", widgetRs.includes("fn app_open("));
  check("решение собрано в отдельной функции", widgetRs.includes("fn hover_allowed("));
  check("в настройках виджета есть переключатель окна", widgetSettings.includes("hideWhenAppOpen"));
  check("в типах есть поле", types.includes("hideWhenAppOpen: boolean"));
}

// Режим слушания трека: большая обложка, текст снизу, переход по строкам.
{
  const app = src("src/App.svelte");
  const listen = lib("listen.svelte.ts");
  const view = component("ListenView.svelte");
  const bar = component("PlayerBar.svelte");
  const lyricsLib = lib("lyrics.svelte.ts");

  check("есть хранилище режима слушания", listen.includes("open = $state(false)"));
  check("приложение показывает экран слушания", app.includes("ListenView"));
  check("экран слушания рисует обложку", view.includes("player.cover"));
  check("экран слушания рисует текст песни", view.includes("lyrics.current?.lines"));
  check("клик по строке перематывает трек", view.includes("player.seek(l.t)"));
  check("слова подсвечиваются по времени", view.includes("w.t <= pos"));
  check("в плеере есть кнопка режима слушания", bar.includes("listen.toggle()"));
  check("есть горячая клавиша", app.includes("listen.toggle()"));
  check("текст умеет разбирать слова", lyricsLib.includes("alignLines"));
}

// Анимации переходов между экранами.
{
  const app = src("src/App.svelte");
  const nav = lib("nav.svelte.ts");
  const anim = lib("anim.ts");
  const panel = component("LyricsPanel.svelte");

  check("навигация помнит направление", nav.includes("direction"));
  check("экраны переезжают в сторону движения", app.includes("page-fwd") && app.includes("page-back"));
  check("общие переходы вынесены в отдельный модуль", anim.includes("panelIn") && anim.includes("fadeIn"));
  check("панели выезжают и заезжают", panel.includes("in:panelIn") && panel.includes("out:panelOut"));
  check("окно появляется с анимацией", app.includes("wake"));
}

// Распознавание речи: «нейронка» для слов песни.
{
  const speechRs = src("src-tauri/src/speech.rs");
  const libRs = src("src-tauri/src/lib.rs");
  const speech = lib("speech.svelte.ts");
  const settings = component("SpeechSettings.svelte");

  check("есть ядро распознавания", speechRs.includes("transcribe_speech"));
  check("команда зарегистрирована", libRs.includes("speech::transcribe_speech"));
  check("фронтенд зовёт распознавание", speech.includes("transcribe_speech"));
  check("в настройках есть ключ API", settings.includes("speechApiKey"));
  check("тайминги подставляются в текст", lib("lyrics.svelte.ts").includes("applySpeech"));
  check("слово сопоставляется с распознанным", lib("align.ts").includes("matchSpeech"));
}

// Прокси и вход по ссылке в Spotify не должны сломаться.
{
  const net = lib("net.svelte.ts");
  const spotify = lib("providers/spotify.svelte.ts");
  check("настройки сети умеют применять прокси", net.includes("proxy_set"));
  check("настройки сети проверяют доступность", net.includes("net_check"));
  check("в Spotify есть вход по ссылке", spotify.includes("spotify_manual_url"));
  check("Spotify понимает, что вход заблокирован", spotify.includes("spotify-login-blocked"));
}

// Чёрный экран вместо интерфейса: спектрограмма в скрытом блоке рисовалась
// с отрицательным радиусом, браузер бросал ошибку, и запуск интерфейса обрывался.
{
  const spectrum = component("Spectrum.svelte");
  const app = src("src/App.svelte");

  check("спектрограмма не рисует в блоке нулевого размера", spectrum.includes("if (w <= 0 || h <= 0) return;"));
  check("радиус скругления не может быть отрицательным", spectrum.includes("Math.max(0, Math.min(bw / 2, 3))"));
  check("ошибка рисования не роняет интерфейс", spectrum.includes("catch {"));
  check("скрытый интерфейс сохраняет разметку", !/\.app\s*\{[^}]*display:\s*none/.test(app));
  check("в приложении нет временной диагностики", !app.includes("INIT TIMEOUT"));
}

// KURO: новое имя, чёрная иконка и тонкая рамка по краю окна.
{
  const css = src("src/app.css");
  const app = src("src/App.svelte");
  const theme = lib("theme.ts");
  const appearance = component("AppearanceSettings.svelte");
  const titleBar = component("TitleBar.svelte");
  const conf = src("src-tauri/tauri.conf.json");

  check("в окне написано KURO", titleBar.includes("KURO"));
  check("в конфигурации продукт называется KURO", conf.includes('"productName": "KURO"'));
  check("идентификатор приложения — com.kuro.app", conf.includes('"identifier": "com.kuro.app"'));
  check("у главного окна задан тёмный фон", conf.includes('"backgroundColor"'));
  check("профиль браузера не теряется при смене имени", conf.includes("appDirectoriesOverride"));
  check("есть стиль рамки окна", css.includes(".window-frame"));
  check("рамка окна рисуется по краю", /\.window-frame\s*\{[^}]*inset:\s*0/.test(css));
  check("рамка окна не перехватывает клики", /\.window-frame\s*\{[^}]*pointer-events:\s*none/.test(css));
  check("в оформлении есть выбор рамки", appearance.includes("windowFrame"));
  check("в теме есть варианты рамки", /FrameStyle\s*=\s*"none"\s*\|\s*"thin"\s*\|\s*"accent"/.test(theme));
  check("рамка добавлена в окно", app.includes('class="window-frame"'));
}

// KURO 1.7: сервисы перестали «молчать» — поиск идёт со страницы сайта,
// ключ SoundCloud добавляется правильным знаком, в режиме слушания есть
// громкость и служебные кнопки.
{
  const sc = src("src-tauri/src/soundcloud.rs");
  const yt = src("src-tauri/src/ytmusic.rs");
  const proxy = src("src-tauri/src/proxy.rs");
  const listen = component("ListenView.svelte");

  check("SoundCloud больше не склеивает ключ через «&»", !sc.includes('{API}{path}&client_id='));
  check("у SoundCloud есть единая сборка адреса", sc.includes("fn api_url("));
  check("разделитель выбирается по наличию параметров", /if path\.contains\('\?'\)/.test(sc));
  check("запросы api-v2 проверяют и 403", sc.includes("== 401 || r.status().as_u16() == 403"));
  check("есть запасные ключи SoundCloud", sc.includes("0cee5ACoYsXOCiDf1bzxpXPKpZmof2hI"));
  check("сработавший ключ запоминается", sc.includes("fn remember_verified("));

  check("YouTube Music читает данные со страницы сайта", yt.includes("fn extract_initial_data("));
  check("есть разбор escape-последовательностей", yt.includes("fn unescape_js_literal("));
  check("поиск сначала идёт со страницы", yt.includes("tracks_from_page(&format!(\"{SITE}/search?q={q}\")"));
  check("InnerTube остался запасным путём", yt.includes('if let Ok(v) = innertube("search", body)'));
  check("для аудио перебираются разные клиенты", yt.includes("const PLAYER_CLIENTS"));
  check("версия клиента берётся с сайта", yt.includes("INNERTUBE_CLIENT_VERSION"));
  check("ошибка воспроизведения объясняет VPN", yt.includes("подтверждение «я не робот»"));

  check("проверка сервисов смотрит каталог, а не сайт", proxy.includes("crate::ytmusic::net_status()"));
  check("Spotify проверяет ключ приложения заранее", src("src-tauri/src/spotify.rs").includes("fn check_client_id("));
  check(
    "встроенный ключ Spotify не принимается — есть подсказка",
    src("src-tauri/src/spotify.rs").includes("Настроить ключ")
  );
  check(
    "адреса сегментов потока остаются относительными",
    src("src-tauri/src/stream.rs").includes('out.push_str("./");')
  );

  check("в режиме слушания есть регулятор громкости", listen.includes('class="vol"'));
  check("в режиме слушания есть кнопка беззвука", listen.includes("player.toggleMute()"));
  check("в режиме слушания есть перемешивание", listen.includes("player.toggleShuffle()"));
  check("в режиме слушания есть повтор", listen.includes("player.cycleRepeat()"));
  check("в режиме слушания есть лайк", listen.includes("player.toggleLike()"));
  check("в режиме слушания есть горячие клавиши", listen.includes("function onKey("));
}

// KURO 1.8: YouTube Music перестал «молчать» на адресах, где сервис закрыт, —
// каталог берётся с обычного YouTube, ссылка на аудио ищется ещё и со страницы
// просмотра, а в настройках появился файл cookies.
{
  const yt = src("src-tauri/src/ytmusic.rs");
  const net = component("NetworkSettings.svelte");
  const netLib = lib("net.svelte.ts");

  check("есть запасной каталог обычного YouTube", yt.includes("fn youtube_search("));
  check("запасной путь включён в поиск", yt.includes("if let Some(tracks) = youtube_search(&query, n)"));
  check("разбираются ответы обычного YouTube", yt.includes("fn to_track_video("));
  check("есть запрос к API обычного YouTube", yt.includes("fn youtube_api("));
  check("запросы идут с cookie согласия", yt.includes('const CONSENT_COOKIE: &str = "SOCS=CAI; CONSENT=YES+cb"'));

  check("ссылка на аудио ищется и со страницы просмотра", yt.includes("fn watch_page_stream("));
  check("ответ плеера вырезается из HTML", yt.includes("fn player_response_from_html("));
  check("зашифрованные ссылки не берутся", yt.includes("fn audio_url_from_player("));

  check("yt-dlp запускается с JS-рантаймом", yt.includes('"--js-runtimes"'));
  check("yt-dlp перебирает клиентов", yt.includes("const YTDLP_CLIENTS"));
  check("в настройках есть поле для cookies", net.includes("Файл cookies для YouTube"));
  check("путь к cookies уходит в ядро", netLib.includes('invoke("yt_cookies_set"'));
  check("ядро умеет принимать файл cookies", yt.includes("pub fn yt_cookies_set("));

  check("проверка отдельно смотрит каталог и воспроизведение", yt.includes("fn playback_available("));
  check("проверка объясняет блокировку Google", yt.includes("требует подтверждение «я не робот» с этого адреса"));

  const sp = src("src-tauri/src/spotify.rs");
  check("отказ ключа Spotify распознаётся точно", sp.includes("fn client_id_rejected_text("));
  check("нет ложного поиска слова «invalid»", !sp.includes('text.to_lowercase().contains("invalid")'));
  check("есть тест на страницу входа", sp.includes("fn login_page_is_not_a_rejection("));
}

// KURO 1.9: аккаунты подключаются как в Яндекс Музыке — окно входа и
// подпись запросов от имени пользователя.
{
  const yt = src("src-tauri/src/ytmusic.rs");
  const services = component("ServicesView.svelte");
  const prov = lib("providers/ytmusic.svelte.ts");

  check("есть вход в аккаунт YouTube Music", yt.includes("pub async fn ytmusic_login("));
  check("окно входа открывается на странице сервиса", yt.includes('WebviewUrl::External(url)'));
  check("cookie сессии читаются из окна", yt.includes(".cookies()"));
  check("чтение cookie идёт из отдельного потока", yt.includes("std::thread::spawn(move ||"));
  check("сессия определяется по LOGIN_INFO", yt.includes('name == "LOGIN_INFO"'));
  check("cookie пишутся в формате для yt-dlp", yt.includes("fn write_cookies_txt("));
  check("файл сессии достаётся из подписи аккаунта", yt.includes('"SID=abc; SSID=def"'));
  check("запросы подписываются как у аккаунта", yt.includes("fn sapisid_auth("));
  check("подпись — SAPISIDHASH", yt.includes('format!("SAPISIDHASH {ts}_{hex}")'));
  check("подпись добавлена к запросам", yt.includes("if let Some(auth) = sapisid_auth()"));
  check("есть список «Мне нравится»", yt.includes("pub async fn ytmusic_liked("));
  check("есть отключение аккаунта", yt.includes("pub fn ytmusic_logout("));
  check("есть диагностика входа", yt.includes("pub async fn ytmusic_login_info("));

  check("в «Сервисах» есть кнопка входа YouTube Music", services.includes("Войти"));
  check("в «Сервисах» видно имя аккаунта", services.includes("ytAccount.account.name"));
  check("провайдер хранит состояние аккаунта", prov.includes("export const ytAccount"));
  check("вход ждёт событие от ядра", prov.includes('listen<YtAccount>("ytmusic-account"'));
}

// KURO 1.10: аккаунт YouTube Music работает как в Яндекс Музыке — «Мне нравится»,
// плейлисты аккаунта и лайк, который уходит в аккаунт.
{
  const yt = src("src-tauri/src/ytmusic.rs");
  const libRs = src("src-tauri/src/lib.rs");
  const services = component("ServicesView.svelte");
  const prov = lib("providers/ytmusic.svelte.ts");
  const libraryView = component("LibraryView.svelte");
  const trackList = component("TrackList.svelte");
  const player = lib("player.svelte.ts");

  check("есть команда «Мне нравится»", yt.includes("pub async fn ytmusic_like("));
  check("лайк уходит в аккаунт", yt.includes('"like/like"') && yt.includes('"like/removallike"'));
  check("есть список плейлистов аккаунта", yt.includes("pub async fn ytmusic_playlists("));
  check("плейлисты разбираются из ответа", yt.includes("fn collect_playlists("));
  check("без аккаунта лайк не отправляется", yt.includes("if session().is_none()"));
  check("команды зарегистрированы", libRs.includes("ytmusic::ytmusic_like") && libRs.includes("ytmusic::ytmusic_playlists"));

  check("провайдер синхронизирует «Мне нравится»", prov.includes("ytmusic_liked"));
  check("провайдер забирает плейлисты аккаунта", prov.includes("ytmusic_playlists"));
  check("провайдер хранит лайки", prov.includes("async setLiked("));
  check("в библиотеке есть вкладка «Мне нравится»", libraryView.includes('source === "ytmusic"'));
  check("в списке треков есть лайк YouTube Music", trackList.includes('t.providerId === "ytmusic"'));
  check("плеер умеет ставить лайк в YouTube Music", player.includes('track.providerId === "ytmusic"'));
  check("в «Сервисах» есть синхронизация", services.includes("Синхронизировать"));

  check("сессия восстанавливается при запуске", yt.includes("pub fn restore_session("));
  check("cookie читаются из файла", yt.includes("fn read_cookies_txt("));
  check("восстановление вызывается при старте", libRs.includes("ytmusic::restore_session("));
  check("фронтенд слушает событие аккаунта", prov.includes('listen<YtAccount>("ytmusic-account"'));
}

// KURO 1.11: аккаунт SoundCloud — вход, «Мне нравится», плейлисты и лайк.
{
  const sc = src("src-tauri/src/soundcloud.rs");
  const libRs = src("src-tauri/src/lib.rs");
  const services = component("ServicesView.svelte");
  const prov = lib("providers/soundcloud.svelte.ts");
  const libraryView = component("LibraryView.svelte");
  const trackList = component("TrackList.svelte");
  const player = lib("player.svelte.ts");

  check("есть вход в аккаунт SoundCloud", sc.includes("pub async fn sc_login("));
  check("адрес авторизации SoundCloud", sc.includes("secure.soundcloud.com/authorize"));
  check("код входа забирается локальным слушателем", sc.includes("TcpListener::bind"));
  check("код читается из адреса перенаправления", sc.includes("fn code_from_request("));
  check("код меняется на токен", sc.includes("fn exchange_code("));
  check("есть список «Мне нравится»", sc.includes("pub async fn sc_liked("));
  check("есть плейлисты аккаунта", sc.includes("pub async fn sc_playlists("));
  check("лайк уходит в аккаунт", sc.includes("pub async fn sc_like("));
  check("есть отключение аккаунта", sc.includes("pub fn sc_logout("));
  check("команды зарегистрированы", libRs.includes("soundcloud::sc_login") && libRs.includes("soundcloud::sc_like"));

  check("провайдер хранит лайки", prov.includes("async setLiked("));
  check("провайдер синхронизирует «Мне нравится»", prov.includes("sc_liked"));
  check("провайдер забирает плейлисты аккаунта", prov.includes("sc_playlists"));
  check("в библиотеке есть вкладка «Мне нравится»", libraryView.includes('source === "soundcloud"'));
  check("в списке треков есть лайк SoundCloud", trackList.includes('t.providerId === "soundcloud"'));
  check("плеер умеет ставить лайк в SoundCloud", player.includes('track.providerId === "soundcloud"'));
  check("в «Сервисах» есть вход SoundCloud", services.includes("connectSoundcloud"));
}

// KURO 1.12: вход в Spotify как у остальных сервисов — код подхватывается сам.
{
  const sp = src("src-tauri/src/spotify.rs");
  const libRs = src("src-tauri/src/lib.rs");
  const services = component("ServicesView.svelte");

  check("слушатель ловит код входа", sp.includes("pub fn start_callback_listener("));
  check("слушатель поднимается при запуске", libRs.includes("spotify::start_callback_listener("));
  check("код читается из локального запроса", sp.includes("fn query_param("));
  check("код проверяется по state", sp.includes("Код входа не подходит этой сессии"));
  check("после сохранения ключа вход начинается сам", services.includes("await connectSpotify();"));
  check("в «Сервисах» есть кнопка входа Spotify", services.includes("connectSpotify"));
  check("вход идёт в обычном браузере", sp.includes("open_url(url, None::<&str>)"));
  check("встроенное окно осталось запасным путём", sp.includes("pub async fn spotify_login_window("));
}

// KURO 1.13–1.14: «Мой эфир» — умная подборка под вкус с выбором
// источников, и честная диагностика входа в Spotify вместо молчаливого 403.
{
  const sp = src("src-tauri/src/spotify.rs");
  const libRs = src("src-tauri/src/lib.rs");
  const services = component("ServicesView.svelte");
  const mixView = component("MixView.svelte");
  const mixLib = lib("mix.ts");
  const mixState = lib("mix.svelte.ts");
  const player = lib("player.svelte.ts");
  const sidebar = component("Sidebar.svelte");
  const app = src("src/App.svelte");
  const view = lib("view.ts");

  // Spotify: диагностика вместо «403 и тишина»
  check("есть команда диагностики входа", sp.includes("pub async fn spotify_diagnose("));
  check("команда зарегистрирована", libRs.includes("spotify::spotify_diagnose"));
  check("распознаётся блокировка адреса", sp.includes("fn blocked_text("));
  check("блокировка объясняется словами про VPN", sp.includes("BLOCKED_ADVICE"));
  check("ошибка обмена кода говорит про VPN", sp.includes("blocked_token_error_mentions_vpn"));
  check("в «Сервисах» есть проверка входа", services.includes("checkSpotify"));
  check("проверка показывает объяснение", services.includes("diag.advice"));

  // «Мой эфир»: экран, кнопка слушать и действия с треками
  check("есть экран «Мой эфир»", existsSync(new URL("../src/components/MixView.svelte", import.meta.url)));
  check("в меню есть пункт «Мой эфир»", sidebar.includes("Мой эфир"));
  check("экран подключён к приложению", app.includes("MixView"));
  check("в типах экранов есть эфир", view.includes('{ kind: "mix" }'));
  check("старый экран волны удалён", !existsSync(new URL("../src/components/WaveView.svelte", import.meta.url)));

  check("есть кнопка «Слушать эфир»", mixView.includes("Слушать эфир"));
  check("эфир ставится в очередь плеера", mixView.includes("player.playList(tracks, 0)"));
  check("эфир можно сохранить в плейлист", mixView.includes("saveToPlaylist"));
  check("эфир можно обновить", mixView.includes("mix.generate(true)"));
  check("в эфире видно профиль вкуса", mixView.includes("profile.artists"));

  // Ядро подбора: чистые функции, которые проверяются тестами
  check("есть ядро подбора", existsSync(new URL("../src/lib/mix.ts", import.meta.url)));
  check("профиль строится из библиотеки, лайков и истории", mixLib.includes("export function buildProfile("));
  check("лайк весит больше библиотеки", mixLib.includes("const W_LIKED = 3"));
  check("недавнее прослушивание весит больше давнего", mixLib.includes("const W_RECENT = 2.4"));
  check("кандидаты оцениваются по опорам", mixLib.includes("export function scoreCandidate("));
  check("исполнитель ограничен в подборке", mixLib.includes("maxPerArtist"));
  check("треки из библиотеки не повторяются", mixLib.includes("export function knownKeys("));
  check("недавно услышанное не предлагается", mixLib.includes("export function recentKeys("));
  check("исполнители сравниваются мягко", mixLib.includes("export function artistMatches("));
  check("опоры подбора строятся по режиму", mixLib.includes("export function planSeeds("));
  check("исполнители чередуются", mixLib.includes("export function interleave("));
  check("профиль помнит, кто звучит сейчас", mixLib.includes("recent: ScoredArtist[]"));
  check("знакомое отсекается по песне", mixLib.includes("export function selectMix("));
  check("есть ключ песни", mixLib.includes("export function songKey("));
  check("библиотека и лайки не считаются дважды", mixLib.includes("likedSongs"));

  // Сбор кандидатов и история
  check("история прослушиваний сохраняется", mixState.includes("mix.history.v1"));
  check("старая история волны переносится", mixState.includes("wave.history.v1"));
  check("плеер пишет историю при старте трека", player.includes("mix.record(this.current)"));
  check("в профиль входит вся библиотека", mixState.includes("library.tracks"));
  check("в профиль входят лайки всех сервисов", mixState.includes("this.likedTracks()"));
  check("кандидаты ищутся по любимым исполнителям", mixState.includes("searchYtMusic(text, PER_QUERY)"));
  check("в подборке не больше одного трека от исполнителя", mixState.includes("maxPerArtist: opts.flat ? 99 : 1"));
  check("отсев знакомого применяется при сборе", mixState.includes("selectMix(found"));
  check("похожие ищутся у многих исполнителей", mixState.includes("sources.slice(0, 12)"));

  // Выбор сервисов-источников и режимы подбора
  check("есть переключатели источников", mixView.includes("MIX_SOURCES"));
  check("источники описаны в ядре", mixLib.includes("export const MIX_SOURCES"));
  check("источник можно включить и выключить", mixState.includes("toggleSource"));
  check("выбор источников сохраняется", mixState.includes("mix.sources.v1"));
  check("в подборке видно доступность сервиса", mixState.includes("availableSources()"));
  check("есть режимы подбора", mixLib.includes("export const MIX_MODES"));
  check("режим выбирается", mixState.includes("setMode"));
  check("список треков ждёт запуска", mixView.includes("mix.started"));
  check("есть кнопка запуска эфира", mixView.includes("Запустить эфир"));

  // Похожие исполнители и рекомендации сервиса
  check("ищутся похожие исполнители", mixState.includes("similarArtists"));
  check("Яндекс отдаёт похожих", mixState.includes("artistPage"));
  check("Spotify отдаёт похожих", sp.includes("pub async fn spotify_similar("));
  check("Spotify отдаёт рекомендации", sp.includes("pub async fn spotify_recommend("));
  check("команды Spotify зарегистрированы", libRs.includes("spotify::spotify_similar") && libRs.includes("spotify::spotify_recommend"));
  check("похожие исполнители доступны в провайдере", lib("providers/spotify.svelte.ts").includes("similarSpotifyArtists"));
  check("рекомендации доступны в провайдере", lib("providers/spotify.svelte.ts").includes("recommendSpotify"));

  // Действия с треками подборки
  check("у трека видно причину подбора", component("TrackList.svelte").includes("reasons"));
  check("Spotify-треки можно лайкать", player.includes("spotify.setLiked"));
  check("лайк Spotify доступен в списке", component("TrackList.svelte").includes("spotify.isConnected()"));
}

// KURO 1.15: мультивыбор треков и удаление из общей библиотеки.
{
  const trackList = component("TrackList.svelte");
  const library = lib("library.svelte.ts");
  const player = lib("player.svelte.ts");
  const libraryView = component("LibraryView.svelte");

  // Мультивыбор
  check("в списке есть выбор треков", trackList.includes("toggleSelect"));
  check("есть выбор всех треков", trackList.includes("toggleAll"));
  check("выбранные треки собираются", trackList.includes("let picked = $derived"));
  check("есть панель массовых действий", trackList.includes('class="bulk"'));
  check("массово можно играть", trackList.includes("playPicked"));
  check("массово можно положить в плейлист", trackList.includes("addPickedTo"));
  check("массово можно отметить как нравится", trackList.includes("likePicked"));
  check("массово можно сохранить для офлайна", trackList.includes("cachePicked"));
  check("массово можно убрать из плейлиста", trackList.includes("removePickedFromPlaylist"));

  // Выделение перетаскиванием: галочек у треков нет, ряд выделяется мышью.
  check("нет кнопки-галочки у трека", !trackList.includes("class=\"check\""));
  check("нет колонки с галочками", !trackList.includes(".pick {"));
  check("строка знает свой номер", trackList.includes("data-i={i}"));
  check("есть начало выделения мышью", trackList.includes("onpointerdown={onListPointerDown}"));
  check("есть продолжение выделения мышью", trackList.includes("onpointermove={onListPointerMove}"));
  check("есть конец выделения мышью", trackList.includes("onpointerup={onListPointerUp}"));
  check("выделяется непрерывный ряд", trackList.includes("function applyRange("));
  check("у края списка идёт автопрокрутка", trackList.includes("trackAutoScroll"));
  check("Ctrl+клик выделяет один трек", trackList.includes("e.ctrlKey || e.metaKey"));
  check("Shift+клик тянет ряд от опоры", trackList.includes("e.shiftKey && anchor != null"));
  check("клик после перетаскивания заглушается", trackList.includes("suppressClick"));
  check("выделение начинается не только с кнопок", trackList.includes("btn.matches(\".play, .icon-btn\")"));
  check("указатель захватывается только при перетаскивании", trackList.includes("if (!dragging) {"));
  check("с кнопок действий выделение не начинается", trackList.includes(".play, .icon-btn"));

  // Удаление из библиотеки
  check("есть удаление треков из библиотеки", library.includes("removeTracks("));
  check("удалённое сохраняется", library.includes("library.removed"));
  check("удалённое не возвращается при синхронизации", library.includes("removedSet.has"));
  check("удалённый трек больше не находится", library.includes("if (this.removedSet.has(k)) return undefined"));
  check("в меню трека есть удаление", trackList.includes("Убрать из библиотеки"));
  check("кнопки возврата в библиотеке нет", !libraryView.includes("restoreRemoved"));
  check("в библиотеке нет кнопки «Вернуть»", !libraryView.includes("Вернуть"));
  check("в библиотеке нет плашки об удалённых", !libraryView.includes("Убрано из библиотеки"));

  // Эфирные треки: обложка и длительность не должны теряться
  check("эфирный трек сохраняет длительность", lib("mix.svelte.ts").includes("duration: t.duration"));
  check("эфирный трек сохраняет обложку", lib("mix.svelte.ts").includes("cover: t.cover"));
  check("длительность приводится к числу", lib("mix.ts").includes("duration: track.duration ?? 0"));

  // Подбор похожих
  check("есть кнопка подбора похожих", trackList.includes("Подобрать похожие"));
  check("есть выбор: эфир из похожих", trackList.includes("Подобрать эфир из похожих"));
  check("есть выбор: показать похожие треки", trackList.includes("Показать похожие треки"));
  check("ядро умеет собрать эфир из похожих", lib("mix.svelte.ts").includes("generateSimilarTo"));
  check("ядро ищет похожих по имени", lib("mix.svelte.ts").includes("similarToNames"));
  check("полный список похожих отличается от подборки", lib("mix.svelte.ts").includes("opts.flat ? 150 : MIX_SIZE"));
  check("полный список не режется до сорока", lib("mix.svelte.ts").includes("interleave(chosen, opts.flat ? 150 : MIX_SIZE)"));

  // Скрытие треков из подборки
  check("есть скрытие треков из подборки", trackList.includes("hidePicked"));
  check("скрытые сохраняются", lib("mix.svelte.ts").includes("mix.hidden.v1"));
  check("скрытые можно вернуть", lib("mix.svelte.ts").includes("unhideAll"));

  // Лайк без переключения — нужно для массовых действий
  check("есть установка лайка без переключения", player.includes("async setLike("));
}

// Режим редактирования интерфейса: панели таскаются между зонами, как в OBS
{
  const app = src("src/App.svelte");
  const layout = lib("layout.svelte.ts");
  const dock = component("DockZone.svelte");
  const splitter = component("Splitter.svelte");
  const editBar = component("LayoutEditBar.svelte");
  const layoutSettings = component("LayoutSettings.svelte");

  check("есть модель раскладки", layout.includes("export const layout"));
  check("раскладка хранится отдельно от настроек", layout.includes("layout.v1"));
  check("есть зоны доков", layout.includes("export type ZoneId"));
  check("панель можно перенести в другую зону", layout.includes("export function movePanel"));
  check("панель можно спрятать", layout.includes("export function setVisible"));
  check("раскладку можно сбросить", layout.includes("export function resetLayout"));
  check("размеры зон ограничены", layout.includes("export const LIMITS"));
  check("режим редактирования включается и выключается", layout.includes("export function setEditing"));
  check("в окне три зоны", (app.match(/DockZone zone=/g) ?? []).length === 3);
  check("режим редактирования включается с клавиатуры", app.includes('e.ctrlKey && e.code === "KeyE"'));
  check("из режима редактирования можно выйти по Escape", app.includes('case "Escape"'));
  check("в зоне есть ручка перетаскивания", dock.includes("onpointerdown"));
  check("зона под курсором определяется", dock.includes("function zoneAt"));
  check("панель переносится в выбранную зону", dock.includes("movePanel(drag.id"));
  check("у зон есть сплиттеры размера", splitter.includes("setZoneSize"));
  check("в режиме редактирования есть панель управления", editBar.includes("Сбросить раскладку"));
  check("в настройках есть раздел «Интерфейс»", component("SettingsView.svelte").includes("LayoutSettings"));
  check("в настройках можно включить режим редактирования", layoutSettings.includes("setEditing"));
  check("в настройках видно размеры зон", layoutSettings.includes("layout.leftWidth"));
  check("старая настройка открытой панели убрана", !lib("settings.svelte.ts").includes('panel: "none"'));
}

if (failed) {
  console.error(`\nПровалено проверок: ${failed}`);
  process.exit(1);
}
console.log("\nВсе проверки пройдены");
