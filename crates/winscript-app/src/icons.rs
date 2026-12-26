use iced::widget::svg;
use iced::{Color, Element};
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconName {
    Daemon,
    Clock,
    Terminal,
    FileText,
    Calendar,
    Power,
    Settings,
    Plus,
    Refresh,
    Search,
    Sun,
    Moon,
    Play,
    Folder,
    Trash,
    Copy,
    Close,
    Minimize,
    Maximize,
    Restore,
    ChevronRight,
    Check,
    Info,
}

// Each glyph shares one handle across sizes and themes. Tiny-skia applies
// the requested RGB after rasterization, retaining the stroke's coverage.
macro_rules! glyph {
    ($path:literal) => {{
        static HANDLE: OnceLock<svg::Handle> = OnceLock::new();
        HANDLE
            .get_or_init(|| {
                svg::Handle::from_memory(
                    concat!(
                        r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d=""##,
                        $path,
                        r#""/></svg>"#
                    )
                    .as_bytes(),
                )
            })
            .clone()
    }};
}

impl IconName {
    pub(crate) fn handle(self) -> svg::Handle {
        match self {
            Self::Daemon => glyph!(
                "M22 12h-4l-3 9L9 3l-3 9H2"
            ),
            Self::Clock => glyph!("M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0ZM12 6v6l4 2"),
            Self::Terminal => glyph!("m4 17 6-6-6-6m8 14h8"),
            Self::FileText => glyph!(
                "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8ZM14 2v6h6M8 9h2m-2 4h8m-8 4h8"
            ),
            Self::Calendar => glyph!(
                "M8 2v4m8-4v4M3 10h18M5 4h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2Z"
            ),
            Self::Power => glyph!("M12 2v10m6.36-5.36a9 9 0 1 1-12.72 0"),
            Self::Settings => glyph!(
                "M9.67 4.32 10.1 2h3.8l.43 2.32 1.76.73 1.95-1.34 2.69 2.69-1.34 1.95.73 1.76L22 10.5v3l-1.88.39-.73 1.76 1.34 1.95-2.69 2.69-1.95-1.34-1.76.73L13.9 22h-3.8l-.43-2.32-1.76-.73-1.95 1.34-2.69-2.69 1.34-1.95-.73-1.76L2 13.5v-3l1.88-.39.73-1.76L3.27 6.4l2.69-2.69 1.95 1.34ZM15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0Z"
            ),
            Self::Plus => glyph!("M5 12h14M12 5v14"),
            Self::Refresh => glyph!(
                "M3 12a9 9 0 0 1 15-6.7L21 8m0-5v5h-5m5 4a9 9 0 0 1-15 6.7L3 16m0 5v-5h5"
            ),
            Self::Search => glyph!("M19 11a8 8 0 1 1-16 0 8 8 0 1 1 16 0Zm-2.35 5.65L21 21"),
            Self::Sun => glyph!(
                "M16 12a4 4 0 1 1-8 0 4 4 0 1 1 8 0ZM12 2v2m0 16v2M2 12h2m16 0h2M4.93 4.93l1.41 1.41m11.32 11.32 1.41 1.41M4.93 19.07l1.41-1.41M17.66 6.34l1.41-1.41"
            ),
            Self::Moon => glyph!("M20.99 12.9A9 9 0 1 1 11.1 3a7 7 0 0 0 9.89 9.9Z"),
            Self::Play => glyph!("M6 4a1 1 0 0 1 1.51-.86l13 8a1 1 0 0 1 0 1.72l-13 8A1 1 0 0 1 6 20Z"),
            Self::Folder => glyph!(
                "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-8l-2-2H4a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2Z"
            ),
            Self::Trash => glyph!("M3 6h18M9 6V3h6v3M5 6l1 15h12l1-15m-9 4v7m4-7v7"),
            Self::Copy => glyph!(
                "M8 8h11a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-9a2 2 0 0 1-2-2ZM15 5V4a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h1"
            ),
            Self::Close => glyph!("M5 5l14 14M19 5 5 19"),
            Self::Minimize => glyph!("M4 12h16"),
            Self::Maximize => glyph!("M4.5 4.5h15v15h-15Z"),
            Self::Restore => glyph!("M4 8h12v12H4ZM8 8V4h12v12h-4"),
            Self::ChevronRight => glyph!("m9 18 6-6-6-6"),
            Self::Check => glyph!("M20 6 9 17l-5-5"),
            Self::Info => glyph!("M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0ZM12 11v5m0-9h.01"),
        }
    }
}

pub fn icon<'a, M: 'a>(name: IconName, size: f32, color: Color) -> Element<'a, M> {
    svg(name.handle())
        .width(size)
        .height(size)
        .opacity(color.a)
        .style(move |_, _| svg::Style { color: Some(color) })
        .into()
}
