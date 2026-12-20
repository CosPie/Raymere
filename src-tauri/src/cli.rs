use crate::{
    config::{self, Levels},
    engine::{Engine, Snapshot},
    hardware::{self, LIGHT},
    native,
};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    All,
    Primary,
    Number(usize),
    Id(String),
    Cursor,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Set(u8),
    Offset(i16),
    Vcp(u8, u16),
    Preset(String),
    NextPreset,
}

impl Target {
    pub fn configured(key: &str) -> Self {
        match key {
            "all" => Self::All,
            "primary" => Self::Primary,
            "cursor" => Self::Cursor,
            id => Self::Id(id.into()),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Args {
    pub demo: bool,
    pub background: bool,
    pub panel: bool,
    pub overlay: bool,
    pub list: bool,
    pub diagnose: bool,
    pub json: bool,
    pub benchmark: bool,
    pub benchmark_ui: bool,
    pub help: bool,
    pub target: Option<Target>,
    pub action: Option<Action>,
}

fn number(value: &str) -> Result<u16, String> {
    let result = if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        u16::from_str_radix(hex, 16)
    } else {
        value.parse()
    };
    result.map_err(|_| format!("Invalid integer: {value}"))
}

impl Args {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut result = Self::default();
        for arg in args {
            let (k, val) = arg.split_once('=').unwrap_or((&arg, ""));
            match k.to_ascii_lowercase().as_str() {
                "--demo" => result.demo = true,
                "--silent" | "--background" => result.background = true,
                "--panel" => result.panel = true,
                "--overlay" => result.overlay = true,
                "--list" => result.list = true,
                "--diagnose" => {
                    result.list = true;
                    result.diagnose = true;
                }
                "--json" => result.json = true,
                "--benchmark" => result.benchmark = true,
                "--benchmark-ui" => result.benchmark_ui = true,
                "--help" | "-h" => result.help = true,
                "--all" => result.target = Some(Target::All),
                "--primary" => result.target = Some(Target::Primary),
                "--cursor" => result.target = Some(Target::Cursor),
                "--monitornum" => {
                    let n = number(val)?;
                    if n == 0 {
                        return Err("Monitor numbers start at 1".into());
                    }
                    result.target = Some(Target::Number(n as usize));
                }
                "--monitorid" if !val.trim().is_empty() => {
                    result.target = Some(Target::Id(val.to_uppercase()))
                }
                "--set" => {
                    let v = number(val)?;
                    if v > 100 {
                        return Err("Expected 0–100".into());
                    }
                    result.action = Some(Action::Set(v as u8));
                }
                "--offset" => {
                    let v: i16 = val.parse().map_err(|_| "Expected a signed number")?;
                    if v.unsigned_abs() > 100 {
                        return Err("Expected -100–100".into());
                    }
                    result.action = Some(Action::Offset(v));
                }
                "--vcp" => {
                    let (code, raw) = val.split_once(':').ok_or("Expected code:value")?;
                    let code = u8::try_from(number(code)?).map_err(|_| "Invalid VCP code")?;
                    result.action = Some(Action::Vcp(code, number(raw)?));
                }
                "--preset" if !val.is_empty() => result.action = Some(Action::Preset(val.into())),
                "--nextpreset" => result.action = Some(Action::NextPreset),
                _ => return Err(format!("Unknown option: {arg}")),
            }
        }
        if result.action.is_some()
            && result.target.is_none()
            && !matches!(result.action, Some(Action::Preset(_) | Action::NextPreset))
        {
            return Err(
                "Select --All, --Primary, --MonitorNum=N, --Cursor or --MonitorID=UID".into(),
            );
        }
        Ok(result)
    }
}

pub const HELP: &str = concat!(
    "Raymere ",
    env!("CARGO_PKG_VERSION"),
    " | Windows 10/11
  --List [--json]             Read connected displays
  --Diagnose [--json]         Also probe contrast, volume and source
  --All | --Primary | --MonitorNum=1 | --MonitorID=UID | --Cursor
      --Set=65 | --Offset=-5 | --VCP=0x12:55 [--Overlay] [--Panel]
  --Preset=read [--Overlay]   Apply a saved preset by ID or name
  --NextPreset                Cycle through saved scenes
  --Panel                     Open quick controls
  --Silent                    Start in the notification area
  --Demo                      Isolated simulated displays, no hardware writes
  --Benchmark                 Simulated 50 ms bus, no hardware writes
  --Benchmark-UI              Hidden Direct2D render test, simulated displays"
);

pub fn list(args: &Args) {
    let settings = if args.demo {
        Default::default()
    } else {
        config::load(&config::data_dir().join("settings.json")).unwrap_or_default()
    };
    let start = Instant::now();
    let screens = if args.demo {
        hardware::demo()
    } else {
        hardware::scan(&settings.codes(), false)
    };
    let scan_ms = start.elapsed().as_secs_f64() * 1000.;
    let mut data = vec![];
    for (i, mut d) in screens.into_iter().enumerate() {
        let monitor = settings.monitor(&d.info.id);
        let level = d.brightness.map(|r| monitor.inverse(r.percent()));
        let mut features = serde_json::Map::new();
        if args.diagnose && d.info.ddc {
            for code in [hardware::CONTRAST, hardware::VOLUME, hardware::INPUT] {
                let sample = Instant::now();
                let result = d.driver.read(code);
                features.insert(
                    format!("0x{code:02X}"),
                    serde_json::json!({
                        "result": result, "ms": sample.elapsed().as_secs_f64() * 1000.
                    }),
                );
            }
        }
        let row = serde_json::json!({
            "number": i+1, "display": d.info, "brightness": level, "raw": d.brightness, "sdr": d.sdr,
            "alias": monitor.name, "hidden": monitor.hidden, "features": features,
        });
        if !args.json {
            println!(
                "{}  {}  {}×{} {}Hz  {} / {}  {}  [{}]",
                i + 1,
                d.info.name,
                d.info.width,
                d.info.height,
                d.info.refresh,
                d.info.connector,
                d.info.kind,
                level.map_or("—".to_string(), |n| format!("{n}%")),
                d.info.id
            );
            if args.diagnose {
                println!("    {}", row["features"]);
            }
        }
        data.push(row);
    }
    if args.json {
        println!(
            "{}",
            serde_json::json!({ "devices": data, "scanMs": scan_ms, "demo": args.demo })
        );
    } else if args.diagnose {
        println!("Scan {scan_ms:.1} ms");
    }
}

pub fn selected(snapshot: &Snapshot, target: &Target) -> Result<Vec<String>, String> {
    let mut result = vec![];
    if let Target::Id(key) = target
        && let Some(exact) = snapshot
            .devices
            .iter()
            .find(|d| d.info.id.eq_ignore_ascii_case(key))
    {
        return Ok(vec![exact.info.id.clone()]);
    }
    let cursor = if matches!(target, Target::Cursor) {
        native::cursor()
    } else {
        Default::default()
    };
    for (index, view) in snapshot.devices.iter().enumerate() {
        let info = &view.info;
        let matches = match target {
            Target::All => true,
            Target::Primary => info.primary,
            Target::Number(n) => *n == index + 1,
            Target::Id(id) => info.id.to_uppercase().contains(&id.to_uppercase()),
            Target::Cursor => {
                cursor.x >= info.x
                    && cursor.x < info.x + info.width
                    && cursor.y >= info.y
                    && cursor.y < info.y + info.height
            }
        };
        if matches {
            result.push(info.id.clone());
        }
    }
    if result.is_empty() {
        return Err("device.none".into());
    }
    if result.len() > 1 && matches!(target, Target::Id(_)) {
        return Err("device.ambiguous".into());
    }
    Ok(result)
}

pub fn act(engine: &Engine, target: &Target, action: &Action) -> Result<(), String> {
    let settings = engine.settings();
    if matches!(action, Action::NextPreset) {
        return engine.next_preset();
    }
    if let Action::Preset(key) = action {
        let preset = settings
            .presets
            .iter()
            .find(|p| p.id == *key || !p.name.is_empty() && p.name == *key)
            .ok_or("preset.missing")?;
        return engine.preset(&preset.id, true);
    }
    let snapshot = engine.snapshot();
    let mut ids = selected(&snapshot, target)?;
    if *target == Target::All {
        ids.retain(|id| !settings.monitors.get(id).is_some_and(|m| m.hidden));
    }
    match action {
        Action::Offset(n) => engine.offset(&ids, *n, snapshot.generation)?,
        Action::Set(n) => {
            let levels: Levels = ids.into_iter().map(|id| (id, *n)).collect();
            engine.apply_for(&levels, true, Some(snapshot.generation))?;
        }
        Action::Vcp(code, raw) => {
            let mut sent = false;
            for view in &snapshot.devices {
                if view.info.ddc && ids.contains(&view.info.id) {
                    engine.control_for(
                        &view.info.id,
                        u16::from(*code),
                        Some(u32::from(*raw)),
                        snapshot.generation,
                    )?;
                    sent = true;
                }
            }
            return if sent {
                Ok(())
            } else {
                Err("device.ddc".into())
            };
        }
        _ => unreachable!(),
    }
    engine.broadcast();
    Ok(())
}

pub fn osd(engine: &Engine, target: &Target) {
    let settings = engine.settings();
    let snapshot = engine.snapshot();
    let Ok(ids) = selected(&snapshot, target) else {
        return;
    };
    let levels: Vec<_> = snapshot
        .devices
        .iter()
        .filter(|d| {
            ids.contains(&d.info.id)
                && !settings.monitor(&d.info.id).hidden
                && d.brightness.is_some()
        })
        .collect();
    if levels.is_empty() {
        return;
    }
    let title = if levels.len() == 1 {
        snapshot.display_name(&settings, levels[0])
    } else {
        crate::locale::tr(
            &settings.language,
            "全部显示器 · 平均亮度",
            "Displays · average",
        )
        .into()
    };
    let mean = levels
        .iter()
        .filter_map(|d| d.brightness)
        .map(u32::from)
        .sum::<u32>() as f64
        / levels.len() as f64;
    native::overlay(title, mean.round() as u8);
}

/// Reproducible hot path measurement, including state locks and dispatch.
/// Deliberately excludes IPC and the compositor, which have separate tests.
pub fn benchmark() -> Result<(), String> {
    let engine: Arc<Engine> = Engine::new(Default::default(), true, |_| {});
    engine.rescan();
    if !engine.wait_ready(Duration::from_secs(2)) {
        return Err("Benchmark setup timed out".into());
    }
    let mut levels = engine.levels();
    let mut samples = Vec::new();
    let start = Instant::now();
    for i in 0..240 {
        let value = if i == 239 { 83 } else { (i % 101) as u8 };
        for v in levels.values_mut() {
            *v = value;
        }
        let t = Instant::now();
        engine.apply(&levels, true)?;
        samples.push(t.elapsed().as_nanos());
        let next = start + Duration::from_micros((i + 1) * 1_000_000 / 120);
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
    }
    let tail = Instant::now();
    if !engine.wait_ready(Duration::from_secs(3)) {
        return Err("Benchmark drain timed out".into());
    }
    let final_ms = tail.elapsed().as_secs_f64() * 1000.;
    let snapshot = engine.snapshot();
    if !snapshot
        .devices
        .iter()
        .all(|d| d.values.get(&LIGHT).is_some_and(|r| r.value == 83))
    {
        return Err("Final hardware value diverged".into());
    }
    samples.sort_unstable();
    println!(
        "{}",
        serde_json::json!({
            "simulated": true, "driverDelayMs": 50, "events": 240, "targetHz": 120, "durationMs": start.elapsed().as_millis(),
            "submitP50us": samples[119] as f64 / 1000., "submitP95us": samples[227] as f64 / 1000.,
            "submitP99us": samples[237] as f64 / 1000., "drainMs": final_ms, "finalRaw": 83,
            "monitors": snapshot.devices.iter().map(|d| &d.stats).collect::<Vec<_>>()
        })
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parse(args: &[&str]) -> Result<Args, String> {
        Args::parse(args.iter().map(|s| s.to_string()))
    }
    #[test]
    fn accepts_original_cli_and_checks_scope() {
        let a = parse(&["--MONITORnum=2", "--Offset=-30", "--Overlay"]).unwrap();
        assert_eq!(a.action, Some(Action::Offset(-30)));
        assert_eq!(a.target, Some(Target::Number(2)));
        assert!(a.overlay);
        assert_eq!(
            parse(&["--All", "--VCP=0x12:42"]).unwrap().action,
            Some(Action::Vcp(18, 42))
        );
        for args in [
            &["--All", "--Set=101"],
            &["--VCP=0x100:3", "--All"],
            &["--MonitorNum=0", "--Set=11"],
            &["--Panel", "--Set=22"],
        ] {
            assert!(parse(args).is_err());
        }
    }
    #[test]
    fn does_not_choose_an_ambiguous_id() {
        let engine = Engine::new(Default::default(), true, |_| {});
        engine.rescan();
        assert!(engine.wait_ready(Duration::from_secs(1)));
        assert!(selected(&engine.snapshot(), &Target::Id("demo".into())).is_err());
        let mut twins = engine.snapshot();
        twins.devices[1].info.id = "demo-10".into();
        assert_eq!(
            selected(&twins, &Target::Id("DEMO-1".into())).unwrap(),
            vec!["demo-1"]
        );
        act(&engine, &Target::Number(1), &Action::Offset(60)).unwrap();
        assert_eq!(engine.levels()["demo-1"], 100);
        assert_eq!(engine.levels()["demo-2"], 48);
    }
}
