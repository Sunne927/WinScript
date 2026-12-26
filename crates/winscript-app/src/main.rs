#![windows_subsystem = "windows"]

mod icons;
mod message;
mod smooth_scroll;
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

    // Match the primary display GPU on DX12 with Mailbox presentation:
    // avoids cross-adapter PCIe copies on MUX/dGPU 4K 160Hz laptops,
    // cuts Task Manager RAM (~53 MB) and removes FIFO vsync scroll stalls.
    if std::env::var_os("WGPU_POWER_PREF").is_none() {
        std::env::set_var("WGPU_POWER_PREF", "high");
    }
    if std::env::var_os("WGPU_BACKEND").is_none() {
        std::env::set_var("WGPU_BACKEND", "dx12");
    }
    if std::env::var_os("ICED_PRESENT_MODE").is_none() {
        std::env::set_var("ICED_PRESENT_MODE", "mailbox");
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
