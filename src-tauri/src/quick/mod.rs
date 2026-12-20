mod benchmark;
#[cfg(test)]
mod gallery;
mod interaction;
mod layout;
mod renderer;
#[cfg(test)]
mod tests;
pub use benchmark::benchmark;

fn xy(l: LPARAM, scale: f32, relative: Option<HWND>) -> (f32, f32) {
    let mut point = POINT {
        x: l.0 as i16 as i32,
        y: (l.0 >> 16) as i16 as i32,
    };
    if let Some(hwnd) = relative {
        let _ = unsafe { ScreenToClient(hwnd, &mut point) };
    }
    (
        point.x as f32 / scale.max(0.1),
        point.y as f32 / scale.max(0.1),
    )
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // Windows can synchronously call back from ShowWindow, SetCapture and
    // SetWindowPos. Handle non-client messages without borrowing the model.
    unsafe {
        match msg {
            WM_NCCALCSIZE => return LRESULT(0),
            WM_NCHITTEST => return LRESULT(HTCLIENT as isize),
            WM_ERASEBKGND => return LRESULT(1),
            WM_NCACTIVATE => return DefWindowProcW(hwnd, msg, w, LPARAM(-1)),
            WM_ACTIVATE if (w.0 & 0xffff) as u32 == WA_INACTIVE => {
                post(BLUR);
                return LRESULT(0);
            }
            WM_KILLFOCUS => {
                post(BLUR);
                return LRESULT(0);
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                return LRESULT(0);
            }
            WM_CLOSE => {
                post(HIDE);
                return LRESULT(0);
            }
            _ => {}
        }
        let handled = INSTANCE.with(|slot| {
            let Ok(mut guard) = slot.try_borrow_mut() else {
                return false;
            };
            let Some(p) = guard.as_mut() else {
                return false;
            };
            let scale = p.bounds.scale;
            match msg {
                SHOW => {
                    let req = REQUEST.lock().take();
                    if let Some((point, toggle)) = req {
                        p.show(point, toggle);
                    }
                }
                UPDATE => {
                    UPDATE_PENDING.store(false, Ordering::Release);
                    p.reflow();
                }
                WM_THEMECHANGED | WM_SETTINGCHANGE | WM_DISPLAYCHANGE | WM_DPICHANGED => {
                    p.theme.clear();
                    p.canvas = None;
                    p.reflow();
                }
                HDR_FAILED if p.visible => p.error("hdr.failed"),
                HIDE => p.hide(),
                BLUR => {
                    if GetForegroundWindow() != hwnd {
                        p.hide();
                    }
                }
                SUSPEND => p.release_later(),
                WM_PAINT => {
                    let mut ps = PAINTSTRUCT::default();
                    let _ = BeginPaint(hwnd, &mut ps);
                    let result = p.paint().or_else(|_| {
                        p.canvas = None;
                        p.paint()
                    });
                    let _ = EndPaint(hwnd, &ps);
                    if let Err(e) = result {
                        eprintln!("Direct2D: {e}");
                        p.fallback();
                    }
                }
                WM_SETCURSOR if p.visible => {
                    let mut pt = native::cursor();
                    let _ = ScreenToClient(hwnd, &mut pt);
                    let over = p.over((pt.x as f32 / scale, pt.y as f32 / scale));
                    let cursor = if over { IDC_HAND } else { IDC_ARROW };
                    if let Ok(icon) = LoadCursorW(None, cursor) {
                        SetCursor(Some(icon));
                    }
                }
                WM_MOUSEMOVE if p.visible => {
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        ..Default::default()
                    };
                    let _ = TrackMouseEvent(&mut track);
                    p.movement(Some(xy(l, scale, None)));
                }
                WM_MOUSELEAVE => p.movement(None),
                WM_LBUTTONDOWN if p.visible => p.down(xy(l, scale, None)),
                WM_LBUTTONUP if p.visible => p.up(xy(l, scale, None)),
                WM_CAPTURECHANGED => {
                    p.dragging = None;
                    p.drag_start = None;
                    p.pressed = None;
                }
                WM_MOUSEWHEEL if p.visible => {
                    p.wheel(xy(l, scale, Some(hwnd)), (w.0 >> 16) as i16 as i32)
                }
                WM_KEYDOWN if p.visible => p.key(VIRTUAL_KEY(w.0 as u16), (l.0 & (1 << 30)) != 0),
                WM_TIMER => {
                    p.timer(w.0, 0);
                    match w.0 {
                        HINT => {
                            p.hint = p.hovered;
                            p.invalidate();
                        }
                        TOAST => {
                            p.toast = None;
                            p.invalidate();
                        }
                        RELEASE if !p.visible => p.canvas = None,
                        CHECK_FOCUS if p.visible && GetForegroundWindow() != hwnd => {
                            // A hotkey can open a topmost tool window without
                            // permission to steal focus. Dismiss on an outside
                            // click even if WM_ACTIVATE is never delivered.
                            let mut r = RECT::default();
                            let _ = GetWindowRect(hwnd, &mut r);
                            let pt = native::cursor();
                            let outside = pt.x < r.left
                                || pt.x >= r.right
                                || pt.y < r.top
                                || pt.y >= r.bottom;
                            let down = GetAsyncKeyState(i32::from(VK_LBUTTON.0)) < 0
                                || GetAsyncKeyState(i32::from(VK_RBUTTON.0)) < 0;
                            if (outside && down)
                                || (p.prior_focus != GetForegroundWindow()
                                    && !GetForegroundWindow().is_invalid())
                            {
                                p.hide();
                            } else {
                                p.timer(CHECK_FOCUS, 60);
                            }
                        }
                        _ => {}
                    }
                }
                _ => return false,
            }
            true
        });
        if handled {
            LRESULT(isize::from(msg == WM_SETCURSOR))
        } else {
            DefWindowProcW(hwnd, msg, w, l)
        }
    }
}

use crate::{engine::Engine, native};
use layout::{Action, Frame, Model, Palette, Selection, Target, WIDTH};
use parking_lot::Mutex;
use renderer::{Canvas, Decoration};
use std::{
    cell::RefCell,
    mem::size_of,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{Dwm::*, Gdi::*},
        System::{
            Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
            LibraryLoader::GetModuleHandleW,
        },
        UI::{
            Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
            Controls::{MARGINS, WM_MOUSELEAVE},
            Input::KeyboardAndMouse::*,
            WindowsAndMessaging::*,
        },
    },
    core::w,
};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

const SHOW: u32 = WM_APP + 41;
const UPDATE: u32 = WM_APP + 42;
const HIDE: u32 = WM_APP + 43;
const SUSPEND: u32 = WM_APP + 44;
const BLUR: u32 = WM_APP + 45;
const HDR_FAILED: u32 = WM_APP + 46;
pub fn hdr_failed() {
    if VISIBLE.load(Ordering::Acquire) {
        post(HDR_FAILED);
    }
}
const HINT: usize = 1;
const RELEASE: usize = 2;
const TOAST: usize = 3;
const CHECK_FOCUS: usize = 4;
static HWND_CACHE: OnceLock<Result<isize, String>> = OnceLock::new();
static REQUEST: Mutex<Option<(POINT, bool)>> = Mutex::new(None);
static VISIBLE: AtomicBool = AtomicBool::new(false);
static UPDATE_PENDING: AtomicBool = AtomicBool::new(false);
static FALLBACK: AtomicBool = AtomicBool::new(false);

pub enum Event {
    Hidden,
    Navigate(&'static str, Option<String>),
    Link,
    Hdr(layout::HdrRequest),
    Fallback(POINT),
}
type Handler = Box<dyn Fn(Event) + Send>;
thread_local! { static INSTANCE: RefCell<Option<Popup>> = const { RefCell::new(None) }; }

pub fn supported() -> bool {
    if FALLBACK.load(Ordering::Acquire) {
        return false;
    }
    // A screen reader needs the accessible HTML range controls. This is
    // checked on open so enabling one doesn't require restarting Raymere.
    let mut reader = 0i32;
    let mut contrast = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            contrast.cbSize,
            Some((&raw mut contrast).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        let _ = SystemParametersInfoW(
            SPI_GETSCREENREADER,
            0,
            Some((&raw mut reader).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    reader == 0 && contrast.dwFlags.0 & HCF_HIGHCONTRASTON.0 == 0
}

fn post(message: u32) {
    if let Some(Ok(handle)) = HWND_CACHE.get() {
        let _ = unsafe { PostMessageW(Some(HWND(*handle as _)), message, WPARAM(0), LPARAM(0)) };
    }
}

pub fn changed() {
    if VISIBLE.load(Ordering::Acquire) && !UPDATE_PENDING.swap(true, Ordering::AcqRel) {
        post(UPDATE);
    }
}

pub fn dismiss() {
    post(HIDE);
}

pub fn reclaim() {
    post(SUSPEND);
}

pub fn open(
    engine: Arc<Engine>,
    point: POINT,
    toggle: bool,
    event: impl Fn(Event) + Send + 'static,
) -> Result<(), String> {
    HWND_CACHE
        .get_or_init(move || {
            let (tx, rx) = mpsc::channel();
            thread::Builder::new()
                .name("luma-quick".into())
                .spawn(move || unsafe {
                    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                    match create(engine.demo) {
                        Ok(hwnd) => {
                            INSTANCE.with(|slot| {
                                slot.replace(Some(Popup::new(hwnd, engine, Box::new(event))))
                            });
                            let _ = tx.send(Ok(hwnd.0 as isize));
                            let mut msg = MSG::default();
                            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                                let _ = TranslateMessage(&msg);
                                DispatchMessageW(&msg);
                            }
                        }
                        Err(e) => {
                            let _ = tx.send(Err(e.to_string()));
                        }
                    }
                })
                .map_err(|e| e.to_string())?;
            rx.recv().map_err(|e| e.to_string())?
        })
        .as_ref()
        .map_err(Clone::clone)?;
    *REQUEST.lock() = Some((point, toggle));
    post(SHOW);
    Ok(())
}

fn create(demo: bool) -> windows::core::Result<HWND> {
    unsafe {
        let module = GetModuleHandleW(None)?.into();
        let name = w!("Raymere.Quick.Direct2D");
        let class = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: module,
            lpszClassName: name,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(windows::core::Error::from_win32());
        }
        // Keep the real flyout out of Alt+Tab. A standalone demo is a
        // discoverable app window so it can be selected for UI tests.
        let style = if demo {
            WS_EX_APPWINDOW
        } else {
            WS_EX_TOOLWINDOW
        };
        let hwnd = CreateWindowExW(
            style | WS_EX_TOPMOST,
            name,
            w!("Raymere · Quick controls"),
            WS_POPUP | WS_THICKFRAME,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(module),
            None,
        )?;
        let _ = DwmExtendFrameIntoClientArea(
            hwnd,
            &MARGINS {
                cxLeftWidth: 1,
                cxRightWidth: 1,
                cyTopHeight: 1,
                cyBottomHeight: 1,
            },
        );
        let corners = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const corners).cast(),
            size_of_val(&corners) as u32,
        );
        Ok(hwnd)
    }
}

fn is_dark(theme: &str) -> bool {
    match theme {
        "light" => false,
        "dark" => true,
        _ => {
            RegKey::predef(HKEY_CURRENT_USER)
                .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
                .ok()
                .and_then(|k| k.get_value::<u32, _>("AppsUseLightTheme").ok())
                == Some(0)
        }
    }
}

#[derive(Default, Clone, Copy, PartialEq)]
struct Bounds {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    scale: f32,
}

fn bounds(area: RECT, scale: f32, point: POINT, desired: f32) -> Bounds {
    let scale = scale.min(((area.right - area.left) as f32 / (WIDTH + 24.)).max(0.1));
    let px = |n: f32| (n * scale).round() as i32;
    let gap = px(12.);
    let width = px(WIDTH).max(1);
    let height = px(desired).min(area.bottom - area.top - 2 * gap).max(1);
    let x = (point.x - width / 2).clamp(
        area.left + gap,
        (area.right - gap - width).max(area.left + gap),
    );
    let y = if point.y < (area.top + area.bottom) / 2 {
        area.top + gap
    } else {
        area.bottom - gap - height
    };
    Bounds {
        x,
        y,
        width: width as u32,
        height: height as u32,
        scale,
    }
}

struct Popup {
    hwnd: HWND,
    prior_focus: HWND,
    engine: Arc<Engine>,
    output: Handler,
    point: POINT,
    bounds: Bounds,
    visible: bool,
    focused: Option<usize>,
    hovered: Option<usize>,
    hint: Option<usize>,
    pressed: Option<Target>,
    dragging: Option<Target>,
    drag_start: Option<crate::config::Levels>,
    toast: Option<String>,
    wheel: Option<(layout::Channel, i32, std::time::Instant)>,
    scroll: f32,
    generation: u64,
    model: Selection,
    frame: Frame,
    confirm: Option<Frame>,
    theme: String,
    language: String,
    palette: Palette,
    canvas: Option<Canvas>,
}

impl Popup {
    fn new(hwnd: HWND, engine: Arc<Engine>, output: Handler) -> Self {
        Self {
            hwnd,
            prior_focus: HWND::default(),
            engine,
            output,
            point: POINT::default(),
            bounds: Bounds::default(),
            visible: false,
            focused: None,
            hovered: None,
            hint: None,
            pressed: None,
            dragging: None,
            drag_start: None,
            toast: None,
            wheel: None,
            scroll: 0.,
            generation: 0,
            model: Selection::default(),
            frame: Frame::default(),
            confirm: None,
            theme: String::new(),
            language: String::new(),
            palette: Palette::new(false),
            canvas: None,
        }
    }

    fn height(&self) -> f32 {
        self.bounds.height as f32 / self.bounds.scale.max(0.1)
    }
    fn max_scroll(&self) -> f32 {
        (self.frame.height - self.height()).max(0.)
    }
    fn active(&self) -> &Frame {
        self.confirm.as_ref().unwrap_or(&self.frame)
    }
    fn invalidate(&self) {
        if self.visible {
            let _ = unsafe { InvalidateRect(Some(self.hwnd), None, false) };
        }
    }
    fn timer(&self, id: usize, ms: u32) {
        unsafe {
            let _ = KillTimer(Some(self.hwnd), id);
            if ms > 0 {
                SetTimer(Some(self.hwnd), id, ms, None);
            }
        }
    }
    fn release_later(&mut self) {
        if self.visible {
            return;
        }
        self.timer(RELEASE, 0);
        let s = self.engine.settings();
        if s.keep_warm == 0 || !s.native_panel {
            self.canvas = None;
        } else if s.keep_warm > 0 {
            self.timer(RELEASE, s.keep_warm as u32 * 1000);
        }
    }

    fn hide(&mut self) {
        if !self.visible {
            return;
        }
        self.visible = false;
        VISIBLE.store(false, Ordering::Release);
        self.pressed = None;
        self.dragging = None;
        self.drag_start = None;
        self.model.editing = None;
        self.model.confirm = None;
        self.confirm = None;
        self.toast = None;
        for id in [HINT, TOAST, CHECK_FOCUS] {
            self.timer(id, 0);
        }
        (self.output)(Event::Hidden);
        unsafe {
            let _ = ReleaseCapture();
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
        self.release_later();
    }

    fn fallback(&mut self) {
        FALLBACK.store(true, Ordering::Release);
        self.hide();
        self.canvas = None;
        (self.output)(Event::Fallback(self.point));
    }

    fn show(&mut self, point: POINT, toggle: bool) {
        if self.visible && toggle {
            self.hide();
            return;
        }
        self.timer(RELEASE, 0);
        self.prior_focus = unsafe { GetForegroundWindow() };
        self.visible = true;
        VISIBLE.store(true, Ordering::Release);
        self.point = point;
        self.hovered = None;
        self.focused = None;
        self.hint = None;
        self.wheel = None;
        self.scroll = 0.;
        self.theme.clear();
        self.reflow();
        if !self.visible {
            return;
        }
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOW);
            let _ = SetForegroundWindow(self.hwnd);
            let _ = SetFocus(Some(self.hwnd));
        }
        self.invalidate();
        self.timer(CHECK_FOCUS, 250);
        if !self.engine.demo {
            self.engine.refresh();
        }
    }

    fn sync_displays(&mut self, snapshot: &crate::engine::Snapshot) {
        if snapshot.generation == self.generation {
            return;
        }
        self.generation = snapshot.generation;
        if matches!(self.model.confirm, Some(layout::Confirmation::Hdr(_))) {
            self.model.confirm = None;
            self.focused = None;
        }
        self.model.controls.clear();
        self.model.editing = None;
        self.pressed = None;
        self.dragging = None;
        self.drag_start = None;
        self.hovered = None;
        self.hint = None;
        self.wheel = None;
        if unsafe { GetCapture() } == self.hwnd && !self.hwnd.is_invalid() {
            let _ = unsafe { ReleaseCapture() };
        }
        let settings = self.engine.settings();
        for device in &snapshot.devices {
            let id = &device.info.id;
            if self.model.expanded.contains(id) && !settings.monitor(id).hidden {
                for code in layout::extras(device) {
                    if !device.values.contains_key(&code) && !device.errors.contains_key(&code) {
                        let _ = self.engine.control_for(id, code, None, snapshot.generation);
                    }
                }
            }
        }
    }

    fn reflow(&mut self) {
        if !self.visible {
            return;
        }
        let snapshot = self.engine.snapshot();
        self.sync_displays(&snapshot);
        let s = self.engine.settings();
        if self.language != s.language {
            self.language.clone_from(&s.language);
            let title = windows::core::HSTRING::from(crate::shell::panel_title(&s.language));
            let _ = unsafe { SetWindowTextW(self.hwnd, &title) };
        }
        if self.theme != s.theme {
            self.theme = s.theme.clone();
            self.palette = Palette::new(is_dark(&s.theme));
            let dark = i32::from(self.palette.dark);
            unsafe {
                let _ = DwmSetWindowAttribute(
                    self.hwnd,
                    DWMWA_USE_IMMERSIVE_DARK_MODE,
                    (&raw const dark).cast(),
                    4,
                );
            }
        }
        self.model.controls.retain(|ch, _| {
            snapshot
                .devices
                .iter()
                .any(|d| d.info.id == ch.0 && d.pending.contains_key(&ch.1))
        });
        self.model
            .expanded
            .retain(|id| snapshot.devices.iter().any(|d| d.info.id == *id));
        let status = self.engine.status.lock().clone();
        let old_focus = self
            .focused
            .and_then(|i| self.active().targets.get(i))
            .map(|t| t.action.clone());
        let model = Model {
            settings: &s,
            snapshot: &snapshot,
            status: &status,
            selection: &self.model,
            palette: self.palette,
            demo: self.engine.demo,
        };
        let frame = model.layout();
        if self.dragging.is_some() && frame.height == self.frame.height && self.canvas.is_some() {
            // Acknowledge the new targets even if an I/O completion changed
            // only counters. During capture the monitor and DPI are stable.
            let changed = frame.paint != self.frame.paint;
            self.frame = frame;
            if changed {
                self.invalidate();
            }
            return;
        }
        self.frame = frame;
        let (work_area, scale) = native::work_area(self.point);
        let next = bounds(work_area, scale as f32, self.point, self.frame.height);
        if next != self.bounds {
            self.bounds = next;
            unsafe {
                if SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    next.x,
                    next.y,
                    next.width as i32,
                    next.height as i32,
                    SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                )
                .is_err()
                {
                    self.fallback();
                    return;
                }
            }
            self.hint = None;
            self.hovered = None;
        }
        self.scroll = self.scroll.min(self.max_scroll());
        self.confirm = self.model.confirm.as_ref().map(|choice| {
            let mut popup = Frame::default();
            popup.confirm(self.palette, &s.language, self.height(), choice);
            popup
        });
        self.focused =
            old_focus.and_then(|a| self.active().targets.iter().position(|t| t.action == a));
        self.invalidate();
    }

    fn paint(&mut self) -> windows::core::Result<()> {
        let b = self.bounds;
        if !self.visible || b.width < 2 || b.height < 2 {
            return Ok(());
        }
        let size = (b.width, b.height);
        if self
            .canvas
            .as_ref()
            .is_none_or(|v| v.palette.dark != self.palette.dark)
        {
            self.canvas = Some(Canvas::new(self.hwnd, size, b.scale, self.palette)?);
        }
        let height = self.height();
        if let Some(canvas) = &mut self.canvas {
            canvas.resize(size, b.scale)?;
            canvas.paint(
                &self.frame,
                Decoration {
                    hovered: self.hovered,
                    focused: self.focused,
                    hint: self.hint,
                    scroll: self.scroll,
                    height,
                    confirm: self.confirm.as_ref(),
                    toast: self.toast.as_deref(),
                },
            )?;
        }
        Ok(())
    }
}
