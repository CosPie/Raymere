//! One Windows message loop handles topology notifications, tray hover,
//! and the small no-activate brightness OSD. It never creates a renderer.
use parking_lot::Mutex;
use std::{
    mem::size_of,
    sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
};
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
            Input::KeyboardAndMouse::{GetAsyncKeyState, VK_SHIFT},
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

// Tauri's default window icon is a single ICO frame. Keep the two native
// sizes alive until the window closes or another DPI replaces them.
#[derive(Default)]
pub struct WindowIcons([isize; 2]);

impl WindowIcons {
    pub fn refresh(&mut self, hwnd: HWND, scale: f64) {
        unsafe {
            let Ok(module) = GetModuleHandleW(None) else {
                return;
            };
            // tauri-build embeds the multi-resolution ICO as resource 32512.
            for (kind, base) in [(ICON_BIG, 32.), (ICON_SMALL, 16.)] {
                let side = (base * scale).round() as i32;
                let Ok(handle) = LoadImageW(
                    Some(module.into()),
                    IDI_APPLICATION,
                    IMAGE_ICON,
                    side,
                    side,
                    LR_DEFAULTCOLOR,
                ) else {
                    continue;
                };
                let owned = &mut self.0[kind as usize];
                SendMessageW(
                    hwnd,
                    WM_SETICON,
                    Some(WPARAM(kind as usize)),
                    Some(LPARAM(handle.0 as isize)),
                );
                // The previous WM_SETICON handle may belong to Tao. Release
                // only handles allocated by this owner, never a shared icon.
                if *owned != 0 {
                    let _ = DestroyIcon(HICON(*owned as _));
                }
                *owned = handle.0 as isize;
            }
        }
    }
}
impl Drop for WindowIcons {
    fn drop(&mut self) {
        for handle in self.0 {
            if handle != 0 {
                unsafe {
                    let _ = DestroyIcon(HICON(handle as _));
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
pub enum Event {
    Topology { resumed: bool },
    Theme,
    Wheel(i32, bool),
    Tooltip,
    Reclaim,
    Clock,
}

static WINDOW: OnceLock<isize> = OnceLock::new();
static RESUMED: AtomicBool = AtomicBool::new(false);
static TOOLTIP_PENDING: AtomicBool = AtomicBool::new(false);
static DISPATCH: OnceLock<mpsc::Sender<Event>> = OnceLock::new();
static TRAY: Mutex<Option<RECT>> = Mutex::new(None);
static HOOK: Mutex<Option<isize>> = Mutex::new(None);
#[derive(Clone)]
enum Overlay {
    Brightness(String, u8),
    Identity(POINT, String, String),
}
static OSD: Mutex<Overlay> = Mutex::new(Overlay::Brightness(String::new(), 0));
const HOVER: u32 = WM_APP + 1;
const SHOW: u32 = WM_APP + 2;
const RELEASE: u32 = WM_APP + 3;
const SLEEP: u32 = WM_APP + 4;
const TOOLTIP: u32 = WM_APP + 5;
const HIDE_TIMER: usize = 1;
const TOPOLOGY_TIMER: usize = 2;
const PANEL_TIMER: usize = 3;
const HOVER_TIMER: usize = 4;
const TOOLTIP_TIMER: usize = 5;

pub fn cursor() -> POINT {
    let mut point = POINT::default();
    let _ = unsafe { GetCursorPos(&mut point) };
    point
}

pub fn work_area(point: POINT) -> (RECT, f64) {
    let mon = unsafe { MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST) };
    let mut m = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let (mut x, mut y) = (96, 96);
    unsafe {
        let _ = GetMonitorInfoW(mon, &mut m);
        let _ = GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut x, &mut y);
    }
    (m.rcWork, f64::from(x.max(72)) / 96.0)
}

fn post(msg: u32, data: usize) {
    if let Some(&handle) = WINDOW.get() {
        let _ = unsafe { PostMessageW(Some(HWND(handle as _)), msg, WPARAM(data), LPARAM(0)) };
    }
}

fn send(event: Event) {
    if let Some(queue) = DISPATCH.get() {
        let _ = queue.send(event);
    }
}

pub fn hover(bounds: Option<RECT>) {
    *TRAY.lock() = bounds;
    post(HOVER, usize::from(bounds.is_some()));
}

pub fn overlay(name: String, value: u8) {
    *OSD.lock() = Overlay::Brightness(name, value.min(100));
    post(SHOW, 0);
}

pub fn identify(point: POINT, title: String, detail: String) {
    *OSD.lock() = Overlay::Identity(point, title, detail);
    post(SHOW, 0);
}

pub fn refresh_tooltip() {
    if WINDOW.get().is_some() && !TOOLTIP_PENDING.swap(true, Ordering::AcqRel) {
        post(TOOLTIP, 0);
    }
}

pub fn reclaim_after(seconds: i32) {
    post(
        RELEASE,
        if seconds < 0 {
            0
        } else {
            (seconds as usize * 1000).max(1)
        },
    );
}

pub fn sleep_displays() {
    post(SLEEP, 0);
}

fn inside(point: POINT) -> bool {
    TRAY.lock().is_some_and(|r| {
        (r.left..r.right).contains(&point.x) && (r.top..r.bottom).contains(&point.y)
    })
}

unsafe extern "system" fn wheel_hook(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code == 0 && w.0 == WM_MOUSEWHEEL as usize && l.0 != 0 {
        let event = unsafe { &*(l.0 as *const MSLLHOOKSTRUCT) };
        if inside(event.pt) {
            let delta = (event.mouseData >> 16) as i16;
            let fine = unsafe { GetAsyncKeyState(i32::from(VK_SHIFT.0)) < 0 };
            send(Event::Wheel(i32::from(delta), fine));
            return LRESULT(1);
        }
    }
    unsafe { CallNextHookEx(None, code, w, l) }
}

fn watch_wheel(hwnd: HWND, enable: bool) {
    let mut hook = HOOK.lock();
    unsafe {
        if !enable {
            if let Some(id) = hook.take() {
                let _ = UnhookWindowsHookEx(HHOOK(id as _));
            }
            let _ = KillTimer(Some(hwnd), HOVER_TIMER);
        } else if hook.is_none() {
            let module = GetModuleHandleW(None).ok().map(Into::into);
            if let Ok(handle) = SetWindowsHookExW(WH_MOUSE_LL, Some(wheel_hook), module, 0) {
                *hook = Some(handle.0 as isize);
                // Safety net if Explorer is restarted under the cursor.
                SetTimer(Some(hwnd), HOVER_TIMER, 500, None);
            }
        }
    }
}

fn show_overlay(hwnd: HWND) {
    let (point, identify) = match &*OSD.lock() {
        Overlay::Brightness(..) => (cursor(), false),
        Overlay::Identity(point, ..) => (*point, true),
    };
    let (area, scale) = work_area(point);
    let px = |v: f64| (v * scale).round() as i32;
    let (width, height) = (px(284.0), px(74.0));
    let x = (area.left + area.right - width) / 2;
    let y = if identify {
        (area.top + area.bottom - height) / 2
    } else {
        area.bottom - height - px(46.)
    };
    unsafe {
        let region = CreateRoundRectRgn(0, 0, width + 1, height + 1, px(30.), px(30.));
        if SetWindowRgn(hwnd, Some(region), false) == 0 {
            let _ = DeleteObject(region.into());
        }
        let _ = SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            x,
            y,
            width,
            height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
        let _ = InvalidateRect(Some(hwnd), None, false);
        SetTimer(
            Some(hwnd),
            HIDE_TIMER,
            if identify { 2600 } else { 1300 },
            None,
        );
    }
}

fn paint(hwnd: HWND) {
    let content = OSD.lock().clone();
    let mut bounds = RECT::default();
    let mut paint = PAINTSTRUCT::default();
    unsafe {
        let target = BeginPaint(hwnd, &mut paint);
        let _ = GetClientRect(hwnd, &mut bounds);
        // A layered window can receive WM_PAINT before its first show.
        // Validate that update region without drawing the empty 1x1 surface.
        if bounds.right < 100 || bounds.bottom < 25 || !IsWindowVisible(hwnd).as_bool() {
            let _ = EndPaint(hwnd, &paint);
            return;
        }
        let dc = CreateCompatibleDC(Some(target));
        let bitmap = CreateCompatibleBitmap(target, bounds.right, bounds.bottom);
        let old_bitmap = SelectObject(dc, bitmap.into());
        let px = |n: i32| (n * bounds.right + 142) / 284;
        let color = |rgb: u32| COLORREF(rgb.swap_bytes() >> 8);
        let bg = CreateSolidBrush(color(0x20232b));
        FillRect(dc, &bounds, bg);
        let _ = DeleteObject(bg.into());
        SetBkMode(dc, TRANSPARENT);
        let font = CreateFontW(
            -px(14),
            0,
            0,
            0,
            600,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            w!("Segoe UI"),
        );
        let old_font = SelectObject(dc, font.into());
        SetTextColor(dc, color(0xfdf6e9));
        let text = |label: &str, left: i32, right: i32, top: i32, align: DRAW_TEXT_FORMAT| {
            if label.is_empty() {
                return;
            }
            let mut units: Vec<_> = label.encode_utf16().chain([0]).collect();
            let mut rect = RECT {
                left: px(left),
                top: px(top),
                right: px(right),
                bottom: px(top + 29),
            };
            DrawTextW(
                dc,
                &mut units,
                &mut rect,
                DT_SINGLELINE | DT_END_ELLIPSIS | DT_VCENTER | DT_NOPREFIX | align,
            );
        };
        let value = match content {
            Overlay::Identity(_, title, detail) => {
                text(&title, 12, 272, 10, DT_CENTER);
                SetTextColor(dc, color(0xffbc82));
                text(&detail, 12, 272, 35, DT_CENTER);
                None
            }
            Overlay::Brightness(title, value) => {
                text(&title, 42, 209, 10, DT_LEFT);
                text(&format!("{value}%"), 210, 264, 10, DT_RIGHT);
                Some(value)
            }
        };
        SelectObject(dc, old_font);
        let _ = DeleteObject(font.into());
        if let Some(value) = value {
            let old_pen = SelectObject(dc, GetStockObject(NULL_PEN));
            let accent = CreateSolidBrush(color(0xffac68));
            let track = CreateSolidBrush(color(0x474b55));
            let old_brush = SelectObject(dc, track.into());
            let _ = RoundRect(dc, px(20), px(47), px(264), px(54), px(7), px(7));
            SelectObject(dc, accent.into());
            if value != 0 {
                let _ = RoundRect(
                    dc,
                    px(20),
                    px(47),
                    px(20) + px(244) * i32::from(value) / 100,
                    px(54),
                    px(7),
                    px(7),
                );
            }
            let _ = Ellipse(dc, px(21), px(18), px(35), px(32));
            SelectObject(dc, old_brush);
            SelectObject(dc, old_pen);
            let _ = DeleteObject(track.into());
            let _ = DeleteObject(accent.into());
        }
        let _ = BitBlt(
            target,
            0,
            0,
            bounds.right,
            bounds.bottom,
            Some(dc),
            0,
            0,
            SRCCOPY,
        );
        SelectObject(dc, old_bitmap);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(dc);
        let _ = EndPaint(hwnd, &paint);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_PAINT => paint(hwnd),
            WM_ERASEBKGND => return LRESULT(1),
            WM_DISPLAYCHANGE => {
                SetTimer(Some(hwnd), TOPOLOGY_TIMER, 1050, None);
            }
            WM_DEVICECHANGE if w.0 == DBT_DEVNODES_CHANGED as usize => {
                SetTimer(Some(hwnd), TOPOLOGY_TIMER, 1500, None);
            }
            WM_POWERBROADCAST if w.0 == PBT_APMRESUMEAUTOMATIC as usize => {
                RESUMED.store(true, Ordering::Release);
                SetTimer(Some(hwnd), TOPOLOGY_TIMER, 2400, None);
                return LRESULT(1);
            }
            WM_TIMECHANGE => send(Event::Clock),
            WM_SETTINGCHANGE | WM_THEMECHANGED => send(Event::Theme),
            WM_TIMER => {
                if w.0 != HOVER_TIMER {
                    let _ = KillTimer(Some(hwnd), w.0);
                }
                match w.0 {
                    TOPOLOGY_TIMER => send(Event::Topology {
                        resumed: RESUMED.swap(false, Ordering::AcqRel),
                    }),
                    HIDE_TIMER => {
                        let _ = ShowWindow(hwnd, SW_HIDE);
                    }
                    PANEL_TIMER => send(Event::Reclaim),
                    TOOLTIP_TIMER => {
                        TOOLTIP_PENDING.store(false, Ordering::Release);
                        send(Event::Tooltip);
                    }
                    HOVER_TIMER if !inside(cursor()) => watch_wheel(hwnd, false),
                    _ => {}
                }
            }
            HOVER => watch_wheel(hwnd, w.0 != 0),
            SHOW => show_overlay(hwnd),
            TOOLTIP => {
                SetTimer(Some(hwnd), TOOLTIP_TIMER, 240, None);
            }
            SLEEP => {
                DefWindowProcW(
                    hwnd,
                    WM_SYSCOMMAND,
                    WPARAM(SC_MONITORPOWER as usize),
                    LPARAM(2),
                );
            }
            RELEASE => {
                let _ = KillTimer(Some(hwnd), PANEL_TIMER);
                if w.0 != 0 {
                    SetTimer(Some(hwnd), PANEL_TIMER, w.0 as u32, None);
                }
            }
            WM_DESTROY => {
                watch_wheel(hwnd, false);
                PostQuitMessage(0);
            }
            _ => return DefWindowProcW(hwnd, msg, w, l),
        }
    }
    LRESULT(0)
}

pub fn start(event: impl Fn(Event) + Send + 'static) -> Result<(), String> {
    let (tx, rx) = mpsc::channel();
    let (ready, ready_rx) = mpsc::channel();
    DISPATCH.set(tx).map_err(|_| "OSD already running")?;
    thread::spawn(move || {
        for message in rx {
            event(message);
        }
    });
    thread::spawn(move || unsafe {
        let name = w!("Raymere.Native.Notices");
        let instance = GetModuleHandleW(None)
            .ok()
            .map(Into::into)
            .unwrap_or_default();
        let class = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: instance,
            lpszClassName: name,
            ..Default::default()
        };
        RegisterClassW(&class);
        let hwnd = match CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_LAYERED,
            name,
            w!("Raymere OSD"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(instance),
            None,
        ) {
            Ok(hwnd) => hwnd,
            Err(e) => {
                let _ = ready.send(Err(e.to_string()));
                return;
            }
        };
        let _ = SetLayeredWindowAttributes(hwnd, COLORREF(0), 248, LWA_ALPHA);
        let _ = WINDOW.set(hwnd.0 as isize);
        let _ = ready.send(Ok(()));
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    });
    ready_rx.recv().map_err(|e| e.to_string())?
}
