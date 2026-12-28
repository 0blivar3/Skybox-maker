mod commands;
mod error;
mod projection;
mod smart_correction;
mod validator;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::inspect_image,
            commands::read_image_preview,
            commands::create_project,
            commands::read_project,
            commands::save_project,
            commands::convert_equirectangular_to_cubemap,
            commands::export_cubemap,
            commands::export_equirectangular,
            commands::smart_correct_cubemap,
            commands::smart_correct_panorama,
            commands::validate_skybox
        ])
        .run(tauri::generate_context!())
        .expect("error while running Skybox Studio");
}