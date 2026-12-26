use crate::models::{AppSettings, RunRecord, ScriptRecord, WatcherConfig};
use chrono::Local;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub struct DataStore {
    pub project_root: PathBuf,
    pub data_dir: PathBuf,
    pub pids_dir: PathBuf,
    pub scripts_file: PathBuf,
    pub settings_file: PathBuf,
    pub watcher_config_file: PathBuf,
    pub runs_file: PathBuf,
    pub watcher_log_file: PathBuf,
    pub watcher_pid_file: PathBuf,
    lock: Mutex<()>,
}

impl DataStore {
    pub fn new(project_root: PathBuf) -> Self {
        let data_dir = project_root.join("data");
        let pids_dir = data_dir.join("pids");
        let store = Self {
            scripts_file: data_dir.join("scripts.json"),
            settings_file: data_dir.join("settings.json"),
            watcher_config_file: data_dir.join("watcher.json"),
            runs_file: data_dir.join("runs.jsonl"),
            watcher_log_file: data_dir.join("desktop-blue-watcher.log"),
            watcher_pid_file: data_dir.join("watcher.pid"),
            project_root,
            data_dir,
            pids_dir,
            lock: Mutex::new(()),
        };
        store.ensure_files();
        store
    }

    pub fn default_scripts_dir(&self) -> String {
        self.project_root
            .join("scripts")
            .to_string_lossy()
            .to_string()
    }

    pub fn ensure_files(&self) {
        let _g = self.lock.lock().unwrap();
        let _ = fs::create_dir_all(&self.data_dir);
        let _ = fs::create_dir_all(&self.pids_dir);
        let _ = fs::create_dir_all(self.project_root.join("scripts"));

        if !self.settings_file.exists() {
            let s = AppSettings {
                scripts_dir: self.default_scripts_dir(),
                ..AppSettings::default()
            };
            if let Ok(txt) = serde_json::to_string_pretty(&s) {
                let _ = fs::write(&self.settings_file, txt);
            }
        }
        if !self.watcher_config_file.exists() {
            let wc = WatcherConfig::default();
            if let Ok(txt) = serde_json::to_string_pretty(&wc) {
                let _ = fs::write(&self.watcher_config_file, txt);
            }
        }
        if !self.scripts_file.exists() {
            let defaults = self.default_scripts();
            if let Ok(txt) = serde_json::to_string_pretty(&defaults) {
                let _ = fs::write(&self.scripts_file, txt);
            }
        }
        if !self.runs_file.exists() {
            let _ = fs::write(&self.runs_file, "");
        }
    }

    fn default_scripts(&self) -> Vec<ScriptRecord> {
        let watcher_exe = self.project_root.join("blue-folder-watcher.exe");
        vec![
            ScriptRecord {
                id: "desktop-blue-watcher".into(),
                name: "桌面蓝文件夹自动监听".into(),
                description: "独立 Rust 守护进程（~1.4 MB）：监听目录新建文件夹并自动应用 FolderPainter 图标，关闭 WinScript 后继续在后台运行。".into(),
                kind: "daemon".into(),
                category: "桌面美化".into(),
                script_path: watcher_exe.to_string_lossy().to_string(),
                working_dir: self.project_root.to_string_lossy().to_string(),
                arguments: String::new(),
                log_path: self.watcher_log_file.to_string_lossy().to_string(),
                pid_file: self.watcher_pid_file.to_string_lossy().to_string(),
                task_name: "DesktopBlueWatcher".into(),
                task_path: "\\MyAutomations\\".into(),
                builtin: true,
            },
            ScriptRecord {
                id: "desktop-blue-sweep".into(),
                name: "桌面一键补蓝扫描".into(),
                description: "内置纯 Rust 扫描器：扫描监听目录中所有缺少 desktop.ini 的文件夹并批量补刷自定义图标。".into(),
                kind: "manual".into(),
                category: "桌面美化".into(),
                script_path: String::new(),
                working_dir: self.project_root.to_string_lossy().to_string(),
                arguments: String::new(),
                log_path: self
                    .data_dir
                    .join("desktop-blue-sweep.log")
                    .to_string_lossy()
                    .to_string(),
                pid_file: String::new(),
                task_name: String::new(),
                task_path: "\\".into(),
                builtin: true,
            },
        ]
    }

    pub fn load_settings(&self) -> AppSettings {
        let _g = self.lock.lock().unwrap();
        let def_scripts = self.default_scripts_dir();
        if let Ok(txt) = fs::read_to_string(&self.settings_file) {
            if let Ok(mut s) = serde_json::from_str::<AppSettings>(&txt) {
                if s.port == 0 {
                    s.port = 47820;
                }
                if s.theme != "dark" {
                    s.theme = "light".into();
                }
                if s.scripts_dir.trim().is_empty() {
                    s.scripts_dir = def_scripts;
                }
                return s;
            }
        }
        AppSettings {
            scripts_dir: def_scripts,
            ..AppSettings::default()
        }
    }

    pub fn save_settings(&self, s: &AppSettings) {
        let _g = self.lock.lock().unwrap();
        let _ = fs::create_dir_all(&self.data_dir);
        if let Ok(txt) = serde_json::to_string_pretty(s) {
            let _ = fs::write(&self.settings_file, txt);
        }
    }

    pub fn load_watcher_config(&self) -> WatcherConfig {
        let _g = self.lock.lock().unwrap();
        if let Ok(txt) = fs::read_to_string(&self.watcher_config_file) {
            if let Ok(mut cfg) = serde_json::from_str::<WatcherConfig>(&txt) {
                if cfg.watch_dirs.is_empty() {
                    cfg.watch_dirs = WatcherConfig::default().watch_dirs;
                }
                if cfg.icon_value.trim().is_empty() {
                    let def = WatcherConfig::default();
                    cfg.icon_mode = def.icon_mode;
                    cfg.icon_value = def.icon_value;
                }
                return cfg;
            }
        }
        WatcherConfig::default()
    }

    pub fn save_watcher_config(&self, cfg: &WatcherConfig) {
        let _g = self.lock.lock().unwrap();
        let _ = fs::create_dir_all(&self.data_dir);
        if let Ok(txt) = serde_json::to_string_pretty(cfg) {
            let _ = fs::write(&self.watcher_config_file, txt);
        }
    }

    pub fn load_scripts(&self) -> Vec<ScriptRecord> {
        let _g = self.lock.lock().unwrap();
        if let Ok(txt) = fs::read_to_string(&self.scripts_file) {
            if let Ok(list) = serde_json::from_str::<Vec<ScriptRecord>>(&txt) {
                return list;
            }
        }
        let defaults = self.default_scripts();
        if let Ok(txt) = serde_json::to_string_pretty(&defaults) {
            let _ = fs::write(&self.scripts_file, txt);
        }
        defaults
    }

    pub fn save_scripts(&self, scripts: &[ScriptRecord]) {
        let _g = self.lock.lock().unwrap();
        let _ = fs::create_dir_all(&self.data_dir);
        if let Ok(txt) = serde_json::to_string_pretty(scripts) {
            let _ = fs::write(&self.scripts_file, txt);
        }
    }

    pub fn get_script(&self, id: &str) -> Option<ScriptRecord> {
        self.load_scripts().into_iter().find(|s| s.id == id)
    }

    pub fn add_script(&self, mut rec: ScriptRecord) -> ScriptRecord {
        let mut scripts = self.load_scripts();
        if rec.id.trim().is_empty() {
            let ts = Local::now().timestamp_millis() as u64;
            rec.id = format!("custom-{:x}", ts & 0xFFFF_FFFF);
        }
        if rec.working_dir.trim().is_empty() && !rec.script_path.trim().is_empty() {
            if let Some(parent) = Path::new(&rec.script_path).parent() {
                rec.working_dir = parent.to_string_lossy().to_string();
            }
        }
        if rec.category.trim().is_empty() {
            rec.category = "自定义".into();
        }
        if rec.task_path.trim().is_empty() {
            rec.task_path = "\\".into();
        }
        if rec.kind == "daemon" {
            if rec.pid_file.trim().is_empty() {
                rec.pid_file = self
                    .pids_dir
                    .join(format!("{}.pid", rec.id))
                    .to_string_lossy()
                    .to_string();
            }
            if rec.task_name.trim().is_empty() {
                rec.task_name = format!("Daemon_{}", rec.id);
                rec.task_path = "\\MyAutomations\\".into();
            }
        }
        scripts.push(rec.clone());
        self.save_scripts(&scripts);
        rec
    }

    pub fn update_script(&self, id: &str, updated: ScriptRecord) -> Option<ScriptRecord> {
        let mut scripts = self.load_scripts();
        let mut result = None;
        for s in &mut scripts {
            if s.id == id {
                s.name = updated.name;
                s.description = updated.description;
                s.category = if updated.category.trim().is_empty() {
                    "自定义".into()
                } else {
                    updated.category
                };
                if !s.builtin {
                    s.kind = updated.kind;
                    s.script_path = updated.script_path;
                    s.task_name = updated.task_name;
                    s.task_path = if updated.task_path.trim().is_empty() {
                        "\\".into()
                    } else {
                        updated.task_path
                    };
                }
                s.working_dir = updated.working_dir;
                s.arguments = updated.arguments;
                s.log_path = updated.log_path;
                result = Some(s.clone());
                break;
            }
        }
        if result.is_some() {
            self.save_scripts(&scripts);
        }
        result
    }

    pub fn delete_script(&self, id: &str) -> bool {
        let mut scripts = self.load_scripts();
        let before = scripts.len();
        scripts.retain(|s| s.id != id);
        if scripts.len() != before {
            self.save_scripts(&scripts);
            return true;
        }
        false
    }

    pub fn append_run(&self, mut entry: RunRecord) -> RunRecord {
        if entry.timestamp.trim().is_empty() {
            entry.timestamp = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        }
        let _g = self.lock.lock().unwrap();
        let _ = fs::create_dir_all(&self.data_dir);
        if let Ok(line) = serde_json::to_string(&entry) {
            if let Ok(mut fh) = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.runs_file)
            {
                let _ = writeln!(fh, "{line}");
            }
        }
        entry
    }

    pub fn get_runs(&self, script_id: Option<&str>, limit: usize) -> Vec<RunRecord> {
        let _g = self.lock.lock().unwrap();
        let content = fs::read_to_string(&self.runs_file).unwrap_or_default();
        let mut out = Vec::new();
        for line in content.lines().rev() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(rec) = serde_json::from_str::<RunRecord>(trimmed) {
                if let Some(sid) = script_id {
                    if rec.script_id != sid {
                        continue;
                    }
                }
                out.push(rec);
                if out.len() >= limit {
                    break;
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn store_crud_roundtrip() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let tmp = std::env::temp_dir().join(format!("winscript-store-test-{stamp}"));
        let store = DataStore::new(tmp.clone());

        assert!(store.load_scripts().len() >= 2);
        let added = store.add_script(ScriptRecord {
            id: String::new(),
            name: "测试脚本".into(),
            description: "desc".into(),
            kind: "manual".into(),
            category: "测试".into(),
            script_path: r"C:\test.ps1".into(),
            working_dir: String::new(),
            arguments: String::new(),
            log_path: String::new(),
            pid_file: String::new(),
            task_name: String::new(),
            task_path: "\\".into(),
            builtin: false,
        });
        assert!(store.get_script(&added.id).is_some());
        assert!(store.delete_script(&added.id));
        assert!(store.get_script(&added.id).is_none());

        let _ = fs::remove_dir_all(&tmp);
    }
}
