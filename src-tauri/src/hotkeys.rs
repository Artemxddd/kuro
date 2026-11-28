//! Глобальные горячие клавиши: работают, даже когда окно плеера не в фокусе.

use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Shortcut, ShortcutState};

/// id сочетания → действие ("toggle-widget", "play-pause", "next", ...)
pub struct HotkeyState(pub Mutex<HashMap<u32, String>>);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HotkeyConfig {
    /// действие → сочетание, например "toggle-widget" → "ctrl+alt+m"
    pub bindings: HashMap<String, String>,
    /// Перехватывать медиаклавиши клавиатуры (Play/Pause, Next, Prev)
    pub media_keys: bool,
}

/// Вызывается плагином при каждом нажатии зарегистрированного сочетания.
pub fn on_shortcut(app: &AppHandle, shortcut: &Shortcut, state: ShortcutState) {
    if state != ShortcutState::Pressed {
        return;
    }
    let action = app
        .state::<HotkeyState>()
        .0
        .lock()
        .unwrap()
        .get(&shortcut.id())
        .cloned();
    let Some(action) = action else { return };

    if action == "toggle-widget" {
        crate::widget::toggle(app);
    } else {
        // Остальные действия выполняет плеер в основном окне
        let _ = app.emit_to("main", "hotkey", action);
    }
}

/// Перерегистрирует все сочетания. Возвращает список ошибок
/// (например, сочетание уже занято другой программой).
#[tauri::command]
pub fn apply_hotkeys(app: AppHandle, config: HotkeyConfig) -> Vec<String> {
    let gs = app.global_shortcut();
    let _ = gs.unregister_all();

    let mut map = HashMap::new();
    let mut errors = Vec::new();
    let mut pairs: Vec<(Shortcut, String)> = Vec::new();

    for (action, accel) in &config.bindings {
        let accel = accel.trim();
        if accel.is_empty() {
            continue;
        }
        match accel.parse::<Shortcut>() {
            Ok(sc) => pairs.push((sc, action.clone())),
            Err(e) => errors.push(format!("{accel}: не удалось разобрать ({e})")),
        }
    }
    if config.media_keys {
        pairs.push((
            Shortcut::new(None, Code::MediaPlayPause),
            "play-pause".into(),
        ));
        pairs.push((Shortcut::new(None, Code::MediaTrackNext), "next".into()));
        pairs.push((Shortcut::new(None, Code::MediaTrackPrevious), "prev".into()));
    }

    for (sc, action) in pairs {
        match gs.register(sc) {
            Ok(_) => {
                map.insert(sc.id(), action);
            }
            Err(e) => errors.push(format!("{sc}: {e}")),
        }
    }

    *app.state::<HotkeyState>().0.lock().unwrap() = map;
    errors
}
