//! Shared drawing and hit-test geometry, measured in device-independent pixels.
//! No HWND, monitor handle, WebView, or system calls live here.
use crate::{
    config::{Preset, Settings},
    engine::{AutoStatus, Snapshot, View},
    hardware::{CONTRAST, LIGHT, SDR, VOLUME},
};
use std::collections::{BTreeMap, HashSet};

pub const WIDTH: f32 = 384.;
pub const HEADER: f32 = 98.;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area(pub f32, pub f32, pub f32, pub f32);

impl Area {
    pub fn contains(self, (x, y): (f32, f32)) -> bool {
        x >= self.0 && x < self.0 + self.2 && y >= self.1 && y < self.1 + self.3
    }
    pub fn value(self, x: f32) -> u8 {
        let inset = if self.3 < 30. { 7. } else { 8.5 };
        (100. * (x - self.0 - inset) / (self.2 - 2. * inset).max(1.))
            .round()
            .clamp(0., 100.) as u8
    }
    pub fn moved(self, delta_y: f32) -> Self {
        Self(self.0, self.1 + delta_y, self.2, self.3)
    }
    pub fn inset(self, by: f32) -> Self {
        Self(self.0 + by, self.1 + by, self.2 - by * 2., self.3 - by * 2.)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Text {
    Heading,
    Name,
    Level,
    SmallLevel,
    Caption,
    Button,
    Badge,
    Label,
    Center,
    Hint,
    Wrap,
}

#[derive(Clone, PartialEq)]
pub enum Paint {
    Header,
    Device(Area, bool, u8),
    Box(Area, f32, u32),
    Line(Area, f32, u32),
    Label(Area, String, Text, u32),
    Icon(Area, u8),
    Scene(Area, u8, String, bool),
    Slider(Area, u8),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Channel(pub String, pub u16);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Hide,
    Settings,
    Home,
    Automation,
    Scenes,
    Refresh,
    Sleep,
    Confirm,
    Cancel,
    Link,
    MatchBrightness(String),
    Display(String),
    More(String),
    Scene(String),
    Hdr(HdrRequest),
    Drag(Channel),
    Input(Channel),
}

#[derive(Clone, Debug)]
pub struct Target {
    pub area: Area,
    pub action: Action,
    pub hint: String,
}

#[derive(Default)]
pub struct Frame {
    pub height: f32,
    pub paint: Vec<Paint>,
    pub targets: Vec<Target>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HdrRequest {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    pub generation: u64,
}
impl HdrRequest {
    pub fn label(&self, lang: &str) -> &'static str {
        if self.enabled {
            crate::locale::tr(lang, "开启 HDR", "Enable HDR")
        } else {
            crate::locale::tr(lang, "关闭 HDR", "Disable HDR")
        }
    }
}
pub enum Confirmation {
    Sleep,
    Hdr(HdrRequest),
}

#[derive(Default)]
pub struct Selection {
    pub expanded: HashSet<String>,
    pub controls: BTreeMap<Channel, u8>,
    pub editing: Option<(Channel, String)>,
    pub confirm: Option<Confirmation>,
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub canvas: u32,
    pub footer: u32,
    pub ink: u32,
    pub muted: u32,
    pub divider: u32,
    pub accent: u32,
    pub active: u32,
    pub ring: u32,
    pub track: u32,
    pub start: u32,
    pub end: u32,
    pub button: u32,
    pub header: u32,
    pub danger: u32,
}

impl Palette {
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                dark,
                canvas: 0x181e27,
                footer: 0x141a22,
                ink: 0xf4f3ed,
                muted: 0xb8c2cf,
                divider: 0x303945,
                accent: 0xffac76,
                active: 0x46332c,
                ring: 0xff995d,
                track: 0x38424f,
                start: 0xf1bd78,
                end: 0xff995d,
                button: 0x11253c,
                header: 0xfff4e3,
                danger: 0xff998e,
            }
        } else {
            Self {
                dark,
                canvas: 0xfcfbf8,
                footer: 0xf4f3ef,
                ink: 0x24272c,
                muted: 0x595e65,
                divider: 0xe7e5de,
                accent: 0xa94216,
                active: 0xf9e6d8,
                ring: 0xc95023,
                track: 0xe8e6e1,
                start: 0xf5a457,
                end: 0xed753d,
                button: 0xfff2db,
                header: 0x322818,
                danger: 0xb64232,
            }
        }
    }
}

fn scene_name(p: &Preset, lang: &str) -> (u8, String) {
    let (id, cn, en) = match p.icon.as_str() {
        "focus" => (12, "明亮", "Bright"),
        "read" => (13, "阅读", "Reading"),
        "cinema" => (14, "观影", "Cinema"),
        "night" => (15, "夜间", "Night"),
        "dawn" => (16, "晨光", "Morning"),
        _ => (17, "自定义", "Custom"),
    };
    let name = if p.name.is_empty() {
        crate::locale::tr(lang, cn, en)
    } else {
        &p.name
    };
    (id, name.into())
}

pub fn extras(d: &View) -> Vec<u16> {
    let mut result = Vec::with_capacity(3);
    if d.info.ddc {
        result.extend(
            [CONTRAST, VOLUME]
                .into_iter()
                .filter(|&v| u16::from(d.info.code) != v),
        );
    }
    if d.values.contains_key(&SDR) {
        result.push(SDR);
    }
    result
}

pub struct Model<'a> {
    pub settings: &'a Settings,
    pub snapshot: &'a Snapshot,
    pub status: &'a AutoStatus,
    pub selection: &'a Selection,
    pub palette: Palette,
    pub demo: bool,
}

impl Model<'_> {
    fn tr<'a>(&self, cn: &'a str, en: &'a str) -> &'a str {
        crate::locale::tr(&self.settings.language, cn, en)
    }

    pub fn layout(&self) -> Frame {
        let mut f = Frame::default();
        let s = self.settings;
        let c = self.palette;
        let tr = |cn, en| self.tr(cn, en);
        f.paint.push(Paint::Header);
        f.text(
            Area(21., 12., 195., 31.),
            tr("屏幕亮度", "Brightness"),
            Text::Heading,
            c.header,
        );
        if self.demo {
            let badge = if s.language.starts_with("zh") {
                Area(108., 20., 32., 16.)
            } else {
                Area(if s.language == "en" { 129. } else { 152. }, 20., 44., 16.)
            };
            f.outline(badge, 3., c.header);
            f.text(badge, tr("演示", "Demo"), Text::Badge, c.header);
        }
        for (x, id, act, title) in [
            (310., 0, Action::Settings, tr("设置", "Settings")),
            (344., 1, Action::Hide, tr("收起", "Dismiss")),
        ] {
            f.fill(Area(x, 14., 28., 28.), 14., c.button);
            f.icon(x + 14., 28., 16., id);
            f.hit(Area(x - 2., 12., 32., 32.), act, title);
        }
        let mut devices: Vec<_> = self
            .snapshot
            .devices
            .iter()
            .filter(|d| !s.monitors.get(&d.info.id).is_some_and(|m| m.hidden))
            .collect();
        devices.sort_by_key(|d| s.monitors.get(&d.info.id).map_or(0, |m| m.order));
        let mut y = HEADER + 4.;
        let active: Vec<_> = devices.iter().filter(|d| d.brightness.is_some()).collect();
        for (i, d) in devices.iter().enumerate() {
            if i > 0 {
                f.fill(Area(21., y, 342., 1.), 0., c.divider);
                y += 1.;
            }
            let name = self.snapshot.display_name(s, d);
            y = self.display(&mut f, d, &name, y);
        }
        if devices.is_empty() {
            f.text(
                Area(20., y + 12., 344., 33.),
                if self.snapshot.scanning {
                    tr("正在检测显示器…", "Detecting displays…")
                } else if self.snapshot.devices.is_empty() {
                    tr("未检测到显示器", "No displays detected")
                } else {
                    tr("显示器已隐藏", "All displays are hidden")
                },
                Text::Center,
                c.ink,
            );
            let a = Area(104., y + 50., 176., 34.);
            f.fill(a, 8., c.active);
            f.text(
                a,
                tr("管理显示器", "Manage displays"),
                Text::Button,
                c.accent,
            );
            f.hit(a, Action::Display(String::new()), "");
            y += 105.;
        }
        y += 1.;
        if !active.is_empty() {
            f.fill(Area(17., y, 350., 1.), 0., c.divider);
            let n = s.presets.len().min(4);
            if n == 0 {
                let a = Area(17., y + 8., 350., 32.);
                f.text(
                    a,
                    tr("＋ 添加场景预设", "＋ Create a scene"),
                    Text::Button,
                    c.accent,
                );
                f.hit(a, Action::Scenes, "");
                y += 48.;
            } else {
                let w = 356. / n as f32;
                for (i, p) in s.presets.iter().take(4).enumerate() {
                    let (id, name) = scene_name(p, &s.language);
                    let selected = active.iter().all(|d| {
                        d.brightness == Some(*p.values.get(&d.info.id).unwrap_or(&p.level))
                    });
                    let x = 17. + i as f32 * w;
                    let a = Area(x, y + 9., w - 6., 58.);
                    f.paint.push(Paint::Scene(a, id, name.clone(), selected));
                    let level = if p.values.is_empty() {
                        format!("{}%", p.level)
                    } else {
                        tr("分屏", "Per display").to_owned()
                    };
                    f.hit(a, Action::Scene(p.id.clone()), &format!("{name} · {level}"));
                }
                y += 77.;
            }
        }
        f.fill(Area(0., y, WIDTH, 50.), 0., c.footer);
        f.fill(Area(0., y, WIDTH, 1.), 0., c.divider);
        let paused = self.status.paused_until > 0;
        let auto = paused || s.schedule.enabled;
        let label = if paused {
            tr("已暂停", "Paused")
        } else if self.status.manual_until > 0 && auto {
            tr("手动调节", "Manual")
        } else if auto {
            tr("自动调节", "Scheduled")
        } else {
            crate::locale::app_name(&s.language)
        };
        f.icon(29., y + 25., 16., if auto { 20 } else { 6 });
        f.text(Area(44., y, 92., 50.), label, Text::Caption, c.muted);
        let arrow = if !auto {
            if s.language.starts_with("zh") {
                79.
            } else {
                111.
            }
        } else if s.language.starts_with("zh") {
            if paused { 91. } else { 104. }
        } else {
            117.
        };
        f.icon(arrow, y + 25., 13., 7);
        f.hit(
            Area(13., y + 8., arrow + 2., 34.),
            if auto {
                Action::Automation
            } else {
                Action::Home
            },
            label,
        );
        if active.len() > 1 {
            let source = active
                .iter()
                .copied()
                .find(|d| d.info.primary)
                .unwrap_or(active[0]);
            let hint = format!(
                "{} · {}% · {}",
                tr("同步亮度", "Match brightness"),
                source.brightness.unwrap_or_default(),
                self.snapshot.display_name(s, source)
            );
            // Keep the existing chain button in place. The equals sign is a
            // one-shot command, without the persistent accent of the link.
            for dy in [22., 28.] {
                f.fill(Area(232.5, y + dy - 0.8, 13., 1.6), 0.8, c.muted);
            }
            f.hit(
                Area(223., y + 8., 32., 33.),
                Action::MatchBrightness(source.info.id.clone()),
                &hint,
            );
            let a = Area(261., y + 8., 32., 33.);
            if s.linked {
                f.fill(a, 8., c.active);
            }
            f.icon(277., y + 25., 17., if s.linked { 9 } else { 8 });
            f.hit(
                a,
                Action::Link,
                if s.linked {
                    tr("解除亮度绑定", "Unlink brightness")
                } else {
                    tr("亮度绑定", "Link brightness")
                },
            );
        }
        f.icon(315., y + 25., 17., 10);
        if !self.snapshot.scanning {
            f.hit(
                Area(298., y + 8., 34., 33.),
                Action::Refresh,
                tr("重新检测", "Detect displays"),
            );
        } else {
            f.fill(Area(308., y + 39., 14., 2.), 1., c.accent);
        }
        f.icon(353., y + 25., 17., 11);
        f.hit(
            Area(336., y + 8., 34., 33.),
            Action::Sleep,
            tr("让所有屏幕休眠", "Sleep all displays"),
        );
        f.height = y + 50.;
        f
    }

    fn display(&self, f: &mut Frame, d: &View, name: &str, y: f32) -> f32 {
        let c = self.palette;
        let tr = |cn, en| self.tr(cn, en);
        let info = &d.info;
        let id = &info.id;
        let expand = self.selection.expanded.contains(id);
        let controls = extras(d);
        let laptop = info.kind == "wmi" || info.connector == "Internal";
        f.paint.push(Paint::Device(
            Area(21., y + 17., 46., 34.),
            laptop,
            self.settings
                .monitors
                .get(id)
                .and_then(|m| m.artwork)
                .unwrap_or(info.artwork),
        ));
        let details = format!(
            "{name}\n{} × {} · {} Hz · {}",
            info.width,
            info.height,
            info.refresh,
            if laptop {
                tr("内置屏幕", "Built-in")
            } else {
                &info.connector
            }
        );
        let show_hdr = (info.hdr_switchable && !info.hdr_limited)
            || info.hdr
            || (self.demo && info.hdr_supported == Some(true));
        let reserve = if show_hdr { 56. } else { 0. };
        f.text(
            Area(79., y + 13., 196. - reserve, 38.),
            name,
            Text::Name,
            c.ink,
        );
        f.hit(
            Area(18., y + 10., 258. - reserve, 43.),
            Action::Display(id.clone()),
            &details,
        );
        if show_hdr {
            let chip = Area(224., y + 20., 48., 24.);
            let ink = if info.hdr { c.accent } else { c.muted };
            if info.hdr {
                f.fill(chip, 7., c.active);
            }
            f.outline(chip, 7., if info.hdr { c.ring } else { c.divider });
            let dot = Area(231., y + 29., 6., 6.);
            if info.hdr {
                f.fill(dot, 3., ink);
            } else {
                f.outline(dot, 3., ink);
            }
            f.text(Area(238., y + 20., 31., 24.), "HDR", Text::Badge, ink);
            if info.hdr_switchable
                && !info.hdr_limited
                && !self.demo
                && !self.snapshot.scanning
                && d.pending.is_empty()
            {
                let request = HdrRequest {
                    id: id.clone(),
                    name: name.into(),
                    generation: self.snapshot.generation,
                    enabled: !info.hdr,
                };
                let hint = request.label(&self.settings.language);
                f.hit(Area(221., y + 15., 54., 34.), Action::Hdr(request), hint);
            }
        }
        let label = if controls.is_empty() {
            tr("显示器设置", "Display settings")
        } else if expand {
            tr("收起附加控制", "Hide controls")
        } else {
            tr("更多控制", "More controls")
        };
        f.icon(
            352.,
            y + 32.,
            17.,
            if controls.is_empty() {
                21
            } else if expand {
                3
            } else {
                2
            },
        );
        f.hit(
            Area(336., y + 15., 32., 34.),
            if controls.is_empty() {
                Action::Display(id.clone())
            } else {
                Action::More(id.clone())
            },
            label,
        );
        let mut end = y + 103.;
        if let Some(value) = d.brightness {
            let channel = Channel(id.clone(), LIGHT);
            self.level(f, Area(278., y + 14., 53., 36.), &channel, value, false);
            let track = Area(21., y + 57., 342., 36.);
            f.paint.push(Paint::Slider(track, value));
            f.hit(track, Action::Drag(channel), "");
            if d.errors.contains_key(&LIGHT) || matches!(d.verification, "mismatch" | "unreadable")
            {
                let r = Area(21., end - 5., 342., 23.);
                f.text(
                    r,
                    match d.verification {
                        "mismatch" => tr("设备读数与目标不一致", "Display differs from target"),
                        "unreadable" => tr("回读失败", "Readback failed"),
                        _ => tr(
                            "写入失败，点击重新检测",
                            "Adjustment failed. Click to retry.",
                        ),
                    },
                    Text::Label,
                    c.danger,
                );
                f.hit(r, Action::Refresh, "");
                end += 25.;
            }
        } else {
            let a = Area(21., y + 59., 342., 34.);
            f.text(
                a,
                if d.interrupted && self.snapshot.scanning {
                    tr("正在恢复亮度控制…", "Reconnecting brightness control…")
                } else if d.interrupted {
                    tr(
                        "亮度连接中断，点击重试",
                        "Brightness connection lost. Click to retry.",
                    )
                } else if info.timed_out {
                    tr(
                        "显示器响应超时，点击重新检测",
                        "Display timed out. Click to retry.",
                    )
                } else if laptop {
                    tr(
                        "内屏亮度不可用，点击重新检测",
                        "Built-in brightness unavailable. Click to retry.",
                    )
                } else {
                    tr(
                        "亮度不可用 · 检查 DDC/CI",
                        "Brightness unavailable · Check DDC/CI",
                    )
                },
                Text::Label,
                if d.interrupted && self.snapshot.scanning {
                    c.muted
                } else {
                    c.danger
                },
            );
            if d.interrupted && self.snapshot.scanning {
                return end;
            }
            if d.interrupted || laptop || info.timed_out {
                f.hit(a, Action::Refresh, "");
            } else {
                f.hit(a, Action::Display(id.clone()), &details);
            }
        }
        if d.interrupted || !expand || controls.is_empty() {
            return end;
        }
        for code in controls {
            let (icon, label) = match code {
                CONTRAST => (18, tr("对比度", "Contrast")),
                VOLUME => (19, tr("音量", "Volume")),
                _ => (22, tr("SDR 亮度", "SDR level")),
            };
            f.icon(29., end + 13., 16., icon);
            f.text(Area(42., end, 65., 26.), label, Text::Label, c.muted);
            if let Some(r) = d.values.get(&code).filter(|r| r.max > r.min) {
                let channel = Channel(id.clone(), code);
                let v = self
                    .selection
                    .controls
                    .get(&channel)
                    .copied()
                    .unwrap_or_else(|| r.percent());
                let slider = Area(112., end - 1., 192., 28.);
                f.paint.push(Paint::Slider(slider, v));
                f.hit(slider, Action::Drag(channel.clone()), "");
                self.level(f, Area(309., end - 2., 55., 30.), &channel, v, true);
                if d.errors.contains_key(&code) {
                    f.fill(Area(311., end + 28., 50., 2.), 1., c.danger);
                }
            } else {
                let unavailable = d.errors.contains_key(&code) || d.values.contains_key(&code);
                let label = if unavailable {
                    tr("设备不支持", "Not available")
                } else {
                    tr("读取中…", "Reading…")
                };
                f.text(Area(211., end, 150., 26.), label, Text::Hint, c.muted);
            }
            end += 38.;
        }
        let a = Area(201., end - 2., 162., 31.);
        f.text(
            Area(204., end - 2., 138., 31.),
            tr("显示器设置", "Display settings"),
            Text::Hint,
            c.muted,
        );
        f.icon(355., end + 13., 14., 7);
        f.hit(a, Action::Display(id.clone()), "");
        end + 39.
    }

    fn level(&self, f: &mut Frame, a: Area, ch: &Channel, v: u8, small: bool) {
        let c = self.palette;
        let editing = self.selection.editing.as_ref().filter(|(key, _)| key == ch);
        let label = if let Some((_, value)) = editing {
            f.fill(a, 6., c.active);
            f.outline(a, 6., c.ring);
            if value.is_empty() {
                format!("{v}")
            } else {
                format!("{value}|")
            }
        } else {
            format!("{v}")
        };
        let mut number = a.inset(2.);
        if editing.is_none() {
            let percent = Area(
                a.0 + a.2 - 14.,
                a.1 + if small { 1.5 } else { 2. },
                13.,
                a.3,
            );
            f.text(percent, "%", Text::Hint, c.muted);
            number.2 -= 13.;
        }
        f.text(
            number,
            &label,
            if small { Text::SmallLevel } else { Text::Level },
            if editing.is_some() { c.accent } else { c.ink },
        );
        f.hit(
            a,
            Action::Input(ch.clone()),
            self.tr("输入百分比", "Enter a percentage"),
        );
    }
}

impl Frame {
    pub fn fill(&mut self, r: Area, radius: f32, rgb: u32) {
        self.paint.push(Paint::Box(r, radius, rgb));
    }
    pub fn outline(&mut self, r: Area, radius: f32, rgb: u32) {
        self.paint.push(Paint::Line(r, radius, rgb));
    }
    pub fn icon(&mut self, cx: f32, cy: f32, size: f32, id: u8) {
        self.paint.push(Paint::Icon(
            Area(cx - size / 2., cy - size / 2., size, size),
            id,
        ));
    }
    pub fn text(&mut self, r: Area, label: &str, font: Text, color: u32) {
        self.paint.push(Paint::Label(r, label.into(), font, color));
    }
    pub fn hit(&mut self, area: Area, action: Action, hint: &str) {
        self.targets.push(Target {
            area,
            action,
            hint: hint.into(),
        });
    }
    pub fn at(&self, pos: (f32, f32)) -> Option<usize> {
        self.targets.iter().position(|t| t.area.contains(pos))
    }

    pub fn confirm(&mut self, c: Palette, lang: &str, height: f32, choice: &Confirmation) {
        self.targets.clear();
        let (heading, message, button) = match choice {
            Confirmation::Sleep => (
                crate::locale::tr(lang, "让所有屏幕休眠？", "Sleep all displays?").to_string(),
                crate::locale::tr(
                    lang,
                    "移动鼠标或按键即可唤醒。",
                    "Move the mouse or press a key to wake them.",
                ),
                crate::locale::tr(lang, "休眠", "Sleep"),
            ),
            Confirmation::Hdr(r) => (
                format!("{} · {}", r.label(lang), r.name),
                crate::locale::tr(
                    lang,
                    "此屏可能短暂黑屏。切换后会重新检测显示器。",
                    "This display may go black briefly. Displays will be detected again.",
                ),
                r.label(lang),
            ),
        };
        let y = ((height - 170.) / 2.).max(0.);
        self.fill(Area(17., y, 350., 170.), 16., c.canvas);
        self.outline(Area(17., y, 350., 170.), 16., c.divider);
        self.text(Area(37., y + 10., 310., 32.), &heading, Text::Name, c.ink);
        self.text(Area(37., y + 43., 310., 55.), message, Text::Wrap, c.muted);
        for (action, x, title) in [
            (
                Action::Cancel,
                61.,
                crate::locale::tr(lang, "取消", "Cancel"),
            ),
            (Action::Confirm, 207., button),
        ] {
            let area = Area(x, y + 112., 132., 35.);
            self.fill(
                area,
                9.,
                if action == Action::Cancel {
                    c.footer
                } else {
                    c.active
                },
            );
            self.text(
                area,
                title,
                Text::Button,
                if action == Action::Cancel {
                    c.ink
                } else {
                    c.accent
                },
            );
            self.hit(area, action, "");
        }
    }
}
