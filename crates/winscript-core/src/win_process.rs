use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, STILL_ACTIVE, WAIT_OBJECT_0};
use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, GetExitCodeProcess, OpenProcess, QueryFullProcessImageNameW,
    TerminateProcess, WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    PROCESS_TERMINATE,
};

pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
pub const DETACHED_PROCESS: u32 = 0x0000_0008;

pub fn current_memory_mb() -> f64 {
    unsafe {
        let mut pmc: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        pmc.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if K32GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, pmc.cb) != 0 {
            ((pmc.WorkingSetSize as f64) / 1024.0 / 1024.0 * 10.0).round() / 10.0
        } else {
            0.0
        }
    }
}

fn process_image_name(handle: HANDLE) -> Option<String> {
    let mut buf = [0u16; 512];
    let mut len = buf.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len) };
    if ok != 0 && len > 0 {
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    } else {
        None
    }
}

pub fn inspect_pid(pid: u32, expected_exe_hint: Option<&str>) -> Option<f64> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut exit_code: u32 = 0;
        let alive = GetExitCodeProcess(h, &mut exit_code) != 0 && exit_code == STILL_ACTIVE as u32;
        let mut matches = true;
        if alive {
            if let Some(hint) = expected_exe_hint {
                if let Some(img) = process_image_name(h) {
                    if !img.to_lowercase().ends_with(&hint.to_lowercase()) {
                        matches = false;
                    }
                }
            }
        }
        let mut mem_mb = 0.0;
        if alive && matches {
            let mut pmc: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
            pmc.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
            if K32GetProcessMemoryInfo(h, &mut pmc, pmc.cb) != 0 {
                mem_mb = ((pmc.WorkingSetSize as f64) / 1024.0 / 1024.0 * 10.0).round() / 10.0;
            }
        }
        CloseHandle(h);
        if alive && matches {
            Some(mem_mb)
        } else {
            None
        }
    }
}

pub fn kill_pid(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, 0, pid);
        if h.is_null() {
            return false;
        }
        let ok = TerminateProcess(h, 0) != 0 && WaitForSingleObject(h, 3000) == WAIT_OBJECT_0;
        CloseHandle(h);
        ok
    }
}

pub fn run_process_hidden(
    program: &str,
    args: &[String],
    work_dir: Option<&str>,
) -> (i32, String, String) {
    let mut cmd = Command::new(program);
    cmd.args(args).creation_flags(CREATE_NO_WINDOW);
    if let Some(wd) = work_dir {
        if !wd.trim().is_empty() && Path::new(wd).exists() {
            cmd.current_dir(wd);
        }
    }
    match cmd.output() {
        Ok(out) => {
            let code = out.status.code().unwrap_or(-1);
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            (code, stdout, stderr)
        }
        Err(err) => (-1, String::new(), err.to_string()),
    }
}

pub fn run_powershell_file(
    script_path: &str,
    extra_args: &str,
    work_dir: Option<&str>,
) -> (i32, String, String) {
    let quoted = format!("'{}'", script_path.replace('\'', "''"));
    let ps_cmd = if extra_args.trim().is_empty() {
        format!("$ProgressPreference='SilentlyContinue'; [Console]::OutputEncoding=[System.Text.Encoding]::UTF8; $OutputEncoding=[System.Text.Encoding]::UTF8; & {quoted}")
    } else {
        format!("$ProgressPreference='SilentlyContinue'; [Console]::OutputEncoding=[System.Text.Encoding]::UTF8; $OutputEncoding=[System.Text.Encoding]::UTF8; & {quoted} {extra_args}")
    };
    let utf16: Vec<u16> = ps_cmd.encode_utf16().collect();
    let mut bytes = Vec::with_capacity(utf16.len() * 2);
    for u in utf16 {
        bytes.extend_from_slice(&u.to_le_bytes());
    }
    let encoded = base64_encode(&bytes);
    let args = vec![
        "-NoProfile".into(),
        "-NonInteractive".into(),
        "-ExecutionPolicy".into(),
        "Bypass".into(),
        "-EncodedCommand".into(),
        encoded,
    ];
    let (code, stdout, stderr) = run_process_hidden("powershell.exe", &args, work_dir);
    let clean_err = if stderr.starts_with("#< CLIXML") && !stderr.contains("S=\"Error\"") {
        String::new()
    } else {
        stderr
    };
    (code, stdout, clean_err)
}

pub fn split_args(input: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    for ch in input.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            c if c.is_whitespace() && !in_quotes => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let mut i = 0;
    while i < input.len() {
        let b0 = input[i] as u32;
        let b1 = if i + 1 < input.len() {
            input[i + 1] as u32
        } else {
            0
        };
        let b2 = if i + 2 < input.len() {
            input[i + 2] as u32
        } else {
            0
        };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3F) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3F) as usize] as char);
        out.push(if i + 1 < input.len() {
            TABLE[((triple >> 6) & 0x3F) as usize] as char
        } else {
            '='
        });
        out.push(if i + 2 < input.len() {
            TABLE[(triple & 0x3F) as usize] as char
        } else {
            '='
        });
        i += 3;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::split_args;

    #[test]
    fn parses_quoted_arguments() {
        assert_eq!(
            split_args("--path \"C:\\My Scripts\\run.ps1\" --quiet"),
            vec!["--path", "C:\\My Scripts\\run.ps1", "--quiet"]
        );
    }
}
