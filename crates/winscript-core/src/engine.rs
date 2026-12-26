use crate::folder_painter;
use crate::models::{
    EnrichedScript, FolderPainterChoice, RunRecord, ScannedScriptFile, ScheduledTaskItem,
    ScriptRecord, StartupItem, StatusTone, WatcherConfig,
};
use crate::store::DataStore;
use crate::win_process::{
    inspect_pid, kill_pid, run_powershell_file, run_process_hidden, split_args, CREATE_NO_WINDOW,
    DETACHED_PROCESS,
};
use crate::{win_registry, win_tasks};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub struct ScriptEngine {
    pub store: Arc<DataStore>,
    tasks_cache: Mutex<Option<Vec<ScheduledTaskItem>>>,
}

impl ScriptEngine {
    pub fn new(store: Arc<DataStore>) -> Self {
        Self {
            store,
            tasks_cache: Mutex::new(None),
        }
    }

    pub fn get_tasks(&self, force_refresh: bool) -> Vec<ScheduledTaskItem> {
        if !force_refresh {
            if let Some(cached) = self.tasks_cache.lock().unwrap().clone() {
                return cached;
            }
        }
        let fresh = win_tasks::list_non_microsoft_tasks();
        *self.tasks_cache.lock().unwrap() = Some(fresh.clone());
        fresh
    }

    pub fn invalidate_tasks_cache(&self) {
        *self.tasks_cache.lock().unwrap() = None;
    }

    pub fn list_startup_items(&self) -> Vec<StartupItem> {
        win_registry::list_startup_items()
    }

    pub fn list_folderpainter_choices(&self) -> Vec<FolderPainterChoice> {
        folder_painter::list_choices()
    }

    pub fn daemon_live_status(&self, s: &ScriptRecord) -> (bool, Option<u32>, Option<f64>) {
        if s.pid_file.trim().is_empty() {
            return (false, None, None);
        }
        let hint = if s.script_path.to_lowercase().ends_with(".exe") {
            Path::new(&s.script_path)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
        } else {
            None
        };
        if let Ok(txt) = fs::read_to_string(&s.pid_file) {
            if let Ok(pid) = txt.trim().parse::<u32>() {
                if let Some(mem) = inspect_pid(pid, hint.as_deref()) {
                    return (true, Some(pid), Some(mem));
                }
            }
        }
        (false, None, None)
    }

    pub fn get_enriched_scripts(&self) -> Vec<EnrichedScript> {
        let tasks = self.get_tasks(false);
        self.enrich_with_tasks(&tasks)
    }

    /// Fast non-blocking enrichment using only cached tasks (never blocks on COM).
    /// Ideal for instantaneous Frame-1 UI rendering at startup.
    pub fn get_enriched_scripts_fast(&self) -> Vec<EnrichedScript> {
        let cached = self.tasks_cache.lock().unwrap().clone().unwrap_or_default();
        self.enrich_with_tasks(&cached)
    }

    fn enrich_with_tasks(&self, tasks: &[ScheduledTaskItem]) -> Vec<EnrichedScript> {
        let scripts = self.store.load_scripts();
        let runs = self.store.get_runs(None, 60);
        let mut last_by_id: HashMap<String, RunRecord> = HashMap::new();
        for r in runs {
            last_by_id.entry(r.script_id.clone()).or_insert(r);
        }

        let mut task_map: HashMap<String, ScheduledTaskItem> = HashMap::new();
        for t in tasks {
            task_map.insert(t.key(), t.clone());
        }

        let mut out = Vec::with_capacity(scripts.len());
        for s in scripts {
            let file_exists = s.id == "desktop-blue-sweep"
                || (!s.script_path.trim().is_empty() && Path::new(&s.script_path).exists());
            let last_run = last_by_id.get(&s.id).cloned();

            match s.kind.as_str() {
                "daemon" => {
                    let (running, pid, memory_mb) = self.daemon_live_status(&s);
                    let tp = if s.task_path.trim().is_empty() {
                        "\\MyAutomations\\"
                    } else {
                        &s.task_path
                    };
                    let key = format!("{tp}{}", s.task_name).to_lowercase();
                    let task_info = task_map.get(&key).cloned();
                    let autostart_enabled = task_info
                        .as_ref()
                        .map(|t| t.state != "Disabled")
                        .unwrap_or(false);
                    out.push(EnrichedScript {
                        record: s,
                        file_exists,
                        running,
                        pid,
                        memory_mb,
                        autostart_enabled,
                        task_info,
                        last_run,
                        status_label: if running {
                            "独立运行中".into()
                        } else {
                            "已停止".into()
                        },
                        status_tone: if running {
                            StatusTone::Ok
                        } else {
                            StatusTone::Neutral
                        },
                    });
                }
                "scheduled_task" => {
                    let tp = if s.task_path.trim().is_empty() {
                        "\\"
                    } else {
                        &s.task_path
                    };
                    let key = format!("{tp}{}", s.task_name).to_lowercase();
                    let task_info = task_map.get(&key).cloned();
                    let st = task_info
                        .as_ref()
                        .map(|t| t.state.as_str())
                        .unwrap_or("NotRegistered");
                    let (label, tone) = match st {
                        "Running" => ("执行中", StatusTone::Ok),
                        "Ready" => ("已启用", StatusTone::Ok),
                        "Disabled" => ("已停用", StatusTone::Warn),
                        _ => ("未注册", StatusTone::Neutral),
                    };
                    out.push(EnrichedScript {
                        record: s,
                        file_exists,
                        running: st == "Running",
                        pid: None,
                        memory_mb: None,
                        autostart_enabled: st == "Ready" || st == "Running",
                        task_info,
                        last_run,
                        status_label: label.into(),
                        status_tone: tone,
                    });
                }
                _ => {
                    let tn = if s.task_name.trim().is_empty() {
                        format!("Daemon_{}", s.id)
                    } else {
                        s.task_name.clone()
                    };
                    let tp = if s.task_path.trim().is_empty() || s.task_path == "\\" {
                        "\\MyAutomations\\".to_string()
                    } else {
                        s.task_path.clone()
                    };
                    let key = format!("{tp}{tn}").to_lowercase();
                    let task_info = task_map.get(&key).cloned();
                    let autostart_enabled = task_info
                        .as_ref()
                        .map(|t| t.state != "Disabled")
                        .unwrap_or(false);
                    out.push(EnrichedScript {
                        record: s,
                        file_exists,
                        running: false,
                        pid: None,
                        memory_mb: None,
                        autostart_enabled,
                        task_info,
                        last_run,
                        status_label: if !file_exists {
                            "文件缺失".into()
                        } else if autostart_enabled {
                            "已挂自启".into()
                        } else {
                            "按需运行".into()
                        },
                        status_tone: if !file_exists {
                            StatusTone::Error
                        } else if autostart_enabled {
                            StatusTone::Ok
                        } else {
                            StatusTone::Neutral
                        },
                    });
                }
            }
        }
        out
    }

    pub fn start_daemon(&self, s: &ScriptRecord) -> RunRecord {
        let start = Instant::now();
        let (alive, pid, _) = self.daemon_live_status(s);
        if alive {
            return self.store.append_run(RunRecord {
                timestamp: String::new(),
                script_id: s.id.clone(),
                script_name: s.name.clone(),
                action: "start_daemon".into(),
                ok: true,
                exit_code: 0,
                duration_sec: 0.0,
                stdout: format!("独立进程已在运行中（PID {}）。", pid.unwrap_or(0)),
                stderr: String::new(),
            });
        }

        let p = Path::new(&s.script_path);
        if s.script_path.trim().is_empty() || !p.exists() {
            return self.store.append_run(RunRecord {
                timestamp: String::new(),
                script_id: s.id.clone(),
                script_name: s.name.clone(),
                action: "start_daemon".into(),
                ok: false,
                exit_code: 1,
                duration_sec: 0.0,
                stdout: String::new(),
                stderr: format!("找不到守护程序：{}", s.script_path),
            });
        }

        let ext = p
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let wd = if !s.working_dir.trim().is_empty() && Path::new(&s.working_dir).exists() {
            Some(s.working_dir.clone())
        } else {
            p.parent().map(|d| d.to_string_lossy().to_string())
        };
        let extra = split_args(s.arguments.trim());

        let mut cmd = match ext.as_str() {
            "ps1" => {
                let mut c = Command::new("powershell.exe");
                c.args([
                    "-NoProfile",
                    "-WindowStyle",
                    "Hidden",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                    &s.script_path,
                ]);
                c.args(&extra);
                c
            }
            "py" => {
                let mut c = Command::new("uv.exe");
                c.args(["run", &s.script_path]);
                c.args(&extra);
                c
            }
            "js" => {
                let mut c = Command::new("node.exe");
                c.arg(&s.script_path);
                c.args(&extra);
                c
            }
            _ => {
                let mut c = Command::new(&s.script_path);
                c.args(&extra);
                c
            }
        };

        if let Some(ref d) = wd {
            cmd.current_dir(d);
        }
        cmd.stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS);

        match cmd.spawn() {
            Ok(child) => {
                let spawned_pid = child.id();
                if !s.pid_file.trim().is_empty() && s.id != "desktop-blue-watcher" {
                    let _ = fs::write(&s.pid_file, spawned_pid.to_string());
                }
                thread::sleep(Duration::from_millis(280));
                let (ok, real_pid, mem) = self.daemon_live_status(s);
                let final_pid = real_pid.unwrap_or(spawned_pid);
                let final_ok = ok || inspect_pid(final_pid, None).is_some();
                self.store.append_run(RunRecord {
                    timestamp: String::new(),
                    script_id: s.id.clone(),
                    script_name: s.name.clone(),
                    action: "start_daemon".into(),
                    ok: final_ok,
                    exit_code: if final_ok { 0 } else { 1 },
                    duration_sec: (start.elapsed().as_secs_f64() * 100.0).round() / 100.0,
                    stdout: if final_ok {
                        format!(
                            "已独立启动（PID {final_pid}，内存 {:.1} MB）。关闭 WinScript 不影响运行。",
                            mem.unwrap_or(0.0)
                        )
                    } else {
                        String::new()
                    },
                    stderr: if final_ok {
                        String::new()
                    } else {
                        "进程启动后很快退出，请查看日志排查。".into()
                    },
                })
            }
            Err(err) => self.store.append_run(RunRecord {
                timestamp: String::new(),
                script_id: s.id.clone(),
                script_name: s.name.clone(),
                action: "start_daemon".into(),
                ok: false,
                exit_code: -1,
                duration_sec: (start.elapsed().as_secs_f64() * 100.0).round() / 100.0,
                stdout: String::new(),
                stderr: format!("启动失败：{err}"),
            }),
        }
    }

    pub fn stop_daemon(&self, s: &ScriptRecord) -> RunRecord {
        let (alive, pid, _) = self.daemon_live_status(s);
        if !alive {
            if !s.pid_file.trim().is_empty() {
                let _ = fs::remove_file(&s.pid_file);
            }
            return self.store.append_run(RunRecord {
                timestamp: String::new(),
                script_id: s.id.clone(),
                script_name: s.name.clone(),
                action: "stop_daemon".into(),
                ok: true,
                exit_code: 0,
                duration_sec: 0.0,
                stdout: "后台进程当前未运行。".into(),
                stderr: String::new(),
            });
        }
        let target_pid = pid.unwrap_or(0);
        let ok = kill_pid(target_pid);
        if !s.pid_file.trim().is_empty() {
            let _ = fs::remove_file(&s.pid_file);
        }
        self.store.append_run(RunRecord {
            timestamp: String::new(),
            script_id: s.id.clone(),
            script_name: s.name.clone(),
            action: "stop_daemon".into(),
            ok,
            exit_code: if ok { 0 } else { 1 },
            duration_sec: 0.05,
            stdout: if ok {
                format!("已停止独立后台进程（PID {target_pid}）。")
            } else {
                String::new()
            },
            stderr: if ok {
                String::new()
            } else {
                format!("无法停止 PID {target_pid}。")
            },
        })
    }

    pub fn toggle_daemon_autostart(
        &self,
        s: &ScriptRecord,
        enable: bool,
    ) -> Result<String, String> {
        let tn = if s.task_name.trim().is_empty() {
            format!("Daemon_{}", s.id)
        } else {
            s.task_name.clone()
        };
        let tp = if s.task_path.trim().is_empty()
            || (s.task_name.trim().is_empty() && s.task_path.trim() == "\\")
        {
            "\\MyAutomations\\".to_string()
        } else {
            s.task_path.clone()
        };

        let res = if !enable {
            win_tasks::unregister_task(&tn, &tp)
        } else {
            let wd = if !s.working_dir.trim().is_empty() {
                s.working_dir.clone()
            } else {
                Path::new(&s.script_path)
                    .parent()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_else(|| self.store.project_root.to_string_lossy().to_string())
            };
            let ext = Path::new(&s.script_path)
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            let (prog, args) = if ext == "ps1" {
                (
                    "powershell.exe".to_string(),
                    format!(
                        "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File \"{}\" {}",
                        s.script_path, s.arguments
                    )
                    .trim()
                    .to_string(),
                )
            } else {
                (s.script_path.clone(), s.arguments.clone())
            };
            win_tasks::register_logon_task(&tn, &tp, &prog, &args, &wd)
        };
        if res.is_ok() {
            self.invalidate_tasks_cache();
        }
        res
    }

    pub fn toggle_scheduled_task(
        &self,
        task_name: &str,
        task_path: &str,
        enable: bool,
    ) -> Result<String, String> {
        let res = win_tasks::toggle_task(task_name, task_path, enable);
        if res.is_ok() {
            self.invalidate_tasks_cache();
        }
        res
    }

    pub fn sweep_blue_folders(&self) -> RunRecord {
        let start = Instant::now();
        let cfg = self.store.load_watcher_config();
        match folder_painter::sweep_directories(&cfg) {
            Ok(msg) => self.store.append_run(RunRecord {
                timestamp: String::new(),
                script_id: "desktop-blue-sweep".into(),
                script_name: "桌面一键补蓝扫描".into(),
                action: "sweep".into(),
                ok: true,
                exit_code: 0,
                duration_sec: (start.elapsed().as_secs_f64() * 100.0).round() / 100.0,
                stdout: msg,
                stderr: String::new(),
            }),
            Err(err) => self.store.append_run(RunRecord {
                timestamp: String::new(),
                script_id: "desktop-blue-sweep".into(),
                script_name: "桌面一键补蓝扫描".into(),
                action: "sweep".into(),
                ok: false,
                exit_code: 1,
                duration_sec: (start.elapsed().as_secs_f64() * 100.0).round() / 100.0,
                stdout: String::new(),
                stderr: err,
            }),
        }
    }

    pub fn update_watcher_config(&self, cfg: WatcherConfig) -> String {
        self.store.save_watcher_config(&cfg);
        if let Some(s) = self.store.get_script("desktop-blue-watcher") {
            let (alive, _, _) = self.daemon_live_status(&s);
            if alive {
                let _ = self.stop_daemon(&s);
                thread::sleep(Duration::from_millis(120));
                let _ = self.start_daemon(&s);
                return "监听配置已保存并热重启独立监听进程。".into();
            }
        }
        "监听配置已保存。".into()
    }

    pub fn run_script(&self, s: &ScriptRecord) -> RunRecord {
        if s.id == "desktop-blue-sweep" {
            return self.sweep_blue_folders();
        }
        if s.kind == "daemon" {
            return self.start_daemon(s);
        }
        let start = Instant::now();
        if s.kind == "scheduled_task" && !s.task_name.trim().is_empty() {
            let tp = if s.task_path.trim().is_empty() {
                "\\"
            } else {
                &s.task_path
            };
            return match win_tasks::run_task(&s.task_name, tp) {
                Ok(msg) => self.store.append_run(RunRecord {
                    timestamp: String::new(),
                    script_id: s.id.clone(),
                    script_name: s.name.clone(),
                    action: "start_task".into(),
                    ok: true,
                    exit_code: 0,
                    duration_sec: (start.elapsed().as_secs_f64() * 100.0).round() / 100.0,
                    stdout: msg,
                    stderr: String::new(),
                }),
                Err(err) => self.store.append_run(RunRecord {
                    timestamp: String::new(),
                    script_id: s.id.clone(),
                    script_name: s.name.clone(),
                    action: "start_task".into(),
                    ok: false,
                    exit_code: 1,
                    duration_sec: (start.elapsed().as_secs_f64() * 100.0).round() / 100.0,
                    stdout: String::new(),
                    stderr: err,
                }),
            };
        }

        let p = Path::new(&s.script_path);
        if s.script_path.trim().is_empty() || !p.exists() {
            return self.store.append_run(RunRecord {
                timestamp: String::new(),
                script_id: s.id.clone(),
                script_name: s.name.clone(),
                action: "run".into(),
                ok: false,
                exit_code: 1,
                duration_sec: 0.0,
                stdout: String::new(),
                stderr: format!("脚本文件不存在：{}", s.script_path),
            });
        }

        let ext = p
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let wd = if !s.working_dir.trim().is_empty() {
            Some(s.working_dir.as_str())
        } else {
            p.parent().and_then(|d| d.to_str())
        };
        let extra = s.arguments.trim();

        let (code, stdout, stderr) = match ext.as_str() {
            "ps1" => run_powershell_file(&s.script_path, extra, wd),
            "bat" | "cmd" => {
                let full = if extra.is_empty() {
                    format!("chcp 65001>nul & \"{}\"", s.script_path)
                } else {
                    format!("chcp 65001>nul & \"{}\" {}", s.script_path, extra)
                };
                run_process_hidden("cmd.exe", &["/c".into(), full], wd)
            }
            "py" => {
                let mut a = vec!["run".to_string(), s.script_path.clone()];
                a.extend(split_args(extra));
                run_process_hidden("uv.exe", &a, wd)
            }
            "js" => {
                let mut a = vec![s.script_path.clone()];
                a.extend(split_args(extra));
                run_process_hidden("node.exe", &a, wd)
            }
            "vbs" => {
                let mut a = vec!["//Nologo".to_string(), s.script_path.clone()];
                a.extend(split_args(extra));
                run_process_hidden("cscript.exe", &a, wd)
            }
            _ => {
                let a = split_args(extra);
                run_process_hidden(&s.script_path, &a, wd)
            }
        };

        self.store.append_run(RunRecord {
            timestamp: String::new(),
            script_id: s.id.clone(),
            script_name: s.name.clone(),
            action: "run".into(),
            ok: code == 0,
            exit_code: code,
            duration_sec: (start.elapsed().as_secs_f64() * 100.0).round() / 100.0,
            stdout,
            stderr,
        })
    }

    pub fn read_log_tail(&self, log_path: &str, max_lines: usize) -> String {
        if log_path.trim().is_empty() {
            return "未配置独立日志文件。".into();
        }
        if !Path::new(log_path).exists() {
            return format!("日志文件尚未生成：{log_path}");
        }
        match fs::read(log_path) {
            Ok(bytes) => {
                let text = String::from_utf8_lossy(&bytes);
                let lines: Vec<&str> = text.lines().collect();
                if lines.is_empty() {
                    return "日志文件为空。".into();
                }
                let start = lines.len().saturating_sub(max_lines);
                lines[start..].join("\n")
            }
            Err(err) => format!("读取日志失败：{err}"),
        }
    }

    pub fn clear_log(&self, log_path: &str) -> Result<String, String> {
        if log_path.trim().is_empty() {
            return Err("未配置日志文件。".into());
        }
        fs::write(log_path, "").map_err(|e| e.to_string())?;
        Ok("日志已清空。".into())
    }

    pub fn read_source_preview(&self, script_path: &str) -> String {
        let p = Path::new(script_path);
        if script_path.trim().is_empty() || !p.is_file() {
            return "该条目为内置 Rust 命令或未设置文件路径。".into();
        }
        let ext = p
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if matches!(ext.as_str(), "exe" | "dll" | "msi" | "ico" | "png" | "jpg") {
            return "该目标为编译后的二进制可执行文件，不支持文本源码预览。".into();
        }
        match fs::read(p) {
            Ok(bytes) => {
                let slice = if bytes.len() > 64 * 1024 {
                    &bytes[..64 * 1024]
                } else {
                    &bytes
                };
                String::from_utf8_lossy(slice).to_string()
            }
            Err(err) => format!("读取失败：{err}"),
        }
    }

    pub fn scan_scripts_dir(&self) -> Vec<ScannedScriptFile> {
        let settings = self.store.load_settings();
        let root = PathBuf::from(&settings.scripts_dir);
        let _ = fs::create_dir_all(&root);
        let existing: HashSet<String> = self
            .store
            .load_scripts()
            .into_iter()
            .map(|s| s.script_path.to_lowercase())
            .collect();

        let mut found = Vec::new();
        let exts = ["ps1", "bat", "cmd", "py", "js", "vbs", "exe"];

        fn walk(
            dir: &Path,
            depth: usize,
            exts: &[&str],
            existing: &HashSet<String>,
            out: &mut Vec<ScannedScriptFile>,
        ) {
            if depth > 2 {
                return;
            }
            if let Ok(entries) = fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.is_dir() {
                        let name = p
                            .file_name()
                            .map(|n| n.to_string_lossy().to_lowercase())
                            .unwrap_or_default();
                        if !matches!(
                            name.as_str(),
                            ".git" | "node_modules" | "__pycache__" | "target"
                        ) {
                            walk(&p, depth + 1, exts, existing, out);
                        }
                    } else if p.is_file() {
                        let ext = p
                            .extension()
                            .map(|e| e.to_string_lossy().to_lowercase())
                            .unwrap_or_default();
                        if exts.contains(&ext.as_str()) {
                            let full = p.to_string_lossy().to_string();
                            let name = p
                                .file_stem()
                                .map(|n| n.to_string_lossy().to_string())
                                .unwrap_or_else(|| full.clone());
                            out.push(ScannedScriptFile {
                                name,
                                path: full.clone(),
                                ext,
                                imported: existing.contains(&full.to_lowercase()),
                            });
                        }
                    }
                }
            }
        }

        walk(&root, 0, &exts, &existing, &mut found);
        found
    }

    pub fn open_in_explorer(&self, target_path: &str) -> Result<(), String> {
        if target_path.trim().is_empty() {
            return Err("路径为空".into());
        }
        let p = Path::new(target_path);
        if p.is_file() {
            Command::new("explorer.exe")
                .arg(format!("/select,{target_path}"))
                .spawn()
                .map_err(|e| e.to_string())?;
        } else if p.is_dir() {
            Command::new("explorer.exe")
                .arg(target_path)
                .spawn()
                .map_err(|e| e.to_string())?;
        } else if let Some(parent) = p.parent().filter(|d| d.exists()) {
            Command::new("explorer.exe")
                .arg(parent)
                .spawn()
                .map_err(|e| e.to_string())?;
        } else {
            return Err(format!("路径不存在：{target_path}"));
        }
        Ok(())
    }

    pub fn open_in_editor(&self, target_path: &str) -> Result<(), String> {
        if target_path.trim().is_empty() || !Path::new(target_path).is_file() {
            return Err("文件不存在".into());
        }
        Command::new("notepad.exe")
            .arg(target_path)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}
