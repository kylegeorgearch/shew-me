mod commands;
mod previews;
#[cfg(test)]
mod types;

use std::sync::Mutex;

use commands::ThumbnailStore;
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
            let path = app
                .path()
                .app_local_data_dir()
                .ok()
                .filter(|folder| std::fs::create_dir_all(folder).is_ok())
                .map(|folder| folder.join("cache.db"));
            let cache = path.as_deref().map_or_else(Cache::in_memory, Cache::open);
            // The interface trims this, as it knows the settings.
            app.manage(ThumbnailStore {
                path,
                job: Mutex::default(),
            });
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
            commands::count_designs,
            commands::stop_counting,
            commands::create_folder,
            commands::delete,
            commands::find_elsewhere,
            commands::is_there,
            commands::open_file,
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
            commands::zip_extras,
            commands::undo_zip_extras,
            commands::progress,
            commands::cancel,
            commands::stop_and_close,
            commands::undo_move,
            commands::trim_thumbnails,
            commands::thumbnail_space,
            commands::viewed,
        ])
        .run(tauri::generate_context!())
        .expect("could not start Shew Me");
}
