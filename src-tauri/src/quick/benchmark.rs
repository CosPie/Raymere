//! Exercise the same hit-test, engine, layout and Direct2D path as the
//! native panel on a hidden HWND. No foreground change or physical DDC I/O.
//! EndDraw is a CPU submission boundary, not a compositor / photon metric.
use super::{Action, Popup, create, native};
use crate::{config::Settings, engine::Engine, hardware::LIGHT};
use std::time::{Duration, Instant};
use windows::Win32::{
    System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx},
    UI::WindowsAndMessaging::DestroyWindow,
};

fn distribution(v: &mut [f64]) -> serde_json::Value {
    v.sort_by(f64::total_cmp);
    let q = |p: usize| (v[(v.len() * p).div_ceil(100) - 1] * 1000.).round() / 1000.;
    serde_json::json!({"p50":q(50),"p95":q(95),"p99":q(99),"max":q(100)})
}

pub fn benchmark() -> Result<(), String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let engine = Engine::new(
        Settings {
            linked: true,
            ..Default::default()
        },
        true,
        |_| {},
    );
    engine.rescan();
    if !engine.wait_ready(Duration::from_secs(3)) {
        return Err("Timed out creating virtual displays".into());
    }
    let start = Instant::now();
    let hwnd = create(false).map_err(|e| e.to_string())?;
    let mut p = Popup::new(hwnd, engine.clone(), Box::new(|_| {}));
    p.visible = true;
    p.point = native::cursor();
    p.reflow();
    p.paint().map_err(|e| e.to_string())?;
    let first = start.elapsed().as_secs_f64() * 1000.;
    let track = p
        .frame
        .targets
        .iter()
        .find(|t| matches!(&t.action,Action::Drag(ch) if ch.1==LIGHT))
        .ok_or("Missing slider")?
        .clone();
    let r = track.area;
    let at = |n: f32| (r.0 + 8.5 + (r.2 - 17.) * n / 100., r.1 + r.3 / 2.);
    if p.frame.at(at(72.)).is_none() {
        return Err("Slider not reachable".into());
    }
    p.drag_start = Some(engine.levels());
    p.dragging = Some(track);
    let mut inputs = Vec::new();
    let mut draws = Vec::new();
    let mut total = Vec::new();
    let begin = Instant::now();
    for i in 0..240 {
        let goal = if i == 239 {
            83.
        } else {
            ((i * 3) % 101) as f32
        };
        let t = Instant::now();
        p.movement(Some(at(goal)));
        let draw = Instant::now();
        p.paint().map_err(|e| e.to_string())?;
        let end = Instant::now();
        inputs.push((draw - t).as_secs_f64() * 1000.);
        draws.push((end - draw).as_secs_f64() * 1000.);
        total.push((end - t).as_secs_f64() * 1000.);
        let next = begin + Duration::from_micros((i + 1) * 1_000_000 / 120);
        std::thread::sleep(next.saturating_duration_since(Instant::now()));
    }
    let elapsed = begin.elapsed().as_secs_f64() * 1000.;
    if !engine.wait_ready(Duration::from_secs(3)) {
        return Err("Timed out settling display workers".into());
    }
    let snapshot = engine.snapshot();
    // A proportional drag starts at 72:48. Moving the first slider to
    // 83 gives round(83 * 48 / 72) = 55 on the second simulated display.
    let final_levels: Vec<_> = snapshot
        .devices
        .iter()
        .filter_map(|v| v.values.get(&LIGHT).map(|r| r.value))
        .collect();
    if final_levels != [83, 55] {
        return Err(format!(
            "Unexpected final levels after linked drag: {final_levels:?}"
        ));
    }
    let output = serde_json::json!({
        "simulated":true, "driverDelayMs":50, "events":total.len(), "targetHz":120,
        "renderer":"Direct2D software, hidden HWND", "scale":p.bounds.scale,
        "width":p.bounds.width,"height":p.bounds.height,
        "firstFrameMs":first,"elapsedMs":elapsed,"inputAndLayoutMs":distribution(&mut inputs),
        "drawMs":distribution(&mut draws),"totalMs":distribution(&mut total),
        "finalRaw":final_levels[0],"finalLevels":final_levels,"monitors":snapshot.devices.iter().map(|v|&v.stats).collect::<Vec<_>>(),
    });
    drop(p);
    unsafe {
        let _ = DestroyWindow(hwnd);
    }
    println!("{output}");
    Ok(())
}
