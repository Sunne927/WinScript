use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub fn default_desktop_dir() -> String {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        let desktop = PathBuf::from(profile).join("Desktop");
        if desktop.exists() {
            return desktop.to_string_lossy().to_string();
        }
    }
    String::new()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default)]
    pub close_to_tray: bool,
    #[serde(default = "default_theme")]
    pub theme: String, // "light" | "dark"
    #[serde(default)]
    pub scripts_dir: String,
}

fn default_port() -> u16 {
    47820
}
fn default_theme() -> String {
    "light".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            port: default_port(),
            close_to_tray: false,
            theme: default_theme(),
            scripts_dir: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WatcherConfig {
    #[serde(default = "default_watch_dirs")]
    pub watch_dirs: Vec<String>,
    #[serde(default)]
    pub include_subdirectories: bool,
    #[serde(default = "default_icon_mode")]
    pub icon_mode: String, // "icon_id" | "preset"
    #[serde(default = "default_icon_id")]
    pub icon_value: String,
}

fn default_watch_dirs() -> Vec<String> {
    let d = default_desktop_dir();
    if d.is_empty() {
        Vec::new()
    } else {
        vec![d]
    }
}
fn default_icon_mode() -> String {
    "icon_id".to_string()
}
fn default_icon_id() -> String {
    "55664942-2e65-4098-8e65-b46cf578f011".to_string()
}

impl Default for WatcherConfig {
    fn default() -> Self {
        Self {
            watch_dirs: default_watch_dirs(),
            include_subdirectories: false,
            icon_mode: default_icon_mode(),
            icon_value: default_icon_id(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScriptRecord {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_kind")]
    pub kind: String, // "daemon" | "scheduled_task" | "manual"
    #[serde(default = "default_category")]
    pub category: String,
    #[serde(default)]
    pub script_path: String,
    #[serde(default)]
    pub working_dir: String,
    #[serde(default)]
    pub arguments: String,
    #[serde(default)]
    pub log_path: String,
    #[serde(default)]
    pub pid_file: String,
    #[serde(default)]
    pub task_name: String,
    #[serde(default = "default_task_path")]
    pub task_path: String,
    #[serde(default)]
    pub builtin: bool,
}

fn default_kind() -> String {
    "manual".to_string()
}
fn default_category() -> String {
    "自定义".to_string()
}
fn default_task_path() -> String {
    "\\".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunRecord {
    pub timestamp: String,
    pub script_id: String,
    pub script_name: String,
    pub action: String,
    pub ok: bool,
    pub exit_code: i32,
    pub duration_sec: f64,
    pub stdout: String,
    pub stderr: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduledTaskItem {
    pub task_name: String,
    pub task_path: String,
    pub state: String, // "Running" | "Ready" | "Disabled" | "Queued" | "Unknown"
    pub triggers: String,
    pub action: String,
    pub last_run: String,
    pub next_run: String,
}

impl ScheduledTaskItem {
    pub fn key(&self) -> String {
        format!("{}{}", self.task_path, self.task_name).to_lowercase()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartupItem {
    pub name: String,
    pub command: String,
    pub source: String,
    pub location: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderPainterChoice {
    pub mode: String,  // "icon_id" | "preset"
    pub value: String, // uuid or preset slug
    pub label: String,
}

impl std::fmt::Display for FolderPainterChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.label)
    }
}

#[derive(Debug, Clone)]
pub struct ScannedScriptFile {
    pub name: String,
    pub path: String,
    pub ext: String,
    pub imported: bool,
}

#[derive(Debug, Clone)]
pub struct EnrichedScript {
    pub record: ScriptRecord,
    pub file_exists: bool,
    pub running: bool,
    pub pid: Option<u32>,
    pub memory_mb: Option<f64>,
    pub autostart_enabled: bool,
    pub task_info: Option<ScheduledTaskItem>,
    pub last_run: Option<RunRecord>,
    pub status_label: String,
    pub status_tone: StatusTone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusTone {
    Ok,
    Warn,
    Error,
    Neutral,
}
