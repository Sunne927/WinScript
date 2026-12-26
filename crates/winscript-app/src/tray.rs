use iced::futures::channel::mpsc;
use iced::futures::{SinkExt, Stream};
use std::ptr;
use std::sync::{Mutex, OnceLock};
use std::thread;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, WAIT_OBJECT_0,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE,
    INFINITE,
};

pub const APP_ICON_PNG: &[u8] = include_bytes!("../../../assets/app-256.png");

const MUTEX_NAME: &str = "Local\\WinScript_App_V2_SingleInstance";
const WAKE_EVENT_NAME: &str = "Local\\WinScript_App_V2_ShowWindow";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayCommand {
    ShowWindow,
    SweepBlue,
    ExitApp,
}

static TRAY_TX: OnceLock<Mutex<Option<mpsc::Sender<TrayCommand>>>> = OnceLock::new();

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn push_command(cmd: TrayCommand) {
    if let Some(lock) = TRAY_TX.get() {
        if let Ok(mut guard) = lock.lock() {
            if let Some(tx) = guard.as_mut() {
                let _ = tx.try_send(cmd);
            }
        }
    }
}

/// Holds the Windows single-instance mutex handle for the process lifetime.
pub struct SingleInstanceGuard {
    mutex: HANDLE,
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.mutex.is_null() {
            unsafe {
                CloseHandle(self.mutex);
            }
        }
    }
}

/// Returns `Some(guard)` if this is the primary instance.
/// Returns `None` after signaling the existing instance to show its window.
pub fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    let wide_mutex = to_wide(MUTEX_NAME);
    let handle = unsafe { CreateMutexW(ptr::null(), 0, wide_mutex.as_ptr()) };
    let already_exists = unsafe { GetLastError() == ERROR_ALREADY_EXISTS };
    if already_exists {
        if !handle.is_null() {
            unsafe {
                CloseHandle(handle);
            }
        }
        let wide_ev = to_wide(WAKE_EVENT_NAME);
        let ev = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, wide_ev.as_ptr()) };
        if !ev.is_null() {
            unsafe {
                SetEvent(ev);
                CloseHandle(ev);
            }
        }
        return None;
    }

    // Start listener thread for secondary instance wakeup signals.
    let wide_ev = to_wide(WAKE_EVENT_NAME);
    let ev = unsafe { CreateEventW(ptr::null(), 0, 0, wide_ev.as_ptr()) };
    if !ev.is_null() {
        let raw_ev = ev as usize;
        thread::spawn(move || {
            let h = raw_ev as HANDLE;
            loop {
                let wait = unsafe { WaitForSingleObject(h, INFINITE) };
                if wait == WAIT_OBJECT_0 {
                    push_command(TrayCommand::ShowWindow);
                } else {
                    break;
                }
            }
        });
    }

    Some(SingleInstanceGuard { mutex: handle })
}

pub fn cached_icon_rgba() -> Option<&'static (Vec<u8>, u32, u32)> {
    static ICON_RGBA: OnceLock<Option<(Vec<u8>, u32, u32)>> = OnceLock::new();
    ICON_RGBA
        .get_or_init(|| {
            let img = image::load_from_memory(APP_ICON_PNG).ok()?.to_rgba8();
            let (w, h) = img.dimensions();
            Some((img.into_raw(), w, h))
        })
        .as_ref()
}

pub fn decode_window_icon() -> Option<iced::window::Icon> {
    let (raw, w, h) = cached_icon_rgba()?;
    iced::window::icon::from_rgba(raw.clone(), *w, *h).ok()
}

fn load_tray_icon_rgba() -> Option<Icon> {
    let (raw, w, h) = cached_icon_rgba()?;
    let img = image::RgbaImage::from_raw(*w, *h, raw.clone())?;
    let resized = image::imageops::resize(&img, 32, 32, image::imageops::FilterType::Triangle);
    Icon::from_rgba(resized.into_raw(), 32, 32).ok()
}

/// Create the minimalist 3-item system tray icon on the UI thread.
pub fn create_tray_icon() -> Option<TrayIcon> {
    let menu = Menu::new();
    let item_open = MenuItem::with_id("open", "打开", true, None);
    let item_sweep = MenuItem::with_id("sweep", "桌面补蓝", true, None);
    let item_exit = MenuItem::with_id("exit", "退出", true, None);

    let _ = menu.append(&item_open);
    let _ = menu.append(&item_sweep);
    let _ = menu.append(&PredefinedMenuItem::separator());
    let _ = menu.append(&item_exit);

    let icon = load_tray_icon_rgba()?;
    let tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("WinScript")
        .with_icon(icon)
        .build()
        .ok()?;

    MenuEvent::set_event_handler(Some(std::sync::Arc::new(|event: MenuEvent| {
        match event.id.0.as_str() {
            "open" => push_command(TrayCommand::ShowWindow),
            "sweep" => push_command(TrayCommand::SweepBlue),
            "exit" => push_command(TrayCommand::ExitApp),
            _ => {}
        }
    })));

    TrayIconEvent::set_event_handler(Some(|event: TrayIconEvent| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            push_command(TrayCommand::ShowWindow);
        }
    }));

    Some(tray)
}

async fn run_tray_channel(mut sender: mpsc::Sender<TrayCommand>) {
    let (tx, mut rx) = mpsc::channel::<TrayCommand>(32);
    let cell = TRAY_TX.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = cell.lock() {
        *guard = Some(tx);
    }
    use iced::futures::StreamExt;
    while let Some(cmd) = rx.next().await {
        if sender.send(cmd).await.is_err() {
            break;
        }
    }
}

pub fn subscription() -> iced::Subscription<TrayCommand> {
    iced::Subscription::run(tray_stream)
}

fn tray_stream() -> impl Stream<Item = TrayCommand> {
    iced::stream::channel(32, run_tray_channel)
}

#[repr(C)]
struct DwmMargins {
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(
        hwnd: isize,
        dw_attribute: u32,
        pv_attribute: *const std::ffi::c_void,
        cb_attribute: u32,
    ) -> i32;
    fn DwmExtendFrameIntoClientArea(hwnd: isize, p_mar_inset: *const DwmMargins) -> i32;
}

/// Applies native Windows 11 rounded corners (`DWMWCP_ROUND`), drop shadow, and
/// theme-matched rounded border color to our frameless window via DWM.
pub fn apply_win11_rounded_corners(raw_hwnd: u64, dark_mode: bool) {
    if raw_hwnd == 0 {
        return;
    }
    let hwnd = raw_hwnd as isize;
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMWCP_ROUND: u32 = 2;

    let corner_pref: u32 = DWMWCP_ROUND;
    let dark_val: u32 = u32::from(dark_mode);
    // Win32 COLORREF is 0x00BBGGRR: Light #D4D7DD -> 0x00DDD7D4, Dark #3F4552 -> 0x0052453F
    let border_color: u32 = if dark_mode { 0x0052_453F } else { 0x00DD_D7D4 };
    let shadow_margins = DwmMargins {
        left: 0,
        right: 0,
        top: 1,
        bottom: 0,
    };

    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark_val as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&corner_pref as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&border_color as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
        let _ = DwmExtendFrameIntoClientArea(hwnd, &shadow_margins);
    }
}
