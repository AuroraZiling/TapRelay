use std::{
    collections::BTreeMap,
    sync::{Arc, LazyLock, Mutex},
};

use image::{ImageFormat, RgbaImage, imageops::FilterType};
use nsh_core::{
    element::{Image, ImageSrc, Svg},
    geometry::{REM_SIZE, Radians},
    prelude::*,
};

const APP_ICON_PNG: &[u8] = include_bytes!("../assets/taprelay-128.png");

static APP_ICON_IMAGE: LazyLock<RgbaImage> = LazyLock::new(|| {
    image::load_from_memory_with_format(APP_ICON_PNG, ImageFormat::Png)
        .expect("embedded taprelay-128.png must decode")
        .into_rgba8()
});

static APP_ICON_CACHE: LazyLock<Mutex<BTreeMap<u32, Arc<[u8]>>>> =
    LazyLock::new(|| Mutex::new(BTreeMap::new()));

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum IconName {
    AppWindow,
    ArrowRight,
    Bluetooth,
    BluetoothConnected,
    BluetoothOff,
    Check,
    ChevronRight,
    CircleAlert,
    CircleCheck,
    CircleX,
    Close,
    Ellipsis,
    FileText,
    Folder,
    FolderOpen,
    Github,
    Globe,
    Info,
    Keyboard,
    Languages,
    LayoutDashboard,
    Link2,
    Loader,
    Minus,
    Monitor,
    Moon,
    Mouse,
    PanelLeftClose,
    PanelLeftOpen,
    Pencil,
    Play,
    Plus,
    RefreshCw,
    RotateCw,
    Save,
    Scale,
    ScrollText,
    Search,
    Settings,
    ShieldCheck,
    Smartphone,
    Square,
    StarFill,
    Sun,
    Tablet,
    Trash,
    TriangleAlert,
    UserRound,
    WandSparkles,
    WindowClose,
    WindowMaximize,
    WindowMinimize,
    WindowRestore,
    X,
}

impl IconName {
    pub const ALL: [Self; 54] = [
        Self::AppWindow,
        Self::ArrowRight,
        Self::Bluetooth,
        Self::BluetoothConnected,
        Self::BluetoothOff,
        Self::Check,
        Self::ChevronRight,
        Self::CircleAlert,
        Self::CircleCheck,
        Self::CircleX,
        Self::Close,
        Self::Ellipsis,
        Self::FileText,
        Self::Folder,
        Self::FolderOpen,
        Self::Github,
        Self::Globe,
        Self::Info,
        Self::Keyboard,
        Self::Languages,
        Self::LayoutDashboard,
        Self::Link2,
        Self::Loader,
        Self::Minus,
        Self::Monitor,
        Self::Moon,
        Self::Mouse,
        Self::PanelLeftClose,
        Self::PanelLeftOpen,
        Self::Pencil,
        Self::Play,
        Self::Plus,
        Self::RefreshCw,
        Self::RotateCw,
        Self::Save,
        Self::Scale,
        Self::ScrollText,
        Self::Search,
        Self::Settings,
        Self::ShieldCheck,
        Self::Smartphone,
        Self::Square,
        Self::StarFill,
        Self::Sun,
        Self::Tablet,
        Self::Trash,
        Self::TriangleAlert,
        Self::UserRound,
        Self::WandSparkles,
        Self::WindowClose,
        Self::WindowMaximize,
        Self::WindowMinimize,
        Self::WindowRestore,
        Self::X,
    ];

    pub const fn svg_markup(self) -> &'static str {
        match self {
            Self::AppWindow => include_str!("../assets/icons/app-window.svg"),
            Self::ArrowRight => include_str!("../assets/icons/arrow-right.svg"),
            Self::Bluetooth => include_str!("../assets/icons/bluetooth.svg"),
            Self::BluetoothConnected => include_str!("../assets/icons/bluetooth-connected.svg"),
            Self::BluetoothOff => include_str!("../assets/icons/bluetooth-off.svg"),
            Self::Check => include_str!("../assets/icons/check.svg"),
            Self::ChevronRight => include_str!("../assets/icons/chevron-right.svg"),
            Self::CircleAlert => include_str!("../assets/icons/circle-alert.svg"),
            Self::CircleCheck => include_str!("../assets/icons/circle-check.svg"),
            Self::CircleX => include_str!("../assets/icons/circle-x.svg"),
            Self::Close => include_str!("../assets/icons/close.svg"),
            Self::Ellipsis => include_str!("../assets/icons/ellipsis.svg"),
            Self::FileText => include_str!("../assets/icons/file-text.svg"),
            Self::Folder => include_str!("../assets/icons/folder.svg"),
            Self::FolderOpen => include_str!("../assets/icons/folder-open.svg"),
            Self::Github => include_str!("../assets/icons/github.svg"),
            Self::Globe => include_str!("../assets/icons/globe.svg"),
            Self::Info => include_str!("../assets/icons/info.svg"),
            Self::Keyboard => include_str!("../assets/icons/keyboard.svg"),
            Self::Languages => include_str!("../assets/icons/languages.svg"),
            Self::LayoutDashboard => include_str!("../assets/icons/layout-dashboard.svg"),
            Self::Link2 => include_str!("../assets/icons/link-2.svg"),
            Self::Loader => include_str!("../assets/icons/loader.svg"),
            Self::Minus => include_str!("../assets/icons/minus.svg"),
            Self::Monitor => include_str!("../assets/icons/monitor.svg"),
            Self::Moon => include_str!("../assets/icons/moon.svg"),
            Self::Mouse => include_str!("../assets/icons/mouse.svg"),
            Self::PanelLeftClose => include_str!("../assets/icons/panel-left-close.svg"),
            Self::PanelLeftOpen => include_str!("../assets/icons/panel-left-open.svg"),
            Self::Pencil => include_str!("../assets/icons/pencil.svg"),
            Self::Play => include_str!("../assets/icons/play.svg"),
            Self::Plus => include_str!("../assets/icons/plus.svg"),
            Self::RefreshCw => include_str!("../assets/icons/refresh-cw.svg"),
            Self::RotateCw => include_str!("../assets/icons/rotate-cw.svg"),
            Self::Save => include_str!("../assets/icons/save.svg"),
            Self::Scale => include_str!("../assets/icons/scale.svg"),
            Self::ScrollText => include_str!("../assets/icons/scroll-text.svg"),
            Self::Search => include_str!("../assets/icons/search.svg"),
            Self::Settings => include_str!("../assets/icons/settings.svg"),
            Self::ShieldCheck => include_str!("../assets/icons/shield-check.svg"),
            Self::Smartphone => include_str!("../assets/icons/smartphone.svg"),
            Self::Square => include_str!("../assets/icons/square.svg"),
            Self::StarFill => include_str!("../assets/icons/star-fill.svg"),
            Self::Sun => include_str!("../assets/icons/sun.svg"),
            Self::Tablet => include_str!("../assets/icons/tablet.svg"),
            Self::Trash => include_str!("../assets/icons/trash.svg"),
            Self::TriangleAlert => include_str!("../assets/icons/triangle-alert.svg"),
            Self::UserRound => include_str!("../assets/icons/user-round.svg"),
            Self::WandSparkles => include_str!("../assets/icons/wand-sparkles.svg"),
            Self::WindowClose => include_str!("../assets/icons/window-close.svg"),
            Self::WindowMaximize => include_str!("../assets/icons/window-maximize.svg"),
            Self::WindowMinimize => include_str!("../assets/icons/window-minimize.svg"),
            Self::WindowRestore => include_str!("../assets/icons/window-restore.svg"),
            Self::X => include_str!("../assets/icons/x.svg"),
        }
    }

    pub fn image_src(self) -> ImageSrc {
        ImageSrc::svg_markup(self.svg_markup())
    }
}

#[derive(Clone)]
pub struct Icon {
    inner: Svg,
}

impl Icon {
    pub fn new(name: IconName) -> Self {
        Self {
            inner: svg(name.image_src())
                .size(rems(1.0))
                .flex_shrink_0()
                .pointer_events(PointerEvents::None),
        }
    }

    pub fn size(mut self, len: impl nsh_core::element::IntoReactive<Length>) -> Self {
        self.inner = self.inner.size(len);
        self
    }

    pub fn px_size(self, pt: f32) -> Self {
        self.size(px(pt))
    }

    pub fn xsmall(self) -> Self {
        self.size(rems(0.75))
    }

    pub fn small(self) -> Self {
        self.size(rems(0.875))
    }

    pub fn medium(self) -> Self {
        self.size(rems(1.0))
    }

    pub fn large(self) -> Self {
        self.size(rems(1.25))
    }

    pub fn color(mut self, color: impl nsh_core::element::IntoReactive<AdaptiveColor>) -> Self {
        self.inner = self.inner.text_color(color);
        self
    }

    pub fn text_color(self, color: impl nsh_core::element::IntoReactive<AdaptiveColor>) -> Self {
        self.color(color)
    }

    pub fn scale(mut self, factor: impl nsh_core::element::IntoReactive<f32>) -> Self {
        self.inner = self.inner.scale(factor);
        self
    }

    pub fn rotate(mut self, angle: impl nsh_core::element::IntoReactive<Radians>) -> Self {
        self.inner = self.inner.rotate(angle);
        self
    }

    pub fn opacity(mut self, opacity: impl nsh_core::element::IntoReactive<f32>) -> Self {
        self.inner = self.inner.opacity(opacity);
        self
    }

    pub fn spin(mut self, spinning: bool) -> Self {
        if spinning {
            self.inner = self.inner.animate_spin();
        }
        self
    }

    pub fn test_id(mut self, id: impl Into<SharedString>) -> Self {
        let id = id.into();
        self.inner = self.inner.test_id(id.as_ref());
        self
    }

    pub fn with(mut self, f: impl FnOnce(Svg) -> Svg) -> Self {
        self.inner = f(self.inner);
        self
    }

    pub fn into_svg(self) -> Svg {
        self.inner
    }
}

impl IntoElement for Icon {
    fn into_element(self) -> AnyElement {
        self.inner.into_element()
    }
}

pub fn icon(name: IconName) -> Icon {
    Icon::new(name)
}

pub fn chevron_down() -> Icon {
    icon(IconName::ChevronRight).rotate(deg(90.0))
}

pub fn raster_image_from_rgba(
    width: u32,
    height: u32,
    rgba: impl AsRef<[u8]> + Send + Sync + 'static,
) -> ImageSrc {
    ImageSrc::rgba(width, height, rgba)
}

pub fn raster_image_from_rgba_sized(
    width: u32,
    height: u32,
    rgba: impl AsRef<[u8]> + Send + Sync + 'static,
    logical_size: Size<Points>,
) -> ImageSrc {
    ImageSrc::rgba(width, height, rgba).size(logical_size)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AppIconSize(pub Points);

impl From<Points> for AppIconSize {
    fn from(value: Points) -> Self {
        Self(value)
    }
}

impl From<Rems> for AppIconSize {
    fn from(value: Rems) -> Self {
        Self(value.to_points(REM_SIZE))
    }
}

impl From<f32> for AppIconSize {
    fn from(value: f32) -> Self {
        Self(px(value))
    }
}

impl From<u32> for AppIconSize {
    fn from(value: u32) -> Self {
        Self(px(value as f32))
    }
}

pub fn app_icon_src(px_size: impl Into<AppIconSize>) -> ImageSrc {
    let logical_pt = px_size.into().0.0.max(1.0);
    let sample_px = (logical_pt * 2.0).round().clamp(16.0, 256.0) as u32;
    let pixels = {
        let mut cache = APP_ICON_CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(existing) = cache.get(&sample_px) {
            Arc::clone(existing)
        } else {
            let decoded = &*APP_ICON_IMAGE;
            let bytes: Arc<[u8]> = if decoded.width() == sample_px && decoded.height() == sample_px
            {
                Arc::from(decoded.as_raw().as_slice())
            } else {
                let resized =
                    image::imageops::resize(decoded, sample_px, sample_px, FilterType::Lanczos3);
                Arc::from(resized.into_raw().into_boxed_slice())
            };
            cache.insert(sample_px, Arc::clone(&bytes));
            bytes
        }
    };
    ImageSrc::rgba(sample_px, sample_px, pixels).size(size(px(logical_pt), px(logical_pt)))
}

pub fn app_icon(px_size: impl Into<AppIconSize>) -> Image {
    let logical = px_size.into().0;
    image(app_icon_src(logical))
        .size(logical)
        .flex_shrink_0()
        .pointer_events(PointerEvents::None)
}
