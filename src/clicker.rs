use crate::win::{self, MouseButton};
use crate::timer::HiResTimer;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub const MAX_CPS: f64 = 400.0;

#[derive(Clone)]
pub struct Stats {
    pub active: bool,
    pub cps: f64,
    pub clicks: u64,
    pub slots_dropped: u64,
    pub panic_fired: u64,
}

struct State {
    cps: f64,
    duty: f64,
    accuracy_mode: String,
    mode: String,
    button: String,
    vks: Vec<i32>,
    panic_vks: Vec<i32>,
    timer_held: bool,
    active: bool,
    rebinding: bool,
    running: bool,
    clicks: u64,
    slots_dropped: u64,
    panic_fired: u64,
    recent: VecDeque<f64>, // perf_counter seconds
    dry: bool,
}

pub struct Engine {
    inner: Arc<Mutex<State>>,
}

impl Engine {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(State {
                cps: 12.0,
                duty: 45.0,
                accuracy_mode: "normal".into(),
                mode: "toggle".into(),
                button: "left".into(),
                vks: vec![0x75],
                panic_vks: vec![0x77],
                timer_held: false,
                active: false,
                rebinding: false,
                running: false,
                clicks: 0,
                slots_dropped: 0,
                panic_fired: 0,
                recent: VecDeque::new(),
                dry: std::env::var_os("ASTRA_DRY_CLICK").is_some(),
            })),
        }
    }

    pub fn configure(&self, cfg: &serde_json::Value) {
        let mut s = self.inner.lock().unwrap();
        if let Some(v) = cfg.get("cps").and_then(|x| x.as_f64()) {
            s.cps = v.clamp(1.0, MAX_CPS);
        }
        if let Some(v) = cfg.get("duty").and_then(|x| x.as_f64()) {
            s.duty = v.clamp(5.0, 95.0);
        }
        if let Some(v) = cfg.get("accuracyMode").and_then(|x| x.as_str()) {
            let ultimate = v.eq_ignore_ascii_case("ultimate");
            if ultimate && !s.timer_held {
                /* Ultimate keeps the 1 ms multimedia timer for the app's lifetime (like Nile v4). */
                win::time_begin_period();
                s.timer_held = true;
            } else if !ultimate && s.timer_held {
                win::time_end_period();
                s.timer_held = false;
            }
            s.accuracy_mode = if ultimate { "ultimate".into() } else { "normal".into() };
        }
        if let Some(v) = cfg.get("mode").and_then(|x| x.as_str()) {
            if v == "toggle" || v == "hold" { s.mode = v.to_string(); }
        }
        if let Some(v) = cfg.get("button").and_then(|x| x.as_str()) {
            if v == "left" || v == "right" || v == "middle" { s.button = v.to_string(); }
        }
        if let Some(v) = cfg.get("vks").and_then(|x| x.as_array()) {
            let keys: Vec<i32> = v.iter().filter_map(|k| k.as_i64()).filter(|k| (1..=254).contains(k)).map(|k| k as i32).collect();
            if !keys.is_empty() { s.vks = keys; }
        } else if let Some(v) = cfg.get("vk").and_then(|x| x.as_i64()) {
            if (1..=254).contains(&v) { s.vks = vec![v as i32]; }
        }
        if let Some(v) = cfg.get("panicVks").and_then(|x| x.as_array()) {
            let keys: Vec<i32> = v.iter().filter_map(|k| k.as_i64()).filter(|k| (1..=254).contains(k)).map(|k| k as i32).collect();
            if !keys.is_empty() { s.panic_vks = keys; }
        } else if let Some(v) = cfg.get("panicVk").and_then(|x| x.as_i64()) {
            if (1..=254).contains(&v) { s.panic_vks = vec![v as i32]; }
        }
    }

    pub fn set_active(&self, on: bool) {
        self.inner.lock().unwrap().active = on;
    }
    pub fn set_rebinding(&self, on: bool) {
        self.inner.lock().unwrap().rebinding = on;
    }

    pub fn running(&self) -> bool {
        self.inner.lock().unwrap().running
    }

    pub fn stats(&self) -> Stats {
        let mut s = self.inner.lock().unwrap();
        let now = perf_now();
        let cutoff = now - 1.0;
        while s.recent.front().copied().unwrap_or(f64::MAX) < cutoff {
            s.recent.pop_front();
        }
        let n = s.recent.len();
        let mut cps = 0.0;
        if n >= 2 {
            let first = s.recent.front().copied().unwrap_or(now);
            let last = s.recent.back().copied().unwrap_or(now);
            let span = last - first;
            if span > 0.0 { cps = (n as f64 - 1.0) / span; }
        }
        Stats { active: s.active, cps: (cps * 100.0).round() / 100.0, clicks: s.clicks, slots_dropped: s.slots_dropped, panic_fired: s.panic_fired }
    }

    pub fn start(&self) {
        {
            let mut s = self.inner.lock().unwrap();
            if s.running { return; }
            s.running = true;
        }
        let clicker = Arc::clone(&self.inner);
        thread::Builder::new().name("astra-click".into()).spawn(move || click_loop(clicker)).unwrap();
        let binder = Arc::clone(&self.inner);
        thread::Builder::new().name("astra-bind".into()).spawn(move || bind_loop(binder)).unwrap();
        let panic = Arc::clone(&self.inner);
        thread::Builder::new().name("astra-panic".into()).spawn(move || panic_loop(panic)).unwrap();
    }

    pub fn stop(&self) {
        let mut s = self.inner.lock().unwrap();
        s.running = false;
        s.active = false;
        if s.timer_held {
            win::time_end_period();
            s.timer_held = false;
        }
    }
}

fn perf_now() -> f64 {
    // Use Instant via a global base? Simpler: use std::time::Instant::now() elapsed from process start.
    // We'll store base in a static.
    use std::sync::OnceLock;
    static BASE: OnceLock<Instant> = OnceLock::new();
    let base = BASE.get_or_init(Instant::now);
    base.elapsed().as_secs_f64()
}

fn hold_time(interval: f64, duty: f64) -> f64 {
    let hold = interval * duty / 100.0;
    let cap = (interval * 0.70).max(0.0002);
    hold.min(cap)
}

fn btn(s: &str) -> MouseButton {
    MouseButton::from_str(s)
}

fn click_loop(state: Arc<Mutex<State>>) {
    let timer = HiResTimer::new();
    let mut was_active = false;
    let mut boosted = false;
    let mut timer_period = false;
    let mut next_deadline = perf_now();
    loop {
        let running = state.lock().unwrap().running;
        if !running { break; }
        let active = {
            let s = state.lock().unwrap();
            s.active && !s.rebinding
        };
        if !active {
            if was_active {
                was_active = false;
                if timer_period { win::time_end_period(); timer_period = false; }
                if boosted { win::restore_normal_priority(); boosted = false; }
            }
            thread::sleep(Duration::from_millis(20));
            continue;
        }
        if !was_active {
            was_active = true;
            next_deadline = perf_now();
            win::time_begin_period();
            timer_period = true;
            boosted = win::set_time_critical();
        }
        let (target_cps, duty, button, dry) = {
            let s = state.lock().unwrap();
            (s.cps, s.duty, s.button.clone(), s.dry)
        };
        let interval = (1.0 / target_cps.clamp(1.0, MAX_CPS)).max(0.5 / target_cps);
        let hold = hold_time(interval, duty);

        if dry {
            if hold >= 0.0015 {
                let until = perf_now() + hold;
                wait_until_simple(&timer, until);
            }
            record_click(&state);
        } else if hold < 0.0015 {
            let b = btn(&button);
            if win::send_click(b) {
                record_click(&state);
            }
        } else {
            let b = btn(&button);
            if win::send_transition(b, true) {
                let until = perf_now() + hold;
                wait_until_simple(&timer, until);
                if win::send_transition(b, false) {
                    record_click(&state);
                }
            }
        }

        let now = perf_now();
        next_deadline += interval;
        if next_deadline <= now {
            let behind = now - next_deadline;
            let missed = (behind / interval).floor() as u64 + 1;
            next_deadline += interval * missed as f64;
            state.lock().unwrap().slots_dropped += missed;
        }
        wait_until_simple(&timer, next_deadline);
    }
    if timer_period { win::time_end_period(); }
    if boosted { win::restore_normal_priority(); }
}

fn next_deadline_unused(nd: &mut f64) -> f64 { *nd }

fn wait_until_simple(timer: &Option<HiResTimer>, deadline: f64) {
    while perf_now() < deadline {
        let w = (deadline - perf_now()).min(0.05);
        if w <= 0.0 { break; }
        let waited = timer.as_ref().map(|t| t.wait(Duration::from_secs_f64(w))).unwrap_or(false);
        if !waited { std::thread::sleep(std::time::Duration::from_secs_f64(w)); }
    }
}

fn record_click(state: &Arc<Mutex<State>>) {
    let now = perf_now();
    let mut s = state.lock().unwrap();
    s.clicks += 1;
    s.recent.push_back(now);
    let cutoff = now - 1.5;
    while s.recent.front().copied().unwrap_or(f64::MAX) < cutoff {
        s.recent.pop_front();
    }
}

/// True when every virtual key in the chord is down. An empty chord never fires.
fn chord_down(vks: &[i32], down: impl Fn(i32) -> bool) -> bool {
    !vks.is_empty() && vks.iter().all(|&v| down(v))
}

fn bind_loop(state: Arc<Mutex<State>>) {
    let mut was_pressed = false;
    loop {
        let running = state.lock().unwrap().running;
        if !running { break; }
        let rebinding = state.lock().unwrap().rebinding;
        if rebinding {
            was_pressed = false;
            thread::sleep(Duration::from_millis(30));
            continue;
        }
        let (vks, mode) = {
            let s = state.lock().unwrap();
            (s.vks.clone(), s.mode.clone())
        };
        let pressed = chord_down(&vks, win::is_vk_pressed);
        if mode == "toggle" {
            if pressed && !was_pressed {
                let mut s = state.lock().unwrap();
                s.active = !s.active;
            }
            was_pressed = pressed;
        } else {
            state.lock().unwrap().active = pressed;
        }
        thread::sleep(Duration::from_millis(10));
    }
}

fn panic_loop(state: Arc<Mutex<State>>) {
    let mut was_down = false;
    loop {
        let running = state.lock().unwrap().running;
        if !running { break; }
        thread::sleep(Duration::from_millis(30));
        let (panic_vks, rebinding) = {
            let s = state.lock().unwrap();
            (s.panic_vks.clone(), s.rebinding)
        };
        if rebinding { was_down = false; continue; }
        let down = chord_down(&panic_vks, win::is_vk_pressed);
        if down && !was_down {
            let mut s = state.lock().unwrap();
            s.panic_fired += 1;
            s.active = false;
        }
        was_down = down;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chord_fires_only_when_every_key_is_down() {
        let keys = [0x11, 0x75];
        assert!(!chord_down(&keys, |_| false));
        assert!(!chord_down(&keys, |v| v == 0x11));
        assert!(!chord_down(&[], |_| true));
        assert!(chord_down(&keys, |v| v == 0x11 || v == 0x75));
    }

    #[test]
    fn dry_engine_clicks_at_the_configured_rate() {
        let engine = Engine::new();
        engine.inner.lock().unwrap().dry = true;
        engine.configure(&serde_json::json!({ "cps": 20.0, "duty": 30.0, "accuracyMode": "ultimate" }));
        engine.start();
        engine.set_active(true);
        thread::sleep(Duration::from_millis(1300));
        let st = engine.stats();
        engine.set_active(false);
        engine.stop();
        assert!(st.active);
        assert!(st.clicks >= 20 && st.clicks <= 34, "clicks={}", st.clicks);
    }
}
