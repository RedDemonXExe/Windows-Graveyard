#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if std::env::args().any(|arg| arg == "--companion") {
        storagexd_core::run_companion();
    } else {
        storagexd_core::run();
    }
}
