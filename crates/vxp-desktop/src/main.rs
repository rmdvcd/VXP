#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(any(windows, target_os = "linux"))]
mod desktop_app;

#[cfg(any(windows, target_os = "linux"))]
fn main() {
    desktop_app::main();
}

#[cfg(not(any(windows, target_os = "linux")))]
fn main() {
    eprintln!("VXP Desktop está disponible en Windows y Linux.");
}
