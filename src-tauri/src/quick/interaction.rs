use super::{
    Action, Event, HINT, Popup, TOAST, Target,
    layout::{Channel, Confirmation, extras},
};
use crate::hardware::{LIGHT, SDR};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

fn shift() -> bool {
    unsafe { GetKeyState(i32::from(VK_SHIFT.0)) < 0 }
}

impl Popup {
    pub(super) fn error(&mut self, key: &str) {
        let s = self.engine.settings();
        let tr = |cn, en| crate::locale::tr(&s.language, cn, en);
        let msg = match key {
            "preview.only" => tr(
                "演示模式不会更改系统设置",
                "Demo mode does not change system settings",
            ),
            "hdr.failed" => tr("Windows 无法切换 HDR", "Windows could not switch HDR"),
            "value.range" => tr("请输入 0 到 100 之间的值", "Enter a number from 0 to 100"),
            _ => tr(
                "操作失败，请重新检测显示器",
                "Adjustment failed. Detect displays again.",
            ),
        };
        self.toast = Some(msg.into());
        self.timer(TOAST, 2800);
        self.invalidate();
    }

    fn value(&self, channel: &Channel) -> Option<u8> {
        if let Some(v) = self.model.controls.get(channel) {
            return Some(*v);
        }
        let snapshot = self.engine.snapshot();
        let d = snapshot.devices.iter().find(|d| d.info.id == channel.0)?;
        if channel.1 == LIGHT {
            d.brightness
        } else {
            d.values.get(&channel.1).map(|v| v.percent())
        }
    }

    fn set(&mut self, ch: &Channel, v: u8) {
        if ch.1 == LIGHT {
            let levels = self
                .engine
                .slider_levels(&ch.0, v, self.drag_start.as_ref());
            if let Err(e) = self.engine.apply_for(&levels, true, Some(self.generation)) {
                self.error(&e);
            }
        } else {
            let snapshot = self.engine.snapshot();
            let Some(d) = snapshot.devices.iter().find(|d| d.info.id == ch.0) else {
                return;
            };
            let Some(range) = d.values.get(&ch.1) else {
                return;
            };
            let raw = range.scale(v);
            if !d.pending.contains_key(&ch.1) && range.value == raw && !d.errors.contains_key(&ch.1)
            {
                return;
            }
            if let Err(e) = self
                .engine
                .control_for(&ch.0, ch.1, Some(raw), self.generation)
            {
                self.error(&e);
            } else {
                self.model.controls.insert(ch.clone(), v);
            }
        }
        self.reflow();
    }

    fn nudge(&mut self, ch: &Channel, delta: i32) {
        if let Some(v) = self.value(ch) {
            self.set(ch, (i32::from(v) + delta).clamp(0, 100) as u8);
        }
    }

    fn commit(&mut self) {
        if let Some((channel, input)) = self.model.editing.take() {
            if !input.is_empty() {
                match input.parse::<u8>() {
                    Ok(v) if v <= 100 => self.set(&channel, v),
                    _ => self.error("value.range"),
                }
            }
            self.reflow();
        }
    }

    fn go(&mut self, page: &'static str, id: Option<String>) {
        self.hide();
        (self.output)(Event::Navigate(page, id));
    }

    fn activate(&mut self, action: Action) {
        match action {
            Action::Hide => self.hide(),
            Action::Home => self.go("home", None),
            Action::Settings => self.go("settings", None),
            Action::Automation => self.go("auto", None),
            Action::Scenes => self.go("presets", None),
            Action::Display(id) => self.go("displays", Some(id).filter(|v| !v.is_empty())),
            Action::Link => (self.output)(Event::Link),
            Action::MatchBrightness(source) => {
                if let Err(e) = self.engine.match_brightness(&source, self.generation) {
                    self.error(&e);
                }
            }
            Action::Refresh => self.engine.rescan(),
            Action::More(id) => {
                if !self.model.expanded.remove(&id) {
                    self.model.expanded.insert(id.clone());
                    let snapshot = self.engine.snapshot();
                    if let Some(d) = snapshot.devices.iter().find(|d| d.info.id == id) {
                        for code in extras(d) {
                            if code != SDR {
                                let _ = self.engine.control_for(&id, code, None, self.generation);
                            }
                        }
                    }
                }
            }
            Action::Scene(id) => {
                if let Err(e) = self.engine.preset(&id, true) {
                    self.error(&e);
                }
            }
            Action::Hdr(request) => {
                self.model.confirm = Some(Confirmation::Hdr(request));
                self.hovered = None;
                self.focused = None;
                self.hint = None;
            }
            Action::Input(ch) => self.model.editing = Some((ch, String::new())),
            Action::Drag(_) => {}
            Action::Sleep => {
                self.model.confirm = Some(Confirmation::Sleep);
                self.hovered = None;
                self.focused = None;
            }
            Action::Cancel => self.model.confirm = None,
            Action::Confirm => match self.model.confirm.take() {
                None => return,
                Some(_) if self.engine.demo => self.error("preview.only"),
                Some(Confirmation::Hdr(request)) => (self.output)(Event::Hdr(request)),
                Some(Confirmation::Sleep) => {
                    self.hide();
                    crate::native::sleep_displays();
                }
            },
        }
        self.reflow();
    }

    fn pos(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (
            x,
            y + if self.confirm.is_none() {
                self.scroll
            } else {
                0.
            },
        )
    }

    fn target(&self, xy: (f32, f32)) -> Option<Target> {
        let f = self.active();
        f.at(self.pos(xy)).and_then(|i| f.targets.get(i)).cloned()
    }

    pub(super) fn over(&self, xy: (f32, f32)) -> bool {
        self.dragging.is_some() || self.active().at(self.pos(xy)).is_some()
    }

    pub(super) fn movement(&mut self, xy: Option<(f32, f32)>) {
        if let Some((x, _)) = xy
            && self.dragging.is_some()
        {
            self.drag_to(x);
            return;
        }
        let hovered = xy.and_then(|v| self.active().at(self.pos(v)));
        if hovered != self.hovered {
            self.hovered = hovered;
            self.hint = None;
            let show = hovered.is_some_and(|i| !self.active().targets[i].hint.is_empty());
            self.timer(HINT, if show { 520 } else { 0 });
            self.invalidate();
        }
    }

    fn drag_to(&mut self, x: f32) {
        if let Some(Target {
            area,
            action: Action::Drag(ch),
            ..
        }) = &self.dragging
        {
            let v = area.value(x);
            if self.value(ch) != Some(v) {
                self.set(&ch.clone(), v);
            }
        }
    }

    pub(super) fn down(&mut self, xy: (f32, f32)) {
        self.timer(HINT, 0);
        self.hint = None;
        self.toast = None;
        self.focused = None;
        let target = self.target(xy);
        if let Some((ch, _)) = &self.model.editing
            && target
                .as_ref()
                .is_some_and(|t| t.action == Action::Input(ch.clone()))
        {
            return;
        }
        self.commit();
        if let Some(t) = target {
            unsafe {
                SetCapture(self.hwnd);
            }
            if matches!(t.action, Action::Drag(_)) {
                self.drag_start = Some(self.engine.levels());
                self.dragging = Some(t);
                self.hovered = None;
                self.drag_to(xy.0);
            } else {
                self.pressed = Some(t);
            }
        }
        self.invalidate();
    }

    pub(super) fn up(&mut self, xy: (f32, f32)) {
        self.drag_to(xy.0);
        self.dragging = None;
        self.drag_start = None;
        let pressed = self.pressed.take();
        unsafe {
            let _ = ReleaseCapture();
        }
        if let Some(t) = pressed
            && self.target(xy).is_some_and(|hit| hit.action == t.action)
        {
            self.activate(t.action);
        }
        if self.visible {
            self.movement(Some(xy));
        }
    }

    pub(super) fn wheel_steps(&mut self, ch: &Channel, delta: i32) -> i32 {
        let previous = self.wheel.take().filter(|(last, remaining, time)| {
            last == ch
                && remaining.signum() == delta.signum()
                && time.elapsed() < std::time::Duration::from_millis(300)
        });
        let total = delta + previous.map_or(0, |(_, remaining, _)| remaining);
        if total % 120 != 0 {
            self.wheel = Some((ch.clone(), total % 120, std::time::Instant::now()));
        }
        total / 120
    }

    pub(super) fn wheel(&mut self, xy: (f32, f32), delta: i32) {
        if self.confirm.is_some() || self.dragging.is_some() {
            return;
        }
        let hit = self.target(xy);
        if let Some(Action::Drag(ch) | Action::Input(ch)) = hit.map(|t| t.action) {
            let steps = self.wheel_steps(&ch, delta);
            if steps != 0 {
                self.commit();
                let amount = self.engine.settings().scroll_amount(steps, shift());
                self.nudge(&ch, amount);
            }
        } else {
            self.wheel = None;
            if self.max_scroll() <= 0. {
                return;
            }
            self.scroll = (self.scroll - delta as f32 * 0.5).clamp(0., self.max_scroll());
            self.movement(Some(xy));
            self.invalidate();
        }
    }

    fn tab(&mut self) {
        self.commit();
        let n = self.active().targets.len();
        if n == 0 {
            return;
        }
        let next = if shift() {
            self.focused.unwrap_or(0).checked_sub(1).unwrap_or(n - 1)
        } else {
            self.focused.map_or(0, |i| (i + 1) % n)
        };
        let next = next.min(n - 1);
        let target = &self.active().targets[next];
        let a = target.area;
        self.hint = matches!(target.action, Action::Display(_) | Action::Hdr(_)).then_some(next);
        self.focused = Some(next);
        if self.confirm.is_none() {
            if a.1 < self.scroll {
                self.scroll = (a.1 - 8.).max(0.);
            }
            if a.1 + a.3 > self.scroll + self.height() {
                self.scroll = (a.1 + a.3 + 8. - self.height()).min(self.max_scroll());
            }
        }
        self.invalidate();
    }

    pub(super) fn key(&mut self, key: VIRTUAL_KEY, repeat: bool) {
        self.timer(HINT, 0);
        self.hint = None;
        self.hovered = None;
        if key == VK_ESCAPE {
            if self.model.confirm.is_some() {
                self.activate(Action::Cancel);
            } else if self.model.editing.take().is_some() {
                self.reflow();
            } else {
                self.hide();
            }
            return;
        }
        if key == VK_TAB {
            self.tab();
            return;
        }
        if let Some((_, input)) = &mut self.model.editing {
            match key {
                VK_RETURN => {
                    self.commit();
                    return;
                }
                VK_BACK => {
                    input.pop();
                }
                _ => {
                    let digit = match key.0 {
                        48..=57 => (key.0 - 48) as u8,
                        96..=105 => (key.0 - 96) as u8,
                        _ => return,
                    };
                    if input.len() < 3 {
                        input.push(char::from(b'0' + digit));
                    }
                }
            }
            self.reflow();
            return;
        }
        let action = self
            .focused
            .and_then(|i| self.active().targets.get(i))
            .map(|t| t.action.clone());
        if key == VK_RETURN || key == VK_SPACE {
            if !repeat && let Some(a) = action {
                self.activate(a);
            }
            return;
        }
        if self.model.confirm.is_some() {
            return;
        }
        let channel = match action {
            Some(Action::Drag(ch) | Action::Input(ch)) => Some(ch),
            Some(_) => return,
            None => self.frame.targets.iter().find_map(|t| {
                if let Action::Drag(ch) = &t.action {
                    Some(ch.clone())
                } else {
                    None
                }
            }),
        };
        let Some(ch) = channel else {
            return;
        };
        let step = if shift() {
            i32::from(self.engine.settings().step)
        } else {
            1
        };
        match key {
            VK_UP | VK_RIGHT => self.nudge(&ch, step),
            VK_DOWN | VK_LEFT => self.nudge(&ch, -step),
            VK_HOME => self.set(&ch, 0),
            VK_END => self.set(&ch, 100),
            VK_PRIOR => self.nudge(&ch, 10),
            VK_NEXT => self.nudge(&ch, -10),
            _ => return,
        }
        self.focused = self
            .frame
            .targets
            .iter()
            .position(|t| matches!(&t.action,Action::Drag(k) if k==&ch));
        self.invalidate();
    }
}
