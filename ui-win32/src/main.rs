//! Window of Registr for Windows. The controls are the system's own: they bring the keyboard, the screen reader and
//! the theme with them. What to show comes from `registr::ui`, the same as for the other windows.
#![cfg_attr(not(test), windows_subsystem = "windows")]
#[cfg(windows)]
mod win;
fn main() {
    #[cfg(windows)]
    win::main();
    #[cfg(not(windows))]
    eprintln!("registr-win32 работает только в Windows; для Linux есть ui-iced");
}
