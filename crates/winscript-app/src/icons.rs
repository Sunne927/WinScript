use iced::widget::image;
use iced::{Color, ContentFit, Element};
use resvg::tiny_skia;
use resvg::usvg;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

impl IconName {
    fn svg_path(self) -> &'static str {
        match self {
            Self::Daemon => "M22 12h-4l-3 9L9 3l-3 9H2",
            Self::Clock => "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0ZM12 6v6l4 2",
            Self::Terminal => "m4 17 6-6-6-6m8 14h8",
            Self::FileText => {
                "M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8ZM14 2v6h6M8 9h2m-2 4h8m-8 4h8"
            }
            Self::Calendar => {
                "M8 2v4m8-4v4M3 10h18M5 4h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2Z"
            }
            Self::Power => "M12 2v10m6.36-5.36a9 9 0 1 1-12.72 0",
            Self::Settings => {
                "M9.67 4.32 10.1 2h3.8l.43 2.32 1.76.73 1.95-1.34 2.69 2.69-1.34 1.95.73 1.76L22 10.5v3l-1.88.39-.73 1.76 1.34 1.95-2.69 2.69-1.95-1.34-1.76.73L13.9 22h-3.8l-.43-2.32-1.76-.73-1.95 1.34-2.69-2.69 1.34-1.95-.73-1.76L2 13.5v-3l1.88-.39.73-1.76L3.27 6.4l2.69-2.69 1.95 1.34ZM15 12a3 3 0 1 1-6 0 3 3 0 1 1 6 0Z"
            }
            Self::Plus => "M5 12h14M12 5v14",
            Self::Refresh => {
                "M3 12a9 9 0 0 1 15-6.7L21 8m0-5v5h-5m5 4a9 9 0 0 1-15 6.7L3 16m0 5v-5h5"
            }
            Self::Search => "M19 11a8 8 0 1 1-16 0 8 8 0 1 1 16 0Zm-2.35 5.65L21 21",
            Self::Sun => {
                "M16 12a4 4 0 1 1-8 0 4 4 0 1 1 8 0ZM12 2v2m0 16v2M2 12h2m16 0h2M4.93 4.93l1.41 1.41m11.32 11.32 1.41 1.41M4.93 19.07l1.41-1.41M17.66 6.34l1.41-1.41"
            }
            Self::Moon => "M20.99 12.9A9 9 0 1 1 11.1 3a7 7 0 0 0 9.89 9.9Z",
            Self::Play => "M6 4a1 1 0 0 1 1.51-.86l13 8a1 1 0 0 1 0 1.72l-13 8A1 1 0 0 1 6 20Z",
            Self::Folder => {
                "M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-8l-2-2H4a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2Z"
            }
            Self::Trash => "M3 6h18M9 6V3h6v3M5 6l1 15h12l1-15m-9 4v7m4-7v7",
            Self::Copy => {
                "M8 8h11a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-9a2 2 0 0 1-2-2ZM15 5V4a2 2 0 0 0-2-2H4a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h1"
            }
            Self::Close => "M5 5l14 14M19 5 5 19",
            Self::Minimize => "M4 12h16",
            Self::Maximize => "M4.5 4.5h15v15h-15Z",
            Self::Restore => "M4 8h12v12H4ZM8 8V4h12v12h-4",
            Self::ChevronRight => "m9 18 6-6-6-6",
            Self::Check => "M20 6 9 17l-5-5",
            Self::Info => "M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0ZM12 11v5m0-9h.01",
        }
    }
}

/// Rasterizes pure-path Lucide SVGs at 48x48 physical pixels using path-only `resvg`
/// (zero `fontdb` / zero Windows system-font scans!) and caches RGBA handles by `(icon, color)`.
type IconCache = Mutex<HashMap<(IconName, [u8; 4]), image::Handle>>;

fn cached_handle(name: IconName, color: Color) -> image::Handle {
    static CACHE: OnceLock<IconCache> = OnceLock::new();
    let rgba = color.into_rgba8();
    let key = (name, rgba);
    let map = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some(existing) = map.lock().unwrap().get(&key) {
        return existing.clone();
    }

    const TEX: u32 = 48;
    let hex = format!("#{:02x}{:02x}{:02x}", rgba[0], rgba[1], rgba[2]);
    let svg_src = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="{hex}" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round"><path d="{}"/></svg>"#,
        name.svg_path()
    );

    let mut pixmap = tiny_skia::Pixmap::new(TEX, TEX).expect("pixmap alloc");
    if let Ok(tree) = usvg::Tree::from_str(&svg_src, &usvg::Options::default()) {
        let scale = TEX as f32 / 24.0;
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(scale, scale),
            &mut pixmap.as_mut(),
        );
    }

    // `resvg` outputs premultiplied RGBA; convert to straight RGBA for iced `image::Handle::from_rgba`.
    let alpha_mul = f32::from(rgba[3]) / 255.0;
    let mut straight = pixmap.take();
    for px in straight.as_chunks_mut::<4>().0 {
        let a = px[3];
        if a > 0 {
            let af = f32::from(a) / 255.0;
            px[0] = (f32::from(px[0]) / af).min(255.0) as u8;
            px[1] = (f32::from(px[1]) / af).min(255.0) as u8;
            px[2] = (f32::from(px[2]) / af).min(255.0) as u8;
            px[3] = (f32::from(a) * alpha_mul).round().min(255.0) as u8;
        }
    }

    let handle = image::Handle::from_rgba(TEX, TEX, straight);
    map.lock().unwrap().insert(key, handle.clone());
    handle
}

pub fn icon<'a, M: 'a>(name: IconName, size: f32, color: Color) -> Element<'a, M> {
    image(cached_handle(name, color))
        .width(size)
        .height(size)
        .content_fit(ContentFit::Contain)
        .filter_method(image::FilterMethod::Linear)
        .into()
}
