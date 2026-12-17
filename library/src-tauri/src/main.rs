#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
fn main() {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--verify-embedded-ui")) {
        std::process::exit(arcgis_pro_agent_desktop_lib::verify_embedded_ui());
    }
    arcgis_pro_agent_desktop_lib::run();
}
