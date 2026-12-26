use crate::icons::{icon, IconName};
use crate::message::Message;
use crate::state::{App, Page};
use crate::theme::{self, Palette};
use crate::tray;
use iced::widget::{button, column, container, image, mouse_area, row, space, text};
use iced::{border, padding, Center, Element, Fill};
use std::sync::OnceLock;

const WIDTH: u32 = 206;

pub fn view(app: &App, p: Palette) -> Element<'_, Message> {
    let total_scripts = app.scripts.len();
    let nav = |page, glyph, count| nav_item(p, app.page, page, glyph, count);

    let groups = column![
        column![
            heading(p, "脚本管理"),
            nav(Page::Scripts, IconName::Terminal, Some(total_scripts)),
            nav(Page::Logs, IconName::FileText, None),
        ]
        .spacing(3),
        column![
            heading(p, "系统查看"),
            nav(Page::AllTasks, IconName::Calendar, None),
            nav(Page::Startup, IconName::Power, None),
        ]
        .spacing(3),
    ]
    .spacing(20);

    let footer = column![
        theme::hairline(p),
        nav(Page::Settings, IconName::Settings, None),
    ]
    .spacing(8);

    let body = column![groups, space().height(Fill), footer]
        .height(Fill)
        .padding(padding::horizontal(12).top(8).bottom(14));

    container(column![brand(p), body])
        .width(WIDTH)
        .height(Fill)
        .style(theme::sidebar_bg(p))
        .into()
}

fn brand<'a>(p: Palette) -> Element<'a, Message> {
    static LOGO: OnceLock<image::Handle> = OnceLock::new();
    let logo = LOGO.get_or_init(|| {
        if let Some((raw, w, h)) = tray::cached_icon_rgba() {
            image::Handle::from_rgba(*w, *h, raw.clone())
        } else {
            image::Handle::from_rgba(1, 1, vec![0, 0, 0, 0])
        }
    });
    let header = row![
        image(logo.clone()).width(22).height(22),
        text("WinScript")
            .font(theme::ui_font_semibold())
            .size(15)
            .color(p.text),
    ]
    .align_y(Center)
    .spacing(10)
    .padding(padding::left(20))
    .width(Fill)
    .height(52);

    mouse_area(header)
        .on_press(Message::WindowDrag)
        .on_double_click(Message::WindowToggleMaximize)
        .into()
}

fn heading<'a>(p: Palette, title: &'static str) -> Element<'a, Message> {
    container(
        text(title)
            .font(theme::ui_font_medium())
            .size(11)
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
        icon(glyph, 16.0, fg),
        text(page.breadcrumb().1).font(font).size(14),
    ]
    .width(Fill)
    .height(35)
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
