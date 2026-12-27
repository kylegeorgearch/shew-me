mod commands;
mod previews;
#[cfg(test)]
mod types;

use shew_library::{Cache, Library, PlaceFinder};
use tauri::{Emitter, Manager, WebviewWindowBuilder, WindowEvent};

pub fn run() {
    tauri::Builder::default()
        // Opening the app again shows the window that's already open. A second
        // one could clear up copies that the first is still making.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event
                && window.state::<Library>().is_busy()
                // If it can't ask, just close.
                && window.emit(commands::CLOSE_BLOCKED, ()).is_ok()
            {
                api.prevent_close();
            }
        })
        .setup(|app| {
            let cache = app
                .path()
                .app_local_data_dir()
                .and_then(|folder| {
                    std::fs::create_dir_all(&folder)?;
                    let path = folder.join("cache.db");
                    let cache = Cache::open(&path);
                    std::thread::spawn(move || {
                        // Let the first folder appear before using the disk.
                        std::thread::sleep(std::time::Duration::from_secs(10));
                        Cache::tidy(&path);
                    });
                    Ok(cache)
                })
                .unwrap_or_else(|_| Cache::in_memory());
            app.manage(Library::new(cache));
            app.manage(PlaceFinder::default());
            // Only now, because the window asks for these straight away.
            for window in &app.config().app.windows {
                WebviewWindowBuilder::from_config(app, window)?.build()?;
            }
            Ok(())
        })
        .register_asynchronous_uri_scheme_protocol(previews::SCHEME, previews::respond)
        .invoke_handler(tauri::generate_handler![
            commands::create_folder,
            commands::delete,
            commands::find_elsewhere,
            commands::is_there,
            commands::open_design,
            commands::open_folder,
            commands::places,
            commands::prioritise,
            commands::rename,
            commands::search,
            commands::stop_search,
            commands::find_duplicates,
            commands::which_exist,
            commands::find_clutter,
            commands::clutter_files,
            commands::clean_up,
            commands::subfolders,
            commands::without_subfolders,
            commands::transfer,
            commands::undo_copy,
            commands::undo_new,
            commands::extract,
            commands::check_name,
            commands::convert,
            commands::undo_conversion,
            commands::progress,
            commands::cancel,
            commands::stop_and_close,
            commands::undo_move,
        ])
        .run(tauri::generate_context!())
        .expect("could not start Shew Me");
}
