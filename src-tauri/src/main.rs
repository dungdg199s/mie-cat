// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Claude CLI chạy `mie-cat.exe --mcp` để lấy công cụ của Mie: không mở giao diện.
    if std::env::args().any(|a| a == "--mcp") {
        mie_cat_lib::run_mcp();
        return;
    }
    mie_cat_lib::run()
}
