pub mod project_library;
pub mod arcgis_install;
mod embedded_ui;
mod gis;
mod sync;
mod app_state {
    use std::path::{PathBuf,Path};
    pub struct DesktopState(pub PathBuf);
    impl DesktopState {
        pub fn local_app_data(&self) -> &Path { &self.0 }
    }
}
fn embedded_context()->tauri::Context<tauri::Wry>{tauri::generate_context!()}
pub fn verify_embedded_ui() -> i32 {
    let context = embedded_context();
    let assets = context.assets();
    let keys = assets
        .iter()
        .map(|(key, _)| key.into_owned())
        .collect::<Vec<_>>();
    match embedded_ui::validate(&keys, |key| {
        assets.get(&key.into()).map(|bytes| bytes.into_owned())
    }) {
        Ok(summary) => {
            println!("{}", serde_json::to_string(&summary).unwrap());
            0
        }
        Err(code) => {
            eprintln!("{code}");
            1
        }
    }
}

pub fn run() {
    let local=std::env::var_os("LOCALAPPDATA").expect("Missing LOCALAPPDATA");
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(app_state::DesktopState(local.into()))
        .invoke_handler(tauri::generate_handler![
            gis::inspect_gis,
            project_library::library_settings,
            project_library::library_configure,
            project_library::library_list,
            project_library::library_import,
            project_library::library_resume,
            project_library::library_scan,
            project_library::library_update,
            project_library::library_classify,
            project_library::library_confirm_move,
            project_library::library_delete_backup,
            project_library::library_open,
            project_library::library_export,
        ])
        .on_window_event(|_,event| {
            if let tauri::WindowEvent::CloseRequested {api,..}=event {
                if project_library::operation_running(){ api.prevent_close(); }
            }
        })
        .run(embedded_context())
        .expect("Unable to run project library");
}
