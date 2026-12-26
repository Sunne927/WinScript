use crate::state::{DrawerTab, Page, ScriptFilter};
use crate::tray::TrayCommand;
use iced::window;
use std::time::Instant;
use winscript_core::{
    EnrichedScript, FolderPainterChoice, RunRecord, ScannedScriptFile, ScheduledTaskItem,
    StartupItem,
};

#[derive(Debug, Clone)]
pub enum Message {
    // Window & shell
    WindowOpened(window::Id),
    WindowRawId(u64),
    WindowCloseRequested(window::Id),
    WindowDrag,
    WindowMinimize,
    WindowToggleMaximize,
    WindowClose,
    WindowMaximizedQueried(bool),
    Tray(TrayCommand),
    AnimationFrame(Instant),
    KeyboardShortcut(Shortcut),
    TickLogRefresh,
    TickToast,

    // Navigation & filters
    Navigate(Page),
    SelectFilter(ScriptFilter),
    SearchChanged(String),
    ToggleTheme,

    // Async data loading
    RefreshAll,
    DataLoaded {
        scripts: Vec<EnrichedScript>,
        runs: Vec<RunRecord>,
        memory_mb: f64,
    },
    TasksLoaded(Vec<ScheduledTaskItem>),
    StartupLoaded(Vec<StartupItem>),
    ChoicesLoaded(Vec<FolderPainterChoice>),
    ScannedDirLoaded(Vec<ScannedScriptFile>),

    // Daemon & script actions
    ToggleDaemon(String, bool),
    ToggleDaemonAutostart(String, bool),
    RunScript(String),
    SweepBlueNow,
    ScriptActionFinished {
        run: RunRecord,
        toast: String,
    },
    ToggleScheduledTask {
        task_name: String,
        task_path: String,
        enable: bool,
    },
    RunScheduledTask {
        task_name: String,
        task_path: String,
    },
    SimpleActionFinished(Result<String, String>),

    // Drawer
    OpenDrawer(String),
    CloseDrawer,
    SelectDrawerTab(DrawerTab),
    DrawerLogLoaded(String),
    DrawerSourceLoaded(String),
    ToggleDrawerAutoRefresh(bool),
    ClearDrawerLog,
    RefreshDrawerContent,
    CopyText(String),
    OpenInExplorer(String),
    OpenInEditor(String),

    // Script add/edit modal & delete confirm
    OpenAddScriptModal,
    OpenEditScriptModal(String),
    CloseModal,
    FormNameChanged(String),
    FormDescChanged(String),
    FormKindChanged(String),
    FormCategoryChanged(String),
    FormScriptPathChanged(String),
    FormWorkingDirChanged(String),
    FormArgumentsChanged(String),
    FormLogPathChanged(String),
    FormPidFileChanged(String),
    FormTaskNameChanged(String),
    FormTaskPathChanged(String),
    PickFormScriptFile,
    PickFormWorkingDir,
    PickFormLogFile,
    PickedFormScriptFile(Option<String>),
    PickedFormWorkingDir(Option<String>),
    PickedFormLogFile(Option<String>),
    SaveScriptForm,

    RequestDeleteScript(String),
    CancelConfirm,
    ConfirmDeleteScript,

    // Watcher config (Blue folder daemon)
    PickWatchDir,
    PickedWatchDir(Option<String>),
    RemoveWatchDir(usize),
    ToggleWatchSubdirs(bool),
    SelectFolderPainterChoice(FolderPainterChoice),
    SaveWatcherConfig,

    // Settings
    ToggleCloseToTray(bool),
    PickScriptsDir,
    PickedScriptsDir(Option<String>),
    ScriptsDirInputChanged(String),
    SaveScriptsDir,
    ScanScriptsDir,
    ImportScannedScript(ScannedScriptFile),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    NewScript,
    Refresh,
    Settings,
    Escape,
}
