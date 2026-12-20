//! Reproducible golden-image inputs for visual review. Direct2D renders to
//! an in-memory DIB owned by the test. No desktop or monitor is captured.
use super::*;
use crate::{
    config::{Monitor, Settings},
    engine::AutoStatus,
    hardware::{CONTRAST, Reading, SDR, VOLUME},
};
use std::{
    fs::{self, File},
    time::Duration,
};
use windows::{
    Win32::Graphics::{
        Direct2D::{Common::*, *},
        Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
    },
    core::Interface,
};

fn draw(name: &str, scale: f32, palette: Palette, frame: &Frame, style: Decoration<'_>) {
    let w = (WIDTH * scale).round() as u32;
    let h = (style.height * scale).round() as u32;
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    unsafe {
        let dc = CreateCompatibleDC(None);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut data = std::ptr::null_mut();
        let bitmap = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut data, None, 0).unwrap();
        let old = SelectObject(dc, bitmap.into());
        let factory: ID2D1Factory =
            D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).unwrap();
        let target = factory
            .CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_IGNORE,
                },
                dpiX: 96. * scale,
                dpiY: 96. * scale,
                ..Default::default()
            })
            .unwrap();
        target
            .BindDC(
                dc,
                &RECT {
                    left: 0,
                    top: 0,
                    right: w as i32,
                    bottom: h as i32,
                },
            )
            .unwrap();
        let mut canvas =
            Canvas::from_target(target.cast().unwrap(), (w, h), scale, palette).unwrap();
        canvas.paint(frame, style).unwrap();
        if matches!(
            name,
            "day" | "compact" | "english" | "expanded" | "zh-TW" | "twins"
        ) {
            let bytes = (w * h * 4) as usize;
            let _ = GdiFlush();
            let reference = std::slice::from_raw_parts(data.cast::<u8>(), bytes).to_vec();
            let mut moved = Frame {
                height: frame.height,
                paint: frame.paint.clone(),
                ..Default::default()
            };
            for element in &mut moved.paint {
                match element {
                    layout::Paint::Scene(_, _, _, active) => *active = !*active,
                    layout::Paint::Slider(_, v) => *v = 100,
                    layout::Paint::Label(
                        _,
                        text,
                        layout::Text::Level | layout::Text::SmallLevel,
                        _,
                    ) => *text = "100".into(),
                    _ => {}
                }
            }
            canvas.paint(&moved, style).unwrap();
            canvas.paint(frame, style).unwrap();
            let _ = GdiFlush();
            let actual = std::slice::from_raw_parts(data.cast::<u8>(), bytes);
            let different = actual
                .iter()
                .zip(reference.iter())
                .filter(|(a, b)| a != b)
                .count();
            if different > 0 {
                for (index, (a, b)) in actual
                    .iter()
                    .zip(reference.iter())
                    .enumerate()
                    .filter(|(_, (a, b))| a != b)
                    .take(6)
                {
                    eprintln!(
                        "pixel {} {} {} {a} {b}",
                        index / 4 % w as usize,
                        index / 4 / w as usize,
                        index % 4
                    );
                }
            }
            assert_eq!(different, 0, "incremental repaint in {name}");
        }
        let _ = GdiFlush();
        for pixel in
            std::slice::from_raw_parts(data.cast::<u8>(), (w * h * 4) as usize).chunks_exact(4)
        {
            rgb.extend_from_slice(&[pixel[2], pixel[1], pixel[0]]);
        }
        drop(canvas);
        drop(target);
        SelectObject(dc, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(dc);
    }
    assert!(rgb.iter().any(|b| *b != 0));
    fs::create_dir_all("target/gallery").unwrap();
    let mut encoder = png::Encoder::new(
        File::create(format!("target/gallery/{name}.png")).unwrap(),
        w,
        h,
    );
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&rgb)
        .unwrap();
}

#[test]
#[ignore = "Generates preview PNGs in src-tauri/target/gallery without opening a window"]
fn export_native_gallery() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let engine = Engine::new(Settings::default(), true, |_| {});
    engine.rescan();
    assert!(engine.wait_ready(Duration::from_secs(3)));
    for (key, dark, scale) in [
        ("day", false, 2.),
        ("night", true, 2.),
        ("compact", false, 1.),
        ("expanded", true, 1.75),
        ("english", true, 1.25),
        ("de", false, 1.25),
        ("fr", true, 1.25),
        ("ja", false, 1.25),
        ("es", true, 1.25),
        ("ko", true, 1.25),
        ("zh-TW", false, 1.25),
        ("twins", false, 1.5),
        ("empty", false, 1.25),
        ("long", true, 1.75),
        ("confirm", false, 1.25),
        ("many", true, 1.),
        ("focus", false, 1.75),
        ("error", true, 1.5),
    ] {
        let mut s = Settings::default();
        let mut snapshot = engine.snapshot();
        let mut selection = Selection::default();
        let palette = Palette::new(dark);
        let mut status = AutoStatus::default();
        let mut hint = None;
        let mut focus = None;
        let mut hover = None;
        match key {
            "compact" => snapshot.devices.truncate(1),
            "expanded" => {
                selection.expanded.insert("demo-1".to_string());
                let d = &mut snapshot.devices[0];
                d.values.insert(
                    CONTRAST,
                    Reading {
                        value: 68,
                        min: 0,
                        max: 100,
                    },
                );
                d.values.insert(
                    VOLUME,
                    Reading {
                        value: 24,
                        min: 0,
                        max: 100,
                    },
                );
                d.values.insert(
                    SDR,
                    Reading {
                        value: 3000,
                        min: 1000,
                        max: 6000,
                    },
                );
                s.linked = true;
                status.paused_until = 100;
            }
            "de" | "fr" | "ja" | "es" | "ko" | "zh-TW" => {
                s.language = key.into();
                status.paused_until = 100;
            }
            "english" => {
                s.language = "en".into();
                s.schedule.enabled = true;
                s.presets[0].name = "A very long custom profile".into();
            }
            "twins" => {
                for id in ["demo-1", "demo-2"] {
                    s.monitors.insert(
                        id.into(),
                        Monitor {
                            name: "DELL U2723QE".into(),
                            ..Default::default()
                        },
                    );
                }
            }
            "empty" => snapshot.devices.clear(),
            "long" => {
                snapshot.devices[0].info.name =
                    "LG UltraFine Display Professional Edition — 32UQ950-W".into();
                hint = Some(2);
                hover = Some(2);
            }
            "many" => {
                for i in 3..8 {
                    let mut extra = snapshot.devices[0].clone();
                    extra.info.id = format!("demo-{i}");
                    snapshot.devices.push(extra);
                }
            }
            "focus" => {
                focus = Some(6);
                hover = Some(6);
            }
            "error" => {
                snapshot.devices[0].brightness = Some(100);
                snapshot.devices[0]
                    .errors
                    .insert(crate::hardware::LIGHT, "Error".into());
                snapshot.devices[1].brightness = None;
            }
            _ => {}
        }
        let frame = Model {
            settings: &s,
            snapshot: &snapshot,
            selection: &selection,
            status: &status,
            palette,
            demo: true,
        }
        .layout();
        let height = frame.height.min(650.);
        let mut confirm = Frame::default();
        if key == "confirm" {
            confirm.confirm(palette, &s.language, height, &layout::Confirmation::Sleep);
        }
        draw(
            key,
            scale,
            palette,
            &frame,
            Decoration {
                hovered: hover,
                focused: focus,
                hint,
                scroll: 0.,
                height,
                confirm: (key == "confirm").then_some(&confirm),
                toast: None,
            },
        );
    }
}
