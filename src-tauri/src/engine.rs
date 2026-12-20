use crate::{
    config::{Levels, Monitor, Settings},
    hardware::{self, Detected, Info, LIGHT, Reading, SDR},
    worker::{Completed, Job, Worker},
};
use parking_lot::{Condvar, Mutex, RwLock};
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashSet},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub submitted: u64,
    pub merged: u64,
    pub writes: u64,
    pub retries: u64,
    pub failures: u64,
    pub last_ms: f64,
    pub interval_ms: u64,
    pub checks: u64,
    pub mismatches: u64,
    pub read_errors: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    #[serde(flatten)]
    pub info: Info,
    pub brightness: Option<u8>,
    pub values: BTreeMap<u16, Reading>,
    pub pending: BTreeMap<u16, u64>,
    pub errors: BTreeMap<u16, String>,
    pub stats: Stats,
    pub requested_raw: Option<u32>,
    pub observed_raw: Option<u32>,
    pub verification: &'static str,
    pub interrupted: bool,
}

struct Device {
    view: View,
    writer: Worker,
    calibration: Monitor,
    last_write: Option<Instant>,
    last_read: Option<Instant>,
    goal: Option<u32>,
    checking: Option<u64>,
    retired: bool,
}

impl Device {
    fn disconnect(&mut self) {
        self.retired = true;
        self.writer.stop();
        self.checking = None;
        self.goal = None;
        self.view.interrupted = true;
        self.view.brightness = None;
        self.view.values.clear();
        self.view.errors.clear();
        self.view.verification = "reading";
        self.view.info.ddc = false;
    }

    fn submit(&mut self, feature: u16, raw: Option<u32>, seq: u64) {
        let v = &mut self.view;
        v.pending.insert(feature, seq);
        v.errors.remove(&feature);
        if feature == LIGHT {
            self.goal = raw;
            self.checking = None;
            v.requested_raw = raw;
            v.verification = if raw.is_some() { "pending" } else { "reading" };
        }
        if raw.is_some() {
            v.stats.submitted += 1;
            self.last_write = Some(Instant::now());
        }
        if self.writer.submit(Job { feature, raw, seq }) && raw.is_some() {
            v.stats.merged += 1;
        }
    }

    fn reconcile(&mut self) {
        let v = &mut self.view;
        if let Some(actual) = v.values.get(&LIGHT) {
            v.brightness = Some(self.calibration.inverse(actual.percent()));
        }
    }

    fn set(&mut self, level: u8, seq: u64) -> bool {
        let Some(range) = self.view.values.get(&LIGHT).copied() else {
            return false;
        };
        // The inverse curve clamps out-of-range hardware levels to 0/100.
        // Compare the actual mapped raw value even for the same UI position.
        self.view.brightness = Some(level);
        let next = range.scale(self.calibration.map(level));
        if self.goal == Some(next)
            || (range.value == next
                && !self.view.pending.contains_key(&LIGHT)
                && !self.view.errors.contains_key(&LIGHT))
        {
            // Different slider positions can map to the same hardware step.
            return false;
        }
        self.submit(LIGHT, Some(next), seq);
        true
    }

    fn finish(&mut self, msg: Completed) -> bool {
        let v = &mut self.view;
        let job = msg.job;
        if msg.verification {
            if self.checking != Some(job.seq) {
                return false;
            }
            self.checking = None;
            v.stats.checks += 1;
            if let Ok(Some(actual)) = msg.result
                && actual.min < actual.max
                && (actual.min..=actual.max).contains(&actual.value)
            {
                self.last_read = Some(Instant::now());
                v.observed_raw = Some(actual.value);
                v.values.insert(LIGHT, actual);
                if Some(actual.value) == v.requested_raw {
                    v.verification = "verified";
                } else {
                    v.stats.mismatches += 1;
                    v.verification = "mismatch";
                    self.reconcile();
                }
            } else {
                v.stats.read_errors += 1;
                v.verification = "unreadable";
            }
            return true;
        }
        let latest = v.pending.get(&job.feature) == Some(&job.seq);
        if job.raw.is_some() {
            v.stats.writes += 1;
            if job.feature == LIGHT {
                v.stats.interval_ms = msg.interval_ms;
            }
            v.stats.last_ms = (msg.elapsed.as_secs_f64() * 10000.0).round() / 10.0;
            v.stats.retries += u64::from(msg.retried);
            v.stats.failures += u64::from(msg.result.is_err());
        }
        if !latest && job.raw.is_none() {
            return false;
        }
        // Even an old successful write changes the last known physical value.
        // Only the newest response can change the displayed target or error.
        match msg.result {
            Ok(read) => {
                if let Some(reading) = read {
                    v.values.insert(job.feature, reading);
                } else if let Some(value) = job.raw {
                    v.values
                        .entry(job.feature)
                        .and_modify(|r| r.value = value)
                        .or_insert(Reading {
                            value,
                            min: 0,
                            max: 0,
                        });
                }
                if latest {
                    v.errors.remove(&job.feature);
                }
            }
            Err(e) if latest => {
                v.errors.insert(job.feature, e);
            }
            Err(_) => {}
        }
        if !latest {
            return false;
        }
        v.pending.remove(&job.feature);
        if job.feature == LIGHT {
            self.goal = None;
            if v.errors.contains_key(&LIGHT) {
                v.verification = "failed";
            } else if job.raw.is_none() {
                self.last_read = Some(Instant::now());
                v.observed_raw = v.values.get(&LIGHT).map(|r| r.value);
                v.verification = "read";
            } else if self.calibration.verify_writes {
                self.checking = Some(job.seq);
                v.verification = "checking";
                self.writer.verify_later(self.checking);
            } else {
                v.verification = "sent";
            }
        }
        if job.feature == LIGHT && (job.raw.is_none() || v.errors.contains_key(&LIGHT)) {
            self.reconcile();
        }
        true
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub devices: Vec<View>,
    pub scanning: bool,
    pub generation: u64,
    pub revision: u64,
}

impl Snapshot {
    /// Number duplicate names in discovery order, before filtering/sorting.
    /// Reordering or hiding a twin must not relabel another physical screen.
    pub fn display_name(&self, s: &Settings, view: &View) -> String {
        fn name<'a>(s: &'a Settings, view: &'a View) -> &'a str {
            s.monitors
                .get(&view.info.id)
                .filter(|m| !m.name.is_empty())
                .map_or(&view.info.name, |m| &m.name)
        }
        let label = name(s, view);
        let mut count = 0;
        let mut index = 1;
        for d in &self.devices {
            if name(s, d) == label {
                count += 1;
                if d.info.id == view.info.id {
                    index = count;
                }
            }
        }
        if count > 1 {
            format!("{index} · {label}")
        } else {
            label.to_owned()
        }
    }
}

#[derive(Clone, Default, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoStatus {
    pub paused_until: i64,
    pub manual_until: i64,
    pub idle: bool,
    pub profile: String,
    pub times: Vec<u16>,
}

pub enum Notice {
    Devices(Snapshot),
    Settings(Box<Settings>),
    Automation(AutoStatus),
    Error(String),
}

#[derive(Default)]
struct Fleet {
    devices: Vec<Device>,
    ratio: Option<Ratio>,
    generation: u64,
    revision: u64,
    writes: u64,
    scanning: bool,
    again: bool,
}

// Re-use the original fractions across keyboard and wheel steps. Repeatedly
// scaling rounded percentages would lose the ratio, especially near zero.
struct Ratio {
    source: String,
    base: Levels,
    last: Levels,
}

impl Fleet {
    fn levels(&self) -> Levels {
        self.devices
            .iter()
            .filter(|d| !d.calibration.hidden)
            .filter_map(|d| d.view.brightness.map(|b| (d.view.info.id.clone(), b)))
            .collect()
    }
}

// Each scan owns one bounded recovery budget, including any restarts caused
// by hotplug notifications. Do not retry genuinely unsupported new displays.
struct Recovery {
    started: Instant,
    attempts: usize,
}
impl Recovery {
    fn new() -> Self {
        Self {
            started: Instant::now(),
            attempts: 0,
        }
    }
    fn plan(
        &mut self,
        fleet: &mut Fleet,
        detected: &[Detected],
    ) -> Option<(Duration, HashSet<String>)> {
        let delay = Duration::from_millis(*[450, 1000, 2000, 4000].get(self.attempts)?);
        if self.started.elapsed() + delay > Duration::from_secs(11) {
            return None;
        }
        let mut ids = HashSet::new();
        for d in &mut fleet.devices {
            if !d.view.pending.is_empty() || (d.view.brightness.is_none() && !d.retired) {
                continue;
            }
            let match_now = detected.iter().find(|s| s.info.id == d.view.info.id);
            let retry = match match_now {
                Some(screen) => screen.brightness.is_none() && screen.info.identity != "mirrored",
                // The target can disappear from the topology during a mode
                // switch. Never hold a normal unplug unless already recovering.
                None => d.retired,
            };
            if retry {
                if !d.retired {
                    d.disconnect();
                }
                if let Some(next) = match_now
                    && !next.info.timed_out
                {
                    d.view.info.hdr = next.info.hdr;
                }
                ids.insert(d.view.info.id.clone());
            }
        }
        if ids.is_empty() {
            return None;
        }
        self.attempts += 1;
        fleet.revision += 1;
        Some((delay, ids))
    }
}

pub struct Engine {
    fleet: Mutex<Fleet>,
    settled: Condvar,
    settings: RwLock<Arc<Settings>>,
    pub status: Mutex<AutoStatus>,
    pub demo: bool,
    next: AtomicU64,
    pub manual: AtomicU64,
    pub manual_at: Mutex<Option<Instant>>,
    pub automation_reset: AtomicBool,
    pub resume_pending: AtomicBool,
    pub remember_override: Mutex<Option<Levels>>,
    pub remember_lock: Mutex<()>,
    pub wake: Arc<Signal>,
    emit: Box<dyn Fn(Notice) + Send + Sync>,
}

#[derive(Default)]
pub struct Signal(Mutex<bool>, Condvar);

impl Signal {
    pub fn notify(&self) {
        *self.0.lock() = true;
        self.1.notify_one();
    }

    pub fn wait(&self, duration: Duration) {
        let mut flag = self.0.lock();
        if !*flag {
            self.1.wait_for(&mut flag, duration);
        }
        *flag = false;
    }
}

impl Engine {
    pub fn new(
        settings: Settings,
        demo: bool,
        emit: impl Fn(Notice) + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            fleet: Mutex::default(),
            settled: Condvar::new(),
            settings: RwLock::new(Arc::new(settings)),
            status: Mutex::default(),
            demo,
            next: AtomicU64::new(1),
            manual: AtomicU64::new(0),
            automation_reset: AtomicBool::new(true),
            resume_pending: AtomicBool::new(false),
            remember_override: Mutex::default(),
            remember_lock: Mutex::default(),
            manual_at: Mutex::default(),
            wake: Arc::default(),
            emit: Box::new(emit),
        })
    }

    pub fn settings(&self) -> Arc<Settings> {
        self.settings.read().clone()
    }

    pub fn configure(self: &Arc<Self>, settings: Settings) {
        let old = self.settings();
        let codes = old.codes() != settings.codes();
        let reset = old.schedule != settings.schedule
            || old.profiles != settings.profiles
            || old.idle != settings.idle;
        *self.settings.write() = Arc::new(settings.clone());
        if old.linked != settings.linked || old.relative != settings.relative {
            self.fleet.lock().ratio = None;
        }
        if old.monitors != settings.monitors {
            let mut fleet = self.fleet.lock();
            let mut rebase = false;
            for device in &mut fleet.devices {
                let cal = settings.monitor(&device.view.info.id);
                let changed = cal.curve != device.calibration.curve;
                rebase |= changed || cal.hidden != device.calibration.hidden;
                if !cal.verify_writes && device.checking.take().is_some() {
                    device.writer.verify_later(None);
                    device.view.verification = "sent";
                }
                device.calibration = cal;
                if changed {
                    // Rebase an in-flight target on the new curve without
                    // submitting a second write or showing the pre-drag value.
                    if let (Some(goal), Some(range)) = (device.goal, device.view.values.get(&LIGHT))
                    {
                        device.view.brightness = Some(
                            device.calibration.inverse(
                                Reading {
                                    value: goal,
                                    ..*range
                                }
                                .percent(),
                            ),
                        );
                    } else {
                        device.reconcile();
                    }
                }
            }
            if rebase {
                fleet.ratio = None;
            }
            fleet.revision += 1;
        }
        (self.emit)(Notice::Settings(Box::new(settings)));
        self.broadcast();
        if codes {
            self.rescan();
        }
        if reset {
            self.automation_reset.store(true, Ordering::Release);
        }
        self.wake.notify();
    }

    pub fn set_status(&self, status: AutoStatus) {
        let mut current = self.status.lock();
        if *current != status {
            *current = status.clone();
            drop(current);
            (self.emit)(Notice::Automation(status));
        }
    }

    pub fn pause(&self, minutes: u16) {
        // The first adjustment after an explicit resume starts a new gesture.
        // Do not let the old drag's 140 ms debounce swallow it.
        self.manual_at.lock().take();
        let mut status = self.status.lock();
        status.paused_until = if minutes == 0 {
            0
        } else {
            time::OffsetDateTime::now_utc().unix_timestamp() + i64::from(minutes) * 60
        };
        status.manual_until = 0;
        let copy = status.clone();
        drop(status);
        (self.emit)(Notice::Automation(copy));
        self.automation_reset.store(true, Ordering::Release);
        self.wake.notify();
    }

    pub fn error(&self, message: String) {
        (self.emit)(Notice::Error(message));
    }

    pub fn snapshot(&self) -> Snapshot {
        let fleet = self.fleet.lock();
        Snapshot {
            devices: fleet.devices.iter().map(|d| d.view.clone()).collect(),
            scanning: fleet.scanning,
            generation: fleet.generation,
            revision: fleet.revision,
        }
    }

    pub fn broadcast(&self) {
        (self.emit)(Notice::Devices(self.snapshot()));
    }

    fn complete(&self, generation: u64, id: &str, msg: Completed) {
        let mut fleet = self.fleet.lock();
        if generation != fleet.generation {
            return;
        }
        let Some(device) = fleet.devices.iter_mut().find(|d| d.view.info.id == id) else {
            return;
        };
        if !device.retired && device.finish(msg) {
            fleet.revision += 1;
            self.settled.notify_all();
            drop(fleet);
            self.broadcast();
        }
    }

    fn prepare(self: &Arc<Self>, fleet: &Fleet, screen: Detected) -> Device {
        let id = screen.info.id.clone();
        let weak = Arc::downgrade(self);
        let generation = fleet.generation;
        let calibration = self.settings().monitor(&id);
        let previous = fleet.devices.iter().find(|d| d.view.info.id == id);
        let stats = previous.map(|d| d.view.stats.clone()).unwrap_or_default();
        let writer = Worker::start(screen.driver, move |msg| {
            if let Some(engine) = weak.upgrade() {
                engine.complete(generation, &id, msg);
            }
        });
        let mut values = BTreeMap::new();
        if let Some(light) = screen.brightness {
            values.insert(LIGHT, light);
        }
        if let Some(sdr) = screen.sdr {
            values.insert(SDR, sdr);
        }
        let view = View {
            interrupted: screen.brightness.is_none()
                && previous.is_some_and(|d| d.view.interrupted || d.view.brightness.is_some()),
            info: screen.info,
            brightness: screen.brightness.map(|r| calibration.inverse(r.percent())),
            values,
            pending: BTreeMap::new(),
            errors: BTreeMap::new(),
            stats,
            requested_raw: None,
            observed_raw: screen.brightness.map(|r| r.value),
            verification: "read",
        };
        Device {
            view,
            calibration,
            writer,
            last_write: None,
            last_read: Some(Instant::now()),
            goal: None,
            checking: None,
            retired: false,
        }
    }

    fn install(self: &Arc<Self>, fleet: &mut Fleet, screens: Vec<Detected>) {
        fleet.ratio = None;
        fleet.generation += 1;
        fleet.revision += 1;
        fleet.devices = screens
            .into_iter()
            .map(|screen| self.prepare(fleet, screen))
            .collect();
        fleet.scanning = false;
        self.settled.notify_all();
    }

    // Only the initial scan has no usable previous generation. Publish each
    // ready display right away and never replace a finished writer later in
    // this pass, so early input cannot be lost while another device probes.
    fn publish_first(self: &Arc<Self>, screen: Detected) {
        let mut f = self.fleet.lock();
        if f.again {
            return;
        }
        let device = self.prepare(&f, screen);
        f.devices.push(device);
        f.devices
            .sort_by(|a, b| a.view.info.position().cmp(&b.view.info.position()));
        f.revision += 1;
        drop(f);
        self.broadcast();
    }

    /// Reserve the scan before touching Windows. WM_DISPLAYCHANGE and the
    /// explicit rescan must not probe while the link is still switching.
    pub fn begin_hdr(&self, id: &str, generation: u64, enabled: bool) -> Result<Info, String> {
        let mut f = self.fleet.lock();
        if f.scanning || f.generation != generation {
            return Err("device.changed".into());
        }
        let d = f
            .devices
            .iter_mut()
            .find(|d| d.view.info.id == id)
            .ok_or("device.none")?;
        let info = d.view.info.clone();
        if !info.hdr_switchable || info.hdr_limited {
            return Err("hdr.blocked".into());
        }
        if !d.view.pending.is_empty() || info.hdr == enabled {
            return Err("device.changed".into());
        }
        d.disconnect();
        f.scanning = true;
        f.revision += 1;
        drop(f);
        self.broadcast();
        Ok(info)
    }

    pub fn finish_hdr(self: &Arc<Self>) {
        self.scan_in_background(true)
    }

    /// A scan never replaces the writer while there is pending user input.
    /// If the observed hardware changed under a scan, discard the stale read.
    pub fn rescan(self: &Arc<Self>) {
        {
            let mut fleet = self.fleet.lock();
            if fleet.scanning {
                fleet.again = true;
                return;
            }
            fleet.scanning = true;
            fleet.revision += 1;
        }
        self.broadcast();
        self.scan_in_background(false);
    }

    fn scan_in_background(self: &Arc<Self>, after_hdr: bool) {
        let core = self.clone();
        thread::spawn(move || {
            // Color state confirmation can precede monitor control readiness.
            if after_hdr {
                thread::sleep(Duration::from_millis(650));
            }
            let mut recovery = Recovery::new();
            'scan: loop {
                let (writes, initial) = {
                    let mut f = core.fleet.lock();
                    let deadline = Instant::now() + Duration::from_secs(4);
                    while f.devices.iter().any(|d| !d.view.pending.is_empty()) {
                        if core.settled.wait_until(&mut f, deadline).timed_out() {
                            break;
                        }
                    }
                    f.again = false;
                    let cold = f.generation == 0 && !core.demo;
                    if cold {
                        f.generation = 1;
                    }
                    (f.writes, cold)
                };
                if initial {
                    hardware::discover(&core.settings().codes(), true, None, |d| {
                        core.publish_first(d)
                    });
                    let mut f = core.fleet.lock();
                    if f.again {
                        continue;
                    }
                    f.scanning = false;
                    f.revision += 1;
                    core.settled.notify_all();
                    drop(f);
                    core.broadcast();
                    core.wake.notify();
                    break;
                }
                let mut detected = if core.demo {
                    hardware::demo()
                } else {
                    hardware::scan(&core.settings().codes(), true)
                };
                loop {
                    let mut f = core.fleet.lock();
                    if f.writes != writes || f.again {
                        drop(f);
                        thread::sleep(Duration::from_millis(200));
                        continue 'scan;
                    }
                    let retry = if core.demo {
                        None
                    } else {
                        recovery.plan(&mut f, &detected)
                    };
                    let Some((delay, ids)) = retry else {
                        detected.sort_by(|a, b| a.info.position().cmp(&b.info.position()));
                        core.install(&mut f, detected);
                        drop(f);
                        core.broadcast();
                        core.wake.notify();
                        break 'scan;
                    };
                    drop(f);
                    // Discard failed handles before the wait. Healthy screens
                    // are left alone unless there was new input or a hotplug.
                    detected.retain(|d| !ids.contains(&d.info.id));
                    core.broadcast();
                    thread::sleep(delay);
                    {
                        let f = core.fleet.lock();
                        if f.writes != writes || f.again {
                            continue 'scan;
                        }
                    }
                    hardware::discover(&core.settings().codes(), false, Some(&ids), |d| {
                        detected.push(d)
                    });
                }
            }
        });
    }

    /// CLI requests only need a stable device list. Waiting for unrelated I/O
    /// here would make a fast series of --Offset calls queue behind the bus.
    pub fn wait_discovered(&self, timeout: Duration) -> bool {
        self.wait_for_fleet(timeout, false)
    }

    pub fn wait_ready(&self, timeout: Duration) -> bool {
        self.wait_for_fleet(timeout, true)
    }

    fn wait_for_fleet(&self, timeout: Duration, drain: bool) -> bool {
        let mut f = self.fleet.lock();
        let deadline = Instant::now() + timeout;
        while f.generation == 0
            || f.scanning
            || drain && f.devices.iter().any(|d| !d.view.pending.is_empty())
        {
            if self.settled.wait_until(&mut f, deadline).timed_out() {
                return false;
            }
        }
        true
    }

    pub fn refresh(self: &Arc<Self>) {
        let mut f = self.fleet.lock();
        if f.scanning {
            return;
        }
        // Open/focus is a chance to recover a previously working device
        // even if it came back after our finite retry window. No idle timers.
        if !self.demo
            && f.devices.iter().any(|d| {
                d.view.interrupted
                    && d.last_read
                        .is_some_and(|t| t.elapsed() >= Duration::from_secs(12))
            })
        {
            drop(f);
            self.rescan();
            return;
        }
        for d in &mut f.devices {
            if d.view.brightness.is_some()
                && d.view.pending.is_empty()
                && d.checking.is_none()
                && d.last_read
                    .is_none_or(|t| t.elapsed() >= Duration::from_secs(2))
                && d.last_write
                    .is_none_or(|t| t.elapsed() >= Duration::from_secs(2))
            {
                d.submit(LIGHT, None, self.next.fetch_add(1, Ordering::Relaxed));
            }
        }
    }

    pub fn levels(&self) -> Levels {
        self.fleet.lock().levels()
    }

    pub fn match_brightness(&self, source: &str, generation: u64) -> Result<(), String> {
        let mut levels = {
            let mut f = self.fleet.lock();
            if generation != f.generation {
                return Err("device.changed".into());
            }
            f.ratio = None;
            f.levels()
        };
        let level = levels.remove(source).ok_or("device.none")?;
        levels.retain(|_, v| *v != level);
        if levels.is_empty() {
            return Ok(());
        }
        for v in levels.values_mut() {
            *v = level;
        }
        self.apply_for(&levels, true, Some(generation))?;
        self.broadcast();
        Ok(())
    }

    pub fn slider_levels(&self, id: &str, value: u8, start: Option<&Levels>) -> Levels {
        let s = self.settings();
        if !s.linked {
            return Levels::from([(id.to_string(), value)]);
        }
        let mut f = self.fleet.lock();
        let mut levels = f.levels();
        if !levels.contains_key(id) {
            return Levels::new();
        }
        if let Some(from) = start {
            levels.retain(|key, _| from.contains_key(key));
            if !levels.contains_key(id) {
                return Levels::new();
            }
        }
        let reuse = !s.relative
            && f.ratio
                .as_ref()
                .is_some_and(|r| r.source == id && r.last == levels);
        if !s.relative && !reuse {
            f.ratio = Some(Ratio {
                source: id.to_owned(),
                base: start.unwrap_or(&levels).clone(),
                last: Levels::new(),
            });
        }
        let base = if s.relative {
            start
        } else {
            f.ratio.as_ref().map(|r| &r.base)
        };
        let source = base.unwrap_or(&levels)[id];
        let offset = i16::from(value) - i16::from(source);
        for (key, current) in &mut levels {
            let initial = *base.and_then(|b| b.get(key)).unwrap_or(current);
            *current = if key == id {
                value
            } else if s.relative || source == 0 {
                // A zero source has no defined ratio. Move by the same
                // number of points until a new nonzero baseline is available.
                (i16::from(initial) + offset).clamp(0, 100) as u8
            } else {
                let denominator = u16::from(source);
                ((u16::from(initial) * u16::from(value) + denominator / 2) / denominator).min(100)
                    as u8
            };
        }
        if let Some(ratio) = &mut f.ratio {
            ratio.last.clone_from(&levels);
        }
        levels
    }

    pub fn next_preset(&self) -> Result<(), String> {
        let levels = self.levels();
        let settings = self.settings();
        if settings.presets.is_empty() {
            return Err("preset.missing".into());
        }
        let next = settings
            .presets
            .iter()
            .position(|p| {
                levels
                    .iter()
                    .all(|(id, v)| p.values.get(id).unwrap_or(&p.level) == v)
            })
            .map_or(0, |i| (i + 1) % settings.presets.len());
        self.preset(&settings.presets[next].id, true)
    }

    fn touch(&self) {
        let s = self.settings();
        if !s.restore && !s.schedule.enabled && !s.idle.enabled && s.profiles.is_empty() {
            return;
        }
        let last = self.manual_at.lock().replace(Instant::now());
        if last.is_none_or(|t| t.elapsed() > Duration::from_millis(140)) {
            self.manual.fetch_add(1, Ordering::Release);
            self.wake.notify();
        }
    }

    pub fn apply(&self, levels: &Levels, manual: bool) -> Result<(), String> {
        self.apply_for(levels, manual, None)
    }

    pub fn apply_for(
        &self,
        levels: &Levels,
        manual: bool,
        generation: Option<u64>,
    ) -> Result<(), String> {
        if levels.is_empty() {
            return Err("device.none".into());
        }
        if levels.values().any(|v| *v > 100) {
            return Err("value.range".into());
        }
        self.update_levels(generation, manual, |id, _| levels.get(id).copied())
    }

    // Compute relative changes against the latest goal under the same lock
    // as submission, including concurrent hotkey, wheel and CLI requests.
    pub fn offset(&self, ids: &[String], by: i16, generation: u64) -> Result<(), String> {
        self.update_levels(Some(generation), true, |id, value| {
            ids.iter()
                .any(|item| item == id)
                .then(|| i16::from(value).saturating_add(by).clamp(0, 100) as u8)
        })
    }

    fn update_levels(
        &self,
        generation: Option<u64>,
        manual: bool,
        target: impl Fn(&str, u8) -> Option<u8>,
    ) -> Result<(), String> {
        let mut f = self.fleet.lock();
        if generation.is_some_and(|g| g != f.generation) {
            return Err("device.changed".into());
        }
        let mut found = false;
        let mut writes = 0;
        for d in &mut f.devices {
            let Some(level) = d
                .view
                .brightness
                .and_then(|value| target(&d.view.info.id, value))
            else {
                continue;
            };
            found = true;
            if d.set(level, self.next.fetch_add(1, Ordering::Relaxed)) {
                writes += 1;
            }
        }
        if !found {
            return Err("device.none".into());
        }
        f.writes += writes;
        f.revision += 1;
        drop(f);
        if manual {
            self.touch();
        }
        Ok(())
    }

    pub fn preset(&self, id: &str, manual: bool) -> Result<(), String> {
        let settings = self.settings();
        let preset = settings
            .presets
            .iter()
            .find(|p| p.id == id)
            .ok_or("preset.missing")?;
        let mut levels = self.levels();
        for (key, v) in &mut levels {
            *v = *preset.values.get(key).unwrap_or(&preset.level);
        }
        self.apply(&levels, manual)?;
        self.broadcast();
        Ok(())
    }

    pub fn control_for(
        &self,
        id: &str,
        feature: u16,
        raw: Option<u32>,
        generation: u64,
    ) -> Result<(), String> {
        if feature > SDR || raw.is_some_and(|n| n > 65535) {
            return Err("value.range".into());
        }
        let mut f = self.fleet.lock();
        if generation != f.generation {
            return Err("device.changed".into());
        }
        let d = f
            .devices
            .iter_mut()
            .find(|d| d.view.info.id == id)
            .ok_or("device.none")?;
        if d.retired {
            return Err("device.changed".into());
        }
        if feature < LIGHT && !d.view.info.ddc {
            return Err("device.ddc".into());
        }
        if feature == SDR && !d.view.values.contains_key(&SDR) {
            return Err("device.sdr".into());
        }
        let key = if feature == u16::from(d.view.info.code) && d.view.info.kind == "ddc" {
            LIGHT
        } else {
            feature
        };
        if raw.is_none() && d.view.pending.contains_key(&key) {
            return Ok(());
        }
        if key == LIGHT
            && let Some(value) = raw
        {
            let range = d.view.values.get(&LIGHT).ok_or("device.none")?;
            if value < range.min || value > range.max {
                return Err("value.range".into());
            }
            d.view.brightness = Some(d.calibration.inverse(Reading { value, ..*range }.percent()));
        }
        d.submit(key, raw, self.next.fetch_add(1, Ordering::Relaxed));
        if raw.is_some() {
            f.writes += 1;
        }
        f.revision += 1;
        drop(f);
        if key == LIGHT && raw.is_some() {
            self.touch();
        }
        self.broadcast();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::Simulated;
    fn simulated() -> Arc<Engine> {
        let core = Engine::new(Settings::default(), true, |_| {});
        core.install(&mut core.fleet.lock(), hardware::demo());
        core
    }
    #[test]
    fn hdr_off_isolates_the_target_and_recovers_a_fresh_reading() {
        let core = simulated();
        let gen_before = core.snapshot().generation;
        {
            let mut fleet = core.fleet.lock();
            let info = &mut fleet.devices[0].view.info;
            info.hdr = true;
            info.hdr_switchable = true;
        }
        let old = core.begin_hdr("demo-1", gen_before, false).unwrap();
        assert!(old.hdr);
        assert!(core.begin_hdr("demo-1", gen_before, false).is_err());
        assert!(
            core.control_for("demo-1", LIGHT, Some(25), gen_before)
                .is_err()
        );
        assert!(
            core.apply(&Levels::from([("demo-1".into(), 25)]), true)
                .is_err()
        );
        core.apply(&Levels::from([("demo-2".into(), 31)]), true)
            .unwrap();
        assert_eq!(core.levels()["demo-2"], 31);
        let mut recovery = Recovery::new();
        let mut screens = hardware::demo();
        screens[1].brightness.as_mut().unwrap().value = 31;
        let primary = screens.remove(0);
        let mut f = core.fleet.lock();
        // First the target disappears, then it returns without a DDC reply.
        let expected = HashSet::from(["demo-1".to_string()]);
        assert_eq!(recovery.plan(&mut f, &screens).unwrap().1, expected);
        screens.insert(0, primary);
        let mut light = screens[0].brightness.take().unwrap();
        for _ in 0..2 {
            assert_eq!(recovery.plan(&mut f, &screens).unwrap().1, expected);
            assert!(f.devices[0].view.interrupted);
            assert!(!f.devices[0].view.info.hdr);
            assert_eq!(f.devices[0].view.brightness, None);
        }
        light.value = 56;
        screens[0].brightness = Some(light);
        assert!(recovery.plan(&mut f, &screens).is_none());
        core.install(&mut f, screens);
        drop(f);
        let snap = core.snapshot();
        assert!(!snap.scanning && !snap.devices[0].interrupted);
        assert_eq!(snap.devices[0].brightness, Some(56));
        assert_eq!(snap.devices[1].brightness, Some(31));
        assert!(
            core.control_for("demo-1", LIGHT, Some(20), gen_before)
                .is_err()
        );
    }
    #[test]
    fn failed_recovery_is_bounded_and_a_later_scan_can_restore_control() {
        let core = simulated();
        let mut f = core.fleet.lock();
        let mut failed = hardware::demo();
        failed[0].brightness = None;
        failed[0].info.brightness_error = Some("No DDC/CI handle".into());
        let mut recovery = Recovery::new();
        for _ in 0..4 {
            assert!(recovery.plan(&mut f, &failed).is_some());
        }
        assert!(recovery.plan(&mut f, &failed).is_none());
        core.install(&mut f, failed);
        assert!(f.devices[0].view.interrupted);
        assert_eq!(
            f.devices[0].view.info.brightness_error.as_deref(),
            Some("No DDC/CI handle")
        );
        core.install(&mut f, hardware::demo());
        assert!(!f.devices[0].view.interrupted);
        assert_eq!(f.devices[0].view.brightness, Some(72));
    }
    #[test]
    fn no_retries_for_new_unsupported_mirrored_or_unplugged_devices() {
        let core = simulated();
        let mut f = core.fleet.lock();
        let mut screens = hardware::demo();
        screens[0].brightness = None;
        screens[0].info.identity = "mirrored";
        let mut recovery = Recovery::new();
        assert!(recovery.plan(&mut f, &screens).is_none());
        assert!(recovery.plan(&mut f, &[]).is_none());
        screens[0].info.id = "new".into();
        screens[0].info.identity = "path";
        assert!(recovery.plan(&mut f, &screens).is_none());
        core.install(&mut f, screens);
        assert!(!f.devices[0].view.interrupted);
    }
    #[test]
    fn only_the_latest_settled_brightness_is_verified() {
        let core = simulated();
        let mut cfg = Settings::default();
        cfg.monitors
            .entry("demo-1".into())
            .or_default()
            .verify_writes = true;
        core.configure(cfg);
        for target in [16, 61] {
            core.apply(&Levels::from([("demo-1".into(), target)]), true)
                .unwrap();
            assert!(core.wait_ready(Duration::from_secs(2)));
            assert_eq!(core.snapshot().devices[0].verification, "checking");
        }
        let deadline = Instant::now() + Duration::from_secs(3);
        while core.snapshot().devices[0].verification == "checking" && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        let v = &core.snapshot().devices[0];
        assert_eq!(
            (
                v.observed_raw,
                v.requested_raw,
                v.stats.checks,
                v.verification
            ),
            (Some(61), Some(61), 1, "verified")
        );
    }

    #[test]
    fn stale_or_inaccurate_readback_never_overwrites_new_input() {
        let core = simulated();
        let mut f = core.fleet.lock();
        let d = &mut f.devices[0];
        d.checking = Some(3);
        d.view.requested_raw = Some(72);
        let reply = |seq| Completed {
            job: Job {
                feature: LIGHT,
                raw: None,
                seq,
            },
            result: Ok(Some(Reading {
                min: 0,
                max: 100,
                value: 15,
            })),
            elapsed: Duration::ZERO,
            retried: false,
            verification: true,
            interval_ms: 16,
        };
        assert!(!d.finish(reply(1)));
        assert_eq!(d.view.brightness, Some(72));
        assert!(d.finish(reply(3)));
        assert_eq!(d.view.brightness, Some(15));
        assert_eq!(d.view.verification, "mismatch");
        assert_eq!(d.view.stats.mismatches, 1);
    }

    #[test]
    fn duplicate_names_keep_their_number_when_a_twin_moves_or_hides() {
        let core = simulated();
        let mut cfg = Settings::default();
        for (key, order, hidden) in [("demo-1", 2, true), ("demo-2", 1, false)] {
            cfg.monitors.insert(
                key.into(),
                Monitor {
                    name: "Studio".into(),
                    order,
                    hidden,
                    ..Default::default()
                },
            );
        }
        let snap = core.snapshot();
        assert_eq!(snap.display_name(&cfg, &snap.devices[1]), "2 · Studio");
        assert_eq!(snap.display_name(&cfg, &snap.devices[0]), "1 · Studio");
    }

    #[test]
    fn command_dispatch_does_not_wait_for_a_slow_driver() {
        let core = simulated();
        core.preset("night", true).unwrap();
        assert!(core.wait_discovered(Duration::ZERO));
        assert!(!core.wait_ready(Duration::ZERO));
        assert!(core.wait_ready(Duration::from_secs(1)));
    }
    #[test]
    fn new_goals_survive_slow_io_and_different_ranges() {
        let core = simulated();
        let mut settings = Settings::default();
        settings.monitors.insert(
            "demo-2".into(),
            Monitor {
                curve: [10, 30, 40, 65, 90],
                ..Default::default()
            },
        );
        core.configure(settings);
        core.preset("read", true).unwrap();
        assert_eq!(core.levels()["demo-2"], 50);
        assert!(core.wait_ready(Duration::from_secs(2)));
        assert_eq!(core.snapshot().devices[1].values[&LIGHT].value, 40);
    }

    #[test]
    fn failed_write_reverts_optimistic_position() {
        let core = simulated();
        let mut screens = hardware::demo();
        screens[0].driver = Box::new(Simulated {
            values: Default::default(),
            delay: Duration::ZERO,
            fail: true,
        });
        core.install(&mut core.fleet.lock(), screens);
        core.preset("night", true).unwrap();
        assert!(core.wait_ready(Duration::from_secs(2)));
        let s = core.snapshot();
        assert_eq!(s.devices[0].brightness, Some(72));
        assert_eq!(s.devices[1].brightness, Some(15));
        assert!(s.devices[0].errors.contains_key(&LIGHT));
    }

    #[test]
    fn quantized_levels_do_not_send_duplicate_hardware_steps() {
        let core = simulated();
        let mut settings = Settings::default();
        settings.monitors.insert(
            "demo-1".into(),
            Monitor {
                curve: [50, 51, 52, 53, 54],
                ..Default::default()
            },
        );
        core.configure(settings);
        for v in 40..=60 {
            core.apply(&Levels::from([("demo-1".into(), v)]), true)
                .unwrap();
        }
        assert!(core.wait_ready(Duration::from_secs(2)));
        let d = &core.snapshot().devices[0];
        assert_eq!(d.brightness, Some(60));
        assert_eq!(d.values[&LIGHT].value, 52);
        assert_eq!(d.stats.writes, 1);
        assert_eq!(core.manual.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn returning_to_initial_value_cancels_an_inflight_move() {
        let core = simulated();
        core.apply(&Levels::from([("demo-1".into(), 0)]), true)
            .unwrap();
        core.apply(&Levels::from([("demo-1".into(), 72)]), true)
            .unwrap();
        assert!(core.wait_ready(Duration::from_secs(2)));
        let d = &core.snapshot().devices[0];
        assert_eq!(d.brightness, Some(72));
        assert_eq!(d.values[&LIGHT].value, 72);
    }

    #[test]
    fn refresh_is_rate_limited_after_a_scan() {
        let core = simulated();
        core.refresh();
        assert!(core.snapshot().devices.iter().all(|d| d.pending.is_empty()));
        for d in &mut core.fleet.lock().devices {
            d.last_read = None;
        }
        core.refresh();
        assert!(core.wait_ready(Duration::from_secs(2)));
        assert!(
            core.fleet
                .lock()
                .devices
                .iter()
                .all(|d| d.last_read.is_some())
        );
    }

    #[test]
    fn late_discovery_preserves_early_input() {
        let core = Engine::new(Settings::default(), true, |_| {});
        let mut devices = hardware::demo();
        core.fleet.lock().generation = 1;
        core.publish_first(devices.pop().unwrap());
        core.apply(&Levels::from([("demo-2".into(), 88)]), true)
            .unwrap();
        core.publish_first(devices.pop().unwrap());
        assert!(core.wait_ready(Duration::from_secs(1)));
        let snapshot = core.snapshot();
        assert_eq!(snapshot.devices[0].info.id, "demo-1");
        assert_eq!(snapshot.devices[1].values[&LIGHT].value, 88);
    }

    #[test]
    fn hidden_monitors_ignore_global_actions() {
        let core = simulated();
        let mut settings = Settings::default();
        settings.monitors.insert(
            "demo-1".into(),
            Monitor {
                hidden: true,
                ..Default::default()
            },
        );
        core.configure(settings);
        core.preset("night", true).unwrap();
        assert_eq!(core.snapshot().devices[0].brightness, Some(72));
        assert_eq!(core.snapshot().devices[1].brightness, Some(15));
    }

    #[test]
    fn old_session_cannot_control_a_reconnected_display_with_the_same_id() {
        let core = simulated();
        let old = core.snapshot().generation;
        core.install(&mut core.fleet.lock(), hardware::demo());
        assert!(
            core.apply_for(&Levels::from([("demo-1".into(), 2)]), true, Some(old))
                .is_err()
        );
        assert!(
            core.control_for("demo-1", hardware::INPUT, Some(17), old)
                .is_err()
        );
        assert!(core.offset(&["demo-1".into()], 20, old).is_err());
        assert_eq!(core.snapshot().devices[0].stats.submitted, 0);
    }

    #[test]
    fn concurrent_relative_commands_preserve_every_step() {
        let core = simulated();
        let generation = core.snapshot().generation;
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    for _ in 0..5 {
                        core.offset(&["demo-2".into()], 1, generation).unwrap();
                    }
                });
            }
        });
        assert_eq!(core.levels()["demo-2"], 88);
        assert!(core.wait_ready(Duration::from_secs(1)));
        assert_eq!(core.snapshot().devices[1].values[&LIGHT].value, 88);
    }

    #[test]
    fn linked_input_requires_a_live_source_and_excludes_newcomers() {
        let core = simulated();
        core.configure(Settings {
            linked: true,
            ..Default::default()
        });
        assert!(core.slider_levels("unplugged", 1, None).is_empty());
        let start = Levels::from([("demo-1".into(), 72)]);
        assert_eq!(
            core.slider_levels("demo-1", 5, Some(&start)),
            Levels::from([("demo-1".into(), 5)])
        );
        assert!(core.slider_levels("demo-2", 99, Some(&start)).is_empty());
    }
    #[test]
    fn explicit_endpoint_enforces_an_out_of_range_calibration() {
        let core = simulated();
        let mut cfg = Settings::default();
        cfg.monitors.insert(
            "demo-1".into(),
            Monitor {
                curve: [10, 20, 30, 40, 50],
                ..Default::default()
            },
        );
        core.configure(cfg);
        assert_eq!(core.levels()["demo-1"], 100);
        assert_eq!(core.snapshot().devices[0].stats.submitted, 0);
        core.apply(&Levels::from([("demo-1".into(), 100)]), true)
            .unwrap();
        assert!(core.wait_ready(Duration::from_secs(1)));
        assert_eq!(core.snapshot().devices[0].values[&LIGHT].value, 50);
    }
    #[test]
    fn changing_calibration_during_a_write_rebases_the_pending_level() {
        let core = simulated();
        core.apply(&Levels::from([("demo-1".into(), 40)]), true)
            .unwrap();
        let mut cfg = Settings::default();
        cfg.monitors.insert(
            "demo-1".into(),
            Monitor {
                curve: [0, 10, 20, 40, 80],
                ..Default::default()
            },
        );
        core.configure(cfg);
        assert_eq!(core.levels()["demo-1"], 75);
        assert!(core.wait_ready(Duration::from_secs(1)));
        assert_eq!(core.levels()["demo-1"], 75);
        assert_eq!(core.snapshot().devices[0].stats.submitted, 1);
    }
    #[test]
    fn relative_link_preserves_spread_after_overshooting() {
        let core = simulated();
        core.configure(Settings {
            linked: true,
            relative: true,
            ..Default::default()
        });
        let from = core.levels();
        let low = core.slider_levels("demo-1", 5, Some(&from));
        assert_eq!(low["demo-2"], 0);
        core.apply(&low, true).unwrap();
        assert_eq!(core.slider_levels("demo-1", 72, Some(&from)), from);
        assert_eq!(
            core.slider_levels("demo-2", 100, Some(&from))["demo-1"],
            100
        );
        core.configure(Settings {
            linked: true,
            relative: false,
            ..Default::default()
        });
        assert_eq!(core.slider_levels("demo-1", 72, Some(&from))["demo-2"], 48);
    }
    #[test]
    fn binding_scales_from_original_levels_and_avoids_rounding_drift() {
        let core = simulated();
        let initial = Levels::from([("demo-1".into(), 60), ("demo-2".into(), 40)]);
        core.apply(&initial, true).unwrap();
        core.configure(Settings {
            linked: true,
            ..Default::default()
        });
        assert_eq!(core.levels(), initial);
        for value in 61..=75 {
            let next = core.slider_levels("demo-1", value, None);
            core.apply(&next, true).unwrap();
        }
        assert_eq!(core.levels()["demo-2"], 50);
        for value in [0, 100, 60] {
            let next = core.slider_levels("demo-1", value, None);
            core.apply(&next, true).unwrap();
        }
        assert_eq!(core.levels(), initial);
        let high = core.slider_levels("demo-2", 95, Some(&initial));
        assert_eq!(high["demo-1"], 100);
        core.apply(&high, true).unwrap();
        assert_eq!(core.slider_levels("demo-2", 40, Some(&initial)), initial);
        core.apply(
            &Levels::from([("demo-1".into(), 0), ("demo-2".into(), 24)]),
            true,
        )
        .unwrap();
        assert_eq!(core.slider_levels("demo-1", 10, None)["demo-2"], 34);
    }
    #[test]
    fn one_shot_match_skips_the_source_and_keeps_the_link_setting() {
        for linked in [false, true] {
            let core = simulated();
            core.configure(Settings {
                linked,
                ..Default::default()
            });
            let g = core.snapshot().generation;
            assert!(core.match_brightness("demo-1", g + 1).is_err());
            assert!(core.match_brightness("gone", g).is_err());
            core.match_brightness("demo-1", g).unwrap();
            core.match_brightness("demo-1", g).unwrap();
            assert_eq!(core.settings().linked, linked);
            assert!(core.levels().values().all(|v| *v == 72));
            let snap = core.snapshot();
            assert_eq!(snap.devices[0].stats.submitted, 0);
            assert_eq!(snap.devices[1].stats.submitted, 1);
        }
    }
    #[test]
    fn preset_cycle_starts_at_first_and_wraps() {
        let core = simulated();
        for level in [75, 50, 32, 15, 75] {
            core.next_preset().unwrap();
            assert!(core.levels().values().all(|v| *v == level));
        }
    }
}
