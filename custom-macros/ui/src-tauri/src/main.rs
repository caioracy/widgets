// Sem janela de console no release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    custom_macros_ui_lib::run()
}
