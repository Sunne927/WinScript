use crate::models::ScheduledTaskItem;
use windows::core::{Interface, BSTR};
use windows::Win32::Foundation::{RPC_E_CHANGED_MODE, VARIANT_FALSE, VARIANT_TRUE};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED,
};
use windows::Win32::System::TaskScheduler::{
    IExecAction, ILogonTrigger, ITaskFolder, ITaskService, TaskScheduler, TASK_ACTION_EXEC,
    TASK_CREATE_OR_UPDATE, TASK_ENUM_HIDDEN, TASK_INSTANCES_IGNORE_NEW,
    TASK_LOGON_INTERACTIVE_TOKEN, TASK_STATE_DISABLED, TASK_STATE_QUEUED, TASK_STATE_READY,
    TASK_STATE_RUNNING, TASK_TRIGGER_BOOT, TASK_TRIGGER_DAILY, TASK_TRIGGER_EVENT,
    TASK_TRIGGER_IDLE, TASK_TRIGGER_LOGON, TASK_TRIGGER_MONTHLY, TASK_TRIGGER_MONTHLYDOW,
    TASK_TRIGGER_REGISTRATION, TASK_TRIGGER_SESSION_STATE_CHANGE, TASK_TRIGGER_TIME,
    TASK_TRIGGER_WEEKLY,
};
use windows::Win32::System::Variant::{VariantTimeToSystemTime, VARIANT};

// Bind the guard before the service so all COM interfaces drop before the guard.
struct ComGuard {
    should_uninit: bool,
}

impl ComGuard {
    fn init() -> Result<Self, String> {
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if hr == RPC_E_CHANGED_MODE {
            return Ok(Self {
                should_uninit: false,
            });
        }
        // Both S_OK and S_FALSE increment the thread's COM initialization count.
        hr.ok().map_err(|e| format!("初始化 COM 失败：{e}"))?;
        Ok(Self {
            should_uninit: true,
        })
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            unsafe { CoUninitialize() };
        }
    }
}

fn connect_service() -> Result<ITaskService, String> {
    let svc: ITaskService = unsafe { CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER) }
        .map_err(|e| format!("无法创建 TaskScheduler COM 对象：{e}"))?;
    let empty = VARIANT::default();
    unsafe { svc.Connect(&empty, &empty, &empty, &empty) }
        .map_err(|e| format!("连接计划任务服务失败：{e}"))?;
    Ok(svc)
}

fn normalize_folder_for_com(task_path: &str) -> String {
    let trimmed = task_path.trim().trim_end_matches('\\');
    if trimmed.is_empty() {
        "\\".to_string()
    } else if trimmed.starts_with('\\') {
        trimmed.to_string()
    } else {
        format!("\\{trimmed}")
    }
}

fn format_ole_date(ole_time: f64) -> String {
    if ole_time <= 1.0 {
        return String::new();
    }
    let mut st = windows::Win32::Foundation::SYSTEMTIME::default();
    let ok = unsafe { VariantTimeToSystemTime(ole_time, &mut st) };
    if ok != 0 && st.wYear > 2000 {
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
        )
    } else {
        String::new()
    }
}

fn state_to_str(state: windows::Win32::System::TaskScheduler::TASK_STATE) -> String {
    if state == TASK_STATE_RUNNING {
        "Running".into()
    } else if state == TASK_STATE_READY {
        "Ready".into()
    } else if state == TASK_STATE_DISABLED {
        "Disabled".into()
    } else if state == TASK_STATE_QUEUED {
        "Queued".into()
    } else {
        "Unknown".into()
    }
}

fn trigger_type_name(
    tt: windows::Win32::System::TaskScheduler::TASK_TRIGGER_TYPE2,
) -> &'static str {
    if tt == TASK_TRIGGER_EVENT {
        "Event"
    } else if tt == TASK_TRIGGER_TIME {
        "Time"
    } else if tt == TASK_TRIGGER_DAILY {
        "Daily"
    } else if tt == TASK_TRIGGER_WEEKLY {
        "Weekly"
    } else if tt == TASK_TRIGGER_MONTHLY {
        "Monthly"
    } else if tt == TASK_TRIGGER_MONTHLYDOW {
        "MonthlyDOW"
    } else if tt == TASK_TRIGGER_IDLE {
        "Idle"
    } else if tt == TASK_TRIGGER_REGISTRATION {
        "Registration"
    } else if tt == TASK_TRIGGER_BOOT {
        "Boot"
    } else if tt == TASK_TRIGGER_LOGON {
        "Logon"
    } else if tt == TASK_TRIGGER_SESSION_STATE_CHANGE {
        "SessionState"
    } else {
        "Trigger"
    }
}

fn read_property<T: Default>(
    get: impl FnOnce(&mut T) -> windows::core::Result<()>,
) -> windows::core::Result<T> {
    let mut value = T::default();
    get(&mut value)?;
    Ok(value)
}

fn walk_folder(folder: &ITaskFolder, out: &mut Vec<ScheduledTaskItem>) {
    let raw_path = unsafe { folder.Path() }
        .map(|b| b.to_string())
        .unwrap_or_else(|_| "\\".into());
    if raw_path.to_lowercase().starts_with("\\microsoft") {
        return;
    }
    let norm_path = if raw_path == "\\" {
        "\\".to_string()
    } else {
        format!("{raw_path}\\")
    };

    if let Ok(tasks) = unsafe { folder.GetTasks(TASK_ENUM_HIDDEN.0) } {
        let count = unsafe { tasks.Count() }.unwrap_or(0);
        for i in 1..=count {
            let idx = VARIANT::from(i);
            let Ok(task) = (unsafe { tasks.get_Item(&idx) }) else {
                continue;
            };
            let name = unsafe { task.Name() }
                .map(|b| b.to_string())
                .unwrap_or_default();
            let state = unsafe { task.State() }
                .map(state_to_str)
                .unwrap_or_else(|_| "Unknown".into());
            let last_run = unsafe { task.LastRunTime() }
                .map(format_ole_date)
                .unwrap_or_default();
            let next_run = unsafe { task.NextRunTime() }
                .map(format_ole_date)
                .unwrap_or_default();

            let mut actions_vec = Vec::new();
            let mut triggers_vec = Vec::new();
            if let Ok(def) = unsafe { task.Definition() } {
                if let Ok(acts) = unsafe { def.Actions() } {
                    let ac = read_property(|n| unsafe { acts.Count(n) }).unwrap_or(0);
                    for a_i in 1..=ac {
                        if let Ok(act) = unsafe { acts.get_Item(a_i) } {
                            if let Ok(exec) = act.cast::<IExecAction>() {
                                let p = read_property(|path| unsafe { exec.Path(path) })
                                    .unwrap_or_default();
                                let args = read_property(|args| unsafe { exec.Arguments(args) })
                                    .unwrap_or_default();
                                let full = format!("{p} {args}").trim().to_string();
                                if !full.is_empty() {
                                    actions_vec.push(full);
                                }
                            }
                        }
                    }
                }
                if let Ok(trigs) = unsafe { def.Triggers() } {
                    let tc = read_property(|n| unsafe { trigs.Count(n) }).unwrap_or(0);
                    for t_i in 1..=tc {
                        if let Ok(tr) = unsafe { trigs.get_Item(t_i) } {
                            let label = read_property(|kind| unsafe { tr.Type(kind) })
                                .map(trigger_type_name)
                                .unwrap_or("Trigger");
                            let rep = unsafe { tr.Repetition() }
                                .and_then(|r| read_property(|v| unsafe { r.Interval(v) }))
                                .unwrap_or_default();
                            if rep.is_empty() {
                                triggers_vec.push(label.to_string());
                            } else {
                                triggers_vec.push(format!("{label} ({rep})"));
                            }
                        }
                    }
                }
            }

            out.push(ScheduledTaskItem {
                task_name: name,
                task_path: norm_path.clone(),
                state,
                triggers: triggers_vec.join(" + "),
                action: actions_vec.join(" ; "),
                last_run,
                next_run,
            });
        }
    }

    if let Ok(subs) = unsafe { folder.GetFolders(0) } {
        let count = unsafe { subs.Count() }.unwrap_or(0);
        for i in 1..=count {
            let idx = VARIANT::from(i);
            if let Ok(sub) = unsafe { subs.get_Item(&idx) } {
                walk_folder(&sub, out);
            }
        }
    }
}

/// Native Windows COM Task Scheduler enumeration (~15-40ms, zero PowerShell!).
pub fn list_non_microsoft_tasks() -> Vec<ScheduledTaskItem> {
    let Ok(_com) = ComGuard::init() else {
        return Vec::new();
    };
    let Ok(svc) = connect_service() else {
        return Vec::new();
    };
    let root_bstr = BSTR::from("\\");
    let Ok(root) = (unsafe { svc.GetFolder(&root_bstr) }) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    walk_folder(&root, &mut items);
    items
}

pub fn toggle_task(task_name: &str, task_path: &str, enable: bool) -> Result<String, String> {
    let _com = ComGuard::init()?;
    let svc = connect_service()?;
    let folder_str = normalize_folder_for_com(task_path);
    let folder = unsafe { svc.GetFolder(&BSTR::from(folder_str.as_str())) }
        .map_err(|e| format!("找不到计划任务目录 {folder_str}：{e}"))?;
    let task = unsafe { folder.GetTask(&BSTR::from(task_name)) }
        .map_err(|e| format!("找不到计划任务 {task_name}：{e}"))?;
    unsafe { task.SetEnabled(if enable { VARIANT_TRUE } else { VARIANT_FALSE }) }
        .map_err(|e| format!("修改任务状态失败：{e}"))?;
    Ok(format!(
        "已{}计划任务 {}{}",
        if enable { "启用" } else { "停用" },
        if folder_str == "\\" {
            "\\".to_string()
        } else {
            format!("{folder_str}\\")
        },
        task_name
    ))
}

pub fn run_task(task_name: &str, task_path: &str) -> Result<String, String> {
    let _com = ComGuard::init()?;
    let svc = connect_service()?;
    let folder_str = normalize_folder_for_com(task_path);
    let folder = unsafe { svc.GetFolder(&BSTR::from(folder_str.as_str())) }
        .map_err(|e| format!("找不到计划任务目录 {folder_str}：{e}"))?;
    let task = unsafe { folder.GetTask(&BSTR::from(task_name)) }
        .map_err(|e| format!("找不到计划任务 {task_name}：{e}"))?;
    let empty = VARIANT::default();
    unsafe { task.Run(&empty) }.map_err(|e| format!("触发计划任务失败：{e}"))?;
    Ok(format!("已触发计划任务 {task_name} 立即执行。"))
}

pub fn register_logon_task(
    task_name: &str,
    task_path: &str,
    exe_path: &str,
    arguments: &str,
    working_dir: &str,
) -> Result<String, String> {
    let _com = ComGuard::init()?;
    let svc = connect_service()?;
    let folder_str = normalize_folder_for_com(task_path);

    let folder = match unsafe { svc.GetFolder(&BSTR::from(folder_str.as_str())) } {
        Ok(f) => f,
        Err(_) => {
            let root = unsafe { svc.GetFolder(&BSTR::from("\\")) }
                .map_err(|e| format!("无法访问根计划任务目录：{e}"))?;
            let rel = folder_str.trim_start_matches('\\');
            let empty = VARIANT::default();
            unsafe { root.CreateFolder(&BSTR::from(rel), &empty) }
                .map_err(|e| format!("创建任务目录 {folder_str} 失败：{e}"))?
        }
    };

    let def = unsafe { svc.NewTask(0) }.map_err(|e| format!("创建任务定义失败：{e}"))?;

    if let Ok(settings) = unsafe { def.Settings() } {
        let _ = unsafe { settings.SetDisallowStartIfOnBatteries(VARIANT_FALSE) };
        let _ = unsafe { settings.SetStopIfGoingOnBatteries(VARIANT_FALSE) };
        let _ = unsafe { settings.SetStartWhenAvailable(VARIANT_TRUE) };
        let _ = unsafe { settings.SetMultipleInstances(TASK_INSTANCES_IGNORE_NEW) };
        let _ = unsafe { settings.SetExecutionTimeLimit(&BSTR::from("PT0S")) };
    }

    if let Ok(principal) = unsafe { def.Principal() } {
        let _ = unsafe { principal.SetLogonType(TASK_LOGON_INTERACTIVE_TOKEN) };
    }

    let triggers = unsafe { def.Triggers() }.map_err(|e| format!("获取触发器失败：{e}"))?;
    let trig = unsafe { triggers.Create(TASK_TRIGGER_LOGON) }
        .map_err(|e| format!("创建登录触发器失败：{e}"))?;
    if let Ok(logon_trig) = trig.cast::<ILogonTrigger>() {
        if let Ok(user) = std::env::var("USERNAME") {
            let domain = std::env::var("USERDOMAIN").unwrap_or_default();
            let uid = if domain.is_empty() {
                user
            } else {
                format!("{domain}\\{user}")
            };
            let _ = unsafe { logon_trig.SetUserId(&BSTR::from(uid.as_str())) };
        }
    }

    let actions = unsafe { def.Actions() }.map_err(|e| format!("获取动作集合失败：{e}"))?;
    let action = unsafe { actions.Create(TASK_ACTION_EXEC) }
        .map_err(|e| format!("创建执行动作失败：{e}"))?;
    let exec: IExecAction = action
        .cast()
        .map_err(|e| format!("转换执行动作接口失败：{e}"))?;
    unsafe { exec.SetPath(&BSTR::from(exe_path)) }.map_err(|e| format!("设置程序路径失败：{e}"))?;
    if !arguments.trim().is_empty() {
        unsafe { exec.SetArguments(&BSTR::from(arguments)) }
            .map_err(|e| format!("设置参数失败：{e}"))?;
    }
    if !working_dir.trim().is_empty() {
        unsafe { exec.SetWorkingDirectory(&BSTR::from(working_dir)) }
            .map_err(|e| format!("设置工作目录失败：{e}"))?;
    }

    let empty = VARIANT::default();
    unsafe {
        folder.RegisterTaskDefinition(
            &BSTR::from(task_name),
            &def,
            TASK_CREATE_OR_UPDATE.0,
            &empty,
            &empty,
            TASK_LOGON_INTERACTIVE_TOKEN,
            &empty,
        )
    }
    .map_err(|e| format!("注册计划任务失败：{e}"))?;

    Ok(format!("已开启独立开机自启（{folder_str}\\{task_name}）。"))
}

pub fn unregister_task(task_name: &str, task_path: &str) -> Result<String, String> {
    let _com = ComGuard::init()?;
    let svc = connect_service()?;
    let folder_str = normalize_folder_for_com(task_path);
    if let Ok(folder) = unsafe { svc.GetFolder(&BSTR::from(folder_str.as_str())) } {
        let _ = unsafe { folder.DeleteTask(&BSTR::from(task_name), 0) };
    }
    Ok(format!("已关闭独立开机自启（移除 {task_name}）。"))
}
