//! Мини-виджет: размер, положение, показ/скрытие и появление при наведении курсора.

use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewWindow};

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct WidgetConfig {
    /// top-left | top-center | top-right | bottom-left | bottom-center | bottom-right | free
    pub corner: String,
    /// Отступ от края экрана в логических пикселях
    pub margin: f64,
    pub width: f64,
    pub height: f64,
    /// Появление при наведении: off | spot (место виджета) | corner (угол или край экрана)
    pub hover: String,
    /// Сколько держать курсор, прежде чем виджет появится (мс)
    pub hover_delay: u64,
    /// Показывать виджет при наведении на значок в трее
    pub tray_hover: bool,
    /// Что делает клик по значку в трее: main | widget
    pub tray_click: String,
    /// Виджет включён. Выключенный не появляется сам (наведение, трей, смена трека)
    pub enabled: bool,
    /// Показывать виджет при наведении только когда музыка играет
    pub hover_only_when_playing: bool,
    /// Не показывать виджет по наведению, пока открыто основное окно приложения
    pub hide_when_app_open: bool,
}

impl Default for WidgetConfig {
    fn default() -> Self {
        Self {
            corner: "bottom-right".into(),
            margin: 16.0,
            width: 380.0,
            height: 124.0,
            hover: "spot".into(),
            hover_delay: 450,
            tray_hover: true,
            tray_click: "main".into(),
            enabled: true,
            hover_only_when_playing: true,
            hide_when_app_open: true,
        }
    }
}

#[derive(Default)]
struct Runtime {
    /// Виджет показан наведением: прячется, когда курсор уходит
    hover_shown: bool,
    /// Закреплён пользователем: не прячется сам
    pinned: bool,
    /// Сейчас что-то играет (сообщает основное окно)
    playing: bool,
}

#[derive(Default)]
pub struct WidgetState {
    pub config: Mutex<WidgetConfig>,
    runtime: Mutex<Runtime>,
}

#[derive(Clone, Copy)]
struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

impl Rect {
    fn contains(&self, p: PhysicalPosition<f64>) -> bool {
        p.x >= self.x && p.x <= self.x + self.w && p.y >= self.y && p.y <= self.y + self.h
    }
    fn grow(&self, d: f64) -> Rect {
        Rect {
            x: self.x - d,
            y: self.y - d,
            w: self.w + 2.0 * d,
            h: self.h + 2.0 * d,
        }
    }
}

#[derive(Serialize, Clone)]
struct Shown {
    reason: &'static str,
}

fn widget(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window("widget")
}

fn config(app: &AppHandle) -> WidgetConfig {
    app.state::<WidgetState>().config.lock().unwrap().clone()
}

fn monitor(w: &WebviewWindow) -> Option<tauri::Monitor> {
    w.current_monitor()
        .ok()
        .flatten()
        .or_else(|| w.primary_monitor().ok().flatten())
}

/// Где должен стоять виджет (в физических пикселях экрана)
fn target_rect(w: &WebviewWindow, cfg: &WidgetConfig) -> Option<Rect> {
    let m = monitor(w)?;
    let scale = m.scale_factor();
    let ww = cfg.width * scale;
    let wh = cfg.height * scale;
    if cfg.corner == "free" {
        let p = w.outer_position().ok()?;
        return Some(Rect {
            x: p.x as f64,
            y: p.y as f64,
            w: ww,
            h: wh,
        });
    }
    let area = m.work_area();
    let (ax, ay) = (area.position.x as f64, area.position.y as f64);
    let (aw, ah) = (area.size.width as f64, area.size.height as f64);
    let mg = cfg.margin * scale;
    let (x, y) = match cfg.corner.as_str() {
        "top-left" => (ax + mg, ay + mg),
        "top-right" => (ax + aw - ww - mg, ay + mg),
        "bottom-left" => (ax + mg, ay + ah - wh - mg),
        "top-center" => (ax + (aw - ww) / 2.0, ay + mg),
        "bottom-center" => (ax + (aw - ww) / 2.0, ay + ah - wh - mg),
        _ => (ax + aw - ww - mg, ay + ah - wh - mg),
    };
    Some(Rect {
        x: x.round(),
        y: y.round(),
        w: ww,
        h: wh,
    })
}

/// Зона, наведение на которую показывает спрятанный виджет
fn trigger_zone(w: &WebviewWindow, cfg: &WidgetConfig) -> Option<Rect> {
    match cfg.hover.as_str() {
        "spot" => target_rect(w, cfg),
        "corner" => {
            let m = monitor(w)?;
            let (mx, my) = (m.position().x as f64, m.position().y as f64);
            let (mw, mh) = (m.size().width as f64, m.size().height as f64);
            let s = 6.0 * m.scale_factor(); // толщина «горячей» полосы
            let strip = 160.0 * m.scale_factor();
            Some(match cfg.corner.as_str() {
                "top-left" => Rect {
                    x: mx,
                    y: my,
                    w: s,
                    h: s,
                },
                "top-right" => Rect {
                    x: mx + mw - s,
                    y: my,
                    w: s,
                    h: s,
                },
                "bottom-left" => Rect {
                    x: mx,
                    y: my + mh - s,
                    w: s,
                    h: s,
                },
                "top-center" => Rect {
                    x: mx + (mw - strip) / 2.0,
                    y: my,
                    w: strip,
                    h: s,
                },
                "bottom-center" => Rect {
                    x: mx + (mw - strip) / 2.0,
                    y: my + mh - s,
                    w: strip,
                    h: s,
                },
                // Правый нижний угол занят кнопкой «Свернуть всё», поэтому полоса у правого края над панелью задач
                _ => {
                    let a = m.work_area();
                    let bottom = (a.position.y as f64) + (a.size.height as f64);
                    Rect {
                        x: mx + mw - s,
                        y: bottom - strip,
                        w: s,
                        h: strip,
                    }
                }
            })
        }
        _ => None,
    }
}

fn place(w: &WebviewWindow, cfg: &WidgetConfig) {
    let _ = w.set_size(LogicalSize::new(cfg.width, cfg.height));
    if cfg.corner == "free" {
        return;
    }
    if let Some(r) = target_rect(w, cfg) {
        let _ = w.set_position(PhysicalPosition::new(r.x as i32, r.y as i32));
    }
}

fn show_with(app: &AppHandle, reason: &'static str) {
    let cfg = config(app);
    if !cfg.enabled {
        return;
    }
    // Виджет по наведению не вылезает, когда музыка на паузе или когда открыто окно приложения
    if reason == "hover" && !hover_allowed(&cfg, is_playing(app), app_open(app)) {
        return;
    }
    if let Some(w) = widget(app) {
        place(&w, &cfg);
        let _ = w.show();
        let _ = w.set_always_on_top(true);
        app.state::<WidgetState>()
            .runtime
            .lock()
            .unwrap()
            .hover_shown = reason == "hover";
        let _ = app.emit_to("widget", "widget-shown", Shown { reason });
    }
}

/// Сейчас что-то играет — сообщает основное окно
fn is_playing(app: &AppHandle) -> bool {
    app.state::<WidgetState>().runtime.lock().unwrap().playing
}

/// Открыто ли основное окно приложения: пока пользователь в нём, виджет вылезать не должен
fn app_open(app: &AppHandle) -> bool {
    app.get_webview_window("main")
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false)
}

/// Правило: показывать ли виджет при наведении
///
/// Отдельная функция, чтобы правило можно было проверить в тестах:
/// на паузе не показываем, в открытом приложении тоже не показываем.
fn hover_allowed(cfg: &WidgetConfig, playing: bool, app_is_open: bool) -> bool {
    if !cfg.enabled {
        return false;
    }
    if cfg.hover_only_when_playing && !playing {
        return false;
    }
    if cfg.hide_when_app_open && app_is_open {
        return false;
    }
    true
}

/// Основное окно сообщает, играет ли музыка
#[tauri::command]
pub fn set_player_playing(app: AppHandle, playing: bool) {
    let state = app.state::<WidgetState>();
    let mut rt = state.runtime.lock().unwrap();
    rt.playing = playing;
}

pub fn show(app: &AppHandle) {
    show_with(app, "manual");
}

pub fn hide(app: &AppHandle) {
    if let Some(w) = widget(app) {
        let _ = w.hide();
    }
    app.state::<WidgetState>()
        .runtime
        .lock()
        .unwrap()
        .hover_shown = false;
}

/// Явная просьба показать виджет (кнопка, трей, горячая клавиша): выключенный виджет снова включается
pub fn toggle(app: &AppHandle) {
    let enabled = config(app).enabled;
    if !enabled {
        set_enabled(app, true);
        show(app);
        return;
    }
    if let Some(w) = widget(app) {
        if w.is_visible().unwrap_or(false) {
            hide(app);
        } else {
            show(app);
        }
    }
}

pub fn tray_hover(app: &AppHandle) {
    if !config(app).tray_hover {
        return;
    }
    if let Some(w) = widget(app) {
        if !w.is_visible().unwrap_or(false) {
            show_with(app, "tray");
        }
    }
}

/// Клик по значку в трее: true, если клик обработан виджетом
pub fn tray_click(app: &AppHandle) -> bool {
    if config(app).tray_click == "widget" {
        toggle(app);
        true
    } else {
        false
    }
}

/// Фоновый поток: следит за курсором и показывает/прячет виджет при наведении.
/// Опрос раз в 90 мс почти не нагружает процессор.
pub fn start_hover_watch(app: AppHandle) {
    std::thread::spawn(move || {
        let mut inside_since: Option<Instant> = None;
        let mut outside_since: Option<Instant> = None;
        loop {
            std::thread::sleep(Duration::from_millis(90));
            let cfg = config(&app);
            if !cfg.enabled {
                inside_since = None;
                continue;
            }
            let Some(w) = widget(&app) else { continue };
            let Ok(cursor) = app.cursor_position() else {
                continue;
            };
            let visible = w.is_visible().unwrap_or(false);

            if !visible {
                outside_since = None;
                let hit = trigger_zone(&w, &cfg)
                    .map(|z| z.contains(cursor))
                    .unwrap_or(false);
                if !hit {
                    inside_since = None;
                    continue;
                }
                let since = *inside_since.get_or_insert_with(Instant::now);
                if since.elapsed() >= Duration::from_millis(cfg.hover_delay) {
                    inside_since = None;
                    show_with(&app, "hover");
                }
                continue;
            }

            inside_since = None;
            let (hover_shown, pinned) = {
                let state = app.state::<WidgetState>();
                let rt = state.runtime.lock().unwrap();
                (rt.hover_shown, rt.pinned)
            };
            // Пользователь открыл основное окно — виджет, выехавший по наведению, убираем
            if hover_shown && !pinned && cfg.hide_when_app_open && app_open(&app) {
                let _ = app.emit_to("widget", "widget-hiding", ());
                std::thread::sleep(Duration::from_millis(160));
                hide(&app);
                continue;
            }
            if !hover_shown || pinned {
                outside_since = None;
                continue;
            }
            let scale = w.scale_factor().unwrap_or(1.0);
            let (Ok(p), Ok(s)) = (w.outer_position(), w.outer_size()) else {
                continue;
            };
            let area = Rect {
                x: p.x as f64,
                y: p.y as f64,
                w: s.width as f64,
                h: s.height as f64,
            }
            .grow(24.0 * scale);
            if area.contains(cursor) {
                outside_since = None;
            } else if outside_since.get_or_insert_with(Instant::now).elapsed()
                >= Duration::from_millis(700)
            {
                outside_since = None;
                let _ = app.emit_to("widget", "widget-hiding", ());
                std::thread::sleep(Duration::from_millis(160)); // даём виджету доиграть анимацию
                hide(&app);
            }
        }
    });
}

#[tauri::command]
pub fn apply_widget_config(app: AppHandle, config: WidgetConfig) {
    *app.state::<WidgetState>().config.lock().unwrap() = config.clone();
    if !config.enabled {
        hide(&app);
        return;
    }
    if let Some(w) = widget(&app) {
        if w.is_visible().unwrap_or(false) {
            place(&w, &config);
        } else {
            let _ = w.set_size(LogicalSize::new(config.width, config.height));
        }
    }
}

#[tauri::command]
pub fn show_widget(app: AppHandle) {
    show(&app);
}

#[tauri::command]
pub fn hide_widget(app: AppHandle) {
    hide(&app);
}

#[tauri::command]
pub fn toggle_widget(app: AppHandle) {
    toggle(&app);
}

fn set_enabled(app: &AppHandle, on: bool) {
    app.state::<WidgetState>().config.lock().unwrap().enabled = on;
    if !on {
        hide(app);
    }
    // Основное окно запоминает выбор в настройках
    let _ = app.emit_to("main", "widget-enabled", on);
}

/// Кнопка «Больше не показывать» на самом виджете
#[tauri::command]
pub fn disable_widget(app: AppHandle) {
    set_enabled(&app, false);
}

#[tauri::command]
pub fn set_widget_pinned(app: AppHandle, pinned: bool) {
    app.state::<WidgetState>().runtime.lock().unwrap().pinned = pinned;
}

/// Состояние виджета — для проверок и диагностики
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct WidgetProbe {
    /// Сейчас что-то играет
    pub playing: bool,
    /// Основное окно приложения открыто
    pub app_open: bool,
    /// Виджет виден на экране
    pub visible: bool,
    /// Правило разрешает показать виджет при наведении
    pub hover_allowed: bool,
}

/// Проверка поведения виджета: можно ли показать его при наведении прямо сейчас
///
/// Если передан `hover`, виджет попробует показаться так же, как при наведении.
#[tauri::command]
pub fn widget_probe(app: AppHandle, hover: Option<bool>) -> WidgetProbe {
    if hover.unwrap_or(false) {
        show_with(&app, "hover");
    }
    let cfg = config(&app);
    let playing = is_playing(&app);
    let open = app_open(&app);
    let visible = widget(&app)
        .map(|w| w.is_visible().unwrap_or(false))
        .unwrap_or(false);
    WidgetProbe {
        playing,
        app_open: open,
        visible,
        hover_allowed: hover_allowed(&cfg, playing, open),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> WidgetConfig {
        WidgetConfig::default()
    }

    #[test]
    fn на_паузе_виджет_не_вылезает() {
        assert!(!hover_allowed(&cfg(), false, false));
    }

    #[test]
    fn в_приложении_виджет_не_вылезает() {
        // музыка играет, но окно приложения открыто
        assert!(!hover_allowed(&cfg(), true, true));
    }

    #[test]
    fn когда_приложение_свернуто_виджет_вылезает() {
        assert!(hover_allowed(&cfg(), true, false));
    }

    #[test]
    fn выключенный_виджет_не_вылезает() {
        let mut c = cfg();
        c.enabled = false;
        assert!(!hover_allowed(&c, true, false));
    }

    #[test]
    fn без_ограничения_на_паузу_виджет_вылезает() {
        let mut c = cfg();
        c.hover_only_when_playing = false;
        assert!(hover_allowed(&c, false, false));
    }

    #[test]
    fn без_ограничения_на_приложение_виджет_вылезает() {
        let mut c = cfg();
        c.hide_when_app_open = false;
        assert!(hover_allowed(&c, true, true));
    }
}
