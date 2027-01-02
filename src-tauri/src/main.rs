// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if std::env::args().any(|argument| argument == "--verify-local-runtime") {
        std::process::exit(hesabak_erp_lib::verify_local_runtime());
    }
    hesabak_erp_lib::run()
}
