//! Глобальные горячие клавиши на телефоне: работают только в приложении, поэтому
//! системные сочетания не регистрируются.
//!
//! Команда остаётся той же, чтобы список команд ядра совпадал на всех платформах.

use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::AppHandle;

/// id сценария в действии ("toggle-widget", "play-pause", "next", ...)
pub struct HotkeyState(pub Mutex<HashMap<u32, String>>);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HotkeyConfig {
    /// действия с сочетаниями, например "toggle-widget" → "ctrl+alt+m"
    pub bindings: HashMap<String, String>,
    /// обрабатывать медиаклавиши клавиатуры (Play/Pause, Next, Prev)
    pub media_keys: bool,
}

/// Регистрирует сочетания. На телефоне системных горячих клавиш нет —
/// команда ничего не делает и не сообщает об ошибках.
#[tauri::command]
pub fn apply_hotkeys(_app: AppHandle, _config: HotkeyConfig) -> Vec<String> {
    Vec::new()
}
