use crate::{
    automation,
    cli::{self, Action, Args, Target},
    config::{self, Levels, Settings},
    engine::{AutoStatus, Engine, Notice, Snapshot},
    native, quick,
};
use parking_lot::Mutex;
use serde::Serialize;
use std::{
    collections::HashSet,
    str::FromStr,
    sync::{
        Arc,
        atomic::{AtomicI32, Ordering},
    },
    time::{Duration, Instant},
};
use tauri::{
    AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, WindowEvent,
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use windows::Win32::Foundation::{POINT, RECT};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

pub struct Desktop {
    engine: Arc<Engine>,
    update: Mutex<()>,
    opening: Mutex<()>,
    panel_point: Mutex<POINT>,
    last_hide: Mutex<Option<Instant>>,
    page: Mutex<String>,
    selection: Mutex<String>,
    warning: Mutex<String>,
    wheel_delta: AtomicI32,
}

fn work(
    app: &AppHandle,
    f: impl FnOnce(&AppHandle, &Desktop) -> Result<(), String> + Send + 'static,
) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(state) = app.try_state::<Desktop>()
            && let Err(e) = f(&app, &state)
        {
            state.engine.error(e);
        }
    });
}

fn taskbar_dark() -> bool {
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        .ok()
        .and_then(|k| k.get_value::<u32, _>("SystemUsesLightTheme").ok())
        != Some(1)
}

fn icon() -> tauri::Result<Image<'static>> {
    let data: &[u8] = if taskbar_dark() {
        include_bytes!("../icons/tray-dark.png")
    } else {
        include_bytes!("../icons/tray-light.png")
    };
    Image::from_bytes(data)
}

fn tray_menu(app: &AppHandle, lang: &str) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::new(app)?;
    for (id, cn, en) in [
        ("open", "打开映昼", "Open Raymere"),
        ("panel", "调节亮度", "Quick controls"),
        ("scan", "重新检测显示器", "Detect displays"),
        ("-", "", ""),
        ("pause", "暂停或恢复自动调节", "Pause or resume automation"),
        ("sleep", "让所有屏幕休眠", "Sleep all displays"),
        ("-", "", ""),
        ("quit", "退出映昼", "Quit Raymere"),
    ] {
        if id == "-" {
            menu.append(&PredefinedMenuItem::separator(app)?)?;
        } else {
            menu.append(&MenuItem::with_id(
                app,
                id,
                crate::locale::tr(lang, cn, en),
                true,
                None::<&str>,
            )?)?;
        }
    }
    Ok(menu)
}

fn toggle_pause(engine: &Engine) {
    let paused =
        engine.status.lock().paused_until > time::OffsetDateTime::now_utc().unix_timestamp();
    engine.pause(if paused { 0 } else { 60 });
}

fn tray_rect(rect: tauri::Rect) -> RECT {
    let pos = rect.position.to_physical::<i32>(1.);
    let size = rect.size.to_physical::<u32>(1.);
    RECT {
        left: pos.x - 3,
        top: pos.y - 3,
        right: pos.x + size.width as i32 + 3,
        bottom: pos.y + size.height as i32 + 3,
    }
}

fn main_title(lang: &str, demo: bool) -> String {
    let name = crate::locale::app_name(lang);
    if demo {
        format!("{name} · {}", crate::locale::tr(lang, "演示", "Demo"))
    } else {
        name.into()
    }
}
pub(crate) fn panel_title(lang: &str) -> String {
    format!(
        "{} · {}",
        crate::locale::app_name(lang),
        crate::locale::tr(lang, "快速调节", "Quick controls")
    )
}

fn create_tray(app: &AppHandle, settings: &Settings, demo: bool) -> tauri::Result<()> {
    let menu = tray_menu(app, &settings.language)?;
    TrayIconBuilder::with_id("luma")
        .menu(&menu)
        .icon(icon()?)
        .tooltip(main_title(&settings.language, demo))
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            let app = tray.app_handle();
            let state = app.state::<Desktop>();
            match event {
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    position,
                    ..
                } => {
                    if state
                        .last_hide
                        .lock()
                        .is_some_and(|t| t.elapsed() < Duration::from_millis(180))
                    {
                        return;
                    }
                    let point = POINT {
                        x: position.x as i32,
                        y: position.y as i32,
                    };
                    work(app, move |app, state| open_panel(app, state, point, true));
                }
                TrayIconEvent::Click {
                    button: MouseButton::Middle,
                    button_state: MouseButtonState::Up,
                    ..
                } => work(app, |app, state| open_main(app, state, "home")),
                TrayIconEvent::Enter { rect, .. } if state.engine.settings().wheel => {
                    native::hover(Some(tray_rect(rect)));
                }
                TrayIconEvent::Leave { .. } => native::hover(None),
                _ => {}
            }
        })
        .on_menu_event(|app, event| {
            let id = event.id().as_ref().to_string();
            work(app, move |app, state| {
                match id.as_str() {
                    "open" => return open_main(app, state, "home"),
                    "panel" => return open_panel(app, state, native::cursor(), false),
                    "scan" => state.engine.rescan(),
                    "pause" => toggle_pause(&state.engine),
                    "sleep" if !state.engine.demo => native::sleep_displays(),
                    "quit" => quit_app(app, state),
                    _ => {}
                }
                Ok(())
            });
        })
        .build(app)?;
    Ok(())
}

fn tooltip(engine: &Engine) -> String {
    let cfg = engine.settings();
    let mut message = main_title(&cfg.language, engine.demo);
    if engine.status.lock().paused_until > time::OffsetDateTime::now_utc().unix_timestamp() {
        message.push_str(" · ");
        message.push_str(crate::locale::tr(&cfg.language, "自动调节已暂停", "Paused"));
    }
    let snapshot = engine.snapshot();
    let mut ordered: Vec<_> = snapshot.devices.iter().collect();
    ordered.sort_by_key(|d| cfg.monitors.get(&d.info.id).map_or(0, |m| m.order));
    for d in ordered {
        if cfg.monitors.get(&d.info.id).is_some_and(|m| m.hidden) {
            continue;
        }
        let name = snapshot.display_name(&cfg, d);
        let mut short = name
            .chars()
            .filter(|v| !v.is_control())
            .take(27)
            .collect::<String>();
        if name.chars().count() > 27 {
            short.push('…');
        }
        let n = d.brightness.map_or("—".into(), |v| format!("{v}%"));
        let line = format!("\n{short}   {n}");
        if message.encode_utf16().count() + line.encode_utf16().count() > 123 {
            message.push_str("\n…");
            break;
        }
        message.push_str(&line);
    }
    message
}

fn system_event(app: &AppHandle, event: native::Event) -> Result<(), String> {
    let state = app.state::<Desktop>();
    let engine = &state.engine;
    match event {
        native::Event::Tooltip => {
            if let Some(tray) = app.tray_by_id("luma") {
                let _ = tray.set_tooltip(Some(tooltip(engine)));
            }
        }
        native::Event::Topology { resumed } => {
            if !engine.demo {
                if resumed {
                    engine.resume_pending.store(true, Ordering::Release);
                }
                engine.rescan();
            }
        }
        native::Event::Theme => {
            if let Some(tray) = app.tray_by_id("luma") {
                let _ = tray.set_icon(icon().ok());
            }
        }
        native::Event::Clock => {
            engine.automation_reset.store(true, Ordering::Release);
            engine.wake.notify();
        }
        native::Event::Reclaim => {
            let _guard = state.opening.lock();
            if let Some(panel) = app.get_webview_window("panel")
                && !panel.is_visible().unwrap_or(true)
                && engine.settings().keep_warm >= 0
            {
                let _ = panel.destroy();
            }
        }
        native::Event::Wheel(delta, fine) => {
            let s = engine.settings();
            if !s.wheel {
                native::hover(None);
                return Ok(());
            }
            let previous = state.wheel_delta.load(Ordering::Relaxed);
            let total = if previous.signum() == delta.signum() {
                previous + delta
            } else {
                delta
            };
            state.wheel_delta.store(total % 120, Ordering::Relaxed);
            let steps = total / 120;
            if steps != 0 {
                let offset = s.scroll_amount(steps, fine).clamp(-100, 100) as i16;
                let target = Target::configured(&s.wheel_target);
                cli::act(engine, &target, &Action::Offset(offset))?;
                if s.osd {
                    cli::osd(engine, &target);
                }
            }
        }
    }
    Ok(())
}

/// Request cache eviction while a window is inactive. On an older WebView2
/// runtime the newer interface is simply absent. Keep the renderer responsive
/// to messages and restore the normal target before interacting again.
fn webview_memory(window: &WebviewWindow, active: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
        ICoreWebView2_19,
    };
    use windows::core::Interface;
    let level = if active {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
    } else {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
    };
    // with_webview executes on the owner STA. Never move COM pointers onto
    // the hardware workers or retain them past the native window lifetime.
    let _ = window.with_webview(move |platform| unsafe {
        if let Ok(core) = platform.controller().CoreWebView2()
            && let Ok(modern) = core.cast::<ICoreWebView2_19>()
        {
            let _ = modern.SetMemoryUsageTargetLevel(level);
        }
    });
}

// Both WebViews share a browser process, so keep their environment options
// identical for the lifetime of the application. Never change global Edge flags.
static WEBVIEW_ARGS: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
fn webview_args() -> &'static str {
    WEBVIEW_ARGS.get().copied().unwrap_or(DEFAULT_ARGS)
}
const DEFAULT_ARGS: &str = "--enable-low-end-device-mode --js-flags=--optimize-for-size";
const ECO_ARGS: &str = "--enable-low-end-device-mode --js-flags=--optimize-for-size --disable-gpu";

fn hide_panel(window: &WebviewWindow, state: &Desktop) {
    if !window.is_visible().unwrap_or(false) {
        return;
    }
    *state.last_hide.lock() = Some(Instant::now());
    let _ = window.hide();
    webview_memory(window, false);
    native::reclaim_after(state.engine.settings().keep_warm);
}

fn position_panel(window: &WebviewWindow, state: &Desktop, height: f64) -> Result<(), String> {
    let p = *state.panel_point.lock();
    let (area, scale) = native::work_area(p);
    let px = |v: f64| (v * scale).round() as i32;
    let gap = px(12.);
    let width = px(384.).min(area.right - area.left - 2 * gap).max(1);
    let height = px(height.clamp(165., 900.))
        .min(area.bottom - area.top - 2 * gap)
        .max(1);
    let left = (p.x - width / 2).clamp(
        area.left + gap,
        (area.right - width - gap).max(area.left + gap),
    );
    let top = if p.y < (area.top + area.bottom) / 2 {
        area.top + gap
    } else {
        area.bottom - height - gap
    };
    window
        .set_position(PhysicalPosition::new(left, top))
        .map_err(|e| e.to_string())?;
    window
        .set_size(PhysicalSize::new(width as u32, height as u32))
        .map_err(|e| e.to_string())
}

fn reveal(win: &WebviewWindow) -> Result<(), String> {
    if win.is_minimized().unwrap_or(false) {
        let _ = win.unminimize();
    }
    win.show().map_err(|e| e.to_string())?;
    win.set_focus().map_err(|e| e.to_string())
}

fn open_panel(app: &AppHandle, state: &Desktop, point: POINT, toggle: bool) -> Result<(), String> {
    if state.engine.settings().native_panel && quick::supported() {
        let handle = app.clone();
        let native = quick::open(state.engine.clone(), point, toggle, move |event| {
            if matches!(event, quick::Event::Hidden) {
                *handle.state::<Desktop>().last_hide.lock() = Some(Instant::now());
                return;
            }
            work(&handle, move |app, state| match event {
                quick::Event::Navigate(page, id) => {
                    if let Some(id) = id {
                        *state.selection.lock() = id.clone();
                        let _ = app.emit_to("main", "display-selected", id);
                    }
                    open_main(app, state, page)
                }
                quick::Event::Link => link(app, state),
                quick::Event::Hdr(request) => {
                    let result = switch_hdr(
                        &state.engine,
                        &request.id,
                        request.generation,
                        request.enabled,
                    );
                    if result.is_err() {
                        quick::hdr_failed();
                    }
                    result
                }
                quick::Event::Fallback(point) => open_web_panel(app, state, point, false),
                quick::Event::Hidden => Ok(()),
            });
        });
        if native.is_ok() {
            return Ok(());
        }
    }
    open_web_panel(app, state, point, toggle)
}

fn open_web_panel(
    app: &AppHandle,
    state: &Desktop,
    point: POINT,
    toggle: bool,
) -> Result<(), String> {
    let _guard = state.opening.lock();
    *state.panel_point.lock() = point;
    native::reclaim_after(-1);
    if let Some(win) = app.get_webview_window("panel") {
        if toggle && win.is_visible().unwrap_or(false) {
            hide_panel(&win, state);
            return Ok(());
        }
        let h = win.inner_size().map_or(320., |s| {
            f64::from(s.height) / win.scale_factor().unwrap_or(1.)
        });
        position_panel(&win, state, h)?;
        webview_memory(&win, true);
        let _ = win.emit("panel-opened", ());
        reveal(&win)?;
    } else {
        let win = WebviewWindowBuilder::new(app, "panel", WebviewUrl::App("index.html".into()))
            .additional_browser_args(webview_args())
            .title(panel_title(&state.engine.settings().language))
            .inner_size(384., 340.)
            .decorations(false)
            .resizable(false)
            .shadow(true)
            .skip_taskbar(true)
            .visible(false)
            .focused(false)
            .always_on_top(true)
            .disable_drag_drop_handler()
            .build()
            .map_err(|e| e.to_string())?;
        let handle = app.clone();
        win.on_window_event(move |event| {
            if matches!(event, WindowEvent::Focused(false))
                && let Some(window) = handle.get_webview_window("panel")
            {
                hide_panel(&window, &handle.state::<Desktop>());
            }
        });
    }
    if !state.engine.demo {
        state.engine.refresh();
    }
    Ok(())
}

fn open_main(app: &AppHandle, state: &Desktop, page: &str) -> Result<(), String> {
    quick::dismiss();
    let _guard = state.opening.lock();
    *state.page.lock() = page.to_string();
    if let Some(window) = app.get_webview_window("panel") {
        hide_panel(&window, state);
    }
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.emit("navigate", page);
        reveal(&window)?;
    } else {
        let win = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
            .additional_browser_args(webview_args())
            .title(main_title(
                &state.engine.settings().language,
                state.engine.demo,
            ))
            .inner_size(1010., 728.)
            .min_inner_size(700., 506.)
            .center()
            .prevent_overflow_with_margin(tauri::LogicalSize::new(32., 32.))
            .decorations(false)
            .shadow(true)
            .visible(false)
            .disable_drag_drop_handler()
            .build()
            .map_err(|e| e.to_string())?;
        let mut icons = native::WindowIcons::default();
        if let (Ok(hwnd), Ok(scale)) = (win.hwnd(), win.scale_factor()) {
            icons.refresh(hwnd, scale);
        }
        let icons = Mutex::new(icons);
        let handle = app.clone();
        win.on_window_event(move |event| {
            if let WindowEvent::ScaleFactorChanged { scale_factor, .. } = event
                && let Some(window) = handle.get_webview_window("main")
                && let Ok(hwnd) = window.hwnd()
            {
                icons.lock().refresh(hwnd, *scale_factor);
            }
            if let WindowEvent::Focused(active) = event
                && let Some(window) = handle.get_webview_window("main")
            {
                webview_memory(&window, *active);
            }
        });
    }
    if !state.engine.demo {
        state.engine.refresh();
    }
    Ok(())
}

fn bindings(settings: &Settings) -> Result<HashSet<Shortcut>, String> {
    let mut keys = HashSet::new();
    for k in settings.shortcuts.iter().filter(|k| k.enabled) {
        let hotkey =
            Shortcut::from_str(&k.keys).map_err(|_| format!("shortcut.invalid {}", k.keys))?;
        if hotkey.mods.is_empty() || !keys.insert(hotkey) {
            return Err(format!("shortcut.invalid {}", k.keys));
        }
    }
    Ok(keys)
}

/// Register new keys before removing old ones. A conflict leaves the user's
/// previous bindings intact, even if only the last requested key conflicted.
fn bind(app: &AppHandle, old: &Settings, new: &Settings) -> Result<(), String> {
    let before = bindings(old)?;
    let after = bindings(new)?;
    let manager = app.global_shortcut();
    let mut added = Vec::new();
    for key in after.difference(&before) {
        if manager.register(*key).is_err() {
            for k in added {
                let _ = manager.unregister(k);
            }
            return Err(format!("shortcut.conflict {key}"));
        }
        added.push(*key);
    }
    for key in before.difference(&after) {
        let _ = manager.unregister(*key);
    }
    Ok(())
}

fn persist(app: &AppHandle, state: &Desktop, settings: Settings) -> Result<(), String> {
    settings.validate()?;
    let old = state.engine.settings();
    if !state.engine.demo {
        bind(app, &old, &settings)?;
        if let Err(e) = config::atomic_save(&config::data_dir().join("settings.json"), &settings) {
            let _ = bind(app, &settings, &old);
            return Err(e);
        }
    } else {
        bindings(&settings)?;
    }
    let language_changed = settings.language != old.language;
    if language_changed {
        if let Some(win) = app.get_webview_window("main") {
            let _ = win.set_title(&main_title(&settings.language, state.engine.demo));
        }
        if let Some(win) = app.get_webview_window("panel") {
            let _ = win.set_title(&panel_title(&settings.language));
        }
    }
    if language_changed
        && let (Some(tray), Ok(menu)) = (app.tray_by_id("luma"), tray_menu(app, &settings.language))
    {
        let _ = tray.set_menu(Some(menu));
    }
    if !settings.wheel {
        native::hover(None);
    }
    if settings.keep_warm != old.keep_warm
        && app
            .get_webview_window("panel")
            .is_some_and(|w| !w.is_visible().unwrap_or(true))
    {
        native::reclaim_after(settings.keep_warm);
    }
    let renderer_changed = settings.native_panel != old.native_panel;
    let warm_changed = settings.keep_warm != old.keep_warm;
    if renderer_changed {
        quick::dismiss();
        if let Some(panel) = app.get_webview_window("panel") {
            let _ = panel.destroy();
        }
    }
    state.engine.configure(settings);
    if language_changed {
        native::refresh_tooltip();
    }
    if renderer_changed || warm_changed {
        quick::reclaim();
    }
    Ok(())
}

fn link(app: &AppHandle, state: &Desktop) -> Result<(), String> {
    let _lock = state.update.lock();
    let mut s = (*state.engine.settings()).clone();
    s.linked = !s.linked;
    persist(app, state, s)
}

fn shortcut(app: &AppHandle, state: &Desktop, key: Shortcut) -> Result<(), String> {
    let engine = &state.engine;
    let settings = engine.settings();
    let Some(k) = settings
        .shortcuts
        .iter()
        .find(|k| k.enabled && k.keys.parse::<Shortcut>().ok() == Some(key))
    else {
        return Ok(());
    };
    let target = Target::configured(&k.target);
    let action = match k.action.as_str() {
        "up" => Action::Offset(i16::from(k.value)),
        "down" => Action::Offset(-i16::from(k.value)),
        "set" => Action::Set(k.value),
        "preset" => Action::Preset(k.preset.clone()),
        "cycle" => Action::NextPreset,
        "panel" => return open_panel(app, state, native::cursor(), true),
        "link" => return link(app, state),
        "sleep" => {
            if !engine.demo {
                native::sleep_displays();
            }
            return Ok(());
        }
        "pause" => {
            toggle_pause(engine);
            return Ok(());
        }
        _ => return Err("shortcut.invalid".into()),
    };
    cli::act(engine, &target, &action)?;
    if settings.osd {
        cli::osd(engine, &target);
    }
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bootstrap {
    snapshot: Snapshot,
    settings: Settings,
    automation: AutoStatus,
    demo: bool,
    page: String,
    selection: String,
    autostart: bool,
    warning: String,
}

#[tauri::command]
fn initial(app: AppHandle, state: State<'_, Desktop>) -> Bootstrap {
    Bootstrap {
        snapshot: state.engine.snapshot(),
        settings: (*state.engine.settings()).clone(),
        automation: state.engine.status.lock().clone(),
        demo: state.engine.demo,
        page: state.page.lock().clone(),
        selection: state.selection.lock().clone(),
        autostart: !state.engine.demo && app.autolaunch().is_enabled().unwrap_or(false),
        warning: state.warning.lock().clone(),
    }
}

#[tauri::command]
async fn window_ready(
    window: WebviewWindow,
    state: State<'_, Desktop>,
    height: f64,
) -> Result<(), String> {
    if window.label() == "panel" {
        position_panel(&window, &state, height)?;
    }
    reveal(&window)
}

#[tauri::command]
async fn panel_height(
    window: WebviewWindow,
    state: State<'_, Desktop>,
    height: f64,
) -> Result<(), String> {
    if window.label() == "panel" {
        position_panel(&window, &state, height)?;
    }
    Ok(())
}

#[tauri::command]
async fn open(
    app: AppHandle,
    state: State<'_, Desktop>,
    page: String,
    id: Option<String>,
) -> Result<(), String> {
    if let Some(id) = id {
        *state.selection.lock() = id.clone();
        let _ = app.emit_to("main", "display-selected", id);
    }
    if page == "panel" {
        open_panel(&app, &state, native::cursor(), false)
    } else {
        open_main(&app, &state, &page)
    }
}

#[tauri::command]
fn dismiss(window: WebviewWindow, state: State<'_, Desktop>) {
    if window.label() == "panel" {
        hide_panel(&window, &state);
    }
}

#[tauri::command]
fn brightness(state: State<'_, Desktop>, levels: Levels, generation: u64) -> Result<(), String> {
    state.engine.apply_for(&levels, true, Some(generation))
}

#[tauri::command]
fn control(
    state: State<'_, Desktop>,
    id: String,
    feature: u16,
    value: Option<u32>,
    generation: u64,
) -> Result<(), String> {
    state.engine.control_for(&id, feature, value, generation)
}

#[tauri::command]
async fn set_hdr(
    state: State<'_, Desktop>,
    id: String,
    generation: u64,
    enabled: bool,
) -> Result<(), String> {
    let engine = state.engine.clone();
    tauri::async_runtime::spawn_blocking(move || switch_hdr(&engine, &id, generation, enabled))
        .await
        .map_err(|e| e.to_string())?
}

fn switch_hdr(
    engine: &Arc<Engine>,
    id: &str,
    generation: u64,
    enabled: bool,
) -> Result<(), String> {
    if engine.demo {
        return Err("preview.only".into());
    }
    let info = engine.begin_hdr(id, generation, enabled)?;
    let result = crate::hardware::set_hdr(&info, enabled);
    // Even an unconfirmed request may have changed the physical path.
    engine.finish_hdr();
    result
}

#[tauri::command]
fn identify(state: State<'_, Desktop>, id: String) -> Result<(), String> {
    let snapshot = state.engine.snapshot();
    let d = snapshot
        .devices
        .iter()
        .find(|d| d.info.id == id)
        .ok_or("device.none")?;
    let info = &d.info;
    let point = if state.engine.demo {
        native::cursor()
    } else {
        POINT {
            x: info.x + info.width / 2,
            y: info.y + info.height / 2,
        }
    };
    let title = snapshot.display_name(&state.engine.settings(), d);
    let detail = format!(
        "{}  ·  {} × {}  ·  {} Hz",
        info.connector, info.width, info.height, info.refresh
    );
    native::identify(point, title, detail);
    Ok(())
}

#[tauri::command]
fn rescan(state: State<'_, Desktop>) {
    state.engine.rescan();
}

#[tauri::command]
fn snapshot(state: State<'_, Desktop>) -> Snapshot {
    state.engine.snapshot()
}

#[tauri::command]
fn refresh(state: State<'_, Desktop>) {
    state.engine.refresh();
}

#[tauri::command]
fn preset(state: State<'_, Desktop>, id: String) -> Result<(), String> {
    state.engine.preset(&id, true)
}

#[tauri::command]
fn pause(state: State<'_, Desktop>, minutes: u16) {
    state.engine.pause(minutes.min(1440));
}

#[tauri::command]
fn sleep_all(state: State<'_, Desktop>) {
    if !state.engine.demo {
        native::sleep_displays();
    }
}

#[tauri::command]
async fn save(app: AppHandle, settings: Settings) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Desktop>();
        let _lock = state.update.lock();
        persist(&app, &state, settings)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn autostart(app: AppHandle, state: State<'_, Desktop>, enabled: bool) -> Result<(), String> {
    if state.engine.demo {
        return Err("preview.only".into());
    }
    let manager = app.autolaunch();
    if enabled {
        manager.enable()
    } else {
        manager.disable()
    }
    .map_err(|e| e.to_string())
}

fn choose_json(
    window: &WebviewWindow,
    save: bool,
    lang: &str,
) -> Result<Option<std::path::PathBuf>, String> {
    use std::{ffi::OsString, mem::size_of, os::windows::ffi::OsStringExt};
    use windows::{
        Win32::UI::Controls::Dialogs::*,
        core::{PWSTR, w},
    };
    let brand = crate::locale::app_name(lang);
    let filter: Vec<u16> = format!("{brand} (*.json)\0*.json\0\0")
        .encode_utf16()
        .collect();
    let mut path = vec![0u16; 32768];
    if save {
        let name: Vec<_> = format!("{brand}.json").encode_utf16().collect();
        path[..name.len()].copy_from_slice(&name);
    }
    let mut data = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: window.hwnd().map_err(|e| e.to_string())?,
        lpstrFile: PWSTR(path.as_mut_ptr()),
        lpstrFilter: windows::core::PCWSTR(filter.as_ptr()),
        nMaxFile: path.len() as u32,
        lpstrDefExt: w!("json"),
        Flags: OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | if save {
                OFN_OVERWRITEPROMPT
            } else {
                OFN_FILEMUSTEXIST
            },
        ..Default::default()
    };
    let chosen = unsafe {
        if save {
            GetSaveFileNameW(&mut data)
        } else {
            GetOpenFileNameW(&mut data)
        }
    };
    if !chosen.as_bool() {
        let code = unsafe { CommDlgExtendedError() };
        return if code.0 == 0 {
            Ok(None)
        } else {
            Err(format!("File picker: {}", code.0))
        };
    }
    let len = path
        .iter()
        .position(|ch| *ch == 0)
        .ok_or("settings.general")?;
    let path = std::path::PathBuf::from(OsString::from_wide(&path[..len]));
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
    {
        return Err("settings.general".into());
    }
    Ok(Some(path))
}

#[tauri::command]
async fn export_config(window: WebviewWindow, state: State<'_, Desktop>) -> Result<bool, String> {
    let settings = state.engine.settings();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = choose_json(&window, true, &settings.language)? else {
            return Ok(false);
        };
        let data = serde_json::to_vec_pretty(settings.as_ref()).map_err(|e| e.to_string())?;
        std::fs::write(path, data).map_err(|e| e.to_string())?;
        Ok(true)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn import_config(
    window: WebviewWindow,
    state: State<'_, Desktop>,
) -> Result<Option<serde_json::Value>, String> {
    let lang = state.engine.settings().language.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = choose_json(&window, false, &lang)? else {
            return Ok(None);
        };
        if std::fs::metadata(&path).map_err(|e| e.to_string())?.len() > 1_048_576 {
            return Err("settings.general".into());
        }
        use std::io::Read;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .and_then(|f| f.take(1_048_577).read_to_end(&mut bytes))
            .map_err(|e| e.to_string())?;
        config::import(&bytes).map(Some)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn quit_app(app: &AppHandle, state: &Desktop) {
    if state.engine.wait_ready(Duration::from_millis(900)) {
        automation::save_on_exit(&state.engine);
    }
    app.exit(0);
}

#[tauri::command]
async fn quit(app: AppHandle, state: State<'_, Desktop>) -> Result<(), String> {
    quit_app(&app, &state);
    Ok(())
}

fn handle_args(app: &AppHandle, args: Args) {
    work(app, move |app, state| {
        if args.demo != state.engine.demo {
            return Err("preview.only".into());
        }
        if args.action.is_some() || args.overlay {
            if !state.engine.wait_discovered(Duration::from_secs(8)) {
                return Err("device.timeout".into());
            }
            let target = args.target.unwrap_or(Target::All);
            if let Some(action) = &args.action {
                cli::act(&state.engine, &target, action)?;
            }
            if args.overlay {
                cli::osd(&state.engine, &target);
            }
        }
        if args.panel {
            open_panel(app, state, native::cursor(), false)?;
        } else if !args.background && !args.overlay && args.action.is_none() {
            open_main(app, state, "home")?;
        }
        Ok(())
    });
}

pub fn run(args: Args) {
    let mut context = tauri::generate_context!();
    if args.demo {
        context.config_mut().identifier = "app.lumatray.preview".into();
    }
    let instance = tauri_plugin_single_instance::init(|app, args, _| {
        if let Ok(args) = Args::parse(args.into_iter().skip(1)) {
            handle_args(app, args);
        }
    });
    let keys = tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, key, event| {
            if event.state == ShortcutState::Pressed {
                let key = *key;
                work(app, move |app, state| shortcut(app, state, key));
            }
        })
        .build();
    let built = tauri::Builder::default()
        .plugin(instance)
        .plugin(keys)
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .arg("--silent")
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            initial,
            window_ready,
            panel_height,
            open,
            dismiss,
            brightness,
            control,
            identify,
            set_hdr,
            rescan,
            snapshot,
            refresh,
            preset,
            pause,
            sleep_all,
            save,
            autostart,
            export_config,
            import_config,
            quit,
        ])
        .setup(move |app| {
            let handle = app.handle().clone();
            let mut warning = String::new();
            let mut settings = if args.demo {
                Settings::default()
            } else {
                let path = config::data_dir().join("settings.json");
                config::load(&path).unwrap_or_else(|error| {
                    warning = format!("settings.load {error}");
                    let _ = std::fs::copy(&path, path.with_extension("bak"));
                    Settings::default()
                })
            };
            if let Err(error) = bind(app.handle(), &Settings::default(), &settings) {
                warning = error;
                for item in &mut settings.shortcuts {
                    item.enabled = false;
                }
            }
            let _ = WEBVIEW_ARGS.set(if settings.eco_mode {
                ECO_ARGS
            } else {
                DEFAULT_ARGS
            });
            let engine = Engine::new(settings.clone(), args.demo, move |notice| match notice {
                Notice::Devices(snapshot) => {
                    quick::changed();
                    native::refresh_tooltip();
                    let _ = handle.emit("monitors", &snapshot);
                }
                Notice::Settings(settings) => {
                    quick::changed();
                    let _ = handle.emit("settings", &settings);
                }
                Notice::Automation(status) => {
                    quick::changed();
                    native::refresh_tooltip();
                    let _ = handle.emit("automation", &status);
                }
                Notice::Error(error) => {
                    eprintln!("{error}");
                    let _ = handle.emit("failure", error);
                }
            });
            app.manage(Desktop {
                engine: engine.clone(),
                update: Mutex::new(()),
                opening: Mutex::new(()),
                panel_point: Mutex::default(),
                last_hide: Mutex::default(),
                page: Mutex::new("home".into()),
                selection: Mutex::new(String::new()),
                warning: Mutex::new(warning),
                wheel_delta: AtomicI32::new(0),
            });
            create_tray(app.handle(), &settings, args.demo)?;
            let h = app.handle().clone();
            native::start(move |event| {
                if let Err(e) = system_event(&h, event) {
                    h.state::<Desktop>().engine.error(e);
                }
            })?;
            automation::start(&engine);
            engine.rescan();
            handle_args(app.handle(), args);
            Ok(())
        })
        .build(context)
        .expect("Raymere setup failed");
    built.run(|_, event| {
        if let tauri::RunEvent::ExitRequested {
            code: None, api, ..
        } = event
        {
            api.prevent_exit();
        }
    });
}

#[cfg(test)]
mod branding_tests {
    use super::*;
    #[test]
    fn native_window_names_follow_the_current_language() {
        for (lang, name) in [
            ("zh", "映昼"),
            ("zh-TW", "映晝"),
            ("en", "Raymere"),
            ("fr", "Raymere"),
        ] {
            assert_eq!(main_title(lang, false), name);
            assert!(main_title(lang, true).starts_with(&format!("{name} · ")));
            assert!(panel_title(lang).starts_with(&format!("{name} · ")));
        }
    }
}
