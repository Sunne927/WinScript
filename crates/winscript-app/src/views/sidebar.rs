use crate::icons::{icon, IconName};
use crate::message::Message;
use crate::state::{App, Page};
use crate::theme::{self, Palette};
use crate::tray;
use iced::widget::{button, column, container, image, mouse_area, row, space, text};
use iced::{border, padding, Center, Element, Fill};
use std::sync::OnceLock;

const WIDTH: u32 = 212;

pub fn view(app: &App, p: Palette) -> Element<'_, Message> {
    let (mut daemons, mut scheduled, mut manual) = (0, 0, 0);
    for script in &app.scripts {
        match script.record.kind.as_str() {
            "daemon" => daemons += 1,
            "scheduled_task" => scheduled += 1,
            "manual" => manual += 1,
            _ => {}
        }
    }

    let nav = |page, glyph, count| nav_item(p, app.page, page, glyph, count);
    let groups = column![
        column![
            heading(p, Page::Daemons),
            nav(Page::Daemons, IconName::Daemon, Some(daemons)),
            nav(Page::Scheduled, IconName::Clock, Some(scheduled)),
        ]
        .spacing(3),
        column![
            heading(p, Page::Manual),
            nav(Page::Manual, IconName::Terminal, Some(manual)),
            nav(Page::Logs, IconName::FileText, None),
        ]
        .spacing(3),
        column![
            heading(p, Page::AllTasks),
            nav(Page::AllTasks, IconName::Calendar, None),
            nav(Page::Startup, IconName::Power, None),
        ]
        .spacing(3),
    ]
    .spacing(18);

    let tray_on = app.settings.close_to_tray;
    let tray_card = container(
        column![
            row![
                text("软件托盘驻留")
                    .font(theme::ui_font_medium())
                    .size(13)
                    .color(p.text)
                    .width(Fill),
                theme::magpie_switch(p, tray_on, Message::ToggleCloseToTray(!tray_on)),
            ]
            .align_y(Center)
            .spacing(8),
            text(if tray_on {
                "关窗缩到托盘挂后台"
            } else {
                "关窗直接退出 · 不驻留"
            })
            .size(11)
            .color(p.text_muted),
        ]
        .spacing(4),
    )
    .width(Fill)
    .padding([10, 12])
    .style(theme::card(p));

    let footer = column![
        tray_card,
        theme::hairline(p),
        nav(Page::Settings, IconName::Settings, None),
        container(
            text(format!("管理端 {:.1} MB", app.memory_mb))
                .size(11)
                .color(p.text_muted)
        )
        .padding(padding::left(12)),
    ]
    .spacing(8);

    let body = column![groups, space().height(Fill), footer]
        .height(Fill)
        .padding(padding::horizontal(12).top(8).bottom(16));

    container(column![brand(p), body])
        .width(WIDTH)
        .height(Fill)
        .style(theme::sidebar_bg(p))
        .into()
}

fn brand<'a>(p: Palette) -> Element<'a, Message> {
    static LOGO: OnceLock<image::Handle> = OnceLock::new();
    let logo = LOGO.get_or_init(|| image::Handle::from_bytes(tray::APP_ICON_PNG));
    let header = row![
        image(logo.clone()).width(22).height(22),
        text("WinScript")
            .font(theme::ui_font_semibold())
            .size(15)
            .color(p.text),
    ]
    .align_y(Center)
    .spacing(10)
    .padding(padding::left(22))
    .width(Fill)
    .height(56);

    mouse_area(header)
        .on_press(Message::WindowDrag)
        .on_double_click(Message::WindowToggleMaximize)
        .into()
}

fn heading<'a>(p: Palette, first: Page) -> Element<'a, Message> {
    container(
        text(first.breadcrumb().0)
            .font(theme::ui_font_medium())
            .size(12)
            .color(p.text_muted),
    )
    .padding([3, 12])
    .into()
}

fn nav_item<'a>(
    p: Palette,
    current: Page,
    page: Page,
    glyph: IconName,
    count: Option<usize>,
) -> Element<'a, Message> {
    let active = current == page;
    let (fg, font) = if active {
        (p.text, theme::ui_font_semibold())
    } else {
        (p.text_sec, theme::ui_font())
    };
    let mut content = row![
        icon(glyph, 17.0, fg),
        text(page.breadcrumb().1).font(font).size(14),
    ]
    .width(Fill)
    .height(36)
    .spacing(10)
    .align_y(Center);

    if let Some(count) = count {
        let badge = container(
            text(count.to_string())
                .font(theme::ui_font_medium())
                .size(11)
                .color(fg),
        )
        .padding([2, 7])
        .style(move |_| {
            container::background(p.text.scale_alpha(if active { 0.08 } else { 0.05 }))
                .border(border::rounded(10))
        });
        content = content.push(space().width(Fill)).push(badge);
    }

    button(content)
        .width(Fill)
        .padding([0, 12])
        .style(theme::btn_nav(p, active))
        .on_press(Message::Navigate(page))
        .into()
}
