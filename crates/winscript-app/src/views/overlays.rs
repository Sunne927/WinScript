use crate::icons::{icon, IconName};
use crate::message::Message;
use crate::smooth_scroll::smooth_scroll;
use crate::state::{App, DrawerState, DrawerTab};
use crate::theme::{
    self, magpie_switch, mono_font, status_pill, ui_font_medium, ui_font_semibold, Palette,
};
use iced::widget::{
    button, column, container, float, mouse_area, opaque, pick_list, row, scrollable, space, stack,
    text, text_input, Text, TextInput,
};
use iced::{Center, Element, Fill, Vector};
use std::borrow::Cow;
use winscript_core::{EnrichedScript, RunRecord, ScriptRecord, StatusTone};

fn backdrop<'a>(p: Palette, progress: f32, dismiss: Message) -> Element<'a, Message> {
    let scrim = container(space())
        .width(Fill)
        .height(Fill)
        .style(move |_| container::background(p.overlay_scrim.scale_alpha(progress)));
    mouse_area(scrim).on_press(dismiss).into()
}

fn close_button<'a>(p: Palette, message: Message) -> Element<'a, Message> {
    button(icon(IconName::Close, 17.0, p.text_sec))
        .style(theme::btn_ghost(p))
        .padding(7)
        .on_press(message)
        .into()
}

fn action<'a>(p: Palette, label: &'static str, message: Message) -> Element<'a, Message> {
    button(text(label).font(ui_font_medium()).size(13))
        .style(theme::btn_secondary(p))
        .padding([7, 11])
        .on_press(message)
        .into()
}

fn copy_button<'a>(p: Palette, value: impl Fn() -> String + 'a) -> Element<'a, Message> {
    button(
        row![
            icon(IconName::Copy, 14.0, p.text_sec),
            text("复制").size(13)
        ]
        .spacing(6)
        .align_y(Center),
    )
    .style(theme::btn_ghost(p))
    .padding([6, 9])
    .on_press_with(move || Message::CopyText(value()))
    .into()
}

fn external_editor<'a>(p: Palette, r: &ScriptRecord) -> Element<'a, Message> {
    button(text("外部编辑").size(13))
        .padding([7, 10])
        .style(theme::btn_ghost(p))
        .on_press_maybe(
            (!r.script_path.is_empty()).then(|| Message::OpenInEditor(r.script_path.clone())),
        )
        .into()
}

pub fn drawer<'a>(app: &'a App, p: Palette) -> Option<Element<'a, Message>> {
    let drawer = app.drawer.as_ref()?;
    let t = app.anim.drawer_t;
    if t <= 0.005 {
        return None;
    }
    let script = app.selected_script()?;
    let r = &script.record;
    let watcher = r.id == "desktop-blue-watcher";
    let header = row![
        text(r.name.as_str())
            .size(20)
            .font(ui_font_semibold())
            .color(p.text)
            .width(Fill),
        status_pill(p, script.status_label.as_str(), script.status_tone),
        close_button(p, Message::CloseDrawer)
    ]
    .align_y(Center)
    .spacing(10);
    let mut summary = column![header].spacing(8);
    if !r.description.is_empty() {
        summary = summary.push(text(r.description.as_str()).size(13).color(p.text_sec));
    }

    let mut tabs = row![].spacing(4);
    for (tab, label) in [
        (DrawerTab::Output, "运行输出"),
        (DrawerTab::LogFile, "日志文件"),
        (DrawerTab::Source, "源码预览"),
    ]
    .into_iter()
    .chain(watcher.then_some((DrawerTab::Config, "监听配置")))
    {
        tabs = tabs.push(
            button(
                text(label)
                    .font(ui_font_medium())
                    .size(13)
                    .center()
                    .width(Fill),
            )
            .width(Fill)
            .padding([8, 10])
            .style(theme::btn_tab(p, drawer.tab == tab))
            .on_press(Message::SelectDrawerTab(tab)),
        );
    }
    let content = match drawer.tab {
        DrawerTab::Output => output_tab(p, script.last_run.as_ref()),
        DrawerTab::LogFile => log_tab(p, drawer),
        DrawerTab::Source => source_tab(p, drawer, r),
        DrawerTab::Config => config_tab(app, p),
    };
    let summary = smooth_scroll(scrollable(summary).style(theme::scrollable_style(p)));
    let panel = container(
        column![
            container(summary).max_height(125),
            drawer_actions(p, script, watcher)
        ]
        .extend(autostart_bar(p, script))
        .push(theme::hairline(p))
        .push(tabs)
        .push(content)
        .spacing(15)
        .height(Fill),
    )
    .padding(22)
    .width(480.0)
    .height(Fill)
    .style(theme::drawer_panel(p));

    // Translate the whole panel so text keeps its final line breaks throughout the slide.
    let sliding =
        float(opaque(panel)).translate(move |bounds, _| Vector::new(bounds.width * (1.0 - t), 0.0));
    Some(
        stack![
            backdrop(p, t, Message::CloseDrawer),
            container(sliding).align_right(Fill).height(Fill)
        ]
        .into(),
    )
}

fn drawer_actions<'a>(p: Palette, script: &EnrichedScript, watcher: bool) -> Element<'a, Message> {
    let r = &script.record;
    let (label, message) = if r.kind == "daemon" {
        (
            if script.running {
                "关闭常驻"
            } else {
                "开启常驻"
            },
            Message::ToggleDaemon(r.id.clone(), !script.running),
        )
    } else {
        ("立即运行", Message::RunScript(r.id.clone()))
    };
    let location = if r.script_path.is_empty() {
        &r.working_dir
    } else {
        &r.script_path
    };
    let mut bar = row![button(text(label).size(13).font(ui_font_medium()))
        .padding([7, 14])
        .style(theme::btn_primary(p))
        .on_press(message)]
    .align_y(Center)
    .spacing(6);
    if watcher {
        bar = bar.push(action(p, "立即补蓝", Message::SweepBlueNow));
    }
    bar = bar
        .push(action(
            p,
            "编辑",
            Message::OpenEditScriptModal(r.id.clone()),
        ))
        .push(action(
            p,
            "所在目录",
            Message::OpenInExplorer(location.clone()),
        ))
        .push(external_editor(p, r));
    if !r.builtin {
        bar = bar.push(
            button(text("删除").size(13).color(p.err))
                .padding([7, 10])
                .style(theme::btn_ghost(p))
                .on_press(Message::RequestDeleteScript(r.id.clone())),
        );
    }
    bar.wrap().into()
}

fn autostart_bar<'a>(p: Palette, script: &EnrichedScript) -> Option<Element<'a, Message>> {
    let r = &script.record;
    let (label, enabled, toggle) = match r.kind.as_str() {
        "scheduled_task" => {
            let (name, path, enabled) = match &script.task_info {
                Some(task) => (&task.task_name, &task.task_path, task.state != "Disabled"),
                None => (&r.task_name, &r.task_path, false),
            };
            (
                "计划任务启用",
                enabled,
                Message::ToggleScheduledTask {
                    task_name: name.clone(),
                    task_path: path.clone(),
                    enable: !enabled,
                },
            )
        }
        "daemon" => (
            "后台常驻（含开机自启）",
            script.running,
            Message::ToggleDaemon(r.id.clone(), !script.running),
        ),
        "manual" => {
            if r.script_path.trim().is_empty() {
                return None;
            }
            let enabled = script.autostart_enabled;
            (
                "开机自动运行",
                enabled,
                Message::ToggleDaemonAutostart(r.id.clone(), !enabled),
            )
        }
        _ => return None,
    };
    let mut bar = row![
        text(label).size(13).color(p.text_sec),
        magpie_switch(p, enabled, toggle),
        space().width(Fill)
    ]
    .align_y(Center)
    .spacing(10);
    if r.kind == "daemon" && script.running {
        let metric = |value| text(value).font(mono_font()).size(12).color(p.text_sec);
        if let Some(pid) = script.pid {
            bar = bar.push(metric(format!("PID {pid}")));
        }
        if let Some(mb) = script.memory_mb {
            bar = bar.push(metric(format!("{mb:.1} MB")));
        }
    }
    Some(bar.into())
}

fn viewer<'a>(p: Palette, body: Text<'a>, tail: bool) -> Element<'a, Message> {
    let content = body
        .font(mono_font())
        .size(13)
        .color(p.code_text)
        .width(Fill);
    let scroll = scrollable(content)
        .width(Fill)
        .height(Fill)
        .spacing(8)
        .style(theme::scrollable_style(p));
    let scroll = if tail { scroll.anchor_bottom() } else { scroll };
    container(smooth_scroll(scroll))
        .height(Fill)
        .width(Fill)
        .padding(14)
        .style(theme::code_block(p))
        .into()
}

fn output_text(run: &RunRecord) -> Cow<'_, str> {
    match (run.stdout.is_empty(), run.stderr.is_empty()) {
        (false, false) => format!("{}\n\n[stderr]\n{}", run.stdout, run.stderr).into(),
        (false, true) => Cow::Borrowed(&run.stdout),
        (true, false) => Cow::Borrowed(&run.stderr),
        (true, true) => Cow::Borrowed(""),
    }
}

fn output_tab<'a>(p: Palette, run: Option<&'a RunRecord>) -> Element<'a, Message> {
    let Some(run) = run else {
        return viewer(p, text("暂无运行记录"), false);
    };
    let (label, tone) = if run.ok {
        ("成功", StatusTone::Ok)
    } else {
        ("失败", StatusTone::Error)
    };
    let toolbar = row![
        text(run.timestamp.as_str())
            .font(mono_font())
            .size(12)
            .color(p.text_sec),
        status_pill(p, label, tone),
        text(format!("{:.2}s", run.duration_sec))
            .font(mono_font())
            .size(12)
            .color(p.text_sec),
        space().width(Fill),
        copy_button(p, move || output_text(run).into_owned())
    ]
    .spacing(9)
    .align_y(Center);
    let output = output_text(run);
    let body = if output.is_empty() {
        text("本次运行没有输出")
    } else {
        text(output)
    };
    column![toolbar, viewer(p, body, false)]
        .spacing(10)
        .height(Fill)
        .into()
}

fn log_tab<'a>(p: Palette, drawer: &'a DrawerState) -> Element<'a, Message> {
    let toolbar = row![
        text("自动刷新").size(13).color(p.text_sec),
        magpie_switch(
            p,
            drawer.auto_refresh,
            Message::ToggleDrawerAutoRefresh(!drawer.auto_refresh)
        ),
        space().width(Fill),
        action(p, "刷新", Message::RefreshDrawerContent),
        button(text("清空").size(13).color(p.err))
            .padding([7, 10])
            .style(theme::btn_ghost(p))
            .on_press(Message::ClearDrawerLog),
        copy_button(p, move || drawer.log_content.clone()),
    ]
    .align_y(Center)
    .spacing(9);
    let body = if drawer.loading {
        "正在读取日志…"
    } else {
        drawer.log_content.as_str()
    };
    column![toolbar, viewer(p, text(body), true)]
        .spacing(10)
        .height(Fill)
        .into()
}

fn source_tab<'a>(p: Palette, drawer: &'a DrawerState, r: &ScriptRecord) -> Element<'a, Message> {
    let toolbar = row![
        space().width(Fill),
        copy_button(p, move || drawer.source_content.clone()),
        external_editor(p, r)
    ]
    .align_y(Center)
    .spacing(8);
    let body = if drawer.loading {
        "正在读取源码…"
    } else {
        drawer.source_content.as_str()
    };
    column![toolbar, viewer(p, text(body), false)]
        .spacing(10)
        .height(Fill)
        .into()
}

fn config_tab(app: &App, p: Palette) -> Element<'_, Message> {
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
    .width(240)
    .padding([7, 10])
    .style(theme::pick_list_style(p))
    .menu_style(theme::menu_style(p));
    let label = |name: &'static str| text(name).font(ui_font_medium()).size(13).width(Fill);
    let mut settings = column![
        row![label("目标图标样式"), picker].align_y(Center),
        theme::hairline(p),
        row![
            label("递归监听子文件夹"),
            magpie_switch(
                p,
                cfg.include_subdirectories,
                Message::ToggleWatchSubdirs(!cfg.include_subdirectories)
            )
        ]
        .align_y(Center),
        theme::hairline(p),
        row![
            label("监听目录"),
            action(p, "+ 添加目录", Message::PickWatchDir)
        ]
        .align_y(Center),
    ]
    .spacing(12);
    if cfg.watch_dirs.is_empty() {
        settings = settings.push(text("尚未添加监听目录").size(13).color(p.text_muted));
    }
    for (idx, dir) in cfg.watch_dirs.iter().enumerate() {
        settings = settings.push(
            row![
                text(dir.as_str())
                    .font(mono_font())
                    .size(12)
                    .color(p.text_sec)
                    .wrapping(text::Wrapping::WordOrGlyph)
                    .width(Fill),
                close_button(p, Message::RemoveWatchDir(idx))
            ]
            .spacing(8)
            .align_y(Center),
        );
    }
    let card = container(settings)
        .padding(14)
        .width(Fill)
        .style(theme::card(p));
    smooth_scroll(
        scrollable(card)
            .spacing(8)
            .height(Fill)
            .style(theme::scrollable_style(p)),
    )
    .into()
}

fn dialog<'a>(
    p: Palette,
    t: f32,
    dismiss: Message,
    panel: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    stack![
        backdrop(p, t, dismiss),
        container(opaque(panel)).padding(20).center(Fill)
    ]
    .into()
}

fn input<'a>(
    p: Palette,
    value: &str,
    hint: &str,
    changed: fn(String) -> Message,
) -> TextInput<'a, Message> {
    text_input(hint, value)
        .on_input(changed)
        .width(Fill)
        .font(theme::ui_font())
        .size(13)
        .padding([8, 10])
        .style(theme::text_input_style(p))
}

fn field<'a>(
    p: Palette,
    label: &'static str,
    control: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    row![text(label).size(13).color(p.text_sec).width(76)]
        .push(control)
        .spacing(10)
        .align_y(Center)
        .into()
}

fn path_field<'a>(
    p: Palette,
    label: &'static str,
    value: &str,
    changed: fn(String) -> Message,
    browse: Message,
) -> Element<'a, Message> {
    field(
        p,
        label,
        row![input(p, value, "", changed), action(p, "浏览", browse)]
            .spacing(8)
            .align_y(Center),
    )
}

pub fn modal<'a>(app: &'a App, p: Palette) -> Option<Element<'a, Message>> {
    let form = app.modal_form.as_ref()?;
    let t = app.anim.modal_t;
    if t <= 0.005 {
        return None;
    }

    let title = if form.editing_id.is_some() {
        "编辑脚本"
    } else {
        "添加脚本"
    };
    let header = row![
        text(title)
            .size(19)
            .font(ui_font_semibold())
            .color(p.text)
            .width(Fill),
        close_button(p, Message::CloseModal)
    ]
    .align_y(Center);

    let mut kinds = row![].spacing(5).width(Fill);
    for (kind, label) in [
        ("daemon", "后台守护"),
        ("scheduled_task", "定时任务"),
        ("manual", "手动脚本"),
    ] {
        kinds = kinds.push(
            button(text(label).size(13).center().width(Fill))
                .padding([8, 6])
                .width(Fill)
                .style(theme::btn_tab(p, form.kind == kind))
                .on_press(Message::FormKindChanged(kind.into())),
        );
    }
    let mut fields = column![
        field(
            p,
            "名称",
            input(p, &form.name, "脚本名称", Message::FormNameChanged).id("script_form_name")
        ),
        field(p, "类型", kinds),
        field(
            p,
            "分类",
            input(p, &form.category, "自定义", Message::FormCategoryChanged)
        ),
        field(
            p,
            "说明",
            input(p, &form.description, "简述用途", Message::FormDescChanged)
        ),
        path_field(
            p,
            "脚本路径",
            &form.script_path,
            Message::FormScriptPathChanged,
            Message::PickFormScriptFile
        ),
        path_field(
            p,
            "工作目录",
            &form.working_dir,
            Message::FormWorkingDirChanged,
            Message::PickFormWorkingDir
        ),
        field(
            p,
            "启动参数",
            input(p, &form.arguments, "可选", Message::FormArgumentsChanged)
        ),
        path_field(
            p,
            "日志文件",
            &form.log_path,
            Message::FormLogPathChanged,
            Message::PickFormLogFile
        ),
    ]
    .spacing(11)
    .padding(1);
    if form.kind == "daemon" {
        fields = fields.push(field(
            p,
            "PID 文件",
            input(
                p,
                &form.pid_file,
                "PID 文件路径",
                Message::FormPidFileChanged,
            ),
        ));
    }
    if matches!(form.kind.as_str(), "daemon" | "scheduled_task") {
        fields = fields
            .push(field(
                p,
                "任务名称",
                input(
                    p,
                    &form.task_name,
                    "Windows 计划任务名称",
                    Message::FormTaskNameChanged,
                ),
            ))
            .push(field(
                p,
                "任务路径",
                input(p, &form.task_path, "\\", Message::FormTaskPathChanged),
            ));
    }

    let footer = row![
        space().width(Fill),
        action(p, "取消", Message::CloseModal),
        button(text("保存").font(ui_font_medium()).size(13))
            .padding([7, 20])
            .style(theme::btn_primary(p))
            .on_press(Message::SaveScriptForm)
    ]
    .spacing(10)
    .align_y(Center);
    let panel = container(
        column![
            header,
            smooth_scroll(
                scrollable(fields)
                    .spacing(10)
                    .height(Fill)
                    .style(theme::scrollable_style(p))
            ),
            theme::hairline(p),
            footer
        ]
        .spacing(15),
    )
    .width(540)
    .height(match form.kind.as_str() {
        "daemon" => 680,
        "scheduled_task" => 634,
        _ => 542,
    })
    .padding(22)
    .style(theme::modal_panel(p));
    Some(dialog(p, t, Message::CloseModal, panel))
}

pub fn confirm<'a>(app: &'a App, p: Palette) -> Option<Element<'a, Message>> {
    let pending = app.confirm_delete.as_ref()?;
    let t = app.anim.modal_t;
    if t <= 0.005 {
        return None;
    }

    let panel = container(
        column![
            row![
                icon(IconName::Trash, 19.0, p.err),
                text("移除脚本")
                    .font(ui_font_semibold())
                    .size(18)
                    .color(p.text)
            ]
            .align_y(Center)
            .spacing(10),
            text(format!(
                "确定从 WinScript 移除「{}」吗？",
                pending.script_name
            ))
            .size(14)
            .color(p.text),
            text("磁盘上的脚本文件会保留。").size(13).color(p.text_sec),
            row![
                space().width(Fill),
                action(p, "取消", Message::CancelConfirm),
                button(text("确认移除").size(13).font(ui_font_medium()))
                    .padding([7, 15])
                    .style(theme::btn_danger(p))
                    .on_press(Message::ConfirmDeleteScript)
            ]
            .spacing(10)
            .align_y(Center)
        ]
        .spacing(15),
    )
    .width(420)
    .padding(24)
    .style(theme::modal_panel(p));
    Some(dialog(p, t, Message::CancelConfirm, panel))
}

pub fn toast<'a>(app: &'a App, p: Palette) -> Option<Element<'a, Message>> {
    let t = app.toast.as_ref()?;
    let (symbol, color) = if t.is_error {
        (IconName::Info, p.err)
    } else {
        (IconName::Check, p.ok)
    };
    let pill = container(
        row![
            icon(symbol, 17.0, color),
            text(t.message.as_str())
                .size(13)
                .font(ui_font_medium())
                .color(color)
        ]
        .align_y(Center)
        .spacing(9),
    )
    .padding([12, 16])
    .max_width(420)
    .style(theme::toast_box(p, t.is_error));
    Some(
        container(pill)
            .align_right(Fill)
            .align_bottom(Fill)
            .padding(24)
            .into(),
    )
}
