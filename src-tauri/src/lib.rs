mod commands;
mod engine;
mod models;
mod process;
mod state;
mod utils;

use commands::download::{cancel_task, enqueue_download, toggle_pause_task};
use commands::inspect::{download_thumbnail_only, inspect_url};
use commands::system::{
    get_engine_report, open_folder_in_explorer, put_system_to_sleep, set_max_concurrent,
    update_ytdlp_binary,
};
use state::QueueState;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(QueueState::new())
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let show_item = MenuItem::with_id(app, "show", "Afficher Stellify", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("Stellify")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        if let Some(win) = tray.app_handle().get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }

            let _ = tray_builder.build(app);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            inspect_url,
            download_thumbnail_only,
            enqueue_download,
            toggle_pause_task,
            cancel_task,
            set_max_concurrent,
            open_folder_in_explorer,
            update_ytdlp_binary,
            get_engine_report,
            put_system_to_sleep
        ])
        .run(tauri::generate_context!())
        .expect("Erreur lors du lancement de Stellify");
}
