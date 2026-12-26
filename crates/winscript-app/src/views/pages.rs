use crate::icons::{icon, IconName};
use crate::message::Message;
use crate::smooth_scroll::smooth_scroll;
use crate::state::{App, Page, ScriptFilter};
use crate::theme::{
    self, magpie_switch, mono_font, status_pill, ui_font_medium, ui_font_semibold, AppThemeMode,
    Palette,
};
use iced::widget::{button, column, container, row, scrollable, text, text_input, Container};
use iced::{border, padding, Center, Element, Fill};
use winscript_core::{EnrichedScript, ScheduledTaskItem, StatusTone};

const PAGE_WIDTH: u32 = 1040;

pub fn view(app: &App, p: Palette) -> Element<'_, Message> {
    let query = app.search_query.trim().to_lowercase();
    let body = match app.page {
        Page::Scripts => scripts(app, p, &query),
        Page::Logs => logs(app, p, &query),
        Page::AllTasks => tasks(app, p, &query),
        Page::Startup => startup(app, p, &query),
        Page::Settings => settings(app, p),
    };

    // Keep filters accessible while scrolling long lists.
    let inset = padding::horizontal(24);
    let header = container(header(app, p))
        .center_x(Fill)
        .padding(inset.top(18).bottom(14));
    let content = container(container(body).max_width(PAGE_WIDTH))
        .center_x(Fill)
        .padding(inset.bottom(24));
    column![
        header,
        smooth_scroll(
            scrollable(content)
                .height(Fill)
                .style(theme::scrollable_style(p))
        )
    ]
    .into()
}

fn header(app: &App, p: Palette) -> Element<'_, Message> {
    let summary = match app.page {
        Page::Scripts => {
            let total = app.scripts.len();
            let active = app.scripts.iter().filter(|s| is_active(s)).count();
            Some(format!("共 {total} 个脚本 · {active} 个后台运行中"))
        }
        Page::AllTasks => Some(format!("共 {} 个非 Microsoft 任务", app.all_tasks.len())),
        Page::Startup => Some(format!("共 {} 项", app.startup_items.len())),
        Page::Logs | Page::Settings => None,
    };
    let mut title = column![text(app.page.breadcrumb().1)
        .font(ui_font_semibold())
        .size(22)
        .color(p.text)]
    .width(Fill)
    .spacing(3);
    if let Some(summary) = summary {
        title = title.push(text(summary).size(12).color(p.text_muted));
    }
    let mut bar = row![title].align_y(Center).spacing(12);
    if app.page == Page::Scripts {
        let mut tabs = row![].spacing(2);
        for f in [
            ScriptFilter::All,
            ScriptFilter::Active,
            ScriptFilter::Daemon,
            ScriptFilter::Scheduled,
            ScriptFilter::Manual,
        ] {
            tabs = tabs.push(
                button(text(f.label()).size(12).font(ui_font_medium()))
                    .padding([6, 10])
                    .style(theme::btn_tab(p, app.script_filter == f))
                    .on_press(Message::SelectFilter(f)),
            );
        }
        bar = bar.push(container(tabs).padding(3).style(theme::card(p)));
    }
    container(bar).width(Fill).max_width(PAGE_WIDTH).into()
}

fn matches_query(query: &str, fields: &[&str]) -> bool {
    query.is_empty() || fields.iter().any(|s| s.to_lowercase().contains(query))
}

fn abbreviated(value: &str, limit: usize) -> String {
    let value = value.trim();
    let line = value.lines().next().unwrap_or_default();
    let end = line
        .char_indices()
        .nth(limit)
        .map_or(line.len(), |(i, _)| i);
    if end < value.len() {
        format!("{}…", value[..end].trim_end())
    } else {
        value.to_owned()
    }
}

fn single_line(line: text::Text<'_>) -> Container<'_, Message> {
    container(line.wrapping(text::Wrapping::None)).clip(true)
}

fn name(p: Palette, value: &str) -> Container<'_, Message> {
    single_line(
        text(abbreviated(value, 48))
            .size(14)
            .font(ui_font_semibold())
            .color(p.text),
    )
}

fn detail<'a>(p: Palette, value: &str, font: iced::Font) -> Element<'a, Message> {
    single_line(
        text(abbreviated(value, 68))
            .font(font)
            .size(12)
            .color(p.text_muted),
    )
    .width(Fill)
    .into()
}

fn item<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content).width(Fill).padding([10, 16]).into()
}

fn group<'a>(
    p: Palette,
    rows: impl IntoIterator<Item = Element<'a, Message>>,
    empty: &'static str,
) -> Element<'a, Message> {
    let mut rows = rows.into_iter();
    let first = rows.next().unwrap_or_else(|| {
        container(text(empty).color(p.text_muted).size(13))
            .center_x(Fill)
            .padding(36)
            .into()
    });
    let content = rows.fold(column![first], |list, entry| {
        list.push(theme::hairline(p)).push(entry)
    });
    container(content)
        .width(Fill)
        .padding(1)
        .style(theme::card(p))
        .into()
}

fn secondary<'a>(p: Palette, label: &'static str, message: Message) -> Element<'a, Message> {
    button(text(label).size(13).font(ui_font_medium()))
        .padding([6, 12])
        .style(theme::btn_secondary(p))
        .on_press(message)
        .into()
}

fn is_active(s: &EnrichedScript) -> bool {
    match s.record.kind.as_str() {
        "daemon" => s.running,
        "scheduled_task" => s.autostart_enabled,
        _ => false,
    }
}

fn scripts<'a>(app: &'a App, p: Palette, query: &str) -> Element<'a, Message> {
    let rows = app
        .scripts
        .iter()
        .filter(|s| {
            let r = &s.record;
            let kind = match r.kind.as_str() {
                "daemon" => ScriptFilter::Daemon,
                "scheduled_task" => ScriptFilter::Scheduled,
                _ => ScriptFilter::Manual,
            };
            let included = match app.script_filter {
                ScriptFilter::All => true,
                ScriptFilter::Active => is_active(s),
                selected => selected == kind,
            };
            if !included {
                return false;
            }
            matches_query(
                query,
                &[
                    &r.name,
                    &r.description,
                    &r.category,
                    &r.script_path,
                    &r.task_name,
                    &r.task_path,
                    &r.id,
                    &r.kind,
                    kind.label(),
                    &s.status_label,
                ],
            ) || s.task_info.as_ref().is_some_and(|t| {
                matches_query(query, &[&t.triggers, &t.next_run, &trigger_summary(t)])
            })
        })
        .map(|s| script_row(p, s, app.loading_tasks));
    let empty = if app.scripts.is_empty() {
        "点击右上角「新建」添加第一个脚本"
    } else {
        "没有匹配的脚本"
    };
    group(p, rows, empty)
}

fn script_row(p: Palette, s: &EnrichedScript, loading_tasks: bool) -> Element<'_, Message> {
    let r = &s.record;
    let (symbol, kind) = match r.kind.as_str() {
        "daemon" => (IconName::Daemon, "常驻"),
        "scheduled_task" => (IconName::Clock, "定时"),
        _ => (IconName::Terminal, "手动"),
    };
    let active = is_active(s);
    let tint = if active { p.ok } else { p.text_sec };
    let tile = container(icon(symbol, 17.0, tint))
        .center(34)
        .style(move |_| container::background(p.surface_hover).border(border::rounded(8)));

    let mut title = row![
        name(p, &r.name).max_width(248),
        text(kind).size(11).color(p.text_muted)
    ]
    .height(22)
    .align_y(Center)
    .spacing(8);
    if r.kind != "scheduled_task" && !s.file_exists {
        title = title.push(status_pill(p, "文件缺失", StatusTone::Error));
    } else if active {
        let label = if r.kind == "daemon" {
            match s.memory_mb {
                Some(mb) => format!("运行中 · {mb:.1} MB"),
                None => "运行中".into(),
            }
        } else {
            s.status_label.clone()
        };
        title = title.push(status_pill(p, label, StatusTone::Ok));
    } else if r.kind == "scheduled_task" && s.task_info.is_none() && !loading_tasks {
        title = title.push(status_pill(p, "未注册", StatusTone::Error));
    }

    let subtitle = if r.kind == "scheduled_task" {
        match &s.task_info {
            Some(t) => {
                let mut summary = trigger_summary(t);
                if !t.next_run.is_empty() {
                    summary = format!("{summary} · 下次运行 {}", t.next_run);
                }
                detail(p, &summary, theme::ui_font())
            }
            None if loading_tasks => detail(p, "正在读取计划任务…", theme::ui_font()),
            None => detail(p, &format!("{}{}", r.task_path, r.task_name), mono_font()),
        }
    } else if !r.description.trim().is_empty() {
        detail(p, &r.description, theme::ui_font())
    } else {
        detail(p, &r.script_path, mono_font())
    };
    let details = column![title, subtitle].width(Fill).spacing(3);

    let controls = row![].spacing(10).align_y(Center);
    let controls = match r.kind.as_str() {
        "daemon" => controls.push(magpie_switch(
            p,
            s.running,
            Message::ToggleDaemon(r.id.clone(), !s.running),
        )),
        "scheduled_task" => {
            let (name, path) = match &s.task_info {
                Some(t) => (&t.task_name, &t.task_path),
                None => (&r.task_name, &r.task_path),
            };
            controls
                .push(
                    button(icon(IconName::Play, 14.0, p.text_sec))
                        .padding(7)
                        .style(theme::btn_ghost(p))
                        .on_press(Message::RunScript(r.id.clone())),
                )
                .push(task_switch(p, name, path, s.autostart_enabled))
        }
        _ => controls.push(secondary(p, "运行", Message::RunScript(r.id.clone()))),
    }
    .push(icon(IconName::ChevronRight, 15.0, p.text_muted));

    button(
        row![tile, details, controls]
            .spacing(12)
            .align_y(Center)
            .height(60),
    )
    .width(Fill)
    .padding([0, 15])
    .style(theme::btn_row(p))
    .on_press(Message::OpenDrawer(r.id.clone()))
    .into()
}

fn task_switch<'a>(p: Palette, name: &str, path: &str, enabled: bool) -> Element<'a, Message> {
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

fn action_label(action: &str) -> &str {
    match action {
        "start_daemon" => "启动守护",
        "stop_daemon" => "停止守护",
        "sweep" => "扫描",
        "start_task" => "运行任务",
        "run" => "运行脚本",
        other => other,
    }
}

fn logs<'a>(app: &'a App, p: Palette, query: &str) -> Element<'a, Message> {
    let rows = app.runs.iter().filter_map(|run| {
        let (status, tone) = if run.ok {
            ("成功", StatusTone::Ok)
        } else {
            ("失败", StatusTone::Error)
        };
        let action = action_label(&run.action);
        if !matches_query(
            query,
            &[
                &run.script_name,
                &run.script_id,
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
            name(p, &run.script_name).width(Fill),
            single_line(text(action).size(12).color(p.text_sec)).width(60),
            status_pill(p, status, tone),
            text(format!("{:.2}s", run.duration_sec))
                .width(72)
                .align_x(iced::alignment::Horizontal::Right)
                .size(12)
                .font(mono_font())
                .color(p.text_sec)
        ]
        .align_y(Center)
        .spacing(12);
        let mut entry = column![top].spacing(8);
        let output = if run.stderr.trim().is_empty() {
            &run.stdout
        } else {
            &run.stderr
        };
        if !output.trim().is_empty() {
            entry = entry.push(
                single_line(
                    text(abbreviated(output, 120))
                        .font(mono_font())
                        .size(12)
                        .color(p.code_text),
                )
                .width(Fill)
                .padding([6, 10])
                .style(theme::code_block(p)),
            );
        }
        Some(item(entry))
    });
    group(
        p,
        rows,
        if query.is_empty() {
            "暂无执行记录"
        } else {
            "没有匹配的执行记录"
        },
    )
}

fn trigger_summary(t: &ScheduledTaskItem) -> String {
    if t.triggers.is_empty() {
        return "未设置触发器".into();
    }
    t.triggers
        .split(" + ")
        .map(|trigger| {
            let (kind, repeat) = trigger.split_once(' ').unwrap_or((trigger, ""));
            let label = match kind {
                "Daily" => "每天",
                "Weekly" => "每周",
                "Monthly" | "MonthlyDOW" => "每月",
                "Logon" => "登录时",
                "Boot" => "开机时",
                "Event" => "事件触发",
                "Idle" => "空闲时",
                "Registration" => "注册时",
                "SessionState" => "会话状态变更时",
                "Time" => "指定时间",
                "Trigger" => "其他触发器",
                other => other,
            };
            if repeat.is_empty() {
                label.to_owned()
            } else {
                format!("{label} {repeat}")
            }
        })
        .collect::<Vec<_>>()
        .join("、")
}

fn tasks<'a>(app: &'a App, p: Palette, query: &str) -> Element<'a, Message> {
    if app.loading_tasks && app.all_tasks.is_empty() {
        return group(p, [], "正在读取计划任务…");
    }
    let rows = app.all_tasks.iter().filter_map(|t| {
        let path = format!("{}{}", t.task_path, t.task_name);
        let triggers = trigger_summary(t);
        let (label, tone) = match t.state.as_str() {
            "Ready" => ("就绪", StatusTone::Ok),
            "Running" => ("运行中", StatusTone::Ok),
            "Disabled" => ("已停用", StatusTone::Neutral),
            "Queued" => ("排队中", StatusTone::Warn),
            _ => ("未知", StatusTone::Neutral),
        };
        if !matches_query(
            query,
            &[&path, &triggers, &t.triggers, &t.action, &t.state, label],
        ) {
            return None;
        }
        let details = column![
            row![
                name(p, &t.task_name).max_width(350),
                status_pill(p, label, tone)
            ]
            .spacing(8)
            .align_y(Center),
            row![
                single_line(
                    text(abbreviated(&path, 64))
                        .size(12)
                        .font(mono_font())
                        .color(p.text_muted)
                )
                .max_width(266),
                text("·").size(12).color(p.text_muted),
                detail(p, &triggers, theme::ui_font())
            ]
            .align_y(Center)
            .spacing(7)
        ]
        .width(Fill)
        .spacing(3);
        Some(item(
            row![
                details,
                button(text("运行").size(13))
                    .padding([6, 10])
                    .style(theme::btn_ghost(p))
                    .on_press(Message::RunScheduledTask {
                        task_name: t.task_name.clone(),
                        task_path: t.task_path.clone(),
                    }),
                task_switch(p, &t.task_name, &t.task_path, t.state != "Disabled")
            ]
            .spacing(10)
            .align_y(Center),
        ))
    });
    group(
        p,
        rows,
        if query.is_empty() {
            "暂无非 Microsoft 任务"
        } else {
            "没有匹配的计划任务"
        },
    )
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
                    name(p, &entry.name).max_width(440),
                    status_pill(p, source, StatusTone::Neutral)
                ]
                .spacing(8)
                .align_y(Center),
                single_line(
                    text(abbreviated(&entry.command, 120))
                        .font(mono_font())
                        .color(p.text_muted)
                        .size(12)
                )
                .width(Fill),
            ]
            .spacing(3),
        ))
    });
    group(
        p,
        rows,
        if query.is_empty() {
            "暂无开机自启项"
        } else {
            "没有匹配的自启项"
        },
    )
}

fn section<'a>(
    p: Palette,
    title: &'static str,
    body: Element<'a, Message>,
) -> Element<'a, Message> {
    column![
        text(title).size(14).font(ui_font_semibold()).color(p.text),
        body
    ]
    .spacing(8)
    .into()
}

fn settings(app: &App, p: Palette) -> Element<'_, Message> {
    let tray = app.settings.close_to_tray;
    let (symbol, theme_label) = match app.theme_mode {
        AppThemeMode::Light => (IconName::Sun, "浅色"),
        AppThemeMode::Dark => (IconName::Moon, "深色"),
    };
    let general = group(
        p,
        [
            item(
                row![
                    column![
                        text("关闭窗口时最小化到托盘").size(14).color(p.text),
                        text("开启后点击关闭按钮将缩到托盘，默认直接退出管理界面")
                            .size(12)
                            .color(p.text_muted)
                    ]
                    .width(Fill)
                    .spacing(3),
                    magpie_switch(p, tray, Message::ToggleCloseToTray(!tray))
                ]
                .align_y(Center)
                .spacing(12),
            ),
            item(
                row![
                    text("外观主题").size(14).color(p.text).width(Fill),
                    button(
                        row![icon(symbol, 15.0, p.text_sec), text(theme_label).size(13)]
                            .align_y(Center)
                            .spacing(6)
                    )
                    .style(theme::btn_secondary(p))
                    .padding([6, 12])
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
                text(concat!(
                    "WinScript v",
                    env!("CARGO_PKG_VERSION"),
                    " · 100% Pure Rust"
                ))
                .size(13)
                .font(ui_font_medium())
                .color(p.text)
                .width(Fill),
                text(format!("管理端内存 {:.1} MB", app.memory_mb))
                    .size(12)
                    .color(p.text_sec),
                text("github.com/Sunne927/WinScript")
                    .size(12)
                    .color(p.text_sec)
            ]
            .align_y(Center)
            .spacing(16)
            .height(26),
        )],
        "",
    );

    column![
        section(p, "WinScript 软件自身", general),
        section(p, "脚本目录", scripts_dir(app, p)),
        section(p, "关于", about),
    ]
    .spacing(20)
    .into()
}

fn scripts_dir(app: &App, p: Palette) -> Element<'_, Message> {
    let path = text_input("选择脚本存放目录", &app.scripts_dir_draft)
        .on_input(Message::ScriptsDirInputChanged)
        .on_submit(Message::SaveScriptsDir)
        .font(mono_font())
        .size(13)
        .width(Fill)
        .padding([6, 10])
        .style(theme::text_input_style(p));
    let actions = item(
        row![
            path,
            secondary(p, "浏览", Message::PickScriptsDir),
            button(text("保存").size(13).font(ui_font_medium()))
                .padding([6, 12])
                .style(theme::btn_primary(p))
                .on_press(Message::SaveScriptsDir),
            secondary(
                p,
                "打开目录",
                Message::OpenInExplorer(app.scripts_dir_draft.clone())
            ),
            secondary(p, "扫描", Message::ScanScriptsDir)
        ]
        .spacing(8)
        .align_y(Center),
    );

    let files = app.scanned_files.iter().map(|file| {
        let action = if file.imported {
            text("已导入").size(12).color(p.text_muted).into()
        } else {
            secondary(p, "导入", Message::ImportScannedScript(file.clone()))
        };
        item(
            row![
                icon(IconName::FileText, 16.0, p.text_sec),
                single_line(
                    text(file.name.as_str())
                        .font(ui_font_medium())
                        .size(13)
                        .color(p.text)
                )
                .max_width(200),
                status_pill(p, format!(".{}", file.ext), StatusTone::Neutral),
                detail(p, &file.path, mono_font()),
                action
            ]
            .height(29)
            .align_y(Center)
            .spacing(10),
        )
    });
    group(p, std::iter::once(actions).chain(files), "")
}
