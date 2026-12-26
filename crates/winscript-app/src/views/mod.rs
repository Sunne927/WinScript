pub mod overlays;
pub mod pages;
pub mod sidebar;
pub mod titlebar;

use crate::message::Message;
use crate::state::App;
use crate::theme;
use iced::widget::{column, container, row, rule, stack};
use iced::{padding, window, Border, Element, Fill};

pub fn view<'a>(app: &'a App, _window: window::Id) -> Element<'a, Message> {
    let p = theme::palette(app.theme_mode);
    let divider = rule::vertical(1).style(move |theme| rule::Style {
        color: p.border,
        ..rule::default(theme)
    });

    // Pixel-snapped entrance offset keeps glyph subpixel caches warm at 60-144 FPS.
    let offset = ((1.0 - app.anim.page_t) * 6.0).round();
    let page = container(pages::view(app, p))
        .width(Fill)
        .height(Fill)
        .padding(padding::top(offset));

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

    container(content)
        .width(Fill)
        .height(Fill)
        .padding(1)
        .style(move |_| {
            container::background(p.bg)
                .color(p.text)
                .border(Border::default().width(1).color(p.border_strong))
        })
        .into()
}
