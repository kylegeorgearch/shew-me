mod commands;

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            commands::open_folder,
            commands::places,
            commands::subfolders,
        ])
        .run(tauri::generate_context!())
        .expect("could not start Shew Me");
}
