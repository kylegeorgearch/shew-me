mod commands;
mod previews;

use shew_library::{Cache, Library};
use tauri::{Manager, WebviewWindowBuilder};

pub fn run() {
    tauri::Builder::default()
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
            // Only now, because the window asks for the library straight away.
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
            commands::subfolders,
            commands::without_subfolders,
            commands::transfer,
            commands::undo_copy,
            commands::progress,
            commands::cancel,
            commands::undo_move,
        ])
        .run(tauri::generate_context!())
        .expect("could not start Shew Me");
}
