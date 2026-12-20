use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
};

pub type Levels = BTreeMap<String, u8>;
pub const ARTWORK_COUNT: u8 = 8;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Monitor {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub artwork: Option<u8>,
    pub hidden: bool,
    pub order: i32,
    pub curve: [u8; 5],
    pub code: u8,
    pub verify_writes: bool,
}

impl Default for Monitor {
    fn default() -> Self {
        Self {
            name: String::new(),
            artwork: None,
            hidden: false,
            order: 0,
            curve: [0, 25, 50, 75, 100],
            code: 0x10,
            verify_writes: false,
        }
    }
}

impl Monitor {
    /// Five strictly increasing knots at 0, 25, 50, 75 and 100 UI percent.
    pub fn map(&self, ui: u8) -> u8 {
        let index = (ui.min(99) / 25) as usize;
        let offset = u16::from(ui.min(100)) - (index as u16 * 25);
        let a = u16::from(self.curve[index]);
        let b = u16::from(self.curve[index + 1]);
        (a + ((b - a) * offset + 12) / 25) as u8
    }

    pub fn inverse(&self, hardware: u8) -> u8 {
        if hardware <= self.curve[0] {
            return 0;
        }
        for (i, pair) in self.curve.windows(2).enumerate() {
            if hardware <= pair[1] {
                let range = u16::from(pair[1] - pair[0]);
                return (i * 25) as u8
                    + ((u16::from(hardware - pair[0]) * 25 + range / 2) / range) as u8;
            }
        }
        100
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub level: u8,
    #[serde(default)]
    pub values: Levels,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Shortcut {
    pub keys: String,
    pub action: String,
    pub target: String,
    pub value: u8,
    pub preset: String,
    pub enabled: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Point {
    pub minute: u16,
    pub level: u8,
    #[serde(default)]
    pub values: Levels,
    #[serde(default)]
    pub anchor: String,
    #[serde(default)]
    pub offset: i16,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Schedule {
    pub enabled: bool,
    pub smooth: bool,
    pub points: Vec<Point>,
    pub latitude: f64,
    pub longitude: f64,
}

impl Default for Schedule {
    fn default() -> Self {
        Self {
            enabled: false,
            smooth: true,
            points: [(450, 54), (630, 82), (1080, 58), (1350, 22)]
                .into_iter()
                .map(|(minute, level)| Point {
                    minute,
                    level,
                    values: Levels::new(),
                    anchor: "clock".into(),
                    offset: 0,
                })
                .collect(),
            latitude: 31.23,
            longitude: 121.47,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Idle {
    pub enabled: bool,
    pub minutes: u16,
    pub level: u8,
}

impl Default for Idle {
    fn default() -> Self {
        Self {
            enabled: false,
            minutes: 10,
            level: 15,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub program: String,
    pub preset: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub schema: u8,
    pub language: String,
    pub theme: String,
    pub animated_header: bool,
    pub eco_mode: bool,
    pub linked: bool,
    pub relative: bool,
    pub wheel_target: String,
    pub step: u8,
    pub wheel: bool,
    pub invert_scroll: bool,
    pub osd: bool,
    pub native_panel: bool,
    pub keep_warm: i32,
    pub monitors: BTreeMap<String, Monitor>,
    pub presets: Vec<Preset>,
    pub shortcuts: Vec<Shortcut>,
    pub schedule: Schedule,
    pub idle: Idle,
    pub profiles: Vec<Rule>,
    pub restore: bool,
}

impl Default for Settings {
    fn default() -> Self {
        let presets = [("focus", 75), ("read", 50), ("cinema", 32), ("night", 15)]
            .into_iter()
            .map(|(icon, level)| Preset {
                id: icon.into(),
                icon: icon.into(),
                name: String::new(),
                level,
                values: Levels::new(),
            })
            .collect();
        let shortcuts = [
            ("Ctrl+Alt+ArrowUp", "up"),
            ("Ctrl+Alt+ArrowDown", "down"),
            ("Ctrl+Alt+KeyL", "panel"),
        ]
        .into_iter()
        .map(|(keys, action)| Shortcut {
            keys: keys.into(),
            action: action.into(),
            target: "all".into(),
            value: 5,
            preset: String::new(),
            enabled: false,
        })
        .collect();
        Self {
            schema: 1,
            language: "zh".into(),
            theme: "system".into(),
            animated_header: true,
            eco_mode: false,
            linked: false,
            relative: false,
            wheel_target: "all".into(),
            step: 5,
            wheel: true,
            invert_scroll: false,
            osd: true,
            native_panel: true,
            keep_warm: 30,
            monitors: BTreeMap::new(),
            presets,
            shortcuts,
            schedule: Schedule::default(),
            idle: Idle::default(),
            profiles: vec![],
            restore: false,
        }
    }
}

fn valid_levels(values: &Levels) -> bool {
    values.len() <= 128 && values.iter().all(|(id, v)| id.len() <= 512 && *v <= 100)
}

impl Settings {
    pub fn scroll_amount(&self, steps: i32, fine: bool) -> i32 {
        let amount = steps * if fine { 1 } else { i32::from(self.step) };
        if self.invert_scroll { -amount } else { amount }
    }

    pub fn monitor(&self, id: &str) -> Monitor {
        self.monitors.get(id).cloned().unwrap_or_default()
    }

    pub fn codes(&self) -> HashMap<String, u8> {
        self.monitors
            .iter()
            .filter(|(_, m)| m.code != 0x10)
            .map(|(id, m)| (id.clone(), m.code))
            .collect()
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema != 1
            || !crate::locale::LANGUAGES.contains(&self.language.as_str())
            || !matches!(self.theme.as_str(), "system" | "light" | "dark")
            || !(1..=25).contains(&self.step)
            || self.wheel_target.is_empty()
            || self.wheel_target.len() > 512
            || !matches!(self.keep_warm, -1 | 0 | 15 | 30 | 60 | 300)
        {
            return Err("settings.general".into());
        }
        if self.monitors.len() > 128
            || self.monitors.iter().any(|(id, m)| {
                id.len() > 512
                    || m.name.chars().count() > 64
                    || m.artwork.is_some_and(|slot| slot >= ARTWORK_COUNT)
                    || m.curve[4] > 100
                    || m.curve.windows(2).any(|p| p[0] >= p[1])
                    || m.order.unsigned_abs() > 1024
                    || matches!(m.code, 0 | 0x04 | 0x05 | 0x06 | 0x08 | 0x60 | 0xd6)
            })
        {
            return Err("settings.monitor".into());
        }
        let mut ids = HashSet::new();
        if self.presets.len() > 32
            || self.presets.iter().any(|p| {
                p.id.is_empty()
                    || p.id.len() > 64
                    || !p
                        .id
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
                    || !ids.insert(&p.id)
                    || p.name.chars().count() > 32
                    || p.level > 100
                    || !valid_levels(&p.values)
                    || !matches!(
                        p.icon.as_str(),
                        "focus" | "read" | "cinema" | "night" | "dawn" | "custom"
                    )
            })
        {
            return Err("settings.preset".into());
        }
        let s = &self.schedule;
        let mut times = HashSet::new();
        if !(2..=24).contains(&s.points.len())
            || !(-90.0..=90.0).contains(&s.latitude)
            || !(-180.0..=180.0).contains(&s.longitude)
            || s.points.iter().any(|p| {
                p.minute >= 1440
                    || p.level > 100
                    || !valid_levels(&p.values)
                    || p.offset.unsigned_abs() > 180
                    || !matches!(p.anchor.as_str(), "" | "clock" | "sunrise" | "sunset")
                    || !times.insert(match p.anchor.as_str() {
                        "sunrise" | "sunset" => (p.anchor.as_str(), p.offset),
                        _ => ("clock", p.minute as i16),
                    })
            })
        {
            return Err("settings.schedule".into());
        }
        if !(1..=720).contains(&self.idle.minutes) || self.idle.level > 100 {
            return Err("settings.idle".into());
        }
        let mut keys = HashSet::new();
        if self.shortcuts.len() > 64
            || self.shortcuts.iter().any(|k| {
                k.keys.len() > 96
                    || k.target.len() > 512
                    || k.preset.len() > 64
                    || k.value > 100
                    || k.enabled && (k.keys.is_empty() || !keys.insert(k.keys.to_ascii_lowercase()))
                    || !matches!(
                        k.action.as_str(),
                        "up" | "down"
                            | "set"
                            | "preset"
                            | "panel"
                            | "sleep"
                            | "link"
                            | "pause"
                            | "cycle"
                    )
                    || k.action == "preset" && !ids.contains(&k.preset)
            })
        {
            return Err("settings.shortcut".into());
        }
        let mut apps = HashSet::new();
        if self.profiles.len() > 64
            || self.profiles.iter().any(|r| {
                let exe = r.program.to_lowercase();
                exe.len() > 255
                    || !exe.ends_with(".exe")
                    || exe.len() == 4
                    || exe.contains(['/', '\\', ':', '*', '?'])
                    || !apps.insert(exe)
                    || !ids.contains(&r.preset)
            })
        {
            return Err("settings.profile".into());
        }
        Ok(())
    }
}

pub fn data_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("app.lumatray.desktop")
}

/// Write a complete sibling file, flush it, then replace the old file in a
/// single rename. The I/O thread is never in the brightness submission path.
pub fn atomic_save(path: &Path, value: &impl Serialize) -> Result<(), String> {
    let dir = path.parent().ok_or("settings.directory")?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("new");
    let buffer = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    let mut stream = fs::File::create(&tmp).map_err(|e| e.to_string())?;
    stream
        .write_all(&buffer)
        .and_then(|_| stream.sync_all())
        .map_err(|e| e.to_string())?;
    drop(stream);
    fs::rename(&tmp, path).map_err(|e| e.to_string())
}

pub fn load(path: &Path) -> Result<Settings, String> {
    if !path.exists() {
        return Ok(Settings::default());
    }
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let parsed: Settings = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    parsed.validate()?;
    Ok(parsed)
}

// Automatic loads accept defaults for fields added in later versions, but
// an explicit import must never silently turn an unrelated JSON object into
// a "valid" set of factory defaults. Never send unrelated third-party keys
// (such as network credentials) to the frontend.
pub fn import(data: &[u8]) -> Result<serde_json::Value, String> {
    use serde_json::Value;
    if data.len() > 1_048_576 {
        return Err("settings.general".into());
    }
    let data = data.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(data);
    let mut value: Value = serde_json::from_slice(data).map_err(|_| "settings.general")?;
    let keys = value.as_object_mut().ok_or("settings.general")?;
    if keys.contains_key("schema") {
        if !["presets", "monitors", "schedule"]
            .iter()
            .all(|key| keys.contains_key(*key))
        {
            return Err("settings.general".into());
        }
        let parsed: Settings = serde_json::from_value(value).map_err(|_| "settings.general")?;
        parsed.validate()?;
        return serde_json::to_value(parsed).map_err(|e| e.to_string());
    }
    if keys
        .get("settingsVer")
        .and_then(Value::as_str)
        .is_some_and(|v| v.starts_with("v1."))
        && ["names", "remaps", "order", "hideDisplays", "scrollShortcut"]
            .iter()
            .any(|key| keys.contains_key(*key))
    {
        keys.retain(|k, _| {
            matches!(
                k.as_str(),
                "settingsVer"
                    | "names"
                    | "remaps"
                    | "order"
                    | "hideDisplays"
                    | "theme"
                    | "linkedLevelsActive"
                    | "scrollShortcut"
                    | "scrollShortcutAmount"
                    | "invertScroll"
            )
        });
        return Ok(value);
    }
    Err("settings.general".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn language_round_trip() {
        for &language in crate::locale::LANGUAGES {
            let cfg = Settings {
                language: language.to_owned(),
                ..Settings::default()
            };
            let restored: Settings =
                serde_json::from_slice(&serde_json::to_vec(&cfg).unwrap()).unwrap();
            restored.validate().unwrap();
            assert_eq!(restored.language, language);
        }
        assert!(
            Settings {
                language: "unknown".into(),
                ..Settings::default()
            }
            .validate()
            .is_err()
        );
    }
    #[test]
    fn landscape_default_and_opt_out_survive_import() {
        let mut old = serde_json::to_value(Settings::default()).unwrap();
        old.as_object_mut().unwrap().remove("animatedHeader");
        let mut restored = import(&serde_json::to_vec(&old).unwrap()).unwrap();
        assert_eq!(restored["animatedHeader"], true);
        restored["animatedHeader"] = false.into();
        assert_eq!(
            import(&serde_json::to_vec(&restored).unwrap()).unwrap()["animatedHeader"],
            false
        );
    }

    #[test]
    fn a_backup_is_recognizable_and_external_credentials_are_excluded() {
        for data in [
            b"{}".as_slice(),
            br#"{"schema":1}"#,
            br#"{"other":[1]}"#,
            b"[]",
        ] {
            assert!(import(data).is_err());
        }
        let fixture = br#"{"settingsVer":"v1.17.2","names":{},"udpKey":"ignored","hotkeys":["ignored"],"openAtLogin":true}"#;
        let doc = import(fixture).unwrap();
        assert_eq!(doc.as_object().unwrap().len(), 2);
        let cfg = Settings::default();
        assert_eq!(
            import(&serde_json::to_vec(&cfg).unwrap()).unwrap(),
            serde_json::to_value(&cfg).unwrap()
        );
        assert!(import(&vec![0; 1_048_577]).is_err());
    }
    #[test]
    fn scroll_inversion_respects_precision() {
        let mut s = Settings::default();
        assert_eq!(s.scroll_amount(-2, false), -10);
        s.invert_scroll = true;
        assert_eq!(s.scroll_amount(-2, false), 10);
        assert_eq!(s.scroll_amount(2, true), -2);
    }
    #[test]
    fn curve_is_invertible() {
        let mut m = Monitor::default();
        for x in 0..=100 {
            assert_eq!(m.inverse(m.map(x)), x);
        }
        m.curve = [10, 15, 33, 75, 84];
        assert_eq!(m.inverse(0), 0);
        assert_eq!(m.inverse(99), 100);
        for x in 10..=84 {
            assert!(m.map(m.inverse(x)).abs_diff(x) <= 1);
        }
    }
    #[test]
    fn invalid_data_is_rejected() {
        let mut settings = Settings::default();
        assert!(settings.validate().is_ok());
        settings
            .schedule
            .points
            .push(settings.schedule.points[0].clone());
        assert!(settings.validate().is_err());
        settings.schedule.points.pop();
        settings.monitors.insert(
            "id".into(),
            Monitor {
                curve: [0, 10, 10, 50, 100],
                ..Default::default()
            },
        );
        assert!(settings.validate().is_err());
    }
    #[test]
    fn picture_overrides_survive_reload_and_old_preferences_use_the_assigned_picture() {
        let path =
            std::env::temp_dir().join(format!("lumatray-pictures-{}.json", std::process::id()));
        let mut settings = Settings::default();
        settings.monitors.entry("first".into()).or_default().artwork = Some(0);
        settings
            .monitors
            .entry("second".into())
            .or_default()
            .artwork = Some(7);
        settings.monitors.entry("third".into()).or_default();
        atomic_save(&path, &settings).unwrap();
        let restored = load(&path).unwrap();
        fs::remove_file(path).unwrap();
        assert_eq!(restored, settings);
        let mut backup = import(&serde_json::to_vec(&restored).unwrap()).unwrap();
        assert_eq!(backup["monitors"]["first"]["artwork"], 0);
        assert!(backup["monitors"]["third"].get("artwork").is_none());
        backup["monitors"]["first"]["artwork"] = serde_json::json!(8);
        assert!(import(&serde_json::to_vec(&backup).unwrap()).is_err());
    }
    #[test]
    fn atomic_write_can_replace_existing_config() {
        let path = std::env::temp_dir().join(format!("lumatray-test-{}.json", std::process::id()));
        let mut s = Settings::default();
        atomic_save(&path, &s).unwrap();
        s.wheel = false;
        atomic_save(&path, &s).unwrap();
        assert_eq!(s, load(&path).unwrap());
        fs::remove_file(path).unwrap();
    }
}
