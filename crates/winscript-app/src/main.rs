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

    // Prefer integrated low-power GPU + single DX12 backend to avoid loading Vulkan+DX12
    // simultaneously or waking the discrete GPU, while keeping 4K 160Hz GPU-accelerated.
    if std::env::var_os("WGPU_POWER_PREF").is_none() {
        std::env::set_var("WGPU_POWER_PREF", "low");
    }
    if std::env::var_os("WGPU_BACKEND").is_none() {
        std::env::set_var("WGPU_BACKEND", "dx12");
    }

    iced::daemon(App::boot, App::update, views::view)
        .title(App::title)
        .subscription(App::subscription)
        .theme(App::theme)
        .default_font(theme::ui_font())
        // Avoid allocating a huge 4x MSAA render target on 4K HiDPI displays;
        // iced's SDF quads, cosmic-text glyphs, and SVGs are already antialiased.
        .antialiasing(false)
        .run()
}
