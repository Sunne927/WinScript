use crate::models::{FolderPainterChoice, WatcherConfig};
use crate::win_process::run_process_hidden;
use std::collections::HashSet;
use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};
use windows_sys::Win32::UI::Shell::SHChangeNotify;

const SHCNE_ATTRIBUTES: i32 = 0x0000_0800;
const SHCNE_UPDATEDIR: i32 = 0x0000_1000;
const SHCNE_UPDATEITEM: i32 = 0x0000_2000;
const SHCNF_PATHW: u32 = 0x0005;

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Sends targeted Shell notifications only for the modified folder(s) and their
/// immediate parent directory, avoiding global `SHCNE_ASSOCCHANGED` desktop flashes.
fn notify_folders_updated(paths: &[&Path]) {
    let mut parents = HashSet::new();
    for path in paths {
        let wide = to_wide(&path.to_string_lossy());
        let ptr = wide.as_ptr().cast::<c_void>();
        unsafe {
            SHChangeNotify(SHCNE_ATTRIBUTES, SHCNF_PATHW, ptr, std::ptr::null());
            SHChangeNotify(SHCNE_UPDATEITEM, SHCNF_PATHW, ptr, std::ptr::null());
        }
        if let Some(parent) = path.parent() {
            parents.insert(parent.to_path_buf());
        }
    }
    for parent in parents {
        let wide = to_wide(&parent.to_string_lossy());
        unsafe {
            SHChangeNotify(
                SHCNE_UPDATEDIR,
                SHCNF_PATHW,
                wide.as_ptr().cast::<c_void>(),
                std::ptr::null(),
            );
        }
    }
}

pub fn folderpainter_cli_path() -> PathBuf {
    let base = std::env::var("LOCALAPPDATA").unwrap_or_default();
    PathBuf::from(base)
        .join("FolderPainter")
        .join("folderpainter-cli.exe")
}

pub fn list_choices() -> Vec<FolderPainterChoice> {
    let mut choices = Vec::new();
    let cli = folderpainter_cli_path();
    if cli.exists() {
        let (code, stdout, _) =
            run_process_hidden(&cli.to_string_lossy(), &["--list-icons".into()], None);
        if code == 0 {
            for line in stdout.lines() {
                let parts: Vec<&str> = line.split('\t').collect();
                if parts.len() >= 2 {
                    choices.push(FolderPainterChoice {
                        mode: "icon_id".into(),
                        value: parts[0].trim().to_string(),
                        label: format!("{}（图标库）", parts[1].trim()),
                    });
                }
            }
        }
    }

    let presets = [
        ("cobalt_blue", "钴蓝 Cobalt Blue"),
        ("sky_azure", "天蓝 Sky Azure"),
        ("royal_indigo", "靛蓝 Royal Indigo"),
        ("teal_mint", "青绿 Teal Mint"),
        ("emerald_green", "翠绿 Emerald Green"),
        ("amber_orange", "琥珀橙 Amber Orange"),
        ("crimson_red", "深红 Crimson Red"),
        ("vibrant_violet", "紫罗兰 Vibrant Violet"),
        ("rose_pink", "玫粉 Rose Pink"),
        ("warm_brown", "暖棕 Warm Brown"),
        ("slate_gray", "石板灰 Slate Gray"),
        ("graphite_black", "石墨黑 Graphite Black"),
    ];
    for (slug, label) in presets {
        choices.push(FolderPainterChoice {
            mode: "preset".into(),
            value: slug.into(),
            label: label.into(),
        });
    }
    choices
}

pub fn paint_single_folder(path: &Path, cfg: &WatcherConfig) -> Result<(), String> {
    if !path.is_dir() || path.join("desktop.ini").exists() {
        return Ok(());
    }
    let cli = folderpainter_cli_path();
    if !cli.exists() {
        return Err(format!(
            "未找到 FolderPainter CLI：{}",
            cli.to_string_lossy()
        ));
    }
    let flag = if cfg.icon_mode == "preset" {
        "--apply-preset"
    } else {
        "--apply-icon"
    };
    let path_str = path.to_string_lossy().to_string();
    let (code, stdout, stderr) = run_process_hidden(
        &cli.to_string_lossy(),
        &[
            flag.into(),
            cfg.icon_value.clone(),
            path_str,
            "--json".into(),
        ],
        cli.parent().and_then(|d| d.to_str()),
    );
    if code == 0 {
        notify_folders_updated(&[path]);
        Ok(())
    } else {
        Err(if stderr.is_empty() { stdout } else { stderr })
    }
}

pub fn sweep_directories(cfg: &WatcherConfig) -> Result<String, String> {
    let cli = folderpainter_cli_path();
    if !cli.exists() {
        return Err(format!(
            "未找到 FolderPainter CLI：{}",
            cli.to_string_lossy()
        ));
    }
    let mut total_dirs = 0usize;
    let mut missing: Vec<String> = Vec::new();

    for root_dir in &cfg.watch_dirs {
        let p = Path::new(root_dir);
        if !p.is_dir() {
            continue;
        }
        if let Ok(entries) = fs::read_dir(p) {
            for entry in entries.flatten() {
                let ep = entry.path();
                if ep.is_dir() {
                    total_dirs += 1;
                    if !ep.join("desktop.ini").exists() {
                        missing.push(ep.to_string_lossy().to_string());
                    }
                    if cfg.include_subdirectories {
                        if let Ok(subs) = fs::read_dir(&ep) {
                            for sub in subs.flatten() {
                                let sp = sub.path();
                                if sp.is_dir() {
                                    total_dirs += 1;
                                    if !sp.join("desktop.ini").exists() {
                                        missing.push(sp.to_string_lossy().to_string());
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if missing.is_empty() {
        return Ok(format!(
            "扫描完成：共检查 {total_dirs} 个文件夹，全部已应用自定义图标。"
        ));
    }

    let flag = if cfg.icon_mode == "preset" {
        "--apply-preset"
    } else {
        "--apply-icon"
    };
    let mut args = vec![flag.to_string(), cfg.icon_value.clone()];
    args.extend(missing.iter().cloned());
    args.push("--json".to_string());

    let (code, stdout, stderr) = run_process_hidden(
        &cli.to_string_lossy(),
        &args,
        cli.parent().and_then(|d| d.to_str()),
    );

    if code == 0 {
        let path_refs: Vec<&Path> = missing.iter().map(Path::new).collect();
        notify_folders_updated(&path_refs);
        let names: Vec<String> = missing
            .iter()
            .map(|m| {
                Path::new(m)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| m.clone())
            })
            .collect();
        Ok(format!(
            "已补刷 {} 个文件夹：{}",
            names.len(),
            names.join("、")
        ))
    } else {
        Err(if stderr.is_empty() { stdout } else { stderr })
    }
}
