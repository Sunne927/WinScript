use crate::message::{Message, Shortcut};
use crate::theme::{self, AppThemeMode};
use crate::tray::{self, TrayCommand};
use iced::keyboard::{self, key::Named, Key, Modifiers};
use iced::widget::operation;
use iced::{window, Size, Subscription, Task, Theme};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tray_icon::TrayIcon;
use winscript_core::{
    current_memory_mb, AppSettings, DataStore, EnrichedScript, FolderPainterChoice, RunRecord,
    ScannedScriptFile, ScheduledTaskItem, ScriptEngine, ScriptRecord, StartupItem, WatcherConfig,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Scripts,
    Logs,
    AllTasks,
    Startup,
    Settings,
}

impl Page {
    pub fn breadcrumb(self) -> (&'static str, &'static str) {
        match self {
            Page::Scripts => ("脚本管理", "全部脚本"),
            Page::Logs => ("脚本管理", "执行日志"),
            Page::AllTasks => ("系统查看", "Windows 计划任务"),
            Page::Startup => ("系统查看", "Windows 启动项"),
            Page::Settings => ("软件设置", "软件设置"),
        }
    }

    pub fn supports_search(self) -> bool {
        matches!(
            self,
            Page::Scripts | Page::Logs | Page::AllTasks | Page::Startup
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptFilter {
    All,
    Active,
    Daemon,
    Scheduled,
    Manual,
}

impl ScriptFilter {
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "全部",
            Self::Active => "运行中",
            Self::Daemon => "常驻守护",
            Self::Scheduled => "定时任务",
            Self::Manual => "手动脚本",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawerTab {
    Output,
    LogFile,
    Source,
    Config,
}

#[derive(Debug, Clone)]
pub struct DrawerState {
    pub script_id: String,
    pub tab: DrawerTab,
    pub log_content: String,
    pub source_content: String,
    pub auto_refresh: bool,
    pub loading: bool,
}

#[derive(Debug, Clone)]
pub struct ScriptForm {
    pub editing_id: Option<String>,
    pub name: String,
    pub description: String,
    pub kind: String,
    pub category: String,
    pub script_path: String,
    pub working_dir: String,
    pub arguments: String,
    pub log_path: String,
    pub pid_file: String,
    pub task_name: String,
    pub task_path: String,
}

impl ScriptForm {
    pub fn blank() -> Self {
        Self {
            editing_id: None,
            name: String::new(),
            description: String::new(),
            kind: "manual".into(),
            category: "工具".into(),
            script_path: String::new(),
            working_dir: String::new(),
            arguments: String::new(),
            log_path: String::new(),
            pid_file: String::new(),
            task_name: String::new(),
            task_path: "\\".into(),
        }
    }

    pub fn from_record(r: &ScriptRecord) -> Self {
        Self {
            editing_id: Some(r.id.clone()),
            name: r.name.clone(),
            description: r.description.clone(),
            kind: r.kind.clone(),
            category: r.category.clone(),
            script_path: r.script_path.clone(),
            working_dir: r.working_dir.clone(),
            arguments: r.arguments.clone(),
            log_path: r.log_path.clone(),
            pid_file: r.pid_file.clone(),
            task_name: r.task_name.clone(),
            task_path: if r.task_path.is_empty() {
                "\\".into()
            } else {
                r.task_path.clone()
            },
        }
    }

    pub fn to_record(&self, existing: Option<&ScriptRecord>) -> ScriptRecord {
        ScriptRecord {
            id: self.editing_id.clone().unwrap_or_default(),
            name: self.name.trim().to_string(),
            description: self.description.trim().to_string(),
            kind: self.kind.clone(),
            category: if self.category.trim().is_empty() {
                "自定义".into()
            } else {
                self.category.trim().to_string()
            },
            script_path: self.script_path.trim().to_string(),
            working_dir: self.working_dir.trim().to_string(),
            arguments: self.arguments.trim().to_string(),
            log_path: self.log_path.trim().to_string(),
            pid_file: self.pid_file.trim().to_string(),
            task_name: self.task_name.trim().to_string(),
            task_path: if self.task_path.trim().is_empty() {
                "\\".into()
            } else {
                self.task_path.trim().to_string()
            },
            builtin: existing.map(|e| e.builtin).unwrap_or(false),
        }
    }
}

#[derive(Debug, Clone)]
pub struct ConfirmDialog {
    pub script_id: String,
    pub script_name: String,
}

#[derive(Debug, Clone)]
pub struct Toast {
    pub message: String,
    pub is_error: bool,
    pub created_at: Instant,
}

#[derive(Debug, Clone)]
pub struct AnimState {
    pub drawer_t: f32,
    pub drawer_target: f32,
    pub modal_t: f32,
    pub modal_target: f32,
    pub last_tick: Instant,
}

impl AnimState {
    pub fn new() -> Self {
        Self {
            drawer_t: 0.0,
            drawer_target: 0.0,
            modal_t: 0.0,
            modal_target: 0.0,
            last_tick: Instant::now(),
        }
    }

    pub fn is_animating(&self) -> bool {
        (self.drawer_t - self.drawer_target).abs() > 0.02
            || (self.modal_t - self.modal_target).abs() > 0.02
    }

    pub fn step(&mut self, now: Instant) {
        let dt = now
            .saturating_duration_since(self.last_tick)
            .as_secs_f32()
            .clamp(0.001, 0.05);
        self.last_tick = now;

        // Snappy ~100ms settle so software tiny-skia stays crisp and low-CPU.
        let k_drawer = 1.0 - (-28.0 * dt).exp();
        let k_modal = 1.0 - (-32.0 * dt).exp();

        self.drawer_t += (self.drawer_target - self.drawer_t) * k_drawer;
        if (self.drawer_t - self.drawer_target).abs() <= 0.02 {
            self.drawer_t = self.drawer_target;
        }

        self.modal_t += (self.modal_target - self.modal_t) * k_modal;
        if (self.modal_t - self.modal_target).abs() <= 0.02 {
            self.modal_t = self.modal_target;
        }
    }
}

pub struct App {
    pub engine: Arc<ScriptEngine>,
    pub window_id: Option<window::Id>,
    pub is_maximized: bool,
    pub _tray: Option<TrayIcon>,

    pub page: Page,
    pub script_filter: ScriptFilter,
    pub theme_mode: AppThemeMode,
    pub settings: AppSettings,
    pub scripts_dir_draft: String,
    pub watcher_config: WatcherConfig,
    pub fp_choices: Vec<FolderPainterChoice>,

    pub scripts: Vec<EnrichedScript>,
    pub runs: Vec<RunRecord>,
    pub all_tasks: Vec<ScheduledTaskItem>,
    pub startup_items: Vec<StartupItem>,
    pub scanned_files: Vec<ScannedScriptFile>,

    pub loading_tasks: bool,
    pub loading_startup: bool,
    pub busy_script_id: Option<String>,
    pub memory_mb: f64,
    pub search_query: String,

    pub drawer: Option<DrawerState>,
    pub modal_form: Option<ScriptForm>,
    pub confirm_delete: Option<ConfirmDialog>,
    pub toast: Option<Toast>,
    pub anim: AnimState,
}

/// Runs synchronous Win32 / COM / filesystem work on a dedicated OS thread
/// so the UI and async executor threads never stall.
fn run_blocking<T, M>(
    work: impl FnOnce() -> T + Send + 'static,
    map: impl Fn(T) -> M + Send + 'static,
) -> Task<M>
where
    T: Send + 'static,
    M: Send + 'static,
{
    Task::future(async move {
        let (tx, rx) = iced::futures::channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = tx.send(work());
        });
        rx.await.ok()
    })
    .and_then(move |v| Task::done(map(v)))
}

fn project_root_dir() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            if dir.join("data").exists() || dir.join("assets").exists() {
                return dir.to_path_buf();
            }
            // During `cargo run` from target/debug or target/release
            if let Some(grand) = dir.parent().and_then(|p| p.parent()) {
                if grand.join("Cargo.toml").exists() {
                    return grand.to_path_buf();
                }
            }
            return dir.to_path_buf();
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub fn main_window_settings() -> window::Settings {
    window::Settings {
        size: Size::new(1120.0, 740.0),
        min_size: Some(Size::new(860.0, 560.0)),
        decorations: false,
        resizable: true,
        transparent: false,
        exit_on_close_request: false,
        icon: tray::decode_window_icon(),
        ..Default::default()
    }
}

impl App {
    pub fn boot() -> (Self, Task<Message>) {
        let root = project_root_dir();
        let store = Arc::new(DataStore::new(root));
        let settings = store.load_settings();
        let watcher_config = store.load_watcher_config();
        let theme_mode = if settings.theme == "dark" {
            AppThemeMode::Dark
        } else {
            AppThemeMode::Light
        };
        let scripts_dir_draft = settings.scripts_dir.clone();
        let engine = Arc::new(ScriptEngine::new(store));

        // Create tray icon on the iced UI thread.
        let tray = tray::create_tray_icon();

        let start_minimized = std::env::args()
            .any(|a| a.eq_ignore_ascii_case("--minimized") || a.eq_ignore_ascii_case("--tray"));

        let (window_id, open_task) = if start_minimized {
            (None, Task::none())
        } else {
            let (id, task) = window::open(main_window_settings());
            (Some(id), task.map(Message::WindowOpened))
        };

        // Populate scripts and runs instantaneously (~1ms) so Frame 1 renders full content
        // with zero empty-state wait; COM Task Scheduler refreshes asynchronously right after.
        let initial_scripts = engine.get_enriched_scripts_fast();
        let initial_runs = engine.store.get_runs(None, 80);

        let app = Self {
            engine: Arc::clone(&engine),
            window_id,
            is_maximized: false,
            _tray: tray,
            page: Page::Scripts,
            script_filter: ScriptFilter::All,
            theme_mode,
            settings,
            scripts_dir_draft,
            watcher_config,
            fp_choices: Vec::new(),
            scripts: initial_scripts,
            runs: initial_runs,
            all_tasks: Vec::new(),
            startup_items: Vec::new(),
            scanned_files: Vec::new(),
            loading_tasks: true,
            loading_startup: true,
            busy_script_id: None,
            memory_mb: current_memory_mb(),
            search_query: String::new(),
            drawer: None,
            modal_form: None,
            confirm_delete: None,
            toast: None,
            anim: AnimState::new(),
        };

        // Run a single COM task enumeration + startup/choices/dir scan in parallel off-thread.
        let e2 = Arc::clone(&engine);
        let load_tasks = run_blocking(move || e2.get_tasks(true), Message::TasksLoaded);

        let e3 = Arc::clone(&engine);
        let load_startup = run_blocking(move || e3.list_startup_items(), Message::StartupLoaded);

        let e4 = Arc::clone(&engine);
        let load_choices = run_blocking(
            move || e4.list_folderpainter_choices(),
            Message::ChoicesLoaded,
        );

        let e5 = Arc::clone(&engine);
        let load_scan = run_blocking(move || e5.scan_scripts_dir(), Message::ScannedDirLoaded);

        (
            app,
            Task::batch([open_task, load_tasks, load_startup, load_choices, load_scan]),
        )
    }

    pub fn title(&self, _window: window::Id) -> String {
        "WinScript".to_string()
    }

    pub fn theme(&self, _window: window::Id) -> Theme {
        theme::iced_theme(self.theme_mode)
    }

    pub fn show_toast(&mut self, msg: impl Into<String>, is_error: bool) {
        self.toast = Some(Toast {
            message: msg.into(),
            is_error,
            created_at: Instant::now(),
        });
    }

    pub fn selected_script(&self) -> Option<&EnrichedScript> {
        let id = self.drawer.as_ref()?.script_id.as_str();
        self.scripts.iter().find(|s| s.record.id == id)
    }

    fn reload_core_task(&self) -> Task<Message> {
        let engine = Arc::clone(&self.engine);
        run_blocking(
            move || {
                let scripts = engine.get_enriched_scripts();
                let runs = engine.store.get_runs(None, 80);
                let memory_mb = current_memory_mb();
                (scripts, runs, memory_mb)
            },
            |(scripts, runs, memory_mb)| Message::DataLoaded {
                scripts,
                runs,
                memory_mb,
            },
        )
    }

    fn reload_tasks_task(&self, force: bool) -> Task<Message> {
        let engine = Arc::clone(&self.engine);
        run_blocking(move || engine.get_tasks(force), Message::TasksLoaded)
    }

    fn reload_drawer_content_task(&self) -> Task<Message> {
        let Some(drawer) = &self.drawer else {
            return Task::none();
        };
        let Some(script) = self
            .scripts
            .iter()
            .find(|s| s.record.id == drawer.script_id)
        else {
            return Task::none();
        };
        let engine = Arc::clone(&self.engine);
        match drawer.tab {
            DrawerTab::LogFile => {
                let log_path = script.record.log_path.clone();
                Task::perform(
                    async move { engine.read_log_tail(&log_path, 260) },
                    Message::DrawerLogLoaded,
                )
            }
            DrawerTab::Source => {
                let script_path = script.record.script_path.clone();
                Task::perform(
                    async move { engine.read_source_preview(&script_path) },
                    Message::DrawerSourceLoaded,
                )
            }
            DrawerTab::Output | DrawerTab::Config => Task::none(),
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WindowOpened(id) => {
                self.window_id = Some(id);
                Task::batch([
                    window::gain_focus(id),
                    window::raw_id::<Message>(id).map(Message::WindowRawId),
                ])
            }
            Message::WindowRawId(hwnd) => {
                tray::apply_win11_rounded_corners(hwnd, self.theme_mode == AppThemeMode::Dark);
                Task::none()
            }
            Message::WindowCloseRequested(id) => {
                if self.settings.close_to_tray {
                    self.window_id = None;
                    window::close(id)
                } else {
                    iced::exit()
                }
            }
            Message::WindowDrag => {
                if let Some(id) = self.window_id {
                    window::drag(id)
                } else {
                    Task::none()
                }
            }
            Message::WindowMinimize => {
                if let Some(id) = self.window_id {
                    window::minimize(id, true)
                } else {
                    Task::none()
                }
            }
            Message::WindowToggleMaximize => {
                if let Some(id) = self.window_id {
                    Task::batch([
                        window::toggle_maximize(id),
                        window::is_maximized(id).map(Message::WindowMaximizedQueried),
                    ])
                } else {
                    Task::none()
                }
            }
            Message::WindowMaximizedQueried(max) => {
                self.is_maximized = max;
                Task::none()
            }
            Message::WindowClose => {
                if let Some(id) = self.window_id {
                    if self.settings.close_to_tray {
                        self.window_id = None;
                        window::close(id)
                    } else {
                        iced::exit()
                    }
                } else {
                    iced::exit()
                }
            }
            Message::Tray(cmd) => match cmd {
                TrayCommand::ShowWindow => {
                    if let Some(id) = self.window_id {
                        Task::batch([window::minimize(id, false), window::gain_focus(id)])
                    } else {
                        let (id, task) = window::open(main_window_settings());
                        self.window_id = Some(id);
                        task.map(Message::WindowOpened)
                    }
                }
                TrayCommand::SweepBlue => {
                    let engine = Arc::clone(&self.engine);
                    Task::perform(
                        async move {
                            let run = engine.sweep_blue_folders();
                            let toast = if run.ok {
                                run.stdout
                                    .lines()
                                    .last()
                                    .unwrap_or("补蓝扫描完成")
                                    .to_string()
                            } else {
                                format!("补蓝失败：{}", run.stderr)
                            };
                            (run, toast)
                        },
                        |(run, toast)| Message::ScriptActionFinished { run, toast },
                    )
                }
                TrayCommand::ExitApp => iced::exit(),
            },
            Message::AnimationFrame(now) => {
                self.anim.step(now);
                if self.anim.drawer_target == 0.0 && self.anim.drawer_t == 0.0 {
                    self.drawer = None;
                }
                if self.anim.modal_target == 0.0 && self.anim.modal_t == 0.0 {
                    self.modal_form = None;
                    self.confirm_delete = None;
                }
                Task::none()
            }
            Message::KeyboardShortcut(sc) => match sc {
                Shortcut::NewScript => self.update(Message::OpenAddScriptModal),
                Shortcut::Refresh => self.update(Message::RefreshAll),
                Shortcut::Settings => self.update(Message::Navigate(Page::Settings)),
                Shortcut::Escape => {
                    if self.confirm_delete.is_some() {
                        self.update(Message::CancelConfirm)
                    } else if self.modal_form.is_some() {
                        self.update(Message::CloseModal)
                    } else if self.drawer.is_some() {
                        self.update(Message::CloseDrawer)
                    } else {
                        Task::none()
                    }
                }
            },
            Message::TickLogRefresh => {
                if let Some(d) = &self.drawer {
                    if d.tab == DrawerTab::LogFile && d.auto_refresh {
                        return self.reload_drawer_content_task();
                    }
                }
                Task::none()
            }
            Message::TickToast => {
                if let Some(t) = &self.toast {
                    if t.created_at.elapsed() >= Duration::from_secs(3) {
                        self.toast = None;
                    }
                }
                Task::none()
            }

            Message::Navigate(p) => {
                if self.page != p {
                    self.page = p;
                    self.search_query.clear();
                }
                if p == Page::Settings {
                    let engine = Arc::clone(&self.engine);
                    return run_blocking(
                        move || engine.scan_scripts_dir(),
                        Message::ScannedDirLoaded,
                    );
                }
                Task::none()
            }
            Message::SelectFilter(f) => {
                self.script_filter = f;
                Task::none()
            }
            Message::SearchChanged(q) => {
                self.search_query = q;
                Task::none()
            }
            Message::ToggleTheme => {
                self.theme_mode = match self.theme_mode {
                    AppThemeMode::Light => AppThemeMode::Dark,
                    AppThemeMode::Dark => AppThemeMode::Light,
                };
                self.settings.theme = match self.theme_mode {
                    AppThemeMode::Light => "light".into(),
                    AppThemeMode::Dark => "dark".into(),
                };
                self.engine.store.save_settings(&self.settings);
                if let Some(id) = self.window_id {
                    window::raw_id::<Message>(id).map(Message::WindowRawId)
                } else {
                    Task::none()
                }
            }

            Message::RefreshAll => {
                self.loading_tasks = true;
                self.loading_startup = true;
                let e_start = Arc::clone(&self.engine);
                Task::batch([
                    self.reload_core_task(),
                    self.reload_tasks_task(true),
                    Task::perform(
                        async move { e_start.list_startup_items() },
                        Message::StartupLoaded,
                    ),
                ])
            }
            Message::DataLoaded {
                scripts,
                runs,
                memory_mb,
            } => {
                self.scripts = scripts;
                self.runs = runs;
                self.memory_mb = memory_mb;
                self.busy_script_id = None;
                Task::none()
            }
            Message::TasksLoaded(tasks) => {
                self.all_tasks = tasks;
                self.loading_tasks = false;
                self.reload_core_task()
            }
            Message::StartupLoaded(items) => {
                self.startup_items = items;
                self.loading_startup = false;
                Task::none()
            }
            Message::ChoicesLoaded(choices) => {
                self.fp_choices = choices;
                Task::none()
            }
            Message::ScannedDirLoaded(files) => {
                self.scanned_files = files;
                Task::none()
            }

            Message::ToggleDaemon(id, enable) => {
                let Some(script) = self.scripts.iter().find(|s| s.record.id == id) else {
                    return Task::none();
                };
                self.busy_script_id = Some(id);
                let rec = script.record.clone();
                let engine = Arc::clone(&self.engine);
                run_blocking(
                    move || {
                        let run = if enable {
                            engine.start_daemon(&rec)
                        } else {
                            engine.stop_daemon(&rec)
                        };
                        let auto_res = if run.ok || !enable {
                            engine.toggle_daemon_autostart(&rec, enable)
                        } else {
                            Ok(String::new())
                        };
                        let toast = if run.ok {
                            match (enable, auto_res) {
                                (true, Ok(_)) => {
                                    format!("已开启后台常驻并设为开机自启：{}", rec.name)
                                }
                                (true, Err(e)) => {
                                    format!("已启动后台进程，但开机自启设置失败：{e}")
                                }
                                (false, Ok(_)) => format!("已停止后台并取消开机自启：{}", rec.name),
                                (false, Err(e)) => format!("已停止后台，但取消自启失败：{e}"),
                            }
                        } else {
                            format!("操作失败：{}", run.stderr)
                        };
                        (run, toast)
                    },
                    |(run, toast)| Message::ScriptActionFinished { run, toast },
                )
            }
            Message::ToggleDaemonAutostart(id, enable) => {
                let Some(script) = self.scripts.iter().find(|s| s.record.id == id) else {
                    return Task::none();
                };
                self.busy_script_id = Some(id);
                let rec = script.record.clone();
                let engine = Arc::clone(&self.engine);
                Task::perform(
                    async move { engine.toggle_daemon_autostart(&rec, enable) },
                    Message::SimpleActionFinished,
                )
            }
            Message::RunScript(id) => {
                let Some(script) = self.scripts.iter().find(|s| s.record.id == id) else {
                    return Task::none();
                };
                self.busy_script_id = Some(id);
                let rec = script.record.clone();
                let engine = Arc::clone(&self.engine);
                Task::perform(
                    async move {
                        let run = engine.run_script(&rec);
                        let toast = if run.ok {
                            format!("执行完成：{} ({:.2}s)", rec.name, run.duration_sec)
                        } else {
                            format!("执行异常：{}", rec.name)
                        };
                        (run, toast)
                    },
                    |(run, toast)| Message::ScriptActionFinished { run, toast },
                )
            }
            Message::SweepBlueNow => {
                self.busy_script_id = Some("desktop-blue-sweep".into());
                let engine = Arc::clone(&self.engine);
                Task::perform(
                    async move {
                        let run = engine.sweep_blue_folders();
                        let toast = if run.ok {
                            run.stdout
                                .lines()
                                .last()
                                .unwrap_or("补蓝扫描完成")
                                .to_string()
                        } else {
                            format!("补蓝失败：{}", run.stderr)
                        };
                        (run, toast)
                    },
                    |(run, toast)| Message::ScriptActionFinished { run, toast },
                )
            }
            Message::ScriptActionFinished { run, toast } => {
                let refresh_tasks = matches!(run.action.as_str(), "start_daemon" | "stop_daemon");
                self.show_toast(toast, !run.ok);
                self.busy_script_id = None;
                let refresh_drawer = self.reload_drawer_content_task();
                if refresh_tasks {
                    Task::batch([
                        self.reload_core_task(),
                        self.reload_tasks_task(true),
                        refresh_drawer,
                    ])
                } else {
                    Task::batch([self.reload_core_task(), refresh_drawer])
                }
            }
            Message::ToggleScheduledTask {
                task_name,
                task_path,
                enable,
            } => {
                let engine = Arc::clone(&self.engine);
                Task::perform(
                    async move { engine.toggle_scheduled_task(&task_name, &task_path, enable) },
                    Message::SimpleActionFinished,
                )
            }
            Message::RunScheduledTask {
                task_name,
                task_path,
            } => {
                let engine = Arc::clone(&self.engine);
                Task::perform(
                    async move {
                        let rec = ScriptRecord {
                            id: format!("task-{}", task_name),
                            name: task_name.clone(),
                            description: String::new(),
                            kind: "scheduled_task".into(),
                            category: "系统".into(),
                            script_path: String::new(),
                            working_dir: String::new(),
                            arguments: String::new(),
                            log_path: String::new(),
                            pid_file: String::new(),
                            task_name,
                            task_path,
                            builtin: false,
                        };
                        let run = engine.run_script(&rec);
                        if run.ok {
                            Ok(run.stdout)
                        } else {
                            Err(run.stderr)
                        }
                    },
                    Message::SimpleActionFinished,
                )
            }
            Message::SimpleActionFinished(res) => {
                match res {
                    Ok(msg) => self.show_toast(msg, false),
                    Err(err) => self.show_toast(err, true),
                }
                self.busy_script_id = None;
                Task::batch([self.reload_tasks_task(true), self.reload_core_task()])
            }

            // Drawer
            Message::OpenDrawer(id) => {
                self.drawer = Some(DrawerState {
                    script_id: id,
                    tab: DrawerTab::Output,
                    log_content: String::new(),
                    source_content: String::new(),
                    auto_refresh: false,
                    loading: false,
                });
                self.anim.drawer_target = 1.0;
                self.anim.last_tick = Instant::now();
                Task::none()
            }
            Message::CloseDrawer => {
                self.anim.drawer_target = 0.0;
                self.anim.last_tick = Instant::now();
                Task::none()
            }
            Message::SelectDrawerTab(tab) => {
                if let Some(d) = &mut self.drawer {
                    d.tab = tab;
                    d.loading = matches!(tab, DrawerTab::LogFile | DrawerTab::Source);
                }
                self.reload_drawer_content_task()
            }
            Message::DrawerLogLoaded(content) => {
                if let Some(d) = &mut self.drawer {
                    d.log_content = content;
                    d.loading = false;
                }
                Task::none()
            }
            Message::DrawerSourceLoaded(content) => {
                if let Some(d) = &mut self.drawer {
                    d.source_content = content;
                    d.loading = false;
                }
                Task::none()
            }
            Message::ToggleDrawerAutoRefresh(enabled) => {
                if let Some(d) = &mut self.drawer {
                    d.auto_refresh = enabled;
                }
                Task::none()
            }
            Message::ClearDrawerLog => {
                let Some(script) = self.selected_script() else {
                    return Task::none();
                };
                let log_path = script.record.log_path.clone();
                match self.engine.clear_log(&log_path) {
                    Ok(msg) => {
                        self.show_toast(msg, false);
                        self.reload_drawer_content_task()
                    }
                    Err(err) => {
                        self.show_toast(err, true);
                        Task::none()
                    }
                }
            }
            Message::RefreshDrawerContent => self.reload_drawer_content_task(),
            Message::CopyText(text) => {
                self.show_toast("已复制到剪贴板", false);
                iced::clipboard::write(text)
            }
            Message::OpenInExplorer(path) => {
                if let Err(err) = self.engine.open_in_explorer(&path) {
                    self.show_toast(err, true);
                }
                Task::none()
            }
            Message::OpenInEditor(path) => {
                if let Err(err) = self.engine.open_in_editor(&path) {
                    self.show_toast(err, true);
                }
                Task::none()
            }

            // Modal form
            Message::OpenAddScriptModal => {
                let mut form = ScriptForm::blank();
                form.kind = match self.script_filter {
                    ScriptFilter::Daemon => "daemon".into(),
                    ScriptFilter::Scheduled => "scheduled_task".into(),
                    _ => "manual".into(),
                };
                self.modal_form = Some(form);
                self.anim.modal_target = 1.0;
                self.anim.last_tick = Instant::now();
                operation::focus("script_form_name")
            }
            Message::OpenEditScriptModal(id) => {
                if let Some(s) = self.scripts.iter().find(|x| x.record.id == id) {
                    self.modal_form = Some(ScriptForm::from_record(&s.record));
                    self.anim.modal_target = 1.0;
                    self.anim.last_tick = Instant::now();
                }
                Task::none()
            }
            Message::CloseModal => {
                self.anim.modal_target = 0.0;
                self.anim.last_tick = Instant::now();
                Task::none()
            }
            Message::FormNameChanged(v) => {
                if let Some(f) = &mut self.modal_form {
                    f.name = v;
                }
                Task::none()
            }
            Message::FormDescChanged(v) => {
                if let Some(f) = &mut self.modal_form {
                    f.description = v;
                }
                Task::none()
            }
            Message::FormKindChanged(v) => {
                if let Some(f) = &mut self.modal_form {
                    f.kind = v;
                }
                Task::none()
            }
            Message::FormCategoryChanged(v) => {
                if let Some(f) = &mut self.modal_form {
                    f.category = v;
                }
                Task::none()
            }
            Message::FormScriptPathChanged(v) => {
                if let Some(f) = &mut self.modal_form {
                    f.script_path = v;
                }
                Task::none()
            }
            Message::FormWorkingDirChanged(v) => {
                if let Some(f) = &mut self.modal_form {
                    f.working_dir = v;
                }
                Task::none()
            }
            Message::FormArgumentsChanged(v) => {
                if let Some(f) = &mut self.modal_form {
                    f.arguments = v;
                }
                Task::none()
            }
            Message::FormLogPathChanged(v) => {
                if let Some(f) = &mut self.modal_form {
                    f.log_path = v;
                }
                Task::none()
            }
            Message::FormPidFileChanged(v) => {
                if let Some(f) = &mut self.modal_form {
                    f.pid_file = v;
                }
                Task::none()
            }
            Message::FormTaskNameChanged(v) => {
                if let Some(f) = &mut self.modal_form {
                    f.task_name = v;
                }
                Task::none()
            }
            Message::FormTaskPathChanged(v) => {
                if let Some(f) = &mut self.modal_form {
                    f.task_path = v;
                }
                Task::none()
            }
            Message::PickFormScriptFile => {
                let start_dir = self.settings.scripts_dir.clone();
                Task::perform(
                    async move {
                        let mut dlg = rfd::AsyncFileDialog::new()
                            .set_title("选择脚本或可执行文件")
                            .add_filter(
                                "脚本与程序",
                                &["ps1", "bat", "cmd", "py", "js", "vbs", "exe"],
                            )
                            .add_filter("所有文件", &["*"]);
                        if !start_dir.is_empty() && PathBuf::from(&start_dir).exists() {
                            dlg = dlg.set_directory(&start_dir);
                        }
                        dlg.pick_file()
                            .await
                            .map(|h| h.path().to_string_lossy().to_string())
                    },
                    Message::PickedFormScriptFile,
                )
            }
            Message::PickedFormScriptFile(path) => {
                if let (Some(p), Some(f)) = (path, &mut self.modal_form) {
                    f.script_path = p.clone();
                    if f.working_dir.trim().is_empty() {
                        if let Some(parent) = PathBuf::from(&p).parent() {
                            f.working_dir = parent.to_string_lossy().to_string();
                        }
                    }
                    if f.name.trim().is_empty() {
                        if let Some(stem) = PathBuf::from(&p).file_stem() {
                            f.name = stem.to_string_lossy().to_string();
                        }
                    }
                }
                Task::none()
            }
            Message::PickFormWorkingDir => Task::perform(
                async move {
                    rfd::AsyncFileDialog::new()
                        .set_title("选择工作目录")
                        .pick_folder()
                        .await
                        .map(|h| h.path().to_string_lossy().to_string())
                },
                Message::PickedFormWorkingDir,
            ),
            Message::PickedFormWorkingDir(path) => {
                if let (Some(p), Some(f)) = (path, &mut self.modal_form) {
                    f.working_dir = p;
                }
                Task::none()
            }
            Message::PickFormLogFile => Task::perform(
                async move {
                    rfd::AsyncFileDialog::new()
                        .set_title("选择日志文件")
                        .add_filter("日志与文本", &["log", "txt"])
                        .add_filter("所有文件", &["*"])
                        .pick_file()
                        .await
                        .map(|h| h.path().to_string_lossy().to_string())
                },
                Message::PickedFormLogFile,
            ),
            Message::PickedFormLogFile(path) => {
                if let (Some(p), Some(f)) = (path, &mut self.modal_form) {
                    f.log_path = p;
                }
                Task::none()
            }
            Message::SaveScriptForm => {
                let Some(form) = self.modal_form.clone() else {
                    return Task::none();
                };
                if form.name.trim().is_empty() {
                    self.show_toast("请填写脚本名称", true);
                    return Task::none();
                }
                if let Some(ref edit_id) = form.editing_id {
                    let existing = self.engine.store.get_script(edit_id);
                    let rec = form.to_record(existing.as_ref());
                    self.engine.store.update_script(edit_id, rec);
                    self.show_toast("脚本配置已更新", false);
                } else {
                    let rec = form.to_record(None);
                    self.engine.store.add_script(rec);
                    self.show_toast("已添加到脚本库", false);
                }
                self.anim.modal_target = 0.0;
                self.anim.last_tick = Instant::now();
                self.reload_core_task()
            }

            // Delete confirm
            Message::RequestDeleteScript(id) => {
                if let Some(s) = self.scripts.iter().find(|x| x.record.id == id) {
                    if s.record.builtin {
                        self.show_toast("内置项目不支持删除", true);
                        return Task::none();
                    }
                    self.confirm_delete = Some(ConfirmDialog {
                        script_id: id,
                        script_name: s.record.name.clone(),
                    });
                    self.anim.modal_target = 1.0;
                    self.anim.last_tick = Instant::now();
                }
                Task::none()
            }
            Message::CancelConfirm => {
                self.anim.modal_target = 0.0;
                self.anim.last_tick = Instant::now();
                Task::none()
            }
            Message::ConfirmDeleteScript => {
                if let Some(dlg) = self.confirm_delete.take() {
                    self.engine.store.delete_script(&dlg.script_id);
                    if self
                        .drawer
                        .as_ref()
                        .map(|d| d.script_id == dlg.script_id)
                        .unwrap_or(false)
                    {
                        self.drawer = None;
                        self.anim.drawer_t = 0.0;
                        self.anim.drawer_target = 0.0;
                    }
                    self.anim.modal_target = 0.0;
                    self.anim.last_tick = Instant::now();
                    self.show_toast(format!("已移除：{}", dlg.script_name), false);
                    return self.reload_core_task();
                }
                Task::none()
            }

            // Watcher config
            Message::PickWatchDir => Task::perform(
                async move {
                    rfd::AsyncFileDialog::new()
                        .set_title("添加自动补蓝监听目录")
                        .pick_folder()
                        .await
                        .map(|h| h.path().to_string_lossy().to_string())
                },
                Message::PickedWatchDir,
            ),
            Message::PickedWatchDir(opt) => {
                if let Some(dir) = opt {
                    if !self
                        .watcher_config
                        .watch_dirs
                        .iter()
                        .any(|d| d.eq_ignore_ascii_case(&dir))
                    {
                        self.watcher_config.watch_dirs.push(dir);
                        return self.update(Message::SaveWatcherConfig);
                    }
                }
                Task::none()
            }
            Message::RemoveWatchDir(idx) => {
                if idx < self.watcher_config.watch_dirs.len() {
                    self.watcher_config.watch_dirs.remove(idx);
                    return self.update(Message::SaveWatcherConfig);
                }
                Task::none()
            }
            Message::ToggleWatchSubdirs(v) => {
                self.watcher_config.include_subdirectories = v;
                self.update(Message::SaveWatcherConfig)
            }
            Message::SelectFolderPainterChoice(choice) => {
                self.watcher_config.icon_mode = choice.mode;
                self.watcher_config.icon_value = choice.value;
                self.update(Message::SaveWatcherConfig)
            }
            Message::SaveWatcherConfig => {
                let cfg = self.watcher_config.clone();
                let engine = Arc::clone(&self.engine);
                Task::perform(
                    async move { Ok(engine.update_watcher_config(cfg)) },
                    Message::SimpleActionFinished,
                )
            }

            // Settings
            Message::ToggleCloseToTray(v) => {
                self.settings.close_to_tray = v;
                self.engine.store.save_settings(&self.settings);
                self.show_toast(
                    if v {
                        "已开启：关闭窗口时最小化到托盘"
                    } else {
                        "已恢复默认：关闭窗口直接退出管理器"
                    },
                    false,
                );
                Task::none()
            }
            Message::PickScriptsDir => {
                let initial = self.scripts_dir_draft.clone();
                Task::perform(
                    async move {
                        let mut dlg = rfd::AsyncFileDialog::new().set_title("选择脚本存放目录");
                        if !initial.is_empty() && PathBuf::from(&initial).exists() {
                            dlg = dlg.set_directory(&initial);
                        }
                        dlg.pick_folder()
                            .await
                            .map(|h| h.path().to_string_lossy().to_string())
                    },
                    Message::PickedScriptsDir,
                )
            }
            Message::PickedScriptsDir(opt) => {
                if let Some(dir) = opt {
                    self.scripts_dir_draft = dir;
                    return self.update(Message::SaveScriptsDir);
                }
                Task::none()
            }
            Message::ScriptsDirInputChanged(v) => {
                self.scripts_dir_draft = v;
                Task::none()
            }
            Message::SaveScriptsDir => {
                let trimmed = self.scripts_dir_draft.trim().to_string();
                if trimmed.is_empty() {
                    self.show_toast("脚本目录不能为空", true);
                    return Task::none();
                }
                let _ = std::fs::create_dir_all(&trimmed);
                self.settings.scripts_dir = trimmed;
                self.engine.store.save_settings(&self.settings);
                self.show_toast("脚本存放目录已更新", false);
                self.update(Message::ScanScriptsDir)
            }
            Message::ScanScriptsDir => {
                let engine = Arc::clone(&self.engine);
                Task::perform(
                    async move { engine.scan_scripts_dir() },
                    Message::ScannedDirLoaded,
                )
            }
            Message::ImportScannedScript(file) => {
                let parent = PathBuf::from(&file.path)
                    .parent()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_default();
                let rec = ScriptRecord {
                    id: String::new(),
                    name: file.name.clone(),
                    description: format!("从脚本目录导入 (.{})", file.ext),
                    kind: "manual".into(),
                    category: "工具".into(),
                    script_path: file.path,
                    working_dir: parent,
                    arguments: String::new(),
                    log_path: String::new(),
                    pid_file: String::new(),
                    task_name: String::new(),
                    task_path: "\\".into(),
                    builtin: false,
                };
                self.engine.store.add_script(rec);
                self.show_toast(format!("已导入：{}", file.name), false);
                Task::batch([
                    self.reload_core_task(),
                    self.update(Message::ScanScriptsDir),
                ])
            }
        }
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            window::close_requests().map(Message::WindowCloseRequested),
            tray::subscription().map(Message::Tray),
            keyboard::listen().filter_map(|event| match event {
                keyboard::Event::KeyPressed { key, modifiers, .. } => {
                    if modifiers == Modifiers::CTRL {
                        match key.as_ref() {
                            Key::Character("n") | Key::Character("N") => {
                                Some(Message::KeyboardShortcut(Shortcut::NewScript))
                            }
                            Key::Character("r") | Key::Character("R") => {
                                Some(Message::KeyboardShortcut(Shortcut::Refresh))
                            }
                            Key::Character(",") => {
                                Some(Message::KeyboardShortcut(Shortcut::Settings))
                            }
                            _ => None,
                        }
                    } else if key == Key::Named(Named::Escape) {
                        Some(Message::KeyboardShortcut(Shortcut::Escape))
                    } else {
                        None
                    }
                }
                _ => None,
            }),
        ];

        // Subscribe to display frames ONLY while an animation is in flight (0% idle CPU).
        if self.anim.is_animating() {
            subs.push(window::frames().map(Message::AnimationFrame));
        }

        // Auto-refresh drawer log only when actively viewing log tab with toggle on.
        if let Some(d) = &self.drawer {
            if d.tab == DrawerTab::LogFile && d.auto_refresh {
                subs.push(
                    iced::time::every(Duration::from_secs(2)).map(|_| Message::TickLogRefresh),
                );
            }
        }

        // Auto-dismiss toast notification.
        if self.toast.is_some() {
            subs.push(iced::time::every(Duration::from_millis(400)).map(|_| Message::TickToast));
        }

        Subscription::batch(subs)
    }
}
