// Windows'ta konsol penceresi acilmasin.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    kuran_kok_atlasi_lib::run()
}
