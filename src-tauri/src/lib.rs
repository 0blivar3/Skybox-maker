mod commands;
mod error;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::inspect_image,
            commands::create_project,
            commands::read_project
        ])
        .run(tauri::generate_context!())
        .expect("error while running Skybox Studio");
}