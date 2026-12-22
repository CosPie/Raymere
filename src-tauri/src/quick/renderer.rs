//! Software Direct2D on the popup's STA. All resources stay on this thread.
//! The bitmap atlas, text formats and brushes are reused between frames.
use super::layout::{Area, Frame, HEADER, Paint, Palette, Text, WIDTH};
use std::collections::HashMap;
use windows::{
    Win32::{
        Foundation::{E_FAIL, HWND},
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
        },
    },
    core::{Error, Interface, Result, w},
};
use windows_numerics::Vector2;

fn color(rgb: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((rgb >> 16) & 255) as f32 / 255.,
        g: ((rgb >> 8) & 255) as f32 / 255.,
        b: (rgb & 255) as f32 / 255.,
        a,
    }
}

fn rect(Area(left, top, width, height): Area) -> D2D_RECT_F {
    D2D_RECT_F {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

fn rounded(r: Area, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: rect(r),
        radiusX: radius,
        radiusY: radius,
    }
}

fn fonts(factory: &IDWriteFactory) -> Result<HashMap<Text, IDWriteTextFormat>> {
    use Text::*;
    let mut fonts = HashMap::new();
    unsafe {
        for style in [
            Heading, Name, Level, SmallLevel, Caption, Button, Badge, Label, Center, Hint, Wrap,
        ] {
            let (size, weight) = match style {
                Heading => (19., DWRITE_FONT_WEIGHT_BOLD),
                Name => (14., DWRITE_FONT_WEIGHT_SEMI_BOLD),
                Level => (18., DWRITE_FONT_WEIGHT_SEMI_BOLD),
                SmallLevel => (15., DWRITE_FONT_WEIGHT_SEMI_BOLD),
                Badge => (10., DWRITE_FONT_WEIGHT_SEMI_BOLD),
                Label | Wrap => (12., DWRITE_FONT_WEIGHT_NORMAL),
                Center => (14., DWRITE_FONT_WEIGHT_SEMI_BOLD),
                _ => (12., DWRITE_FONT_WEIGHT_SEMI_BOLD),
            };
            let font = factory.CreateTextFormat(
                w!("Segoe UI"),
                None,
                weight,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!("zh-CN"),
            )?;
            font.SetTextAlignment(match style {
                Level | SmallLevel | Hint => DWRITE_TEXT_ALIGNMENT_TRAILING,
                Button | Center | Badge => DWRITE_TEXT_ALIGNMENT_CENTER,
                _ => DWRITE_TEXT_ALIGNMENT_LEADING,
            })?;
            font.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            if style != Wrap {
                font.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                let ellipsis = factory.CreateEllipsisTrimmingSign(&font)?;
                font.SetTrimming(
                    &DWRITE_TRIMMING {
                        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                        ..Default::default()
                    },
                    &ellipsis,
                )?;
            }
            fonts.insert(style, font);
        }
    }
    Ok(fonts)
}

fn sprite(target: &ID2D1RenderTarget) -> Result<ID2D1Bitmap> {
    let image = tauri::image::Image::from_bytes(include_bytes!("../../icons/panel.png"))
        .map_err(|_| Error::from_hresult(E_FAIL))?;
    let mut pixels = image.rgba().to_vec();
    for px in pixels.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
        let a = u16::from(px[3]);
        for channel in &mut px[..3] {
            *channel = ((u16::from(*channel) * a + 127) / 255) as u8;
        }
    }
    let props = D2D1_BITMAP_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.,
        dpiY: 96.,
    };
    unsafe {
        target.CreateBitmap(
            D2D_SIZE_U {
                width: image.width(),
                height: image.height(),
            },
            Some(pixels.as_ptr().cast()),
            image.width() * 4,
            &props,
        )
    }
}

pub struct Canvas {
    previous: Vec<Paint>,
    target: ID2D1RenderTarget,
    art: ID2D1Bitmap,
    fonts: HashMap<Text, IDWriteTextFormat>,
    text_factory: IDWriteFactory,
    brush: ID2D1SolidColorBrush,
    gradient: ID2D1LinearGradientBrush,
    pub palette: Palette,
    size: (u32, u32),
    scale: f32,
}

#[derive(Clone, Copy)]
pub struct Decoration<'a> {
    pub hovered: Option<usize>,
    pub focused: Option<usize>,
    pub hint: Option<usize>,
    pub scroll: f32,
    pub height: f32,
    pub confirm: Option<&'a Frame>,
    pub toast: Option<&'a str>,
}

impl Canvas {
    pub fn new(hwnd: HWND, size: (u32, u32), scale: f32, c: Palette) -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let target = factory.CreateHwndRenderTarget(
                &D2D1_RENDER_TARGET_PROPERTIES {
                    r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_IGNORE,
                    },
                    dpiX: 96. * scale,
                    dpiY: 96. * scale,
                    ..Default::default()
                },
                &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                    hwnd,
                    pixelSize: D2D_SIZE_U {
                        width: size.0,
                        height: size.1,
                    },
                    presentOptions: D2D1_PRESENT_OPTIONS_IMMEDIATELY
                        | D2D1_PRESENT_OPTIONS_RETAIN_CONTENTS,
                },
            )?;
            Self::from_target(target.cast()?, size, scale, c)
        }
    }

    pub(super) fn from_target(
        target: ID2D1RenderTarget,
        size: (u32, u32),
        scale: f32,
        c: Palette,
    ) -> Result<Self> {
        unsafe {
            let brush = target.CreateSolidColorBrush(&color(c.ink, 1.), None)?;
            let stops = target.CreateGradientStopCollection(
                &[
                    D2D1_GRADIENT_STOP {
                        position: 0.,
                        color: color(c.start, 1.),
                    },
                    D2D1_GRADIENT_STOP {
                        position: 1.,
                        color: color(c.end, 1.),
                    },
                ],
                D2D1_GAMMA_2_2,
                D2D1_EXTEND_MODE_CLAMP,
            )?;
            let gradient = target.CreateLinearGradientBrush(
                &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                    startPoint: Vector2 { X: 0., Y: 0. },
                    endPoint: Vector2 { X: WIDTH, Y: 0. },
                },
                None,
                &stops,
            )?;
            let art = sprite(&target)?;
            let text_factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_ISOLATED)?;
            let fonts = fonts(&text_factory)?;
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            Ok(Self {
                previous: Vec::new(),
                target,
                art,
                fonts,
                text_factory,
                brush,
                gradient,
                palette: c,
                size,
                scale,
            })
        }
    }

    pub fn resize(&mut self, size: (u32, u32), scale: f32) -> Result<()> {
        if size != self.size || self.scale != scale {
            self.previous.clear();
        }
        unsafe {
            if size != self.size {
                self.target
                    .cast::<ID2D1HwndRenderTarget>()?
                    .Resize(&D2D_SIZE_U {
                        width: size.0,
                        height: size.1,
                    })?;
                self.size = size;
            }
            if self.scale != scale {
                self.target.SetDpi(96. * scale, 96. * scale);
                self.scale = scale;
            }
        }
        Ok(())
    }

    fn fill(&self, r: Area, radius: f32, col: u32, opacity: f32) {
        unsafe {
            self.brush.SetColor(&color(col, opacity));
            self.target
                .FillRoundedRectangle(&rounded(r, radius), &self.brush);
        }
    }

    fn outline(&self, r: Area, radius: f32, col: u32, width: f32) {
        unsafe {
            self.brush.SetColor(&color(col, 1.));
            self.target
                .DrawRoundedRectangle(&rounded(r, radius), &self.brush, width, None);
        }
    }

    fn image(&self, dest: Area, source: Area) {
        unsafe {
            self.target.DrawBitmap(
                &self.art,
                Some(&rect(dest)),
                1.,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                Some(&rect(source)),
            );
        }
    }

    fn label(&self, r: Area, text: &str, style: Text, col: u32) {
        if text.is_empty() {
            return;
        }
        let Some(font) = self.fonts.get(&style) else {
            return;
        };
        let units: Vec<_> = text.encode_utf16().collect();
        unsafe {
            self.brush.SetColor(&color(col, 1.));
            self.target.DrawText(
                &units,
                font,
                &rect(r),
                &self.brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    fn slider(&self, r: Area, value: u8) {
        let c = self.palette;
        let small = r.3 < 30.;
        let (height, radius, ring) = if small { (5., 7., 2.4) } else { (6., 8.5, 3.) };
        let cy = r.1 + r.3 / 2.;
        let y = cy - height / 2.;
        let cx = r.0 + radius + (r.2 - 2. * radius) * f32::from(value) / 100.;
        self.fill(Area(r.0, y, r.2, height), height / 2., c.track, 1.);
        unsafe {
            self.gradient.SetStartPoint(Vector2 { X: r.0, Y: cy });
            self.gradient.SetEndPoint(Vector2 {
                X: r.0 + r.2,
                Y: cy,
            });
            self.target.FillRoundedRectangle(
                &rounded(Area(r.0, y, cx - r.0, height), height / 2.),
                &self.gradient,
            );
        }
        let thumb = Area(cx - radius, cy - radius, radius * 2., radius * 2.);
        self.fill(thumb.moved(1.5).inset(-1.), radius + 1., 0x402916, 0.11);
        self.fill(thumb, radius, c.ring, 1.);
        self.fill(thumb.inset(ring), radius - ring, 0xfffbf5, 1.);
    }

    fn monitor(&self, Area(x, y, w, _): Area, laptop: bool, artwork: u8) {
        let image = Area(
            f32::from(artwork % 4) * 192. + 1.,
            649. + f32::from(artwork / 4) * 108.,
            190.,
            106.,
        );
        if laptop {
            self.fill(Area(x + 3., y + 2.5, w - 6., 27.5), 2.5, 0x242832, 1.);
            self.image(Area(x + 4.5, y + 4., w - 9., 24.), image);
            self.fill(Area(x, y + 30., w, 2.5), 1.25, 0x9299a4, 1.);
            self.fill(Area(x + 0.5, y + 30., w - 1., 1.1), 0.5, 0xc9ccd1, 1.);
            self.fill(Area(x + 19., y + 30., 8., 1.), 0.3, 0x878b91, 1.);
        } else {
            self.fill(Area(x + 19., y + 26., 8., 6.), 0., 0x95979a, 1.);
            self.fill(Area(x + 19., y + 29., 8., 3.), 0., 0xb9babc, 1.);
            self.fill(Area(x + 14., y + 32., 18., 1.6), 0.7, 0xbcbfc4, 1.);
            self.fill(Area(x, y + 1., w, 27.5), 1.6, 0x13151b, 0.14);
            self.fill(Area(x, y, w, 27.5), 1.6, 0x26272d, 1.);
            self.image(Area(x + 1.35, y + 1.35, w - 2.7, 24.4), image);
        }
    }

    fn icon(&self, r: Area, id: u8) {
        let x = f32::from(id % 12) * 64.;
        let y = 392. + if self.palette.dark { 128. } else { 0. } + f32::from(id / 12) * 64.;
        // Keep within the transparent gutter on fractional scale factors.
        self.image(r, Area(x + 1.5, y + 1.5, 61., 61.));
    }

    fn scene(&self, a: Area, id: u8, title: &str, active: bool) {
        let c = &self.palette;
        if active {
            self.fill(a, 10., c.active, 1.);
        }
        self.icon(Area(a.0 + a.2 / 2. - 11., a.1 + 6., 22., 22.), id);
        self.label(
            Area(a.0 + 4., a.1 + 29., a.2 - 8., 23.),
            title,
            Text::Button,
            if active { c.accent } else { c.ink },
        );
    }

    fn layer(&self, f: &Frame, offset: f32) {
        let dark = self.palette.dark;
        for item in &f.paint {
            match item {
                Paint::Header => self.image(
                    Area(0., offset, WIDTH, HEADER),
                    Area(0., if dark { 196. } else { 0. }, 768., 196.),
                ),
                Paint::Device(r, laptop, artwork) => {
                    self.monitor(r.moved(offset), *laptop, *artwork)
                }
                Paint::Box(r, radius, color) => self.fill(r.moved(offset), *radius, *color, 1.),
                Paint::Line(r, radius, color) => {
                    self.outline(r.moved(offset), *radius, *color, 0.8)
                }
                Paint::Label(r, title, style, col) => {
                    self.label(r.moved(offset), title, *style, *col)
                }
                Paint::Icon(r, id) => self.icon(r.moved(offset), *id),
                Paint::Scene(r, id, title, active) => {
                    self.scene(r.moved(offset), *id, title, *active)
                }
                Paint::Slider(r, value) => self.slider(r.moved(offset), *value),
            }
        }
    }

    fn erase(&self, area: Area) {
        // Aliased edges prevent fractional-DPI seams on repeated updates.
        unsafe {
            self.brush.SetColor(&color(self.palette.canvas, 1.));
            self.target.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);
            self.target.FillRectangle(&rect(area), &self.brush);
            self.target
                .SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
    }

    // Only isolated elements on solid canvas can be repainted in place.
    // Validate the entire display list before touching the retained target.
    fn incremental(&self, frame: &Frame) -> bool {
        self.previous.len() == frame.paint.len()
            && !self.previous.is_empty()
            && self.previous.iter().zip(&frame.paint).all(|(old, new)| {
                old == new
                    || match (old, new) {
                        (Paint::Scene(a, ..), Paint::Scene(b, ..))
                        | (Paint::Slider(a, _), Paint::Slider(b, _)) => a == b,
                        (Paint::Label(a, _, style, c), Paint::Label(b, _, next, d)) => {
                            a == b
                                && style == next
                                && matches!(style, Text::Level | Text::SmallLevel)
                                && *c == self.palette.ink
                                && c == d
                        }
                        _ => false,
                    }
            })
    }

    pub fn paint(&mut self, frame: &Frame, state: Decoration<'_>) -> Result<()> {
        let plain = state.scroll == 0.
            && frame.height <= state.height + 0.5
            && state.confirm.is_none()
            && state.hovered.is_none()
            && state.focused.is_none()
            && state.hint.is_none()
            && state.toast.is_none();
        if plain && self.incremental(frame) {
            unsafe {
                self.target.BeginDraw();
            }
            for (idx, item) in frame.paint.iter().enumerate() {
                if self.previous[idx] == *item {
                    continue;
                }
                match item {
                    Paint::Scene(a, id, title, active) => {
                        self.erase(a.inset(-1.));
                        self.scene(*a, *id, title, *active);
                    }
                    Paint::Slider(r, v) => {
                        self.erase(Area(r.0 - 2., r.1 + 2., r.2 + 4., r.3 - 4.));
                        self.slider(*r, *v);
                    }
                    Paint::Label(r, title, style, color) => {
                        self.erase(r.inset(-0.8));
                        self.label(*r, title, *style, *color);
                    }
                    _ => unreachable!(),
                }
                self.previous[idx].clone_from(item);
            }
            return unsafe { self.target.EndDraw(None, None) };
        }
        if plain {
            self.previous.clone_from(&frame.paint)
        } else {
            self.previous.clear()
        }
        let c = self.palette;
        unsafe {
            self.target.BeginDraw();
            self.target.Clear(Some(&color(c.canvas, 1.)));
        }
        self.layer(frame, -state.scroll);
        if frame.height > state.height + 0.5 {
            let h = (state.height * state.height / frame.height).max(15.);
            let y = state.scroll * (state.height - h) / (frame.height - state.height);
            self.fill(Area(WIDTH - 5., y, 3., h), 1.5, c.muted, 0.48);
        }
        if let Some(dialog) = state.confirm {
            self.fill(Area(0., 0., WIDTH, state.height), 0., 0x101620, 0.43);
            self.layer(dialog, 0.);
        }
        let active = state.confirm.unwrap_or(frame);
        let offset = if state.confirm.is_some() {
            0.
        } else {
            -state.scroll
        };
        if let Some(target) = state.hovered.and_then(|i| active.targets.get(i)) {
            let area = target.area.moved(offset);
            if matches!(target.action, super::layout::Action::Drag(_)) {
                if let Some(value) = active.paint.iter().find_map(|p| match p {
                    Paint::Slider(r, v) if *r == target.area => Some(*v),
                    _ => None,
                }) {
                    let r = if area.3 < 30. { 7. } else { 8.5 };
                    let x = area.0 + r + (area.2 - 2. * r) * f32::from(value) / 100.;
                    let y = area.1 + area.3 / 2.;
                    self.fill(
                        Area(x - r - 5., y - r - 5., 2. * r + 10., 2. * r + 10.),
                        r + 5.,
                        c.ring,
                        0.14,
                    );
                    self.slider(area, value);
                }
            } else {
                self.fill(area, 8., c.ink, 0.055);
            }
        }
        if let Some(target) = state.focused.and_then(|i| active.targets.get(i)) {
            self.outline(target.area.moved(offset).inset(0.8), 7., c.accent, 1.75);
        }
        if let Some(title) = state.toast {
            let y = state.height - 58.;
            self.fill(Area(24., y, 336., 44.), 10., c.ink, 1.);
            self.label(Area(35., y, 314., 44.), title, Text::Button, c.canvas);
        } else if let Some(target) = state
            .hint
            .and_then(|i| active.targets.get(i))
            .filter(|t| !t.hint.is_empty())
        {
            let a = target.area.moved(offset);
            let mut measure = DWRITE_TEXT_METRICS::default();
            let text: Vec<_> = target.hint.encode_utf16().collect();
            if let Some(font) = self.fonts.get(&Text::Wrap)
                && let Ok(layout) =
                    unsafe { self.text_factory.CreateTextLayout(&text, font, 310., 150.) }
            {
                let _ = unsafe { layout.GetMetrics(&mut measure) };
            }
            let w = (measure.width.ceil() + 24.).clamp(48., 334.);
            let h = (measure.height.ceil() + 15.).clamp(32., 150.);
            let x = (a.0 + a.2 / 2. - w / 2.).clamp(9., WIDTH - w - 9.);
            let y = if a.1 >= h + 8. {
                a.1 - h - 5.
            } else {
                a.1 + a.3 + 5.
            };
            self.fill(Area(x, y, w, h), 8., c.ink, 1.);
            self.label(
                Area(x + 11., y + 2., w - 22., h - 4.),
                &target.hint,
                Text::Wrap,
                c.canvas,
            );
        }
        unsafe { self.target.EndDraw(None, None) }
    }
}
