//! Drives the window headlessly: layout, navigation, search and controls.

use atmos::metrics::{History, Metric, Reading, State, Value};
use atmos::state::{HostInfo, LiveMetrics};
use atmos::{AppState, Hub, view};
use rune::{Env, Key, KeyEvent, Mods, Runtime};

/// Controls save by running `bin/atmosd`, found from the working directory, and it writes the
/// real `~/.config/atmos/settings.json`. Leave the package root so tests can't reach it.
fn app(state: AppState, size: (f32, f32)) -> Runtime<AppState> {
    std::env::set_current_dir(std::env::temp_dir()).unwrap();
    assert!(!std::path::Path::new("bin/atmosd").exists());
    let mut rt = Runtime::new(state, view, size, Env::new(true, 1.0));
    settle(&mut rt);
    rt
}

fn settle(rt: &mut Runtime<AppState>) {
    for _ in 0..90 {
        rt.frame(1.0 / 60.0);
    }
}

fn press(rt: &mut Runtime<AppState>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key}"));
    rt.pointer_down(x, y);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(x, y);
    settle(rt);
}

fn on(hub: Hub) -> AppState {
    AppState { active_hub: hub, backend_connected: true, ..AppState::default() }
}

fn reading(state: State, values: impl IntoIterator<Item = (String, f64)>) -> Reading {
    let reason = (state != State::Ok).then(|| "it broke".to_string());
    let values = values.into_iter().map(|(key, v)| (key, Value::Number(v))).collect();
    Reading { state, reason, at: 1, values, rows: Vec::new() }
}

fn single(state: State, value: Value) -> Reading {
    Reading { values: [(String::new(), value)].into(), ..reading(state, []) }
}

/// Monitor with `n` threads, thread i at i percent.
fn monitor(state: State, n: u32) -> AppState {
    let mut s = on(Hub::Monitor);
    s.metrics.put(Metric::CpuThreadUsage, reading(state, (0..n).map(|i| (i.to_string(), f64::from(i)))));
    s.metrics.put(Metric::CpuUsage, reading(state, [(String::new(), 12.4)]));
    s
}

fn texts(rt: &Runtime<AppState>) -> Vec<String> {
    rt.elements().into_iter().filter_map(|e| e.text).collect()
}

#[test]
fn threads_are_drawn_in_number_order() {
    for (count, width) in [(32, 560.0), (32, 1040.0), (128, 1040.0), (128, 560.0)] {
        let rt = app(monitor(State::Ok, count), (width, 1400.0));
        let elements = rt.elements();
        let rect = |n: u32| {
            let end = format!("/thread-{n}");
            elements.iter().find(|e| e.path.ends_with(&end)).unwrap_or_else(|| panic!("no thread {n}")).rect
        };
        for n in 1..count {
            let ([x0, y0, w, _], [x1, y1, ..]) = (rect(n - 1), rect(n));
            assert!(w >= 2.0, "{count} threads at {width}: bars are {w} wide");
            assert!(if n % 64 == 0 { y1 > y0 } else { y1 == y0 && x1 >= x0 + w }, "thread {n} is out of place");
        }
        assert!(texts(&rt).contains(&format!("12% in use across {count} threads")));
        for e in &elements {
            assert!(e.rect[0] >= -0.5 && e.rect[0] + e.rect[2] <= width + 0.5, "{} at {width}", e.path);
        }
    }
}

#[test]
fn threads_that_can_not_be_read_say_why() {
    let caption = |s: AppState| texts(&app(s, (1040.0, 1400.0)));
    assert!(caption(on(Hub::Monitor)).contains(&"Taking the first reading".into()));
    assert!(caption(monitor(State::Stale, 8)).contains(&"Not updating: it broke".into()));
    let failed = caption(monitor(State::Failed, 0));
    assert!(failed.contains(&"Not available: it broke".into()));
    assert!(!failed.iter().any(|t| t.contains("in use across")), "{failed:?}");
}

#[test]
fn every_hub_fits_its_window() {
    for &hub in Hub::ALL {
        for connected in [true, false] {
            for width in [560.0, 1040.0, 2200.0] {
                let mut state = on(hub);
                state.backend_connected = connected;
                let rt = app(state, (width, 720.0));
                for e in rt.elements() {
                    let [x, _, w, _] = e.rect;
                    assert!(
                        x >= -0.5 && x + w <= width + 0.5,
                        "{hub:?} at {width}: {} spans {x}..{}",
                        e.path,
                        x + w
                    );
                }
            }
        }
    }
}

#[test]
fn row_labels_and_controls_share_a_centre_line() {
    let rt = app(on(Hub::Network), (1040.0, 720.0));
    let elements = rt.elements();
    let centre = |suffix: &str| {
        let e = elements.iter().find(|e| e.path.ends_with(suffix)).unwrap_or_else(|| panic!("no {suffix}"));
        e.rect[1] + e.rect[3] / 2.0
    };
    let row = centre("net-fw");
    assert!((centre("net-fw/labels") - row).abs() <= 1.0);
    assert!((centre("net-fw/switch") - row).abs() <= 1.0);
}

#[test]
fn every_hub_opens_from_the_sidebar() {
    let mut rt = app(AppState::default(), (1040.0, 2000.0));
    for &hub in Hub::ALL {
        press(&mut rt, &format!("nav-{}", hub.slug()));
        assert_eq!(rt.state.active_hub, hub);
    }
}

#[test]
fn search_filters_the_sidebar_and_opens_the_first_match() {
    for width in [1040.0, 600.0] {
        let mut rt = app(AppState::default(), (width, 720.0));
        press(&mut rt, if width < 760.0 { "search-open" } else { "search" });
        assert!(rt.state.search.focused, "at {width}");
        for c in "blueto".chars() {
            rt.key(KeyEvent { key: Key::Text(c.into()), mods: Mods::default() });
        }
        settle(&mut rt);
        assert_eq!(rt.state.search_query, "blueto");
        assert!(rt.find("nav-bluetooth").is_some());
        assert!(rt.find("nav-home").is_none());
        rt.key(KeyEvent { key: Key::Enter, mods: Mods::default() });
        settle(&mut rt);
        assert_eq!(rt.state.active_hub, Hub::Bluetooth);
        assert!(rt.state.search_query.is_empty());
    }
}

/// Pressing a row takes focus from the empty search field, which must not fold the sidebar away
/// before the release lands.
#[test]
fn a_hub_opens_from_the_sidebar_search_unfolded() {
    let mut rt = app(AppState::default(), (600.0, 720.0));
    press(&mut rt, "search-open");
    let [x, y, w, h] = rt.elements().into_iter().find(|e| e.path.ends_with("nav-windows")).unwrap().rect;
    assert!(w > 150.0, "the sidebar did not unfold: {w}");
    let (x, y) = (x + w * 0.75, y + h / 2.0);
    rt.pointer_down(x, y);
    settle(&mut rt);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert_eq!(rt.state.active_hub, Hub::Windows);
}

#[test]
fn a_slider_follows_the_pointer_and_escape_puts_it_back() {
    let mut rt = app(on(Hub::Windows), (1040.0, 1400.0));
    let (x, y) = rt.find("gapsIn-slider").unwrap();
    rt.pointer_down(x, y);
    rt.pointer_move(x + 40.0, y);
    rt.frame(1.0 / 60.0);
    assert!(rt.state.settings.gaps_in > 24, "{}", rt.state.settings.gaps_in);
    rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.settings.gaps_in, 6);
    rt.pointer_up(x, y);
}

#[test]
fn pickers_choose_the_option_pressed() {
    let mut rt = app(on(Hub::Appearance), (1040.0, 1400.0));
    press(&mut rt, "theme-gruvbox");
    press(&mut rt, "accent-green");
    assert_eq!(rt.state.settings.theme, "gruvbox");
    assert_eq!(rt.state.settings.accent_color, "green");
}

/// What Atmos can't change is shown as the system reports it, never as stored.
#[test]
fn system_readings_are_shown_not_the_stored_settings() {
    let shown = |hub, metric, reading: Reading| {
        let mut s = on(hub);
        s.metrics.put(metric, reading);
        let rt = app(s, (1040.0, 900.0));
        let switches = ["bt-en", "snd-mute", "home-bluetooth"].iter().any(|key| {
            rt.elements().iter().any(|e| e.path.ends_with(key) && e.role == "switch")
        });
        assert!(!switches, "a reading on {hub:?} looks like a control");
        texts(&rt)
    };
    // The stored defaults are on, balanced and 65.
    let off = || single(State::Ok, Value::Flag(false));
    assert!(shown(Hub::Bluetooth, Metric::BluetoothPowered, off()).contains(&"Off".into()));
    assert!(shown(Hub::Home, Metric::BluetoothPowered, off()).contains(&"Off".into()));
    let profile = shown(Hub::Power, Metric::PowerProfile, single(State::Ok, Value::Text("performance".into())));
    assert!(profile.contains(&"Performance".into()) && !profile.contains(&"Balanced".into()));
    assert!(shown(Hub::Sound, Metric::AudioVolume, single(State::Ok, Value::Number(125.0))).contains(&"125%".into()));
    let stale = shown(Hub::Sound, Metric::AudioVolume, single(State::Stale, Value::Number(40.0)));
    assert!(stale.contains(&"40% a while ago: it broke".into()), "{stale:?}");
    let none = shown(Hub::Bluetooth, Metric::BluetoothPowered, reading(State::Unavailable, []));
    assert!(none.contains(&"Not available: it broke".into()));
}

#[test]
fn paired_devices_are_listed() {
    let shown = |rows: serde_json::Value| {
        let mut s = on(Hub::Bluetooth);
        let rows = rows.as_array().unwrap().clone();
        s.metrics.put(Metric::BluetoothDevices, Reading { rows, ..reading(State::Ok, []) });
        texts(&app(s, (1040.0, 900.0)))
    };
    let two = shown(serde_json::json!([
        {"address": "1", "name": "Headset", "connected": true, "battery": 80},
        {"address": "2", "name": "Mouse", "connected": false},
    ]));
    for want in ["Headset", "Connected, 80% battery", "Mouse", "Not connected"] {
        assert!(two.contains(&want.into()), "{two:?}");
    }
    let none = shown(serde_json::json!([]));
    assert!(none.contains(&"None".into()) && !none.contains(&"Not reported yet".into()), "{none:?}");
}

#[test]
fn the_day_chart_and_the_collecting_switch() {
    let mut s = on(Hub::Monitor);
    let caption = |s: AppState| texts(&app(s, (1040.0, 1600.0)));
    assert!(caption(on(Hub::Monitor)).contains(&"Reading".into()));
    s.metrics.put_history(Metric::CpuUsage, Err("no disk".into()));
    assert!(caption(s).contains(&"Not available: no disk".into()));

    let mut s = on(Hub::Monitor);
    // With a gap, and a reading at each end.
    let points = [0, 1, 2, 50, 287].map(|i| [f64::from(i) * 300_000.0, 20.0, 10.0, 60.0]);
    let history =
        History { from: 0, to: 86_400_000, step_ms: 300_000, points: [(String::new(), points.to_vec())].into() };
    s.metrics.put_history(Metric::CpuUsage, Ok(history));
    s.metrics.put(Metric::HistoryCollecting, single(State::Ok, Value::Flag(true)));
    let mut rt = app(s, (1040.0, 1600.0));
    assert!(texts(&rt).contains(&"Average, with the highest shaded".into()));
    let elements = rt.elements();
    let switch = elements.iter().find(|e| e.path.ends_with("mon-collect")).expect("no switch");
    assert_eq!(switch.role, "switch");
    // It shows what atmosd says: without one, pressing changes nothing.
    press(&mut rt, "mon-collect");
    assert_eq!(rt.state.metrics.get(Metric::HistoryCollecting).flag(), Some(true));
}

#[test]
fn offline_shows_no_made_up_readings() {
    let mut state = on(Hub::Home);
    state.backend_connected = false;
    let rt = app(state, (1040.0, 720.0));
    let shown: Vec<_> = rt.elements().into_iter().filter_map(|e| e.text).collect();
    assert!(shown.iter().any(|t| t == "—"));
    assert!(!shown.iter().any(|t| t.contains("GB") || t.contains("threads")), "{shown:?}");
}

/// The spelling atmosd uses, which differs from serde's camelCase.
#[test]
fn live_metrics_read_atmosd_memory_keys() {
    let live: LiveMetrics =
        serde_json::from_str(r#"{"cpuCores":32,"memTotalMB":128075,"memUsedMB":23597,"memAvailMB":104477}"#).unwrap();
    assert_eq!((live.mem_total_mb, live.mem_used_mb, live.mem_avail_mb), (128_075, 23_597, 104_477));
}

#[test]
fn kernel_release_is_cut_from_the_version_line() {
    let host = |kernel: &str| HostInfo { kernel: kernel.into(), ..HostInfo::default() };
    assert_eq!(host("Linux version 7.3.10-4-omarchy (linux@omarchy) (gcc").kernel_release(), "7.3.10-4-omarchy");
    assert_eq!(host("Linux").kernel_release(), "Linux");
}
