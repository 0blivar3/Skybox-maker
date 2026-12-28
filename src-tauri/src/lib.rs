mod commands;
mod error;
mod projection;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .invoke_handler(tauri::generate_handler![
            commands::inspect_image,
            commands::create_project,
            commands::read_project,
            commands::save_project,
            commands::convert_equirectangular_to_cubemap
        ])
        .run(tauri::generate_context!())
        .expect("error while running Skybox Studio");
}