#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() {
    #[cfg(not(target_os = "android"))]
    luz_de_avalon::launch();
}
