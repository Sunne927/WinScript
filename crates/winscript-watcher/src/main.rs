#![windows_subsystem = "windows"]

use chrono::Local;
use notify::{Event, EventKind, RecursiveMode, Watcher};
use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::Threading::CreateMutexW;
use winscript_core::{folder_painter, DataStore};

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn append_log(log_file: &Path, msg: &str) {
    let ts = Local::now().format("%Y-%m-%d %H:%M:%S");
    if let Ok(mut fh) = OpenOptions::new().create(true).append(true).open(log_file) {
        let _ = writeln!(fh, "{ts}  {msg}");
    }
}

fn main() {
    let root = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

    let store = DataStore::new(root);
    let pid_file = store.watcher_pid_file.clone();
    let log_file = Arc::new(store.watcher_log_file.clone());

    let mutex_name = to_wide("Local\\WinScriptHub_BlueFolderWatcher_v1");
    let hmutex = unsafe { CreateMutexW(ptr::null(), 1, mutex_name.as_ptr()) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        if !hmutex.is_null() {
            unsafe { CloseHandle(hmutex) };
        }
        return;
    }

    let pid = std::process::id();
    let _ = fs::write(&pid_file, pid.to_string());

    let cfg = Arc::new(store.load_watcher_config());
    let in_flight: Arc<Mutex<HashSet<PathBuf>>> = Arc::new(Mutex::new(HashSet::new()));

    let (tx, rx) = std::sync::mpsc::channel::<Result<Event, notify::Error>>();
    let mut watcher = match notify::recommended_watcher(move |res| {
        let _ = tx.send(res);
    }) {
        Ok(w) => w,
        Err(err) => {
            append_log(&log_file, &format!("初始化目录监听失败：{err}"));
            let _ = fs::remove_file(&pid_file);
            if !hmutex.is_null() {
                unsafe { CloseHandle(hmutex) };
            }
            return;
        }
    };

    let mode = if cfg.include_subdirectories {
        RecursiveMode::Recursive
    } else {
        RecursiveMode::NonRecursive
    };

    let mut active_dirs = Vec::new();
    for dir in &cfg.watch_dirs {
        let p = PathBuf::from(dir);
        if p.is_dir() && watcher.watch(&p, mode).is_ok() {
            active_dirs.push(dir.clone());
        }
    }

    append_log(
        &log_file,
        &format!(
            "独立监听进程已启动 (PID {pid}) | 目录: {} | 模式: {} ({})",
            active_dirs.join(", "),
            cfg.icon_mode,
            cfg.icon_value
        ),
    );

    for event in rx.into_iter().flatten() {
        match event.kind {
            EventKind::Create(_) | EventKind::Modify(notify::event::ModifyKind::Name(_)) => {
                for path in event.paths {
                    {
                        let mut set = in_flight.lock().unwrap();
                        if set.contains(&path) {
                            continue;
                        }
                        set.insert(path.clone());
                    }
                    let c = Arc::clone(&cfg);
                    let l = Arc::clone(&log_file);
                    let fl = Arc::clone(&in_flight);
                    thread::spawn(move || {
                        thread::sleep(Duration::from_millis(650));
                        if path.is_dir() && !path.join("desktop.ini").exists() {
                            match folder_painter::paint_single_folder(&path, &c) {
                                Ok(()) => append_log(
                                    &l,
                                    &format!("已自动补蓝 -> {}", path.to_string_lossy()),
                                ),
                                Err(err) => append_log(
                                    &l,
                                    &format!("补蓝失败 -> {} | {err}", path.to_string_lossy()),
                                ),
                            }
                        }
                        let mut set = fl.lock().unwrap();
                        set.remove(&path);
                    });
                }
            }
            _ => {}
        }
    }

    let _ = fs::remove_file(&pid_file);
    if !hmutex.is_null() {
        unsafe { CloseHandle(hmutex) };
    }
}
