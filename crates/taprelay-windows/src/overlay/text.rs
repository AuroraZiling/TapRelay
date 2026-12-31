use super::{CONTENT_INSET, Surface, TEXT_LEFT};
use windows::{
    Win32::{
        Foundation::RECT,
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::GdiFlush,
        },
    },
    core::{Result, w},
};

const HEIGHT: f32 = 44.0;
const GUTTER: f32 = 8.0;

pub(super) struct Renderer {
    write: IDWriteFactory,
    draw: ID2D1Factory,
}

impl Renderer {
    pub(super) fn new() -> Result<Self> {
        unsafe {
            Ok(Self {
                write: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
                draw: D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?,
            })
        }
    }

    pub(super) fn mask(
        &self,
        locale: &str,
        parts: (&str, &str, &str),
        max_width: i32,
        scale: f32,
    ) -> Result<Surface> {
        let (family, language) = if locale == "zh-CN" {
            (w!("Microsoft YaHei UI"), w!("zh-CN"))
        } else {
            (w!("Segoe UI"), w!("en-US"))
        };
        let format = unsafe {
            let format = self.write.CreateTextFormat(
                family,
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                14.0,
                language,
            )?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            format
        };
        let available = (max_width as f32 / scale - CONTENT_INSET).max(0.0);
        let (layout, width) = fit_notice(parts, available, |text| unsafe {
            let layout = self.write.CreateTextLayout(
                &text.encode_utf16().collect::<Vec<_>>(),
                &format,
                available,
                HEIGHT,
            )?;
            let mut metrics = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut metrics)?;
            Ok((layout, metrics.widthIncludingTrailingWhitespace))
        })?;
        let width = (((width + CONTENT_INSET) * scale).ceil() as i32).min(max_width);
        let px = |value: f32| (value * scale).round() as i32;
        let mut surface = Surface::new(width, px(HEIGHT + 2.0 * GUTTER))?;
        surface.pixels().fill(0);
        let bounds = RECT {
            left: px(TEXT_LEFT),
            top: px(GUTTER),
            right: width - px(24.0),
            bottom: px(GUTTER + HEIGHT),
        };
        if bounds.right > bounds.left {
            self.draw_mask(&surface, &bounds, &layout, scale)?;
        }
        Ok(surface)
    }

    fn draw_mask(
        &self,
        surface: &Surface,
        bounds: &RECT,
        layout: &IDWriteTextLayout,
        scale: f32,
    ) -> Result<()> {
        unsafe {
            let target = self
                .draw
                .CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                    r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    dpiX: 96.0 * scale,
                    dpiY: 96.0 * scale,
                    ..Default::default()
                })?;
            target.BindDC(surface.dc, bounds)?;
            let defaults = self.write.CreateRenderingParams()?;
            let params = self.write.CreateCustomRenderingParams(
                defaults.GetGamma(),
                defaults.GetEnhancedContrast(),
                0.0,
                DWRITE_PIXEL_GEOMETRY_FLAT,
                DWRITE_RENDERING_MODE_NATURAL_SYMMETRIC,
            )?;
            target.SetTextRenderingParams(&params);
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let white = D2D1_COLOR_F {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 1.0,
            };
            let brush = target.CreateSolidColorBrush(&white, None)?;
            target.BeginDraw();
            target.Clear(None);
            target.DrawTextLayout(
                Default::default(),
                layout,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
            );
            target.EndDraw(None, None)?;
            GdiFlush().ok()
        }
    }
}

fn fit_notice<T>(
    (prefix, device, suffix): (&str, &str, &str),
    available: f32,
    layout: impl Fn(&str) -> Result<(T, f32)>,
) -> Result<(T, f32)> {
    let full = layout(&format!("{prefix}{device}{suffix}"))?;
    if full.1 <= available || device.is_empty() {
        return Ok(full);
    }
    let mut best = layout(&format!("{prefix}…{suffix}"))?;
    let chars: Vec<char> = device.chars().collect();
    let (mut low, mut high) = (0, chars.len() - 1);
    while low < high {
        let mid = (low + high).div_ceil(2);
        let name: String = chars[..mid].iter().collect();
        let candidate = layout(&format!("{prefix}{name}…{suffix}"))?;
        if candidate.1 <= available {
            low = mid;
            best = candidate;
        } else {
            high = mid - 1;
        }
    }
    Ok(best)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_names_leave_the_status_and_exit_shortcut_intact() {
        let parts = ("正在控制 ", "小白的 iPad Pro", "，Ctrl+侧键 2 退出透传");
        let expected = "正在控制 小白的…，Ctrl+侧键 2 退出透传";
        let (text, _) = fit_notice(parts, expected.chars().count() as f32, |s| {
            Ok((s.to_owned(), s.chars().count() as f32))
        })
        .unwrap();
        assert_eq!(text, expected);
    }

    #[test]
    fn a_notice_that_fits_uses_the_original_layout() {
        let parts = ("Controlling ", "Office iPad", ", F8 to exit");
        let (text, _) = fit_notice(parts, 1.0, |s| Ok((s.to_owned(), 1.0))).unwrap();
        assert_eq!(text, "Controlling Office iPad, F8 to exit");
    }

    #[test]
    fn draws_localized_notices_without_an_interactive_window() {
        let renderer = Renderer::new().unwrap();
        let device = "平板 🖥️ / Tablet ".repeat(12);
        for (locale, prefix, suffix) in [
            ("zh-CN", "正在控制 ", "，Ctrl+侧键 2 退出透传"),
            ("en", "Controlling ", ", Ctrl+Side button 2 to exit"),
        ] {
            renderer
                .mask(locale, (prefix, &device, suffix), 650, 1.25)
                .unwrap();
        }
    }
}
