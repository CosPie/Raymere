//! A physical monitor handle belongs to exactly one writer. Discovery and
//! driver calls run off the event loop. Neither path needs a webview.
mod artwork;
mod identity;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::{cell::RefCell, collections::HashMap, mem::size_of, time::Duration};
use std::{
    collections::HashSet,
    sync::{LazyLock, mpsc},
    time::Instant,
};
use windows::{
    Win32::{
        Devices::Display::*,
        Foundation::{HANDLE, LPARAM, LUID, RECT},
        Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW},
    },
    core::BOOL,
};
use wmi::WMIConnection;

pub const LIGHT: u16 = 256;
pub const SDR: u16 = 257;
pub const CONTRAST: u16 = 0x12;
pub const VOLUME: u16 = 0x62;
pub const INPUT: u16 = 0x60;
pub const POWER: u16 = 0xd6;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub struct Reading {
    pub value: u32,
    pub min: u32,
    pub max: u32,
}

impl Reading {
    pub fn percent(self) -> u8 {
        if self.min >= self.max {
            return 0;
        }
        let range = u64::from(self.max - self.min);
        let value = u64::from(self.value.clamp(self.min, self.max) - self.min);
        ((value * 100 + range / 2) / range) as u8
    }
    pub fn scale(self, percent: u8) -> u32 {
        self.min
            + ((u64::from(self.max.saturating_sub(self.min)) * u64::from(percent.min(100)) + 50)
                / 100) as u32
    }
}

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub connector: String,
    pub primary: bool,
    pub artwork: u8,
    pub width: i32,
    pub height: i32,
    pub x: i32,
    pub y: i32,
    pub refresh: u32,
    pub hdr: bool,
    #[serde(skip)]
    pub instance: String,
    pub hdr_supported: Option<bool>,
    pub hdr_switchable: bool,
    pub hdr_limited: bool,
    pub hdr_source: &'static str,
    pub identity: &'static str,
    pub ddc: bool,
    pub timed_out: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub brightness_error: Option<String>,
    pub code: u8,
}

pub trait Driver: Send {
    fn read(&mut self, feature: u16) -> Result<Reading, String>;
    fn write(&mut self, feature: u16, raw: u32) -> Result<(), String>;
}

pub struct Detected {
    pub info: Info,
    pub brightness: Option<Reading>,
    pub sdr: Option<Reading>,
    pub driver: Box<dyn Driver>,
}

fn wide(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|v| *v == 0).unwrap_or(s.len())])
        .trim()
        .to_string()
}

#[derive(Clone, Copy)]
struct Target {
    pq: bool,
    adapter: LUID,
    id: u32,
}

#[derive(Default)]
struct Hdr {
    active: bool,
    supported: Option<bool>,
    limited: bool,
    source: &'static str,
}

// WinSDK wingdi.h DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO_2. The pinned
// windows crate only exposes the original packet. Probe, don't version-gate.
#[repr(C)]
struct Color2 {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    flags: u32,
    encoding: u32,
    bits: u32,
    mode: u32,
}

impl Hdr {
    fn switchable(&self) -> bool {
        self.supported == Some(true)
            && !self.limited
            && matches!(self.source, "DisplayConfig2" | "DisplayConfig+EDID")
    }
    fn modern(flags: u32, mode: u32) -> Self {
        Self {
            active: mode == 2,
            supported: Some(flags & 16 != 0),
            limited: flags & 8 != 0,
            source: "DisplayConfig2",
        }
    }
    fn legacy(flags: u32, pq: bool) -> Self {
        let supported = flags & 1 != 0;
        // Advanced color alone may indicate WCG. Only call it HDR when
        // the monitor also advertises PQ. Missing EDID is inconclusive.
        Self {
            active: flags & 2 != 0 && flags & 4 == 0 && pq,
            supported: if pq {
                Some(true)
            } else if supported {
                None
            } else {
                Some(false)
            },
            limited: flags & 12 != 0 || (pq && !supported),
            source: if pq {
                "DisplayConfig+EDID"
            } else {
                "DisplayConfig"
            },
        }
    }
}

impl Target {
    fn header<T>(self, kind: DISPLAYCONFIG_DEVICE_INFO_TYPE) -> DISPLAYCONFIG_DEVICE_INFO_HEADER {
        DISPLAYCONFIG_DEVICE_INFO_HEADER {
            r#type: kind,
            size: size_of::<T>() as u32,
            adapterId: self.adapter,
            id: self.id,
        }
    }

    fn hdr(self) -> Hdr {
        let pq = self.pq;
        let mut packet = Color2 {
            header: self.header::<Color2>(DISPLAYCONFIG_DEVICE_INFO_TYPE(15)),
            flags: 0,
            encoding: 0,
            bits: 0,
            mode: 0,
        };
        if unsafe { DisplayConfigGetDeviceInfo(&mut packet.header) } == 0 {
            return Hdr::modern(packet.flags, packet.mode);
        }
        let mut color = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO {
            header: self.header::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>(
                DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO,
            ),
            ..Default::default()
        };
        if unsafe { DisplayConfigGetDeviceInfo(&mut color.header) } == 0 {
            Hdr::legacy(unsafe { color.Anonymous.value }, pq)
        } else {
            Hdr {
                supported: pq.then_some(true),
                source: if pq { "EDID" } else { "unknown" },
                ..Default::default()
            }
        }
    }

    fn sdr(self) -> Result<Reading, String> {
        let mut white = DISPLAYCONFIG_SDR_WHITE_LEVEL {
            header: self.header::<DISPLAYCONFIG_SDR_WHITE_LEVEL>(
                DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL,
            ),
            ..Default::default()
        };
        let status = unsafe { DisplayConfigGetDeviceInfo(&mut white.header) };
        if status != 0 || white.SDRWhiteLevel == 0 {
            return Err(format!("SDR read ({status})"));
        }
        // Windows maps the 0–100 SDR slider to 80–480 nits in 1/1000 * 80 nits.
        Ok(Reading {
            value: white.SDRWhiteLevel,
            min: 1000,
            max: 6000,
        })
    }

    fn set_sdr(self, value: u32) -> Result<(), String> {
        // Windows has a public query, but no documented setter. This packet
        // is used only after a successful HDR query, never for SDR desktops.
        #[repr(C)]
        struct SetWhite {
            header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
            level: u32,
            commit: u8,
            _pad: [u8; 3],
        }
        if !self.hdr().active {
            return Err("HDR inactive".into());
        }
        let packet = SetWhite {
            header: self.header::<SetWhite>(DISPLAYCONFIG_DEVICE_INFO_TYPE(-18)),
            level: value.clamp(1000, 6000),
            commit: 1,
            _pad: [0; 3],
        };
        let status = unsafe { DisplayConfigSetDeviceInfo(&packet.header) };
        if status == 0 {
            Ok(())
        } else {
            Err(format!("SDR write ({status})"))
        }
    }
}

struct Path {
    edid: identity::Descriptor,
    anchor: String,
    identity: &'static str,
    gdi: String,
    id: String,
    name: String,
    port: &'static str,
    target: Target,
    hz: u32,
}

// Match both the current Windows instance and the persisted identity afresh.
// Do not use a display index or a global Win+Alt+B keystroke.
fn current_hdr(info: &Info) -> Result<(Target, Hdr), String> {
    if !info.hdr_switchable || info.instance.is_empty() {
        return Err("hdr.blocked".into());
    }
    let mut list = paths();
    identity::assign(&mut list, false);
    let path = list
        .iter()
        .find(|p| p.id == info.instance && p.anchor == info.id)
        .ok_or("device.changed")?;
    if list
        .iter()
        .filter(|p| p.gdi == path.gdi || p.id == path.id)
        .count()
        != 1
    {
        return Err("device.ambiguous".into());
    }
    Ok((path.target, path.target.hdr()))
}

pub fn set_hdr(info: &Info, enabled: bool) -> Result<(), String> {
    let (target, status) = current_hdr(info)?;
    if !status.switchable() || info.hdr_source != status.source {
        return Err("hdr.blocked".into());
    }
    if status.active == enabled {
        return Ok(());
    }
    if status.active != info.hdr {
        return Err("device.changed".into());
    }
    // Both official SDK packets contain a header and a single UINT32
    // bitfield. Do not retry with the legacy setter on policy/API errors.
    #[repr(C)]
    struct ColorState {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
        enable: u32,
    }
    let kind = if status.source == "DisplayConfig2" {
        DISPLAYCONFIG_DEVICE_INFO_TYPE(16)
    } else {
        DISPLAYCONFIG_DEVICE_INFO_SET_ADVANCED_COLOR_STATE
    };
    let packet = ColorState {
        header: target.header::<ColorState>(kind),
        enable: u32::from(enabled),
    };
    let result = unsafe { DisplayConfigSetDeviceInfo(&packet.header) };
    if result != 0 {
        return Err(format!("hdr.failed {result}"));
    }
    for _ in 0..12 {
        std::thread::sleep(Duration::from_millis(250));
        if let Ok((_, current)) = current_hdr(info)
            && current.source == status.source
            && current.active == enabled
        {
            return Ok(());
        }
    }
    Err("hdr.unconfirmed".into())
}

fn paths() -> Vec<Path> {
    let mut result = vec![];
    for _ in 0..3 {
        let (mut pc, mut mc) = (0, 0);
        let flags = QDC_ONLY_ACTIVE_PATHS;
        if unsafe { GetDisplayConfigBufferSizes(flags, &mut pc, &mut mc) }.is_err()
            || pc == 0
            || pc > 256
            || mc > 4096
        {
            break;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); pc as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mc as usize];
        let status = unsafe {
            QueryDisplayConfig(
                flags,
                &mut pc,
                paths.as_mut_ptr(),
                &mut mc,
                modes.as_mut_ptr(),
                None,
            )
        };
        if status.is_err() {
            continue;
        }
        for path in paths.into_iter().take(pc as usize) {
            let source = Target {
                pq: false,
                adapter: path.sourceInfo.adapterId,
                id: path.sourceInfo.id,
            };
            let target = Target {
                pq: false,
                adapter: path.targetInfo.adapterId,
                id: path.targetInfo.id,
            };
            let mut src = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
                header: source.header::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>(
                    DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                ),
                ..Default::default()
            };
            let mut dev = DISPLAYCONFIG_TARGET_DEVICE_NAME {
                header: target.header::<DISPLAYCONFIG_TARGET_DEVICE_NAME>(
                    DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME,
                ),
                ..Default::default()
            };
            if unsafe {
                DisplayConfigGetDeviceInfo(&mut src.header) != 0
                    || DisplayConfigGetDeviceInfo(&mut dev.header) != 0
            } {
                continue;
            }
            let id = wide(&dev.monitorDevicePath);
            let port = match path.targetInfo.outputTechnology {
                DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HDMI => "HDMI",
                DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EXTERNAL => "DisplayPort",
                DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_USB_TUNNEL => "USB-C",
                DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL
                | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS
                | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED
                | DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED => "Internal",
                DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DVI => "DVI",
                DISPLAYCONFIG_OUTPUT_TECHNOLOGY_HD15 => "VGA",
                DISPLAYCONFIG_OUTPUT_TECHNOLOGY_MIRACAST => "Miracast",
                DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INDIRECT_VIRTUAL => "Virtual",
                _ => "Display",
            };
            let rate = path.targetInfo.refreshRate;
            result.push(Path {
                edid: Default::default(),
                anchor: String::new(),
                identity: "path",
                gdi: wide(&src.viewGdiDeviceName),
                id: id
                    .trim_start_matches(r"\\?\")
                    .split("#{")
                    .next()
                    .unwrap_or("")
                    .replace('#', r"\")
                    .to_uppercase(),
                name: wide(&dev.monitorFriendlyDeviceName),
                port,
                target,
                hz: (f64::from(rate.Numerator) / f64::from(rate.Denominator.max(1))).round() as u32,
            });
        }
        break;
    }
    for path in &mut result {
        path.edid = identity::descriptor(&path.id);
        path.target.pq = path.edid.pq;
    }
    result
}

// Store the opaque value, not a shared pointer. Windows permits owning the
// monitor on a worker thread. Moving this type transfers unique ownership.
struct Physical(usize);

impl Drop for Physical {
    fn drop(&mut self) {
        let _ = unsafe { DestroyPhysicalMonitor(self.handle()) };
    }
}

impl Physical {
    fn handle(&self) -> HANDLE {
        HANDLE(self.0 as _)
    }
    fn read(&self, code: u8) -> Result<Reading, String> {
        let (mut value, mut max) = (0, 0);
        if unsafe {
            GetVCPFeatureAndVCPFeatureReply(self.handle(), code, None, &mut value, Some(&mut max))
        } == 0
        {
            return Err(format!(
                "VCP 0x{code:02X} read · {}",
                std::io::Error::last_os_error()
            ));
        }
        // 0xffff and 0 are common "unspecified maximum" replies for 0x62.
        if code == VOLUME as u8 && matches!(max, 0 | 65535) && value <= 100 {
            max = 100;
        }
        Ok(Reading { value, min: 0, max })
    }
    fn brightness(&self) -> Result<Reading, String> {
        let (mut min, mut value, mut max) = (0, 0, 0);
        if unsafe { GetMonitorBrightness(self.handle(), &mut min, &mut value, &mut max) } == 0 {
            return Err(format!(
                "GetMonitorBrightness · {}",
                std::io::Error::last_os_error()
            ));
        }
        Ok(Reading { min, value, max })
    }
    fn write(&self, code: u8, value: u32) -> Result<(), String> {
        if unsafe { SetVCPFeature(self.handle(), code, value) } != 0 {
            Ok(())
        } else {
            Err(format!(
                "VCP 0x{code:02X} write · {}",
                std::io::Error::last_os_error()
            ))
        }
    }
}

struct Logical {
    name: String,
    primary: bool,
    area: RECT,
    screens: Vec<(Physical, String)>,
}

unsafe extern "system" fn visit_monitor(
    monitor: HMONITOR,
    _: HDC,
    _: *mut RECT,
    ctx: LPARAM,
) -> BOOL {
    // EnumDisplayMonitors calls synchronously and cannot retain the vector.
    let out = unsafe { &mut *(ctx.0 as *mut Vec<Logical>) };
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if !unsafe { GetMonitorInfoW(monitor, &mut info.monitorInfo) }.as_bool() {
        return BOOL(1);
    }
    let mut screens = vec![];
    let mut count = 0;
    if unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(monitor, &mut count) }.is_ok()
        && (1..=64).contains(&count)
    {
        let mut handles = vec![PHYSICAL_MONITOR::default(); count as usize];
        if unsafe { GetPhysicalMonitorsFromHMONITOR(monitor, &mut handles) }.is_ok() {
            for handle in handles {
                let desc = handle.szPhysicalMonitorDescription;
                let raw = handle.hPhysicalMonitor;
                if !raw.is_invalid() {
                    screens.push((Physical(raw.0 as usize), wide(&desc)));
                }
            }
        }
    }
    out.push(Logical {
        name: wide(&info.szDevice),
        primary: info.monitorInfo.dwFlags & 1 != 0,
        area: info.monitorInfo.rcMonitor,
        screens,
    });
    BOOL(1)
}

#[derive(Deserialize)]
#[serde(rename = "WmiMonitorBrightnessMethods")]
struct WmiMethods {
    #[serde(rename = "InstanceName")]
    instance: String,
    #[serde(rename = "__PATH")]
    path: String,
}

#[derive(Deserialize)]
struct WmiLight {
    #[serde(rename = "InstanceName")]
    instance: String,
    #[serde(rename = "CurrentBrightness")]
    value: u8,
    #[serde(rename = "Level", default)]
    levels: Vec<u8>,
}

#[derive(Serialize)]
struct WmiSet {
    #[serde(rename = "Brightness")]
    value: u8,
    #[serde(rename = "Timeout")]
    timeout: u32,
}

#[derive(Deserialize)]
struct WmiStatus {
    #[serde(rename = "ReturnValue")]
    status: u32,
}

thread_local! {
    // COM interfaces belong to the apartment that created them.
    static WMI: RefCell<Option<WMIConnection>> = const { RefCell::new(None) };
}

fn wmi<T>(call: impl FnOnce(&WMIConnection) -> wmi::WMIResult<T>) -> Result<T, String> {
    WMI.with(|slot| {
        let mut con = slot.borrow_mut();
        if con.is_none() {
            *con =
                Some(WMIConnection::with_namespace_path(r"ROOT\WMI").map_err(|e| e.to_string())?);
        }
        let result = call(con.as_ref().expect("initialized")).map_err(|e| e.to_string());
        if result.is_err() {
            *con = None;
        }
        result
    })
}

fn internal_panels() -> Vec<WmiMethods> {
    wmi(|con| con.raw_query("SELECT * FROM WmiMonitorBrightnessMethods WHERE Active = TRUE"))
        .unwrap_or_default()
}

#[derive(Clone)]
enum Route {
    Ddc(u8),
    HighLevel,
    Internal {
        path: String,
        instance: String,
        levels: Vec<u8>,
    },
    Hdr,
    Unavailable,
}

struct WindowsDriver {
    physical: Option<Physical>,
    target: Option<Target>,
    route: Route,
}

impl WindowsDriver {
    fn handle(&self) -> Result<&Physical, String> {
        self.physical
            .as_ref()
            .ok_or_else(|| "No DDC/CI handle".into())
    }
    fn target(&self) -> Result<Target, String> {
        self.target.ok_or_else(|| "No HDR target".into())
    }
}

impl Driver for WindowsDriver {
    fn read(&mut self, feature: u16) -> Result<Reading, String> {
        match feature {
            LIGHT => match &mut self.route {
                Route::Ddc(code) => self
                    .physical
                    .as_ref()
                    .ok_or("No DDC/CI handle")?
                    .read(*code),
                Route::HighLevel => self.handle()?.brightness(),
                Route::Internal {
                    instance, levels, ..
                } => {
                    let data: Vec<WmiLight> = wmi(|con| {
                        con.raw_query("SELECT * FROM WmiMonitorBrightness WHERE Active = TRUE")
                    })?;
                    let row = data
                        .into_iter()
                        .find(|row| row.instance == *instance)
                        .ok_or("WMI display offline")?;
                    *levels = row.levels;
                    Ok(Reading {
                        value: row.value.into(),
                        min: 0,
                        max: 100,
                    })
                }
                Route::Hdr => self.target()?.sdr(),
                Route::Unavailable => Err("No brightness channel".into()),
            },
            SDR => self.target()?.sdr(),
            0..=255 => self.handle()?.read(feature as u8),
            _ => Err("Unknown feature".into()),
        }
    }
    fn write(&mut self, feature: u16, raw: u32) -> Result<(), String> {
        match feature {
            LIGHT => match &self.route {
                Route::Ddc(code) => self.handle()?.write(*code, raw),
                Route::HighLevel => {
                    if unsafe { SetMonitorBrightness(self.handle()?.handle(), raw) } != 0 {
                        Ok(())
                    } else {
                        Err(std::io::Error::last_os_error().to_string())
                    }
                }
                Route::Internal { path, levels, .. } => {
                    let requested = raw.min(100) as u8;
                    let value = levels
                        .iter()
                        .copied()
                        .min_by_key(|v| v.abs_diff(requested))
                        .unwrap_or(requested);
                    let result: WmiStatus = wmi(|con| {
                        con.exec_instance_method::<WmiMethods, _>(
                            path,
                            "WmiSetBrightness",
                            WmiSet { value, timeout: 0 },
                        )
                    })?;
                    if result.status == 0 {
                        Ok(())
                    } else {
                        Err(format!("WMI {}", result.status))
                    }
                }
                Route::Hdr => self.target()?.set_sdr(raw),
                Route::Unavailable => Err("No brightness channel".into()),
            },
            SDR => self.target()?.set_sdr(raw),
            0..=255 => self.handle()?.write(feature as u8, raw),
            _ => Err("Unknown feature".into()),
        }
    }
}

fn probe(mut info: Info, mut driver: WindowsDriver) -> Detected {
    let read_light = |driver: &mut WindowsDriver| {
        let r = driver.read(LIGHT)?;
        if r.max <= r.min || !(r.min..=r.max).contains(&r.value) {
            return Err(format!(
                "VCP 0x{:02X} · {} [{}, {}]",
                info.code, r.value, r.min, r.max
            ));
        }
        Ok(r)
    };
    let mut reading = read_light(&mut driver);
    if let Err(first) = &reading
        && driver.physical.is_some()
        && info.code == 0x10
    {
        driver.route = Route::HighLevel;
        reading = read_light(&mut driver).map_err(|second| format!("{first} / {second}"));
    }
    if !matches!(driver.route, Route::Internal { .. }) && info.identity != "mirrored" {
        info.brightness_error = reading.as_ref().err().cloned();
    }
    let mut light = reading.ok();
    let mut sdr = if info.hdr {
        driver.read(SDR).ok()
    } else {
        None
    };
    if light.is_none() {
        if sdr.is_some() {
            light = sdr.take();
            driver.route = Route::Hdr;
        } else {
            driver.route = Route::Unavailable;
        }
    }
    info.kind = match driver.route {
        Route::Ddc(_) | Route::HighLevel => "ddc",
        Route::Internal { .. } => "wmi",
        Route::Hdr => "sdr",
        Route::Unavailable => "unsupported",
    }
    .into();
    Detected {
        info,
        brightness: light,
        sdr,
        driver: Box::new(driver),
    }
}

// A buggy driver can block inside a synchronous Windows monitor API. Keep
// its handle on its owner thread until it returns, even after the UI gives
// up waiting. Rescans never accumulate more blocked probes for the same ID.
static PROBING: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);
struct ProbeGuard(String);
impl Drop for ProbeGuard {
    fn drop(&mut self) {
        PROBING.lock().remove(&self.0);
    }
}

fn timeout(mut info: Info) -> Detected {
    info.kind = "unsupported".into();
    info.timed_out = true;
    info.brightness_error = Some("Timeout".into());
    info.ddc = false;
    Detected {
        info,
        brightness: None,
        sdr: None,
        driver: Box::new(WindowsDriver {
            physical: None,
            target: None,
            route: Route::Unavailable,
        }),
    }
}

fn collect_replies(
    rx: mpsc::Receiver<Detected>,
    mut waiting: HashMap<String, Info>,
    limit: Duration,
    mut ready: impl FnMut(Detected),
) {
    let deadline = Instant::now() + limit;
    while !waiting.is_empty() {
        let Ok(screen) = rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) else {
            break;
        };
        if waiting.remove(&screen.info.id).is_some() {
            ready(screen);
        }
    }
    for (_, info) in waiting {
        ready(timeout(info));
    }
}

pub fn scan(codes: &HashMap<String, u8>, persist: bool) -> Vec<Detected> {
    let mut result = Vec::new();
    discover(codes, persist, None, |screen| result.push(screen));
    result.sort_by(|a, b| a.info.position().cmp(&b.info.position()));
    result
}

impl Info {
    pub fn position(&self) -> (bool, i32, i32, &str) {
        (!self.primary, self.x, self.y, &self.id)
    }
}

pub fn discover(
    codes: &HashMap<String, u8>,
    persist: bool,
    only: Option<&HashSet<String>>,
    ready: impl FnMut(Detected),
) {
    let mut logical: Vec<Logical> = vec![];
    let _ = unsafe {
        EnumDisplayMonitors(
            None,
            None,
            Some(visit_monitor),
            LPARAM(&mut logical as *mut _ as isize),
        )
    };
    let mut paths = paths();
    identity::assign(&mut paths, persist);
    let art_path = crate::config::data_dir().join("display-art.json");
    let mut gallery = artwork::Gallery::load(&art_path, paths.iter().map(|p| &p.anchor));
    let only_panel = paths.iter().filter(|p| p.port == "Internal").count() == 1;
    let single_unknown = paths.is_empty() && logical.len() == 1;
    let (tx, rx) = mpsc::channel();
    let mut waiting = HashMap::new();
    for group in logical {
        let configs: Vec<_> = paths.iter().filter(|p| p.gdi == group.name).collect();
        let count = 1.max(configs.len()).max(group.screens.len());
        let mut handles = group.screens.into_iter();
        for i in 0..count {
            let (physical, description) = match handles.next() {
                Some((handle, name)) => (Some(handle), name),
                None => (None, String::new()),
            };
            let path = configs.get(i);
            let instance = path.map(|p| p.id.clone()).unwrap_or_default();
            let id = path
                .map(|p| p.anchor.clone())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("{}-{}", group.name, i + 1));
            let name = path
                .map(|p| p.name.clone())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| {
                    if !description.is_empty() {
                        description
                    } else {
                        format!("Display {}", waiting.len() + 1)
                    }
                });
            let port = path.map_or("Display", |p| p.port);
            let target = path.map(|p| p.target);
            // Mirrored displays share a GDI source. Physical handle order
            // is unspecified, so never send a DDC command by guessed index.
            let physical = if count > 1 { None } else { physical };
            let check_wmi = port == "Internal" || port == "Display" || physical.is_none();
            let fallback = (only_panel && port == "Internal") || single_unknown && count == 1;
            let code = codes.get(&id).copied().unwrap_or(0x10);
            let mut info = Info {
                name,
                id,
                primary: group.primary && i == 0,
                connector: port.into(),
                instance: instance.clone(),
                identity: if count > 1 {
                    "mirrored"
                } else {
                    path.map_or("path", |p| p.identity)
                },
                width: group.area.right - group.area.left,
                height: group.area.bottom - group.area.top,
                x: group.area.left,
                y: group.area.top,
                refresh: path.map_or(0, |p| p.hz),
                ddc: physical.is_some(),
                code,
                ..Default::default()
            };
            if waiting.contains_key(&info.id) {
                info.id = format!("{}-{}-{}", info.id, group.name, i);
            }
            // Always re-enumerate physical handles. Retrying a failed handle
            // across an HDR link retrain can never repair a stale driver route.
            if only.is_some_and(|ids| !ids.contains(&info.id)) {
                continue;
            }
            info.artwork = gallery.picture(&info.id);
            waiting.insert(info.id.clone(), info.clone());
            if !PROBING.lock().insert(info.id.clone()) {
                let _ = tx.send(timeout(info));
                continue;
            }
            let guard = ProbeGuard(info.id.clone());
            let reply = tx.clone();
            let _ = std::thread::Builder::new()
                .name("luma-probe".into())
                .spawn(move || {
                    let mut route = Route::Ddc(code);
                    if let Some(target) = target {
                        let hdr = target.hdr();
                        info.hdr = hdr.active;
                        info.hdr_switchable =
                            hdr.switchable() && count == 1 && !instance.is_empty();
                        info.hdr_supported = hdr.supported;
                        info.hdr_limited = hdr.limited;
                        info.hdr_source = hdr.source;
                    }
                    if check_wmi {
                        let mut internal = internal_panels();
                        let prefix = format!("{instance}_");
                        let index = internal
                            .iter()
                            .position(|w| {
                                w.instance.to_uppercase().starts_with(&prefix)
                                    || w.instance.eq_ignore_ascii_case(&instance)
                            })
                            .or_else(|| (fallback && internal.len() == 1).then_some(0));
                        if let Some(index) = index {
                            let item = internal.remove(index);
                            route = Route::Internal {
                                path: item.path,
                                instance: item.instance,
                                levels: vec![],
                            };
                            info.ddc = false;
                        }
                    }
                    let screen = probe(
                        info,
                        WindowsDriver {
                            physical,
                            target,
                            route,
                        },
                    );
                    drop(guard);
                    let _ = reply.send(screen);
                });
        }
    }
    drop(tx);
    if persist {
        gallery.save(&art_path);
    }
    collect_replies(rx, waiting, Duration::from_millis(2600), ready);
}

/// An explicit opt-in test transport. Never used as a fallback for real devices.
pub struct Simulated {
    pub values: HashMap<u16, Reading>,
    pub delay: Duration,
    pub fail: bool,
}

impl Driver for Simulated {
    fn read(&mut self, feature: u16) -> Result<Reading, String> {
        self.values
            .get(&feature)
            .copied()
            .ok_or_else(|| "Unsupported VCP".into())
    }
    fn write(&mut self, feature: u16, raw: u32) -> Result<(), String> {
        std::thread::sleep(self.delay);
        if self.fail {
            return Err("Simulated I/O failure".into());
        }
        let slot = self.values.get_mut(&feature).ok_or("Unsupported VCP")?;
        slot.value = raw;
        Ok(())
    }
}

pub fn demo() -> Vec<Detected> {
    [
        ("Studio Display", 72, "ddc", "DisplayPort"),
        ("Surface Laptop", 48, "wmi", "Internal"),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (name, value, kind, port))| {
        let light = Reading {
            value,
            min: 0,
            max: 100,
        };
        let mut values = HashMap::from([(LIGHT, light)]);
        if i == 0 {
            for (code, v) in [(CONTRAST, 68), (VOLUME, 24), (INPUT, 15), (POWER, 1)] {
                values.insert(
                    code,
                    Reading {
                        value: v,
                        min: 0,
                        max: 100,
                    },
                );
            }
        }
        Detected {
            info: Info {
                id: format!("demo-{}", i + 1),
                name: name.into(),
                kind: kind.into(),
                connector: port.into(),
                primary: i == 0,
                artwork: i as u8,
                width: if i == 0 { 3840 } else { 2256 },
                height: if i == 0 { 2160 } else { 1504 },
                x: if i == 0 { 0 } else { 3840 },
                y: 0,
                refresh: 60,
                hdr: false,
                ddc: i == 0,
                code: 16,
                timed_out: false,
                brightness_error: None,
                hdr_supported: Some(i == 0),
                identity: "demo",
                hdr_source: "demo",
                hdr_switchable: false,
                instance: String::new(),
                hdr_limited: false,
            },
            brightness: Some(light),
            sdr: None,
            driver: Box::new(Simulated {
                values,
                delay: Duration::from_millis(50),
                fail: false,
            }),
        }
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wide_color_is_not_hdr_and_policy_is_distinct_from_support() {
        assert!(!Hdr::modern(0x43, 1).switchable());
        assert!(!Hdr::modern(0x43, 1).active);
        assert_eq!(Hdr::modern(0x43, 1).supported, Some(false));
        assert!(Hdr::modern(0x33, 2).active);
        let blocked = Hdr::modern(0x19, 0);
        assert!(blocked.limited && !blocked.active && blocked.supported == Some(true));
        assert!(!Hdr::legacy(1, false).switchable());
        assert!(Hdr::legacy(1, true).switchable());
        assert!(!blocked.switchable());
        assert_eq!(Hdr::legacy(1, false).supported, None);
        assert!(!Hdr::legacy(7, true).active);
        assert!(Hdr::legacy(3, true).active);
    }
    #[test]
    fn nonstandard_hardware_range() {
        for value in 0..=100 {
            let range = Reading {
                value: 0,
                min: 21,
                max: 4089,
            };
            assert_eq!(
                Reading {
                    value: range.scale(value),
                    ..range
                }
                .percent(),
                value
            );
        }
        assert_eq!(
            Reading {
                value: 0,
                min: 1,
                max: 1
            }
            .percent(),
            0
        );
    }
    #[test]
    fn trims_wide_nul() {
        assert_eq!(wide(&[71, 77, 0, 32]), "GM");
    }

    #[test]
    fn stalled_display_does_not_block_ready_displays_or_hide_the_timeout() {
        let (tx, rx) = mpsc::channel();
        let mut screens = demo();
        let waiting = screens
            .iter()
            .map(|s| (s.info.id.clone(), s.info.clone()))
            .collect();
        tx.send(screens.pop().unwrap()).unwrap();
        let mut seen = Vec::new();
        collect_replies(rx, waiting, Duration::from_millis(30), |screen| {
            seen.push(screen)
        });
        assert_eq!(seen.len(), 2);
        assert_eq!(seen[0].info.id, "demo-2");
        assert!(seen[0].brightness.is_some() && !seen[0].info.timed_out);
        assert_eq!(seen[1].info.id, "demo-1");
        assert!(seen[1].info.timed_out && seen[1].brightness.is_none());
        assert!(tx.send(screens.pop().unwrap()).is_err());
    }
}
