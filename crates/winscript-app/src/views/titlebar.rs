use crate::icons::{icon, IconName};
use crate::message::Message;
use crate::state::App;
use crate::theme::{self, AppThemeMode, Palette};
use iced::widget::{button, container, mouse_area, row, space, stack, svg, text, text_input};
use iced::{padding, Center, Color, ContentFit, Element, Fill};

const HEIGHT: u32 = 46;

pub fn view(app: &App, p: Palette) -> Element<'_, Message> {
    let (group, page) = app.page.breadcrumb();
    let breadcrumb = row![
        text(group).size(13).color(p.text_sec),
        text("/").size(13).color(p.text_muted),
        text(page)
            .size(13)
            .font(theme::ui_font_semibold())
            .color(p.text),
    ]
    .padding(padding::left(20))
    .spacing(9)
    .align_y(Center)
    .width(Fill)
    .height(HEIGHT);
    let drag = mouse_area(breadcrumb)
        .on_press(Message::WindowDrag)
        .on_double_click(Message::WindowToggleMaximize);

    let mut actions = row![].align_y(Center).spacing(6);
    if app.page.supports_search() {
        let input = text_input("搜索", &app.search_query)
            .font(theme::ui_font())
            .size(13)
            .width(176)
            .padding(padding::vertical(6).left(31).right(9))
            .style(theme::text_input_style(p))
            .on_input(Message::SearchChanged);
        let lens = container(icon(IconName::Search, 15.0, p.text_muted))
            .padding(padding::left(10))
            .center_y(Fill);
        actions = actions.push(stack![input, lens]);
    }

    let mode_icon = match app.theme_mode {
        AppThemeMode::Light => IconName::Moon,
        AppThemeMode::Dark => IconName::Sun,
    };
    let create = button(
        row![
            icon(IconName::Plus, 15.0, p.accent_text),
            text("新建").size(13).font(theme::ui_font_medium()),
        ]
        .spacing(5)
        .align_y(Center)
        .height(30),
    )
    .padding([0, 12])
    .style(theme::btn_primary(p))
    .on_press(Message::OpenAddScriptModal);

    let actions = actions
        .push(tool(p, IconName::Refresh, Message::RefreshAll))
        .push(tool(p, mode_icon, Message::ToggleTheme))
        .push(create);
    let maximize = if app.is_maximized {
        IconName::Restore
    } else {
        IconName::Maximize
    };

    let bar = row![
        drag,
        actions,
        space().width(12),
        window_control(p, IconName::Minimize, Message::WindowMinimize),
        window_control(p, maximize, Message::WindowToggleMaximize),
        window_control(p, IconName::Close, Message::WindowClose),
    ]
    .width(Fill)
    .height(HEIGHT)
    .align_y(Center);

    container(bar).style(theme::titlebar_bg(p)).into()
}

fn tool<'a>(p: Palette, name: IconName, message: Message) -> Element<'a, Message> {
    button(icon(name, 16.0, p.text_sec))
        .padding(7)
        .style(theme::btn_ghost(p))
        .on_press(message)
        .into()
}

fn window_control<'a>(p: Palette, name: IconName, message: Message) -> Element<'a, Message> {
    let is_close = name == IconName::Close;
    // Match the SVG hover bounds to the button while keeping its glyph at 16px.
    let glyph = svg(name.handle())
        .width(HEIGHT)
        .height(HEIGHT)
        .content_fit(ContentFit::ScaleDown)
        .style(move |_, status| {
            let color = if is_close && matches!(status, svg::Status::Hovered) {
                Color::WHITE
            } else {
                p.text
            };
            svg::Style { color: Some(color) }
        });

    button(glyph)
        .padding(0)
        .style(theme::btn_win_ctrl(p, is_close))
        .on_press(message)
        .into()
}
