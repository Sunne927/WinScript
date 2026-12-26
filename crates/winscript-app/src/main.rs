#![windows_subsystem = "windows"]

mod icons;
mod message;
mod state;
mod theme;
mod tray;
mod views;

use state::App;

fn main() -> iced::Result {
    // Enforce single instance; signal existing instance to surface its window if already running.
    let Some(_instance_guard) = tray::acquire_single_instance() else {
        return Ok(());
    };

    iced::daemon(App::boot, App::update, views::view)
        .title(App::title)
        .subscription(App::subscription)
        .theme(App::theme)
        .default_font(theme::ui_font())
        .antialiasing(true)
        .run()
}
