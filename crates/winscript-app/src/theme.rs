use iced::font::Weight;
use iced::overlay::menu;
use iced::widget::{button, container, pick_list, rule, scrollable, space, text, text_input};
use iced::{alignment, border, color, Border, Color, Element, Font, Shadow, Theme, Vector};
use winscript_core::StatusTone;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppThemeMode {
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg: Color,
    pub sidebar: Color,
    pub surface: Color,
    pub surface_hover: Color,
    pub border: Color,
    pub border_strong: Color,
    pub text: Color,
    pub text_sec: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_text: Color,
    pub ok: Color,
    pub ok_bg: Color,
    pub warn: Color,
    pub warn_bg: Color,
    pub err: Color,
    pub err_bg: Color,
    pub code_bg: Color,
    pub code_text: Color,
    pub overlay_scrim: Color,
}

pub fn palette(mode: AppThemeMode) -> Palette {
    match mode {
        AppThemeMode::Light => Palette {
            bg: color!(0xF4F5F6),
            sidebar: color!(0xF4F5F6),
            surface: Color::WHITE,
            surface_hover: color!(0xF7F8FA),
            border: color!(0xE5E7EB),
            border_strong: color!(0xD4D7DD),
            text: color!(0x16181D),
            text_sec: color!(0x5B6270),
            text_muted: color!(0x8C93A0),
            accent: color!(0x1F2329),
            accent_text: Color::WHITE,
            ok: color!(0x16803C),
            ok_bg: color!(0xECFDF3),
            warn: color!(0xB45309),
            warn_bg: color!(0xFFFBEB),
            err: color!(0xDC2626),
            err_bg: color!(0xFEF2F2),
            code_bg: color!(0x181A1F),
            code_text: color!(0xE5E7EB),
            overlay_scrim: color!(0x16181D, 0.28),
        },
        AppThemeMode::Dark => Palette {
            bg: color!(0x191B1F),
            sidebar: color!(0x191B1F),
            surface: color!(0x22252B),
            surface_hover: color!(0x292D35),
            border: color!(0x30353F),
            border_strong: color!(0x3F4552),
            text: color!(0xF3F4F6),
            text_sec: color!(0x9CA3AF),
            text_muted: color!(0x6B7280),
            accent: color!(0xF3F4F6),
            accent_text: color!(0x16181D),
            ok: color!(0x4ADE80),
            ok_bg: color!(0x143322),
            warn: color!(0xFBBF24),
            warn_bg: color!(0x382A12),
            err: color!(0xF87171),
            err_bg: color!(0x3B181A),
            code_bg: color!(0x111317),
            code_text: color!(0xE5E7EB),
            overlay_scrim: color!(0x000000, 0.52),
        },
    }
}

pub fn iced_theme(mode: AppThemeMode) -> iced::Theme {
    let p = palette(mode);
    let name = match mode {
        AppThemeMode::Light => "WinScript Light",
        AppThemeMode::Dark => "WinScript Dark",
    };

    Theme::custom(
        name,
        iced::theme::Palette {
            background: p.bg,
            text: p.text,
            primary: p.accent,
            success: p.ok,
            warning: p.warn,
            danger: p.err,
        },
    )
}

pub fn ui_font() -> Font {
    Font::with_name("HarmonyOS Sans SC")
}

pub fn ui_font_medium() -> Font {
    Font {
        weight: Weight::Medium,
        ..ui_font()
    }
}

pub fn ui_font_semibold() -> Font {
    Font {
        weight: Weight::Semibold,
        ..ui_font()
    }
}

pub fn mono_font() -> Font {
    Font::with_name("JetBrains Mono")
}

fn outline(radius: f32, color: Color) -> Border {
    border::rounded(radius).width(1).color(color)
}

fn shadow(y: f32, blur_radius: f32, opacity: f32) -> Shadow {
    Shadow {
        color: Color::BLACK.scale_alpha(opacity),
        offset: Vector::new(0.0, y),
        blur_radius,
    }
}

pub fn card(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        container::background(p.surface)
            .color(p.text)
            .border(outline(10.0, p.border))
    }
}

pub fn sidebar_bg(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::background(p.sidebar).color(p.text)
}

pub fn titlebar_bg(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::background(p.bg).color(p.text)
}

pub fn code_block(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        container::background(p.code_bg)
            .color(p.code_text)
            .border(border::rounded(8))
    }
}

pub fn drawer_panel(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        container::background(p.surface)
            .color(p.text)
            .border(outline(0.0, p.border))
            .shadow(shadow(0.0, 24.0, 0.12))
    }
}

pub fn modal_panel(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        container::background(p.surface)
            .color(p.text)
            .border(outline(14.0, p.border))
            .shadow(shadow(10.0, 32.0, 0.16))
    }
}

pub fn toast_box(p: Palette, is_error: bool) -> impl Fn(&Theme) -> container::Style {
    let (fg, bg) = if is_error {
        (p.err, p.err_bg)
    } else {
        (p.ok, p.ok_bg)
    };
    move |_| {
        container::background(bg)
            .color(fg)
            .border(outline(9.0, fg.scale_alpha(0.18)))
            .shadow(shadow(4.0, 16.0, 0.1))
    }
}

fn button_style(bg: Color, fg: Color, border: Border) -> button::Style {
    button::Style {
        background: Some(bg.into()),
        text_color: fg,
        border,
        ..button::Style::default()
    }
}

pub fn btn_primary(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let opacity = match status {
            button::Status::Active => 1.0,
            button::Status::Hovered => 0.9,
            button::Status::Pressed => 0.78,
            button::Status::Disabled => 0.4,
        };
        button_style(
            p.accent.scale_alpha(opacity),
            p.accent_text,
            border::rounded(7),
        )
    }
}

pub fn btn_secondary(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, fg, edge) = match status {
            button::Status::Active => (p.surface, p.text, p.border),
            button::Status::Hovered => (p.surface_hover, p.text, p.border_strong),
            button::Status::Pressed => (p.border, p.text, p.border_strong),
            button::Status::Disabled => (p.bg, p.text_muted, p.border),
        };
        button_style(bg, fg, outline(7.0, edge))
    }
}

pub fn btn_ghost(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, fg) = match status {
            button::Status::Active => (Color::TRANSPARENT, p.text_sec),
            button::Status::Hovered => (p.text.scale_alpha(0.06), p.text),
            button::Status::Pressed => (p.text.scale_alpha(0.11), p.text),
            button::Status::Disabled => (Color::TRANSPARENT, p.text_muted),
        };
        button_style(bg, fg, border::rounded(7))
    }
}

pub fn btn_danger(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = match status {
            button::Status::Active => p.err_bg,
            button::Status::Hovered => p.err.scale_alpha(0.14),
            button::Status::Pressed => p.err.scale_alpha(0.22),
            button::Status::Disabled => Color::TRANSPARENT,
        };
        let fg = if status == button::Status::Disabled {
            p.text_muted
        } else {
            p.err
        };
        button_style(bg, fg, border::rounded(7))
    }
}

pub fn btn_nav(p: Palette, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        if active {
            let mut style = btn_secondary(p)(theme, status);
            style.shadow = shadow(1.0, 3.0, 0.04);
            style
        } else {
            btn_ghost(p)(theme, status)
        }
    }
}

pub fn btn_row(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = match status {
            button::Status::Hovered => p.surface_hover,
            button::Status::Pressed => p.border,
            _ => Color::TRANSPARENT,
        };
        button_style(bg, p.text, border::rounded(8))
    }
}

pub fn btn_win_ctrl(
    p: Palette,
    is_close: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        if is_close && matches!(status, button::Status::Hovered | button::Status::Pressed) {
            let red = if status == button::Status::Pressed {
                color!(0xC50F1F)
            } else {
                color!(0xE81123)
            };
            button_style(red, Color::WHITE, Border::default())
        } else {
            button::Style {
                border: Border::default(),
                text_color: p.text,
                ..btn_ghost(p)(theme, status)
            }
        }
    }
}

pub fn btn_tab(p: Palette, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        if active {
            button_style(p.text.scale_alpha(0.08), p.text, border::rounded(6))
        } else {
            btn_ghost(p)(theme, status)
        }
    }
}

pub fn text_input_style(p: Palette) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| {
        let edge = match status {
            text_input::Status::Focused { .. } => p.accent,
            text_input::Status::Hovered => p.border_strong,
            _ => p.border,
        };
        let disabled = status == text_input::Status::Disabled;
        text_input::Style {
            background: (if disabled { p.bg } else { p.surface }).into(),
            border: outline(7.0, edge),
            icon: p.text_muted,
            placeholder: p.text_muted,
            value: if disabled { p.text_muted } else { p.text },
            selection: p.accent.scale_alpha(0.2),
        }
    }
}

pub fn pick_list_style(p: Palette) -> impl Fn(&Theme, pick_list::Status) -> pick_list::Style {
    move |_, status| {
        let edge = match status {
            pick_list::Status::Active => p.border,
            pick_list::Status::Hovered => p.border_strong,
            pick_list::Status::Opened { .. } => p.accent,
        };
        pick_list::Style {
            text_color: p.text,
            placeholder_color: p.text_muted,
            handle_color: p.text_sec,
            background: p.surface.into(),
            border: outline(7.0, edge),
        }
    }
}

pub fn menu_style(p: Palette) -> impl Fn(&Theme) -> iced::overlay::menu::Style {
    move |_| menu::Style {
        background: p.surface.into(),
        border: outline(8.0, p.border_strong),
        text_color: p.text_sec,
        selected_text_color: p.text,
        selected_background: p.surface_hover.into(),
        shadow: shadow(4.0, 14.0, 0.1),
    }
}

pub fn scrollable_style(p: Palette) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    move |theme, status| {
        let (vertical, horizontal) = match status {
            scrollable::Status::Active { .. } => (false, false),
            scrollable::Status::Hovered {
                is_vertical_scrollbar_hovered,
                is_horizontal_scrollbar_hovered,
                ..
            } => (
                is_vertical_scrollbar_hovered,
                is_horizontal_scrollbar_hovered,
            ),
            scrollable::Status::Dragged {
                is_vertical_scrollbar_dragged,
                is_horizontal_scrollbar_dragged,
                ..
            } => (
                is_vertical_scrollbar_dragged,
                is_horizontal_scrollbar_dragged,
            ),
        };
        let rail = |active: bool| scrollable::Rail {
            background: None,
            border: Border::default(),
            scroller: scrollable::Scroller {
                background: if active {
                    p.text_muted.into()
                } else {
                    p.border_strong.into()
                },
                border: border::rounded(6),
            },
        };
        scrollable::Style {
            vertical_rail: rail(vertical),
            horizontal_rail: rail(horizontal),
            ..scrollable::default(theme, status)
        }
    }
}

pub fn magpie_switch<'a, M: Clone + 'a>(p: Palette, checked: bool, on_toggle: M) -> Element<'a, M> {
    let (track, knob, side) = if checked {
        (p.accent, p.accent_text, alignment::Horizontal::Right)
    } else {
        (p.border_strong, Color::WHITE, alignment::Horizontal::Left)
    };
    let dot = container(space().width(14).height(14)).style(move |_| {
        container::background(knob)
            .border(border::rounded(7))
            .shadow(shadow(1.0, 2.0, 0.12))
    });

    button(container(dot).width(32).align_x(side))
        .width(38)
        .height(20)
        .padding(3)
        .on_press(on_toggle)
        .style(move |_, status| {
            let bg = match status {
                button::Status::Hovered | button::Status::Pressed if !checked => p.text_muted,
                button::Status::Pressed => track.scale_alpha(0.8),
                button::Status::Hovered => track.scale_alpha(0.9),
                _ => track,
            };
            button_style(bg, knob, border::rounded(10))
        })
        .into()
}

pub fn hairline<'a, M: 'a>(p: Palette) -> Element<'a, M> {
    rule::horizontal(1)
        .style(move |theme| rule::Style {
            color: p.border,
            ..rule::default(theme)
        })
        .into()
}

pub fn status_pill<'a, M: 'a>(
    p: Palette,
    label: impl Into<String>,
    tone: winscript_core::StatusTone,
) -> Element<'a, M> {
    let (fg, bg) = match tone {
        StatusTone::Ok => (p.ok, p.ok_bg),
        StatusTone::Warn => (p.warn, p.warn_bg),
        StatusTone::Error => (p.err, p.err_bg),
        StatusTone::Neutral => (p.text_sec, p.bg),
    };
    let label: String = label.into();
    container(text(label).font(ui_font_medium()).size(12).color(fg))
        .padding([3, 9])
        .style(move |_| container::background(bg).border(border::rounded(12)))
        .into()
}
