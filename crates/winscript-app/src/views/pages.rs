use crate::icons::{icon, IconName};
use crate::message::Message;
use crate::smooth_scroll::smooth_scroll;
use crate::state::{App, Page};
use crate::theme::{
    self, magpie_switch, mono_font, status_pill, ui_font_medium, ui_font_semibold, AppThemeMode,
    Palette,
};
use iced::widget::{button, column, container, pick_list, row, scrollable, text, text_input};
use iced::{Center, Element, Fill};
use winscript_core::{EnrichedScript, RunRecord, ScheduledTaskItem, StatusTone};

pub fn view<'a>(app: &'a App, p: Palette) -> Element<'a, Message> {
    let query = app.search_query.trim().to_lowercase();
    let subtitle = match app.page {
        Page::Daemons => "这里管理挂载到系统后台的脚本（独立进程 / 计划任务），开关只控制脚本本身；是否将 WinScript 软件挂托盘由左下角「软件托盘驻留」控制。",
        Page::Scheduled => "由 Windows 任务计划程序托管执行，管理端关闭后依然按计划触发。",
        Page::Manual => "平时零后台占用的工具脚本；任意外部脚本文件也可通过右侧「开机挂载」开关设为登录自动运行。",
        Page::Logs => "最近通过 WinScript 触发的脚本执行记录。",
        Page::AllTasks => "通过 Windows 原生 COM (ITaskService) 枚举本机非 Microsoft 计划任务。",
        Page::Startup => "通过 Win32 注册表 API (RegOpenKeyExW) 与启动文件夹直读，零外部脚本开销。",
        Page::Settings => "",
    };
    let mut header = column![text(app.page.breadcrumb().1)
        .font(ui_font_semibold())
        .size(25)
        .color(p.text)]
    .spacing(6);
    if !subtitle.is_empty() {
        header = header.push(text(subtitle).size(14).color(p.text_sec));
    }

    let body = match app.page {
        Page::Daemons => column![
            section(
                p,
                "常驻后台脚本（独立进程）",
                scripts(app, p, "daemon", &query)
            ),
            section(
                p,
                "定时 / 触发挂载（Windows 计划任务）",
                scripts(app, p, "scheduled_task", &query)
            ),
            section(p, "蓝文件夹监听配置", watcher_settings(app, p))
        ]
        .spacing(22)
        .into(),
        Page::Scheduled => scripts(app, p, "scheduled_task", &query),
        Page::Manual => scripts(app, p, "manual", &query),
        Page::Logs => logs(app, p, &query),
        Page::AllTasks => tasks(app, p, &query),
        Page::Startup => startup(app, p, &query),
        Page::Settings => settings(app, p),
    };
    let content = column![header, body].width(Fill).max_width(920).spacing(22);
    smooth_scroll(
        scrollable(container(content).padding(26).center_x(Fill))
            .height(Fill)
            .style(theme::scrollable_style(p)),
    )
    .into()
}

fn matches_query(query: &str, fields: &[&str]) -> bool {
    query.is_empty() || fields.iter().any(|s| s.to_lowercase().contains(query))
}

fn abbreviated(value: &str, limit: usize) -> String {
    match value.char_indices().nth(limit) {
        Some((end, _)) => format!("{}…", value[..end].trim_end()),
        None => value.to_owned(),
    }
}

fn section<'a>(
    p: Palette,
    title: &'static str,
    body: Element<'a, Message>,
) -> Element<'a, Message> {
    column![
        text(title).size(16).font(ui_font_semibold()).color(p.text),
        body
    ]
    .spacing(10)
    .into()
}

fn item<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content).width(Fill).padding([15, 18]).into()
}

fn group<'a>(
    p: Palette,
    rows: impl IntoIterator<Item = Element<'a, Message>>,
    empty: &str,
) -> Element<'a, Message> {
    let mut rows = rows.into_iter();
    let first = rows.next().unwrap_or_else(|| {
        container(text(empty.to_owned()).color(p.text_muted).size(14))
            .center_x(Fill)
            .padding(24)
            .into()
    });
    let content = rows.fold(column![first], |list, entry| {
        list.push(theme::hairline(p)).push(entry)
    });
    container(content).width(Fill).style(theme::card(p)).into()
}

fn empty_label<'a>(query: &str, fallback: &'a str) -> &'a str {
    if query.is_empty() {
        fallback
    } else {
        "没有匹配的结果"
    }
}

fn secondary<'a>(p: Palette, label: &'static str, message: Message) -> Element<'a, Message> {
    button(text(label).size(13).font(ui_font_medium()))
        .padding([7, 13])
        .style(theme::btn_secondary(p))
        .on_press(message)
        .into()
}

fn path_line<'a>(p: Palette, value: &'a str) -> Element<'a, Message> {
    text(value)
        .size(12)
        .font(mono_font())
        .color(p.text_muted)
        .width(Fill)
        .into()
}

fn scripts<'a>(app: &'a App, p: Palette, kind: &str, query: &str) -> Element<'a, Message> {
    let rows = app
        .scripts
        .iter()
        .filter(|s| {
            let r = &s.record;
            r.kind == kind
                && matches_query(
                    query,
                    &[
                        &r.name,
                        &r.description,
                        &r.category,
                        &r.script_path,
                        &r.task_name,
                        &r.id,
                        &s.status_label,
                        s.task_info.as_ref().map_or("", |t| t.triggers.as_str()),
                    ],
                )
        })
        .map(|s| script_row(p, s));
    group(p, rows, empty_label(query, "暂无脚本"))
}

fn script_row<'a>(p: Palette, s: &'a EnrichedScript) -> Element<'a, Message> {
    let r = &s.record;
    let watcher = r.kind == "daemon" && r.id == "desktop-blue-watcher";
    let symbol = match r.kind.as_str() {
        "daemon" => IconName::Daemon,
        "scheduled_task" => IconName::Clock,
        _ => IconName::Terminal,
    };
    let mut title = row![text(r.name.as_str())
        .size(15)
        .font(ui_font_semibold())
        .color(p.text)]
    .align_y(Center)
    .spacing(8);
    if r.kind == "manual" {
        let (label, tone) = match &s.last_run {
            Some(run) => (
                format!(
                    "上次{} · {}",
                    if run.ok { "成功" } else { "失败" },
                    run.timestamp
                ),
                run_tone(run),
            ),
            None => ("尚未运行".into(), StatusTone::Neutral),
        };
        title = title.push(status_pill(p, label, tone));
    } else {
        title = title.push(status_pill(p, s.status_label.as_str(), s.status_tone));
    }
    if s.running && r.kind == "daemon" {
        if let Some(pid) = s.pid {
            let mut metrics = format!("PID {pid}");
            if let Some(mb) = s.memory_mb {
                metrics.push_str(&format!(" · {mb:.1} MB"));
            }
            title = title.push(status_pill(p, metrics, StatusTone::Neutral));
        }
    }

    let mut details = column![title.wrap().vertical_spacing(5)]
        .width(Fill)
        .spacing(5);
    let mut controls = row![].spacing(14).align_y(Center);
    if r.kind == "scheduled_task" {
        let (name, path, enabled) = if let Some(t) = &s.task_info {
            details = details
                .push(
                    text(or_label(&t.triggers, "未设置触发器"))
                        .size(13)
                        .color(p.text_sec),
                )
                .push(
                    text(format!(
                        "上次运行  {}     下次运行  {}",
                        or_label(&t.last_run, "—"),
                        or_label(&t.next_run, "—")
                    ))
                    .size(12)
                    .color(p.text_muted),
                );
            (&t.task_name, &t.task_path, t.state != "Disabled")
        } else {
            details = details.push(
                text("未找到对应的 Windows 计划任务")
                    .size(13)
                    .color(p.text_muted),
            );
            (&r.task_name, &r.task_path, false)
        };
        controls = controls
            .push(secondary(p, "立即运行", Message::RunScript(r.id.clone())))
            .push(labeled_switch(
                p,
                "后台挂载",
                task_switch(p, name, path, enabled),
            ));
    } else {
        if !r.description.trim().is_empty() {
            details = details.push(
                text(abbreviated(&r.description, 76))
                    .size(13)
                    .color(p.text_sec),
            );
        }
        if r.kind == "daemon" {
            controls = controls.push(autostart(p, s)).push(labeled_switch(
                p,
                "后台挂载",
                magpie_switch(
                    p,
                    s.running,
                    Message::ToggleDaemon(r.id.clone(), !s.running),
                ),
            ));
        } else {
            let fallback = if r.builtin {
                "WinScript 内置工具"
            } else {
                "未设置脚本路径"
            };
            details = details.push(path_line(p, or_label(&r.script_path, fallback)));
            if !r.script_path.trim().is_empty() {
                controls = controls.push(labeled_switch(
                    p,
                    "开机挂载",
                    magpie_switch(
                        p,
                        s.autostart_enabled,
                        Message::ToggleDaemonAutostart(r.id.clone(), !s.autostart_enabled),
                    ),
                ));
            }
            controls = controls.push(
                button(
                    row![
                        icon(IconName::Play, 14.0, p.accent_text),
                        text("运行").size(13)
                    ]
                    .align_y(Center)
                    .spacing(6),
                )
                .padding([7, 14])
                .style(theme::btn_primary(p))
                .on_press(Message::RunScript(r.id.clone())),
            );
        }
    }

    let main = button(
        row![
            icon(symbol, 21.0, p.accent),
            details,
            controls,
            icon(IconName::ChevronRight, 16.0, p.text_muted)
        ]
        .spacing(14)
        .align_y(Center),
    )
    .width(Fill)
    .padding([17, 18])
    .style(theme::btn_row(p))
    .on_press(Message::OpenDrawer(r.id.clone()));
    if watcher {
        column![
            main,
            theme::hairline(p),
            item(
                row![
                    text("补蓝工具：立即扫描全部监听目录，给缺失图标的文件夹补蓝")
                        .size(12)
                        .color(p.text_muted)
                        .width(Fill),
                    secondary(p, "立即补蓝", Message::SweepBlueNow),
                ]
                .align_y(Center)
                .spacing(12)
            )
        ]
        .into()
    } else {
        main.into()
    }
}

fn labeled_switch<'a>(
    p: Palette,
    label: &'static str,
    switch: Element<'a, Message>,
) -> Element<'a, Message> {
    row![text(label).size(12).color(p.text_sec), switch]
        .align_y(Center)
        .spacing(8)
        .into()
}

fn or_label<'a>(value: &'a str, fallback: &'a str) -> &'a str {
    if value.trim().is_empty() {
        fallback
    } else {
        value
    }
}

fn autostart<'a>(p: Palette, s: &'a EnrichedScript) -> Element<'a, Message> {
    row![
        text("开机自启").size(13).color(p.text_sec),
        magpie_switch(
            p,
            s.autostart_enabled,
            Message::ToggleDaemonAutostart(s.record.id.clone(), !s.autostart_enabled)
        )
    ]
    .align_y(Center)
    .spacing(10)
    .into()
}

fn task_switch<'a>(
    p: Palette,
    name: &'a str,
    path: &'a str,
    enabled: bool,
) -> Element<'a, Message> {
    magpie_switch(
        p,
        enabled,
        Message::ToggleScheduledTask {
            task_name: name.to_owned(),
            task_path: path.to_owned(),
            enable: !enabled,
        },
    )
}

fn watcher_settings<'a>(app: &'a App, p: Palette) -> Element<'a, Message> {
    let cfg = &app.watcher_config;
    let selected = app
        .fp_choices
        .iter()
        .find(|choice| choice.mode == cfg.icon_mode && choice.value == cfg.icon_value);
    let picker = pick_list(
        app.fp_choices.as_slice(),
        selected,
        Message::SelectFolderPainterChoice,
    )
    .placeholder("选择图标样式")
    .font(theme::ui_font())
    .text_size(13)
    .width(254)
    .padding([8, 12])
    .style(theme::pick_list_style(p))
    .menu_style(theme::menu_style(p));
    let mut paths = column![row![
        text("监听目录").width(Fill).size(14).color(p.text),
        button(
            row![
                icon(IconName::Plus, 14.0, p.text),
                text("添加目录").size(13)
            ]
            .spacing(6)
            .align_y(Center)
        )
        .padding([7, 12])
        .style(theme::btn_secondary(p))
        .on_press(Message::PickWatchDir)
    ]
    .align_y(Center)]
    .spacing(9);
    for (idx, dir) in cfg.watch_dirs.iter().enumerate() {
        paths = paths.push(
            row![
                icon(IconName::Folder, 16.0, p.text_muted),
                path_line(p, dir),
                button(icon(IconName::Close, 14.0, p.text_sec))
                    .padding(7)
                    .style(theme::btn_ghost(p))
                    .on_press(Message::RemoveWatchDir(idx))
            ]
            .spacing(10)
            .align_y(Center),
        );
    }
    if cfg.watch_dirs.is_empty() {
        paths = paths.push(text("尚未添加监听目录").size(13).color(p.text_muted));
    }
    group(
        p,
        [
            item(
                row![
                    text("目标图标样式").size(14).color(p.text).width(Fill),
                    picker
                ]
                .align_y(Center),
            ),
            item(
                row![
                    text("递归监听子文件夹").size(14).color(p.text).width(Fill),
                    magpie_switch(
                        p,
                        cfg.include_subdirectories,
                        Message::ToggleWatchSubdirs(!cfg.include_subdirectories)
                    )
                ]
                .align_y(Center),
            ),
            item(paths),
        ],
        "",
    )
}

fn run_tone(run: &RunRecord) -> StatusTone {
    if run.ok {
        StatusTone::Ok
    } else {
        StatusTone::Error
    }
}

fn action_label(action: &str) -> &str {
    match action {
        "start_daemon" => "启动守护",
        "stop_daemon" => "停止守护",
        "sweep" => "立即补蓝",
        "start_task" => "运行任务",
        "run" => "运行脚本",
        other => other,
    }
}

fn logs<'a>(app: &'a App, p: Palette, query: &str) -> Element<'a, Message> {
    let rows = app.runs.iter().filter_map(|run| {
        let status = if run.ok { "成功" } else { "失败" };
        let action = action_label(&run.action);
        if !matches_query(
            query,
            &[
                &run.script_name,
                &run.timestamp,
                action,
                &run.action,
                status,
                &run.stdout,
                &run.stderr,
            ],
        ) {
            return None;
        }
        let top = row![
            text(run.timestamp.as_str())
                .size(12)
                .font(mono_font())
                .color(p.text_muted),
            text(run.script_name.as_str())
                .size(14)
                .font(ui_font_semibold())
                .color(p.text)
                .width(Fill),
            text(action).size(13).color(p.text_sec),
            status_pill(p, status, run_tone(run)),
            text(format!("{:.2}s", run.duration_sec))
                .size(12)
                .font(mono_font())
                .color(p.text_sec)
        ]
        .align_y(Center)
        .spacing(12);
        let mut entry = column![top].spacing(10);
        let mut lines = Vec::new();
        for (stream, body) in [("stdout", &run.stdout), ("stderr", &run.stderr)] {
            let mut output = body.trim().lines();
            if let Some(first) = output.next() {
                let suffix = if output.next().is_some() { " …" } else { "" };
                lines.push(format!("{stream}  {}{suffix}", abbreviated(first, 100)));
            }
        }
        if !lines.is_empty() {
            entry = entry.push(
                container(
                    text(lines.join("\n"))
                        .font(mono_font())
                        .size(12)
                        .color(p.code_text),
                )
                .width(Fill)
                .padding([10, 12])
                .style(theme::code_block(p)),
            );
        }
        Some(item(entry))
    });
    group(p, rows, empty_label(query, "暂无执行记录"))
}

fn task_status(t: &ScheduledTaskItem) -> (&'static str, StatusTone) {
    match t.state.as_str() {
        "Ready" => ("就绪", StatusTone::Ok),
        "Running" => ("运行中", StatusTone::Ok),
        "Disabled" => ("已停用", StatusTone::Warn),
        "Queued" => ("排队中", StatusTone::Neutral),
        _ => ("未知", StatusTone::Neutral),
    }
}

fn tasks<'a>(app: &'a App, p: Palette, query: &str) -> Element<'a, Message> {
    if app.loading_tasks && app.all_tasks.is_empty() {
        return group(p, [], "正在读取计划任务…");
    }
    let rows = app.all_tasks.iter().filter_map(|t| {
        let path = format!("{}{}", t.task_path, t.task_name);
        let (label, tone) = task_status(t);
        if !matches_query(query, &[&path, &t.triggers, &t.action, &t.state, label]) {
            return None;
        }
        let details = column![
            row![
                text(t.task_name.as_str())
                    .font(ui_font_semibold())
                    .color(p.text)
                    .size(14),
                status_pill(p, label, tone)
            ]
            .spacing(8)
            .align_y(Center)
            .wrap(),
            text(path).size(12).font(mono_font()).color(p.text_muted),
            text(format!(
                "{}  ·  {}",
                or_label(&t.triggers, "无触发器"),
                abbreviated(or_label(&t.action, "无操作"), 86)
            ))
            .size(13)
            .color(p.text_sec)
        ]
        .width(Fill)
        .spacing(5);
        Some(item(
            row![
                details,
                button(text("运行").size(13))
                    .padding([7, 12])
                    .style(theme::btn_ghost(p))
                    .on_press(Message::RunScheduledTask {
                        task_name: t.task_name.clone(),
                        task_path: t.task_path.clone(),
                    }),
                labeled_switch(
                    p,
                    "启用",
                    task_switch(p, &t.task_name, &t.task_path, t.state != "Disabled"),
                )
            ]
            .spacing(14)
            .align_y(Center),
        ))
    });
    group(p, rows, empty_label(query, "暂无第三方计划任务"))
}

fn startup<'a>(app: &'a App, p: Palette, query: &str) -> Element<'a, Message> {
    if app.loading_startup && app.startup_items.is_empty() {
        return group(p, [], "正在读取开机自启项…");
    }
    let rows = app.startup_items.iter().filter_map(|entry| {
        let source = if entry.source.contains("HKCU") {
            "HKCU Run"
        } else if entry.source.contains("HKLM") {
            "HKLM Run"
        } else {
            "Startup"
        };
        if !matches_query(
            query,
            &[
                &entry.name,
                &entry.command,
                &entry.source,
                &entry.location,
                source,
            ],
        ) {
            return None;
        }
        Some(item(
            column![
                row![
                    text(entry.name.as_str())
                        .font(ui_font_semibold())
                        .size(14)
                        .color(p.text),
                    status_pill(p, source, StatusTone::Neutral)
                ]
                .spacing(10)
                .align_y(Center)
                .wrap(),
                text(abbreviated(&entry.command, 105))
                    .font(mono_font())
                    .color(p.text_sec)
                    .size(12),
            ]
            .spacing(6),
        ))
    });
    group(p, rows, empty_label(query, "暂无开机自启项"))
}

fn settings<'a>(app: &'a App, p: Palette) -> Element<'a, Message> {
    let tray = app.settings.close_to_tray;
    let tray_description = column![
        text("关闭窗口时最小化到托盘").size(14).color(p.text),
        text("默认关闭。点击 × 退出管理端后，内存占用为 0 MB，独立后台脚本继续运行。")
            .size(13)
            .color(p.text_sec)
    ]
    .width(Fill)
    .spacing(5);
    let (symbol, theme_label) = match app.theme_mode {
        AppThemeMode::Light => (IconName::Sun, "浅色"),
        AppThemeMode::Dark => (IconName::Moon, "深色"),
    };
    let behavior = group(
        p,
        [
            item(
                row![
                    tray_description,
                    magpie_switch(p, tray, Message::ToggleCloseToTray(!tray))
                ]
                .spacing(20)
                .align_y(Center),
            ),
            item(
                row![
                    text("界面主题").size(14).color(p.text).width(Fill),
                    button(
                        row![icon(symbol, 16.0, p.text), text(theme_label).size(13)]
                            .align_y(Center)
                            .spacing(7)
                    )
                    .style(theme::btn_secondary(p))
                    .padding([7, 14])
                    .on_press(Message::ToggleTheme)
                ]
                .align_y(Center),
            ),
        ],
        "",
    );

    let about = group(
        p,
        [item(
            row![
                column![
                    text("v2.0.0 · 100% Pure Rust (iced 0.14 + tiny-skia + Win32 COM)")
                        .size(14)
                        .color(p.text),
                    text("github.com/Sunne927/WinScript")
                        .size(13)
                        .color(p.accent),
                ]
                .spacing(6)
                .width(Fill),
                status_pill(
                    p,
                    format!("管理端内存 {:.1} MB", app.memory_mb),
                    StatusTone::Neutral
                )
            ]
            .align_y(Center)
            .spacing(14),
        )],
        "",
    );

    column![
        section(p, "行为与外观", behavior),
        section(p, "脚本统一目录", scripts_dir(app, p)),
        section(p, "关于 WinScript", about),
    ]
    .spacing(24)
    .into()
}

fn scripts_dir<'a>(app: &'a App, p: Palette) -> Element<'a, Message> {
    let path = text_input("选择脚本存放目录", &app.scripts_dir_draft)
        .on_input(Message::ScriptsDirInputChanged)
        .on_submit(Message::SaveScriptsDir)
        .font(mono_font())
        .size(13)
        .width(Fill)
        .padding([8, 10])
        .style(theme::text_input_style(p));
    let actions = item(
        column![
            row![
                text("存放目录").size(14).color(p.text),
                path,
                secondary(p, "浏览…", Message::PickScriptsDir),
                button(text("保存").size(13))
                    .padding([7, 14])
                    .style(theme::btn_primary(p))
                    .on_press(Message::SaveScriptsDir)
            ]
            .spacing(10)
            .align_y(Center),
            row![
                text(format!("发现 {} 个脚本", app.scanned_files.len()))
                    .color(p.text_muted)
                    .size(13)
                    .width(Fill),
                secondary(
                    p,
                    "打开目录",
                    Message::OpenInExplorer(app.scripts_dir_draft.clone())
                ),
                secondary(p, "扫描目录", Message::ScanScriptsDir)
            ]
            .spacing(10)
            .align_y(Center)
        ]
        .spacing(14),
    );
    let files = app.scanned_files.iter().map(|file| {
        let action = if file.imported {
            text("已导入").size(13).color(p.text_muted).into()
        } else {
            secondary(p, "导入", Message::ImportScannedScript(file.clone()))
        };
        item(
            row![
                icon(IconName::FileText, 18.0, p.text_sec),
                column![
                    row![
                        text(file.name.as_str())
                            .font(ui_font_medium())
                            .size(14)
                            .color(p.text),
                        status_pill(p, format!(".{}", file.ext), StatusTone::Neutral)
                    ]
                    .align_y(Center)
                    .spacing(8)
                    .wrap(),
                    path_line(p, &file.path),
                ]
                .width(Fill)
                .spacing(5),
                action
            ]
            .align_y(Center)
            .spacing(12),
        )
    });
    group(p, std::iter::once(actions).chain(files), "")
}
