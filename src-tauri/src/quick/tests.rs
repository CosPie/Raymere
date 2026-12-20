use super::*;
use crate::{
    config::{Monitor, Settings},
    engine::AutoStatus,
    hardware::{CONTRAST, LIGHT, Reading, VOLUME},
};
use layout::{Area, Channel};
use std::time::Duration;

fn engine() -> Arc<Engine> {
    let engine = Engine::new(Settings::default(), true, |_| {});
    engine.rescan();
    assert!(engine.wait_ready(Duration::from_secs(2)));
    engine
}

#[test]
fn rescan_reloads_only_expanded_controls_and_cancels_obsolete_edits() {
    let core = engine();
    let mut popup = Popup::new(HWND::default(), core.clone(), Box::new(|_| {}));
    popup.sync_displays(&core.snapshot());
    assert!(core.snapshot().devices[0].pending.is_empty());
    popup.model.expanded.insert("demo-1".into());
    popup.model.editing = Some((Channel("demo-1".into(), LIGHT), "7".into()));
    popup.drag_start = Some(core.levels());
    core.rescan();
    assert!(core.wait_ready(Duration::from_secs(1)));
    popup.sync_displays(&core.snapshot());
    assert!(popup.drag_start.is_none() && popup.model.editing.is_none());
    assert!(core.wait_ready(Duration::from_secs(1)));
    let snap = core.snapshot();
    assert!(snap.devices[0].values.contains_key(&VOLUME));
    assert!(snap.devices[0].values.contains_key(&CONTRAST));
    popup.sync_displays(&snap);
    assert!(core.snapshot().devices[0].pending.is_empty());
}

#[test]
fn partial_wheel_detents_never_leak_between_channels_or_devices() {
    let mut popup = Popup::new(HWND::default(), engine(), Box::new(|_| {}));
    let a = Channel("demo-1".into(), LIGHT);
    let b = Channel("demo-2".into(), LIGHT);
    let volume = Channel("demo-1".into(), VOLUME);
    assert_eq!(popup.wheel_steps(&a, 90), 0);
    assert_eq!(popup.wheel_steps(&b, 60), 0);
    assert_eq!(popup.wheel_steps(&b, 60), 1);
    assert_eq!(popup.wheel_steps(&a, 90), 0);
    assert_eq!(popup.wheel_steps(&volume, 60), 0);
    assert_eq!(popup.wheel_steps(&volume, -60), 0);
    assert_eq!(popup.wheel_steps(&volume, -180), -2);
}

#[test]
fn focused_buttons_do_not_forward_home_or_arrows_to_first_display() {
    let core = engine();
    let mut popup = Popup::new(HWND::default(), core.clone(), Box::new(|_| {}));
    popup.sync_displays(&core.snapshot());
    popup
        .frame
        .hit(Area(0., 0., 20., 20.), Action::Settings, "");
    popup.frame.hit(
        Area(0., 30., 280., 36.),
        Action::Drag(Channel("demo-1".into(), LIGHT)),
        "",
    );
    popup.focused = Some(0);
    popup.key(VK_HOME, false);
    popup.key(VK_RIGHT, false);
    assert_eq!(core.levels()["demo-1"], 72);
    assert_eq!(popup.focused, Some(0));
}

#[test]
fn slider_hit_test_matches_thumb_for_every_percent() {
    for (r, inset) in [
        (Area(52., 0., 280., 36.), 8.5),
        (Area(112., 0., 192., 28.), 7.),
    ] {
        for n in 0..=100u8 {
            let x = r.0 + inset + (r.2 - 2. * inset) * f32::from(n) / 100.;
            assert_eq!(r.value(x), n);
        }
        assert_eq!(r.value(-5000.), 0);
        assert_eq!(r.value(65000.), 100);
    }
}

#[test]
fn panel_anchors_within_negative_origin_and_mixed_dpi_work_areas() {
    for area in [
        RECT {
            left: -2560,
            top: -120,
            right: 0,
            bottom: 1280,
        },
        RECT {
            left: 1920,
            top: 40,
            right: 3840,
            bottom: 1080,
        },
        RECT {
            left: 0,
            top: 0,
            right: 480,
            bottom: 720,
        },
    ] {
        for scale in [1., 1.25, 1.5, 1.75, 2., 3.] {
            for point in [
                POINT {
                    x: area.left,
                    y: area.top - 20,
                },
                POINT {
                    x: area.right,
                    y: area.bottom + 40,
                },
            ] {
                let a = bounds(area, scale, point, 437.);
                let b = bounds(area, scale, point, 1800.);
                for rect in [a, b] {
                    assert!(rect.x >= area.left && rect.x + rect.width as i32 <= area.right);
                    assert!(rect.y >= area.top && rect.y + rect.height as i32 <= area.bottom);
                }
                if point.y > area.bottom {
                    assert_eq!(a.y + a.height as i32, b.y + b.height as i32);
                } else {
                    assert_eq!(a.y, b.y);
                }
            }
        }
    }
}

#[test]
fn every_target_is_reachable_across_languages_and_themes() {
    let core = engine();
    let mut snapshot = core.snapshot();
    let r = Reading {
        value: 50,
        min: 0,
        max: 100,
    };
    snapshot.devices[0]
        .values
        .extend([(CONTRAST, r), (VOLUME, r)]);
    let mut settings = Settings::default();
    let mut selection = Selection::default();
    selection.expanded.insert("demo-1".into());
    for &lang in crate::locale::LANGUAGES {
        settings.language = lang.into();
        for dark in [false, true] {
            let frame = Model {
                settings: &settings,
                snapshot: &snapshot,
                selection: &selection,
                palette: Palette::new(dark),
                status: &AutoStatus::default(),
                demo: true,
            }
            .layout();
            assert!(frame.height > 545.);
            assert!(
                frame
                    .targets
                    .iter()
                    .any(|t| t.action == Action::Home && t.hint == crate::locale::app_name(lang))
            );
            let first = frame
                .targets
                .iter()
                .find(|t| matches!(&t.action,Action::Scene(id) if id=="focus"))
                .unwrap();
            let name = crate::locale::tr(lang, "明亮", "Bright");
            assert_eq!(first.hint, format!("{name} · 75%"));
            if lang != "en" {
                assert_ne!(name, "Bright");
            }
            for (i, t) in frame.targets.iter().enumerate() {
                let Area(x, y, w, h) = t.area;
                assert!(x >= 0. && x + w <= WIDTH && y >= 0. && y + h <= frame.height);
                assert_eq!(frame.at((x + w / 2., y + h / 2.)), Some(i), "{t:?}");
            }
            assert_eq!(
                frame
                    .targets
                    .iter()
                    .filter(|t| matches!(t.action, Action::Drag(_)))
                    .count(),
                4
            );
        }
    }
}

#[test]
fn panel_picture_override_follows_identity_and_reset_keeps_original() {
    let core = engine();
    let snapshot = core.snapshot();
    let mut settings = Settings::default();
    let pictures = |s: &Settings| {
        Model {
            settings: s,
            snapshot: &snapshot,
            selection: &Selection::default(),
            palette: Palette::new(false),
            status: &AutoStatus::default(),
            demo: true,
        }
        .layout()
        .paint
        .into_iter()
        .filter_map(|p| match p {
            layout::Paint::Device(_, _, slot) => Some(slot),
            _ => None,
        })
        .collect::<Vec<_>>()
    };
    assert_eq!(pictures(&settings), [0, 1]);
    settings
        .monitors
        .entry("demo-1".into())
        .or_default()
        .artwork = Some(6);
    assert_eq!(pictures(&settings), [6, 1]);
    settings.monitors.get_mut("demo-1").unwrap().order = 1;
    assert_eq!(pictures(&settings), [1, 6]);
    settings.monitors.get_mut("demo-1").unwrap().artwork = None;
    assert_eq!(pictures(&settings), [1, 0]);
}

#[test]
fn names_are_disambiguated_and_hidden_devices_do_not_link() {
    let core = engine();
    let snapshot = core.snapshot();
    let mut settings = Settings::default();
    for d in &snapshot.devices {
        settings.monitors.insert(
            d.info.id.clone(),
            Monitor {
                name: "Studio".into(),
                ..Default::default()
            },
        );
    }
    let build = |settings: &Settings| {
        Model {
            settings,
            snapshot: &snapshot,
            selection: &Selection::default(),
            palette: Palette::new(false),
            status: &AutoStatus::default(),
            demo: true,
        }
        .layout()
    };
    let frame = build(&settings);
    for i in [1, 2] {
        let label = format!("{i} · Studio");
        assert!(frame.targets.iter().any(|t| t.hint.starts_with(&label)));
    }
    settings.monitors.get_mut("demo-1").unwrap().hidden = true;
    let single = build(&settings);
    assert!(!single.targets.iter().any(|t| t.action == Action::Link));
    assert!(
        !single
            .targets
            .iter()
            .any(|t| matches!(t.action, Action::MatchBrightness(_)))
    );
    assert_eq!(
        single
            .targets
            .iter()
            .filter(|t| matches!(&t.action, Action::Drag(Channel(_, LIGHT))))
            .count(),
        1
    );
    assert!(single.height < frame.height);
}

#[test]
fn sleep_modal_only_accepts_cancel_or_confirm() {
    let mut frame = Frame::default();
    frame.hit(Area(0., 0., 384., 337.), Action::Sleep, "Sleep");
    frame.confirm(
        Palette::new(false),
        "zh",
        337.,
        &layout::Confirmation::Sleep,
    );
    assert_eq!(frame.targets.len(), 2);
    assert_eq!(frame.targets[0].action, Action::Cancel);
    assert_eq!(frame.targets[1].action, Action::Confirm);
    assert_eq!(frame.at((0., 0.)), None);
}

#[test]
fn match_prefers_primary_then_first_visible_adjustable_display() {
    let core = engine();
    let mut snapshot = core.snapshot();
    let mut third = snapshot.devices[0].clone();
    third.info.primary = false;
    third.info.id = "third".into();
    snapshot.devices.push(third);
    let mut settings = Settings::default();
    settings.monitors.entry("demo-1".into()).or_default().order = 2;
    let source = |s: &crate::engine::Snapshot| {
        let f = Model {
            settings: &settings,
            snapshot: s,
            selection: &Selection::default(),
            palette: Palette::new(false),
            status: &AutoStatus::default(),
            demo: true,
        }
        .layout();
        f.targets
            .into_iter()
            .find_map(|t| {
                if let Action::MatchBrightness(id) = t.action {
                    Some((id, t.hint))
                } else {
                    None
                }
            })
            .unwrap()
    };
    assert_eq!(source(&snapshot).0, "demo-1");
    snapshot.devices[0].brightness = None;
    let (id, hint) = source(&snapshot);
    assert_eq!(id, "demo-2");
    assert!(hint.contains("48%"));
}

#[test]
fn recovering_display_does_not_disable_another_slider() {
    let core = engine();
    let mut snapshot = core.snapshot();
    snapshot.devices[0].brightness = None;
    snapshot.devices[0].interrupted = true;
    let mut refresh = Vec::new();
    for scanning in [true, false] {
        snapshot.scanning = scanning;
        let frame = Model {
            settings: &core.settings(),
            snapshot: &snapshot,
            selection: &Selection::default(),
            palette: Palette::new(false),
            status: &AutoStatus::default(),
            demo: false,
        }
        .layout();
        let drags = frame
            .targets
            .iter()
            .filter_map(|t| match &t.action {
                Action::Drag(Channel(id, LIGHT)) => Some(id.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(drags, ["demo-2"]);
        refresh.push(
            frame
                .targets
                .iter()
                .filter(|t| t.action == Action::Refresh)
                .count(),
        );
    }
    assert!(refresh[1] > refresh[0]);
}

#[test]
fn hdr_button_is_targeted_and_expires_when_a_monitor_reconnects() {
    let core = engine();
    let mut snapshot = core.snapshot();
    let settings = core.settings();
    let selection = Selection::default();
    let status = AutoStatus::default();
    let build = |snap: &crate::engine::Snapshot| {
        Model {
            settings: &settings,
            snapshot: snap,
            status: &status,
            selection: &selection,
            palette: Palette::new(false),
            demo: false,
        }
        .layout()
    };
    let find = |f: Frame| {
        f.targets.into_iter().find_map(|t| {
            if let Action::Hdr(request) = t.action {
                Some(request)
            } else {
                None
            }
        })
    };
    assert!(find(build(&snapshot)).is_none());
    snapshot.devices[0].info.hdr_switchable = true;
    let frame = build(&snapshot);
    for (i, t) in frame.targets.iter().enumerate() {
        let Area(x, y, w, h) = t.area;
        assert_eq!(frame.at((x + w / 2., y + h / 2.)), Some(i));
        if matches!(t.action, Action::Drag(Channel(_, LIGHT))) {
            assert_eq!(w, 342.);
        }
    }
    let request = find(frame).unwrap();
    assert_eq!(request.id, "demo-1");
    assert!(request.enabled);
    assert_eq!(request.generation, snapshot.generation);
    snapshot.devices[0].info.hdr = true;
    assert!(!find(build(&snapshot)).unwrap().enabled);
    snapshot.devices[0].info.hdr_limited = true;
    assert!(find(build(&snapshot)).is_none());
    let mut popup = Popup::new(
        HWND::default(),
        core,
        Box::new(|_| panic!("unexpected command")),
    );
    popup.sync_displays(&snapshot);
    popup.model.confirm = Some(layout::Confirmation::Hdr(request));
    snapshot.generation += 1;
    popup.sync_displays(&snapshot);
    assert!(popup.model.confirm.is_none());
}
