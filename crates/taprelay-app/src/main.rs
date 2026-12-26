#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() -> std::process::ExitCode {
    taprelay_app::ui::bootstrap::run()
}
