//! The few GDI+ calls the window needs, on logical (96 DPI) coordinates.

use windows::Win32::Graphics::Gdi::HDC;
use windows::Win32::Graphics::GdiPlus::*;
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{HSTRING, w};

#[derive(Clone, Copy)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }

    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

#[derive(Clone, Copy)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy)]
pub enum Weight {
    Regular,
    Bold,
}

/// GDI+ lifetime; drop it after every `Image`.
pub struct Session(usize);

impl Session {
    pub fn start() -> Option<Session> {
        let input = GdiplusStartupInput {
            GdiplusVersion: 1,
            ..Default::default()
        };
        let mut token = 0;
        let status = unsafe { GdiplusStartup(&mut token, &input, std::ptr::null_mut()) };
        (status == Ok).then_some(Session(token))
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        unsafe { GdiplusShutdown(self.0) };
    }
}

pub struct Image(*mut GpImage);

impl Image {
    /// Decodes an embedded PNG.
    pub fn load(bytes: &[u8]) -> Option<Image> {
        unsafe {
            let stream = SHCreateMemStream(Some(bytes))?;
            let mut bitmap = std::ptr::null_mut();
            let status = GdipCreateBitmapFromStream(&stream, &mut bitmap);
            (status == Ok).then_some(Image(bitmap.cast()))
        }
    }
}

impl Drop for Image {
    fn drop(&mut self) {
        unsafe { GdipDisposeImage(self.0) };
    }
}

pub fn argb(rgb: u32, alpha: u8) -> u32 {
    (u32::from(alpha) << 24) | (rgb & 0x00FF_FFFF)
}

/// Drawing surface for one paint. Failed draw calls only leave a visual gap,
/// so their status codes are not checked.
pub struct Canvas(*mut GpGraphics);

impl Canvas {
    pub fn new(context: HDC, scale: f32) -> Option<Canvas> {
        let mut graphics = std::ptr::null_mut();
        unsafe {
            if GdipCreateFromHDC(context, &mut graphics) != Ok {
                return None;
            }
            Some(Self::set_up(
                graphics,
                scale,
                TextRenderingHintClearTypeGridFit,
            ))
        }
    }

    /// Draws into `bits`, `size` pixels of premultiplied BGRA, top row first.
    ///
    /// # Safety
    /// `bits` must hold that many pixels and outlive the canvas.
    #[allow(dead_code)] // The preview renders through a device context.
    pub unsafe fn on_bits(bits: *const u8, size: (i32, i32), scale: f32) -> Option<Canvas> {
        /// PixelFormat32bppPARGB, which the bindings do not name.
        const PARGB: i32 = 0x000E_200B;
        let mut bitmap = std::ptr::null_mut();
        let mut graphics = std::ptr::null_mut();
        unsafe {
            if GdipCreateBitmapFromScan0(size.0, size.1, size.0 * 4, PARGB, Some(bits), &mut bitmap)
                != Ok
            {
                return None;
            }
            let made = GdipGetImageGraphicsContext(bitmap.cast(), &mut graphics);
            // The graphics object keeps what it needs of the bitmap.
            GdipDisposeImage(bitmap.cast());
            if made != Ok {
                return None;
            }
            // ClearType needs to know what is behind the text.
            Some(Self::set_up(
                graphics,
                scale,
                TextRenderingHintAntiAliasGridFit,
            ))
        }
    }

    unsafe fn set_up(graphics: *mut GpGraphics, scale: f32, text: TextRenderingHint) -> Canvas {
        unsafe {
            GdipSetSmoothingMode(graphics, SmoothingModeAntiAlias);
            GdipSetTextRenderingHint(graphics, text);
            GdipSetInterpolationMode(graphics, InterpolationModeHighQualityBicubic);
            GdipScaleWorldTransform(graphics, scale, scale, MatrixOrderPrepend);
        }
        Canvas(graphics)
    }

    pub fn clear(&self, color: u32) {
        unsafe { GdipGraphicsClear(self.0, color) };
    }

    /// Draws the image scaled into `rect`.
    pub fn image(&self, image: &Image, rect: Rect) {
        unsafe { GdipDrawImageRect(self.0, image.0, rect.x, rect.y, rect.w, rect.h) };
    }

    fn with_pen(&self, color: u32, width: f32, draw: impl FnOnce(*mut GpPen)) {
        unsafe {
            let mut pen = std::ptr::null_mut();
            if GdipCreatePen1(color, width, UnitPixel, &mut pen) == Ok {
                GdipSetPenStartCap(pen, LineCapRound);
                GdipSetPenEndCap(pen, LineCapRound);
                GdipSetPenLineJoin(pen, LineJoinRound);
                draw(pen);
                GdipDeletePen(pen);
            }
        }
    }

    fn points(points: &[(f32, f32)]) -> Vec<PointF> {
        points.iter().map(|&(x, y)| PointF { X: x, Y: y }).collect()
    }

    pub fn polyline(&self, points: &[(f32, f32)], color: u32, width: f32) {
        if points.len() < 2 {
            return;
        }
        let points = Self::points(points);
        self.with_pen(color, width, |pen| unsafe {
            GdipDrawLines(self.0, pen, points.as_ptr(), points.len() as i32);
        });
    }

    pub fn polygon(&self, points: &[(f32, f32)], color: u32) {
        let points = Self::points(points);
        unsafe {
            let mut brush = std::ptr::null_mut();
            if GdipCreateSolidFill(color, &mut brush) == Ok {
                GdipFillPolygon(
                    self.0,
                    brush.cast(),
                    points.as_ptr(),
                    points.len() as i32,
                    FillModeAlternate,
                );
                GdipDeleteBrush(brush.cast());
            }
        }
    }

    /// Circular arc; angles in degrees, clockwise from 3 o'clock.
    pub fn arc(&self, center: (f32, f32), radius: f32, angles: (f32, f32), color: u32, width: f32) {
        let (start, sweep) = angles;
        let d = radius * 2.0;
        self.with_pen(color, width, |pen| unsafe {
            GdipDrawArc(
                self.0,
                pen,
                center.0 - radius,
                center.1 - radius,
                d,
                d,
                start,
                sweep,
            );
        });
    }

    fn rounded(rect: Rect, radius: f32, draw: impl FnOnce(*mut GpPath)) {
        unsafe {
            let mut path = std::ptr::null_mut();
            if GdipCreatePath(FillModeAlternate, &mut path) != Ok {
                return;
            }
            if radius <= 0.5 {
                GdipAddPathRectangle(path, rect.x, rect.y, rect.w, rect.h);
            } else {
                let d = (radius * 2.0).min(rect.w).min(rect.h);
                GdipAddPathArc(path, rect.x, rect.y, d, d, 180.0, 90.0);
                GdipAddPathArc(path, rect.x + rect.w - d, rect.y, d, d, 270.0, 90.0);
                GdipAddPathArc(
                    path,
                    rect.x + rect.w - d,
                    rect.y + rect.h - d,
                    d,
                    d,
                    0.0,
                    90.0,
                );
                GdipAddPathArc(path, rect.x, rect.y + rect.h - d, d, d, 90.0, 90.0);
                GdipClosePathFigure(path);
            }
            draw(path);
            GdipDeletePath(path);
        }
    }

    pub fn fill(&self, rect: Rect, radius: f32, color: u32) {
        Self::rounded(rect, radius, |path| unsafe {
            let mut brush = std::ptr::null_mut();
            if GdipCreateSolidFill(color, &mut brush) == Ok {
                GdipFillPath(self.0, brush.cast(), path);
                GdipDeleteBrush(brush.cast());
            }
        });
    }

    pub fn outline(&self, rect: Rect, radius: f32, color: u32, width: f32) {
        Self::rounded(rect, radius, |path| unsafe {
            let mut pen = std::ptr::null_mut();
            if GdipCreatePen1(color, width, UnitPixel, &mut pen) == Ok {
                GdipDrawPath(self.0, pen, path);
                GdipDeletePen(pen);
            }
        });
    }

    pub fn line(&self, from: (f32, f32), to: (f32, f32), color: u32, width: f32) {
        self.with_pen(color, width, |pen| unsafe {
            GdipDrawLine(self.0, pen, from.0, from.1, to.0, to.1);
        });
    }

    pub fn dashed_line(&self, from: (f32, f32), to: (f32, f32), color: u32, width: f32) {
        self.with_pen(color, width, |pen| unsafe {
            GdipSetPenDashStyle(pen, DashStyleDash);
            GdipDrawLine(self.0, pen, from.0, from.1, to.0, to.1);
        });
    }

    /// Smooth cardinal spline through `points` (e.g. curved heatpipes).
    pub fn curve(&self, points: &[(f32, f32)], tension: f32, color: u32, width: f32) {
        if points.len() < 2 {
            return;
        }
        let pts = Self::points(points);
        self.with_pen(color, width, |pen| unsafe {
            GdipDrawCurve2(self.0, pen, pts.as_ptr(), pts.len() as i32, tension);
        });
    }

    pub fn polygon_outline(&self, points: &[(f32, f32)], color: u32, width: f32) {
        if points.len() < 2 {
            return;
        }
        let pts = Self::points(points);
        self.with_pen(color, width, |pen| unsafe {
            GdipDrawPolygon(self.0, pen, pts.as_ptr(), pts.len() as i32);
        });
    }

    /// Moves the origin for everything drawn afterwards.
    /// Runs `draw` with its origin moved to `origin` and its units scaled.
    pub fn scaled(&self, origin: (f32, f32), factor: f32, draw: impl FnOnce()) {
        let mut state = 0;
        // SAFETY: the graphics object lives as long as `self`; the state saved
        // here is restored before returning.
        unsafe {
            GdipSaveGraphics(self.0, &mut state);
            GdipTranslateWorldTransform(self.0, origin.0, origin.1, MatrixOrderPrepend);
            GdipScaleWorldTransform(self.0, factor, factor, MatrixOrderPrepend);
        }
        draw();
        // SAFETY: as above.
        unsafe { GdipRestoreGraphics(self.0, state) };
    }

    pub fn translate(&self, dx: f32, dy: f32) {
        // SAFETY: the graphics object lives as long as `self`.
        unsafe { GdipTranslateWorldTransform(self.0, dx, dy, MatrixOrderPrepend) };
    }

    pub fn dot(&self, center: (f32, f32), radius: f32, color: u32) {
        let rect = Rect::new(
            center.0 - radius,
            center.1 - radius,
            radius * 2.0,
            radius * 2.0,
        );
        self.fill(rect, radius, color);
    }

    pub fn text(&self, text: &str, rect: Rect, size: f32, color: u32, align: Align) {
        self.styled(text, rect, (size, Weight::Regular), color, align);
    }

    pub fn bold(&self, text: &str, rect: Rect, size: f32, color: u32, align: Align) {
        self.styled(text, rect, (size, Weight::Bold), color, align);
    }

    /// Width in pixels that `text` needs on one line.
    pub fn text_width(&self, text: &str, size: f32, bold: bool) -> f32 {
        let style = if bold {
            FontStyleBold
        } else {
            FontStyleRegular
        };
        let text = HSTRING::from(text);
        let mut bounds = RectF::default();
        // SAFETY: every handle is created, used and released inside this call.
        unsafe {
            let mut family = std::ptr::null_mut();
            if GdipCreateFontFamilyFromName(w!("Segoe UI"), std::ptr::null_mut(), &mut family) != Ok
            {
                return 0.0;
            }
            let mut font = std::ptr::null_mut();
            if GdipCreateFont(family, size, style.0, UnitPixel, &mut font) == Ok {
                let layout = RectF {
                    X: 0.0,
                    Y: 0.0,
                    Width: 1000.0,
                    Height: 100.0,
                };
                GdipMeasureString(
                    self.0,
                    &text,
                    -1,
                    font,
                    &layout,
                    std::ptr::null(),
                    &mut bounds,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                );
            }
            GdipDeleteFont(font);
            GdipDeleteFontFamily(family);
        }
        bounds.Width
    }

    fn styled(&self, text: &str, rect: Rect, font: (f32, Weight), color: u32, align: Align) {
        let (size, weight) = font;
        let style = match weight {
            Weight::Regular => FontStyleRegular,
            Weight::Bold => FontStyleBold,
        };
        let text = HSTRING::from(text);
        unsafe {
            let mut family = std::ptr::null_mut();
            if GdipCreateFontFamilyFromName(w!("Segoe UI"), std::ptr::null_mut(), &mut family) != Ok
            {
                return;
            }
            let mut font = std::ptr::null_mut();
            let mut format = std::ptr::null_mut();
            let mut brush = std::ptr::null_mut();
            if GdipCreateFont(family, size, style.0, UnitPixel, &mut font) == Ok
                && GdipCreateStringFormat(StringFormatFlagsNoWrap.0, 0, &mut format) == Ok
                && GdipCreateSolidFill(color, &mut brush) == Ok
            {
                let alignment = match align {
                    Align::Left => StringAlignmentNear,
                    Align::Center => StringAlignmentCenter,
                    Align::Right => StringAlignmentFar,
                };
                GdipSetStringFormatAlign(format, alignment);
                GdipSetStringFormatLineAlign(format, StringAlignmentCenter);
                let area = RectF {
                    X: rect.x,
                    Y: rect.y,
                    Width: rect.w,
                    Height: rect.h,
                };
                GdipDrawString(self.0, &text, -1, font, &area, format, brush.cast());
            }
            GdipDeleteBrush(brush.cast());
            GdipDeleteStringFormat(format);
            GdipDeleteFont(font);
            GdipDeleteFontFamily(family);
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe { GdipDeleteGraphics(self.0) };
    }
}
