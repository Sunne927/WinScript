use crate::models::StartupItem;
use std::fs;
use std::path::PathBuf;
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegEnumValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE,
    KEY_READ, REG_EXPAND_SZ, REG_SZ,
};

/// Native Win32 Registry + Startup folder scanner (< 1ms, zero subprocesses).
pub fn list_startup_items() -> Vec<StartupItem> {
    let mut res = Vec::new();
    let reg_sources: &[(HKEY, &str, &str)] = &[
        (
            HKEY_CURRENT_USER,
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            "当前用户 (HKCU)",
        ),
        (
            HKEY_LOCAL_MACHINE,
            r"Software\Microsoft\Windows\CurrentVersion\Run",
            "系统全局 (HKLM)",
        ),
        (
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run",
            "系统 32位 (HKLM)",
        ),
    ];

    for (root, subkey, scope) in reg_sources {
        let wide_sub: Vec<u16> = subkey.encode_utf16().chain(std::iter::once(0)).collect();
        let mut hkey: HKEY = std::ptr::null_mut();
        let status = unsafe { RegOpenKeyExW(*root, wide_sub.as_ptr(), 0, KEY_READ, &mut hkey) };
        if status != ERROR_SUCCESS || hkey.is_null() {
            continue;
        }
        let mut idx: u32 = 0;
        loop {
            let mut name_buf = [0u16; 256];
            let mut name_len = name_buf.len() as u32;
            let mut val_type: u32 = 0;
            let mut data_buf = [0u8; 2048];
            let mut data_len = data_buf.len() as u32;
            let r = unsafe {
                RegEnumValueW(
                    hkey,
                    idx,
                    name_buf.as_mut_ptr(),
                    &mut name_len,
                    std::ptr::null_mut(),
                    &mut val_type,
                    data_buf.as_mut_ptr(),
                    &mut data_len,
                )
            };
            if r != ERROR_SUCCESS {
                break;
            }
            idx += 1;
            let name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
            if name.trim().is_empty() {
                continue;
            }
            if val_type == REG_SZ || val_type == REG_EXPAND_SZ {
                let (pairs, _) = data_buf[..data_len as usize].as_chunks::<2>();
                let mut u16s = Vec::with_capacity(pairs.len());
                for &pair in pairs {
                    let v = u16::from_le_bytes(pair);
                    if v == 0 {
                        break;
                    }
                    u16s.push(v);
                }
                res.push(StartupItem {
                    name,
                    command: String::from_utf16_lossy(&u16s),
                    source: (*scope).to_string(),
                    location: (*subkey).to_string(),
                });
            }
        }
        unsafe { RegCloseKey(hkey) };
    }

    let mut dirs: Vec<(PathBuf, &str)> = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        dirs.push((
            PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs\Startup"),
            "启动文件夹 (用户)",
        ));
    }
    if let Ok(progdata) = std::env::var("ProgramData") {
        dirs.push((
            PathBuf::from(progdata).join(r"Microsoft\Windows\Start Menu\Programs\StartUp"),
            "启动文件夹 (公共)",
        ));
    }
    for (dir, scope) in dirs {
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                let fname = p
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default();
                if fname.eq_ignore_ascii_case("desktop.ini") {
                    continue;
                }
                let stem = p
                    .file_stem()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or(fname);
                res.push(StartupItem {
                    name: stem,
                    command: p.to_string_lossy().to_string(),
                    source: scope.to_string(),
                    location: dir.to_string_lossy().to_string(),
                });
            }
        }
    }
    res
}
