// Мобильная версия KURO: точка входа для Android и iOS.
//
// Ядро — то же, что и у версии для компьютера (kuro_lib). Здесь только
// своя конфигурация приложения: свой идентификатор, своя иконка,
// полноэкранный режим и безопасные зоны телефона.

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    kuro_lib::configure(tauri::Builder::default())
        .run(tauri::generate_context!())
        .expect("ошибка при запуске приложения");
}
