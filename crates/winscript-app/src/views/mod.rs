pub mod overlays;
pub mod pages;
pub mod sidebar;
pub mod titlebar;

use crate::message::Message;
use crate::state::App;
use crate::theme;
use iced::widget::{column, container, row, rule, stack};
use iced::{window, Element, Fill};

pub fn view<'a>(app: &'a App, _window: window::Id) -> Element<'a, Message> {
    let p = theme::palette(app.theme_mode);
    let divider = rule::vertical(1).style(move |theme| rule::Style {
        color: p.border,
        ..rule::default(theme)
    });

    let page = container(pages::view(app, p)).width(Fill).height(Fill);

    let right = column![titlebar::view(app, p), theme::hairline(p), page]
        .width(Fill)
        .height(Fill);
    let base = row![sidebar::view(app, p), divider, right]
        .width(Fill)
        .height(Fill);

    let content = stack![base]
        .extend(overlays::drawer(app, p))
        .extend(overlays::modal(app, p))
        .extend(overlays::confirm(app, p))
        .extend(overlays::toast(app, p));

    // Windows 11 DWM supplies the hardware-antialiased rounded corners, border, and drop shadow.
    container(content)
        .width(Fill)
        .height(Fill)
        .style(move |_| container::background(p.bg).color(p.text))
        .into()
}
