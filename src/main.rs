#![windows_subsystem = "windows"]
mod chrome;
mod count;
mod fmt;
mod splash;
mod store;
mod tracker;
mod ui;
mod update;
mod win;

use std::time::Duration;

fn main() {
    let arg = std::env::args().nth(1).unwrap_or_default();
    if arg == "--background" {
        tracker::run();
        return;
    }
    let updated = arg == "--updated";
    let mut first = win::take_lock("window");
    for _ in 0..60 {
        if first || !updated {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
        first = win::take_lock("window");
    }
    if !first {
        win::focus_window(ui::TITLE);
        return;
    }
    let running = win::tracker_running();
    let found = if running && !updated { update::check(Duration::from_secs(2)) } else { None };
    if !running || updated || found.is_some() {
        if splash::run(found, !running && !updated) {
            return;
        }
    }
    ui::run();
}
