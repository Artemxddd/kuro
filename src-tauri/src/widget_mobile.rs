//! Виджет на телефоне: отдельное окно поверх всех программ есть только на компьютере.
//!
//! Здесь живут те же команды с теми же именами, но они ничего не делают:
//! мобильное приложение их не вызывает, а общий список команд ядра остаётся
//! одинаковым для обеих платформ.

use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

/// Настройки виджета — те же поля, что и на компьютере
#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase", default)]
pub struct WidgetConfig {
    pub corner: String,
    pub margin: f64,
    pub width: f64,
    pub height: f64,
    pub hover: String,
    pub hover_delay: u64,
    pub tray_hover: bool,
    pub tray_click: String,
    pub enabled: bool,
    pub hover_only_when_playing: bool,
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
pub struct WidgetState {
    pub config: Mutex<WidgetConfig>,
}

/// Состояние виджета — для проверок и диагностики
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct WidgetProbe {
    pub playing: bool,
    pub app_open: bool,
    pub visible: bool,
    pub hover_allowed: bool,
}

#[tauri::command]
pub fn apply_widget_config(app: AppHandle, config: WidgetConfig) {
    *app.state::<WidgetState>().config.lock().unwrap() = config;
}

#[tauri::command]
pub fn show_widget(_app: AppHandle) {}

#[tauri::command]
pub fn hide_widget(_app: AppHandle) {}

#[tauri::command]
pub fn toggle_widget(_app: AppHandle) {}

#[tauri::command]
pub fn disable_widget(_app: AppHandle) {}

#[tauri::command]
pub fn set_widget_pinned(_app: AppHandle, _pinned: bool) {}

#[tauri::command]
pub fn widget_probe(_app: AppHandle, _hover: Option<bool>) -> WidgetProbe {
    WidgetProbe {
        playing: false,
        app_open: true,
        visible: false,
        hover_allowed: false,
    }
}

#[tauri::command]
pub fn set_player_playing(_app: AppHandle, _playing: bool) {}
