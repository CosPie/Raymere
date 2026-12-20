//! Automation is independent of WebView2. No timers in the UI are needed.
use crate::{
    config::{self, Levels, Schedule, Settings},
    engine::Engine,
};
use std::{
    collections::HashSet,
    f64::consts::TAU,
    mem::size_of,
    sync::{Arc, atomic::Ordering},
    thread,
    time::Duration,
};
use time::OffsetDateTime;
use windows::{
    Win32::{
        Foundation::CloseHandle,
        System::{
            SystemInformation::GetTickCount64,
            Threading::{
                OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
                QueryFullProcessImageNameW,
            },
        },
        UI::{
            Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO},
            WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
        },
    },
    core::PWSTR,
};

fn idle_seconds() -> u32 {
    let mut info = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    if unsafe { GetLastInputInfo(&mut info) }.as_bool() {
        (unsafe { GetTickCount64() } as u32).wrapping_sub(info.dwTime) / 1000
    } else {
        0
    }
}

/// This is called only while foreground profiles are enabled. No titles,
/// arguments, window contents or history are read or persisted.
fn foreground() -> Option<String> {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
        if pid == 0 || pid == std::process::id() {
            return None;
        }
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut path = [0; 1024];
        let mut size = path.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(path.as_mut_ptr()),
            &mut size,
        );
        let _ = CloseHandle(handle);
        ok.ok()?;
        let full = String::from_utf16_lossy(&path[..size as usize]);
        Some(full.rsplit('\\').next()?.to_lowercase())
    }
}

// NOAA fractional-year approximation. All calculations stay on the machine.
// https://gml.noaa.gov/grad/solcalc/solareqns.PDF
fn solar(day0: u32, year_days: f64, lat: f64, lon: f64, zone_min: f64) -> Option<(i32, i32)> {
    let g = TAU * f64::from(day0) / year_days;
    let equation = 229.18
        * (0.000075 + 0.001868 * g.cos()
            - 0.032077 * g.sin()
            - 0.014615 * (2.0 * g).cos()
            - 0.040849 * (2.0 * g).sin());
    let decl = 0.006918 - 0.399912 * g.cos() + 0.070257 * g.sin() - 0.006758 * (2.0 * g).cos()
        + 0.000907 * (2.0 * g).sin()
        - 0.002697 * (3.0 * g).cos()
        + 0.00148 * (3.0 * g).sin();
    let rad = lat.to_radians();
    let cos = 90.833_f64.to_radians().cos() / (rad.cos() * decl.cos()) - rad.tan() * decl.tan();
    if !(-1.0..=1.0).contains(&cos) {
        return None;
    }
    let half = cos.acos().to_degrees() * 4.0;
    let noon = 720.0 - 4.0 * lon - equation + zone_min;
    Some(((noon - half).round() as i32, (noon + half).round() as i32))
}

pub fn times(schedule: &Schedule, now: OffsetDateTime) -> Vec<u16> {
    let solar = solar(
        u32::from(now.ordinal() - 1),
        f64::from(time::util::days_in_year(now.year())),
        schedule.latitude,
        schedule.longitude,
        f64::from(now.offset().whole_seconds()) / 60.0,
    );
    schedule
        .points
        .iter()
        .map(|p| {
            let base = match (p.anchor.as_str(), solar) {
                ("sunrise", Some((rise, _))) => rise,
                ("sunset", Some((_, set))) => set,
                _ => return p.minute, // explicit fallback for polar day/night
            };
            (base + i32::from(p.offset)).rem_euclid(1440) as u16
        })
        .collect()
}

fn minutes_to_next(times: &[u16], now: u16) -> u16 {
    times
        .iter()
        .map(|&m| if m > now { m - now } else { m + 1440 - now })
        .min()
        .unwrap_or(1440)
}

pub fn scheduled(schedule: &Schedule, times: &[u16], minute: u16, id: &str) -> u8 {
    let mut prev = (1441, 0);
    let mut next = (1441, 0);
    for (point, &time) in schedule.points.iter().zip(times) {
        let value = *point.values.get(id).unwrap_or(&point.level);
        let elapsed = (minute + 1440 - time) % 1440;
        let ahead = 1440 - elapsed;
        if elapsed <= prev.0 {
            prev = (elapsed, value);
        }
        if ahead <= next.0 {
            next = (ahead, value);
        }
    }
    if !schedule.smooth || prev.0 == 0 {
        return prev.1;
    }
    let fraction = f64::from(prev.0) / f64::from(prev.0 + next.0);
    (f64::from(prev.1) * (1.0 - fraction) + f64::from(next.1) * fraction).round() as u8
}

#[derive(Default)]
struct Runner {
    generation: u64,
    minute: i64,
    manual: u64,
    before_idle: Option<Levels>,
    before_profile: Option<Levels>,
    active: String,
    saved: Option<Levels>,
    connected: HashSet<String>,
}

fn apply(engine: &Engine, levels: &Levels) {
    if !levels.is_empty() && engine.apply(levels, false).is_ok() {
        engine.broadcast();
    }
}

pub fn read_saved() -> Levels {
    let levels: Levels = std::fs::read(config::data_dir().join("levels.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    levels.into_iter().filter(|(_, v)| *v <= 100).collect()
}

fn store(engine: &Engine, levels: &Levels) -> bool {
    if engine.demo || levels.is_empty() || !engine.settings().restore {
        return false;
    }
    let _lock = engine.remember_lock.lock();
    let mut saved = read_saved();
    if levels
        .iter()
        .all(|(id, value)| saved.get(id) == Some(value))
    {
        return true;
    }
    saved.extend(levels.clone());
    if let Err(e) = config::atomic_save(&config::data_dir().join("levels.json"), &saved) {
        engine.error(e);
        return false;
    }
    true
}

/// Flush a recent adjustment without remembering an idle dim or app override.
pub fn save_on_exit(engine: &Engine) {
    if !engine.demo && engine.settings().restore {
        let baseline = engine.remember_override.lock().clone();
        store(engine, &baseline.unwrap_or_else(|| engine.levels()));
    }
}

fn restore_targets(
    known: &HashSet<String>,
    current: &HashSet<String>,
    mut saved: Levels,
    resumed: bool,
) -> Levels {
    // A manual rescan, a dock notification or attaching a USB keyboard must
    // not revert adjustments made on a monitor's physical controls.
    saved.retain(|id, _| current.contains(id) && (resumed || !known.contains(id)));
    saved
}

impl Runner {
    fn persist(&mut self, engine: &Engine) {
        if engine.demo {
            return;
        }
        let levels = self
            .before_profile
            .clone()
            .or_else(|| self.before_idle.clone())
            .unwrap_or_else(|| engine.levels());
        if levels.is_empty() || self.saved.as_ref() == Some(&levels) {
            return;
        }
        if store(engine, &levels) {
            self.saved = Some(levels);
        }
    }

    fn profile(&mut self, engine: &Engine, settings: &Settings, reset: bool) -> bool {
        let name = if settings.profiles.is_empty() {
            String::new()
        } else {
            let Some(exe) = foreground() else {
                return false;
            };
            settings
                .profiles
                .iter()
                .find(|r| r.program.to_lowercase() == exe)
                .map(|r| r.program.clone())
                .unwrap_or_default()
        };
        if !reset && name == self.active {
            return false;
        }
        self.active = name;
        if let Some(rule) = settings.profiles.iter().find(|r| r.program == self.active) {
            self.before_profile.get_or_insert_with(|| engine.levels());
            if let Err(error) = engine.preset(&rule.preset, false) {
                engine.error(error);
            }
        } else if let Some(levels) = self.before_profile.take() {
            apply(engine, &levels);
        }
        true
    }

    fn tick(&mut self, engine: &Engine) -> Duration {
        let settings = engine.settings();
        let s = &settings.schedule;
        // If Windows is temporarily unable to return the local offset,
        // wait instead of applying a brightness curve in the wrong zone.
        let Ok(now) = OffsetDateTime::now_local() else {
            return Duration::from_secs(60);
        };
        let timestamp = now.unix_timestamp();
        let minute = u16::from(now.hour()) * 60 + u16::from(now.minute());
        let mut status = engine.status.lock().clone();
        let was_paused = status.paused_until > 0;
        let paused = status.paused_until > timestamp;
        if !paused {
            status.paused_until = 0;
        }
        let snapshot = engine.snapshot();
        let reconnected = snapshot.generation != self.generation;
        if snapshot.generation == 0 || snapshot.scanning {
            return Duration::from_secs(60);
        }
        let mut reset = engine.automation_reset.swap(false, Ordering::AcqRel)
            || reconnected
            || was_paused && !paused;
        if reset || self.minute != timestamp / 60 {
            status.times = times(s, now);
        }
        if reconnected {
            let current: HashSet<_> = engine.levels().into_keys().collect();
            let resumed = engine.resume_pending.swap(false, Ordering::AcqRel);
            if settings.restore
                && !engine.demo
                && (resumed || !current.is_subset(&self.connected))
                && engine.manual.load(Ordering::Acquire) == self.manual
                && engine
                    .manual_at
                    .lock()
                    .is_none_or(|t| t.elapsed() > Duration::from_secs(2))
            {
                let previous = restore_targets(&self.connected, &current, read_saved(), resumed);
                if !previous.is_empty() {
                    apply(engine, &previous);
                }
            }
            self.connected = current;
        }
        self.generation = snapshot.generation;
        let seq = engine.manual.load(Ordering::Acquire);
        let manual = seq != self.manual;
        self.manual = seq;
        if manual {
            self.before_idle.take();
            if s.enabled && !paused {
                status.manual_until = timestamp - i64::from(now.second())
                    + 60 * i64::from(minutes_to_next(&status.times, minute));
            }
        }
        if !s.enabled || status.manual_until <= timestamp {
            status.manual_until = 0;
        }

        let idle = !paused
            && settings.idle.enabled
            && !manual
            && idle_seconds() >= u32::from(settings.idle.minutes) * 60;
        if idle && self.before_idle.is_none() {
            let old = engine.levels();
            let dim = old
                .iter()
                .map(|(id, &v)| (id.clone(), v.min(settings.idle.level)))
                .collect();
            self.before_idle = Some(old);
            apply(engine, &dim);
        } else if !idle {
            if let Some(levels) = self.before_idle.take() {
                apply(engine, &levels);
                reset = true;
            }
            if paused {
                self.active.clear();
                if let Some(levels) = self.before_profile.take() {
                    apply(engine, &levels);
                }
            } else {
                reset |= self.profile(engine, &settings, reset);
                if s.enabled
                    && status.manual_until == 0
                    && self.active.is_empty()
                    && !manual
                    && (reset || self.minute != timestamp / 60)
                {
                    let mut levels = engine.levels();
                    for (id, value) in &mut levels {
                        *value = scheduled(s, &status.times, minute, id);
                    }
                    apply(engine, &levels);
                }
            }
        }
        self.minute = timestamp / 60;
        status.profile = self.active.clone();
        status.idle = self.before_idle.is_some();
        // Keep a pause action that raced with I/O in this tick.
        if !engine.automation_reset.load(Ordering::Acquire) {
            engine.set_status(status.clone());
        }
        let mut wait = if paused {
            Duration::from_secs((status.paused_until - timestamp).max(1) as u64)
        } else if settings.idle.enabled || !settings.profiles.is_empty() {
            Duration::from_secs(1)
        } else if s.enabled {
            Duration::from_secs(60 - u64::from(now.second()))
        } else {
            Duration::from_secs(3600)
        };
        if settings.restore && !engine.demo {
            *engine.remember_override.lock() = self
                .before_profile
                .clone()
                .or_else(|| self.before_idle.clone());
            let recent = engine
                .manual_at
                .lock()
                .is_some_and(|t| t.elapsed() < Duration::from_secs(2));
            if recent || !engine.wait_ready(Duration::ZERO) {
                wait = wait.min(Duration::from_secs(2));
            } else {
                self.persist(engine);
            }
        } else {
            self.saved = None;
            engine.remember_override.lock().take();
        }
        wait
    }
}

pub fn start(engine: &Arc<Engine>) {
    let weak = Arc::downgrade(engine);
    let wake = engine.wake.clone();
    thread::spawn(move || {
        let mut runner = Runner::default();
        while let Some(engine) = weak.upgrade() {
            let wait = runner.tick(&engine);
            drop(engine);
            wake.wait(wait);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scanning_only_restores_reconnected_displays_unless_resuming() {
        let known = HashSet::from(["A".into(), "C".into()]);
        let now = HashSet::from(["A".into(), "B".into()]);
        let saved = Levels::from([("A".into(), 13), ("B".into(), 87), ("C".into(), 33)]);
        assert!(restore_targets(&known, &known, saved.clone(), false).is_empty());
        assert_eq!(
            restore_targets(&known, &now, saved.clone(), false),
            Levels::from([("B".into(), 87)])
        );
        assert_eq!(
            restore_targets(&known, &now, saved, true),
            Levels::from([("A".into(), 13), ("B".into(), 87)])
        );
    }
    #[test]
    fn schedule_wraps_at_midnight_and_respects_per_display_levels() {
        let mut s = Schedule::default();
        s.points.truncate(2);
        s.points[0].level = 20;
        s.points[1].level = 60;
        s.points[1].values.insert("extra".into(), 80);
        let times = [1320, 120];
        assert_eq!(scheduled(&s, &times, 0, "normal"), 40);
        assert_eq!(scheduled(&s, &times, 0, "extra"), 50);
        assert_eq!(scheduled(&s, &times, 120, "extra"), 80);
        s.smooth = false;
        assert_eq!(scheduled(&s, &times, 119, "extra"), 20);
        assert_eq!(minutes_to_next(&times, 1320), 240);
        assert_eq!(minutes_to_next(&times, 1439), 121);
    }

    #[test]
    fn sun_times_and_polar_fallback() {
        let (am, pm) = solar(171, 365.0, 31.23, 121.47, 480.0).unwrap();
        assert!((280..305).contains(&am));
        assert!((1130..1160).contains(&pm));
        assert!(solar(171, 365.0, 89.0, 1.0, 0.0).is_none());
    }

    #[test]
    fn solar_schedule_uses_calendar_ordinals_and_zone_minutes_on_leap_day() {
        use time::{Date, Month, UtcOffset};
        let date = Date::from_calendar_date(2024, Month::February, 29)
            .unwrap()
            .with_hms(12, 0, 0)
            .unwrap();
        let local = date.assume_offset(UtcOffset::from_hms(8, 0, 0).unwrap());
        let mut schedule = Schedule::default();
        schedule.points[0].anchor = "sunrise".into();
        schedule.points[0].offset = -15;
        schedule.points[1].anchor = "sunset".into();
        schedule.points[1].offset = 30;
        let (rise, set) = solar(59, 366., schedule.latitude, schedule.longitude, 480.).unwrap();
        let values = times(&schedule, local);
        assert_eq!(values[..2], [(rise - 15) as u16, (set + 30) as u16]);
        let shifted = times(
            &schedule,
            date.assume_offset(UtcOffset::from_hms(5, 45, 0).unwrap()),
        );
        assert_eq!(values[0] - shifted[0], 135);
        assert_eq!(values[1] - shifted[1], 135);
        assert_eq!(values[2..], shifted[2..]);
    }

    #[test]
    fn solar_offsets_wrap_at_midnight_and_polar_nights_use_fixed_time() {
        use time::{Date, Month};
        let now = Date::from_calendar_date(2026, Month::December, 21)
            .unwrap()
            .midnight()
            .assume_utc();
        let mut s = Schedule {
            latitude: 0.,
            longitude: 90.,
            ..Default::default()
        };
        s.points[0].anchor = "sunrise".into();
        s.points[0].offset = -30;
        let rise = times(&s, now)[0];
        assert!((1370..1440).contains(&rise));
        s.latitude = 89.;
        assert_eq!(times(&s, now)[0], s.points[0].minute);
    }

    #[test]
    fn resume_restores_the_schedule_and_allows_an_immediate_new_adjustment() {
        let mut s = Settings::default();
        s.schedule.enabled = true;
        for p in &mut s.schedule.points {
            p.level = 57;
        }
        let engine = Engine::new(s, true, |_| {});
        engine.rescan();
        assert!(engine.wait_ready(Duration::from_secs(1)));
        let mut runner = Runner::default();
        runner.tick(&engine);
        assert_eq!(engine.levels()["demo-1"], 57);
        engine.preset("night", true).unwrap();
        runner.tick(&engine);
        assert_ne!(engine.status.lock().manual_until, 0);
        engine.pause(0);
        runner.tick(&engine);
        assert_eq!(engine.status.lock().manual_until, 0);
        assert_eq!(engine.levels()["demo-1"], 57);
        engine.preset("read", true).unwrap();
        runner.tick(&engine);
        assert_eq!(engine.levels()["demo-1"], 50);
        assert_ne!(engine.status.lock().manual_until, 0);
    }

    #[test]
    fn manual_adjustment_holds_until_a_new_point() {
        let engine = Engine::new(Settings::default(), true, |_| {});
        engine.rescan();
        assert!(engine.wait_ready(Duration::from_secs(1)));
        let mut s = Settings::default();
        s.schedule.enabled = true;
        engine.configure(s);
        let mut runner = Runner::default();
        runner.tick(&engine);
        engine.preset("night", true).unwrap();
        runner.tick(&engine);
        assert!(engine.status.lock().manual_until > OffsetDateTime::now_utc().unix_timestamp());
        assert_eq!(engine.levels()["demo-1"], 15);
    }
}
