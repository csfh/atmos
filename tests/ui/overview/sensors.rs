//! Temperatures, fans and the memory of graphics cards.

use crate::{app, machine, press, reading, rect_of, settle, texts, write};
use atmos::metrics::{Metric, Reading, State};
use atmos::{AppState, Hub};
use rune::Runtime;
use serde_json::json;

/// What stands still is said in words. A zero could be a sensor that doesn't work.
#[test]
fn a_fan_that_rests_says_so() {
    let mut s = machine(Hub::Monitor);
    let fans = [("Rear".to_string(), 0.0), ("Front".to_string(), 900.0)];
    s.metrics.put(Metric::SensorsFans, reading(State::Ok, fans));
    let all = texts(&app(s, (1040.0, 5000.0)));
    let after = |name: &str| all[all.iter().rposition(|t| t == name).unwrap() + 1..][0].clone();
    assert_eq!((after("Rear"), after("Front")), ("Stopped".into(), "900 RPM".into()));
}

/// Temperatures, fans and graphics memory are apart, as one card may have all three. A machine
/// without one of them says so.
#[test]
fn each_kind_of_sensor_has_a_section() {
    let mut s = machine(Hub::Monitor);
    let one = |v: f64| reading(State::Ok, [("Card".to_string(), v)]);
    s.metrics.put(Metric::SensorsTemperature, one(47.0));
    s.metrics.put(Metric::SensorsLimits, reading(State::Unavailable, []));
    s.metrics.put(Metric::SensorsFans, reading(State::Ok, []));
    s.metrics.put(Metric::GpuMemoryUsed, one(1_073_741_824.0));
    let all = texts(&app(s, (1040.0, 5000.0)));
    let from = all.iter().position(|t| t == "Temperature sensors").unwrap();
    let want = ["Temperature sensors", "Sensor", "Temperature", "Card", "47 °C", "Fan speeds", "No fans"];
    assert_eq!(all[from..][..7], want);
    assert_eq!(all[from + 7..][..3], ["Graphics memory in use", "Card", "1.0 GB"]);
}

/// Each temperature stands beside how hot its sensor may get, below the names of both. One that is as hot is red,
/// and one without a limit has only what it measures.
#[test]
fn temperatures_are_told_with_their_limits() {
    let mut s = machine(Hub::Monitor);
    let now = [("Card".to_string(), 53.2), ("Drive".to_string(), 94.0), ("Wi-Fi".to_string(), 40.0)];
    s.metrics.put(Metric::SensorsTemperature, reading(State::Ok, now));
    let limits = [("Card".to_string(), 110.0), ("Drive".to_string(), 93.85)];
    s.metrics.put(Metric::SensorsLimits, reading(State::Ok, limits));
    let rt = app(s, (560.0, 5000.0));
    let all = texts(&rt);
    let from = all.iter().position(|t| t == "Temperature sensors").unwrap();
    let want =
        ["Sensor", "Temperature", "Limit", "Card", "53 °C", "110 °C", "Drive", "94 °C", "94 °C", "Wi-Fi", "40 °C"];
    assert_eq!(all[from + 1..][..want.len()], want);
    // The columns end where their names do.
    let end = |path: &str| {
        let [x, _, w, _] = rect_of(&rt, path);
        x + w
    };
    let list = "list sensors.temperature";
    assert!((end(&format!("/{list} heads/columns/Temperature")) - end(&format!("/{list} Card value"))).abs() < 1.0);
    assert!((end("/amount-box/Limit") - end(&format!("/{list} Card/control/amount-box/words"))).abs() < 1.0);
    let color = |name: &str| {
        let all = rt.elements();
        all.iter().find(|e| e.path.ends_with(&format!("/{list} {name} value"))).unwrap().text_color
    };
    assert_eq!(color("Card"), color("Wi-Fi"));
    assert_ne!(color("Card"), color("Drive"));
}

/// Many sensors can be searched, and be in the order of how hot they are, as other long lists.
#[test]
fn the_hottest_sensor_can_be_first() {
    let list = "list sensors.temperature";
    let sensors = |count: usize| {
        let mut s = machine(Hub::Monitor);
        let now = (0..count).map(|i| (format!("Sensor {i:02}"), 40.0 + ((i * 7) % 12) as f64 + 0.1 * i as f64));
        s.metrics.put(Metric::SensorsTemperature, reading(State::Ok, now.collect::<Vec<_>>()));
        s.metrics.put(Metric::SensorsLimits, reading(State::Ok, [("Sensor 00".to_string(), 110.0)]));
        app(s, (1040.0, 5000.0))
    };
    let names = |rt: &Runtime<AppState>| {
        let named = |t: &String| t.strip_prefix("Sensor ").filter(|n| n.len() == 2).map(str::to_string);
        texts(rt).iter().filter_map(named).collect::<Vec<_>>()
    };
    let few = sensors(6);
    assert!(few.find(&format!("{list} order-Temperature")).is_none(), "all of them are in sight");
    let mut rt = sensors(12);
    let by_name = names(&rt);
    assert!(by_name.is_sorted() && by_name.len() == 12, "{by_name:?}");
    press(&mut rt, &format!("{list} order-Temperature"));
    settle(&mut rt);
    let hottest = names(&rt);
    // The numbers are those of i * 7 modulo 12.
    assert_eq!((hottest[0].as_str(), hottest[11].as_str()), ("05", "00"), "{hottest:?}");
    press(&mut rt, &format!("{list} order-Sensor"));
    settle(&mut rt);
    assert_eq!(names(&rt), by_name);
    press(&mut rt, list);
    write(&mut rt, "sensor 07");
    settle(&mut rt);
    assert_eq!(names(&rt), ["07"]);
}

/// Graphics memory is told of how much there is, with a bar as for a disk. A card that doesn't tell its total, or
/// one that can't be right, has only the number.
#[test]
fn graphics_memory_is_told_of_all_there_is() {
    const GB: f64 = 1_073_741_824.0;
    let used = [("Large".to_string(), 4.0 * GB), ("Odd".to_string(), 2.0 * GB), ("Silent".to_string(), GB)];
    let card = |name: &str, memory: Option<f64>| json!({"address": name, "name": name, "driver": "", "memory": memory});
    let rows = vec![card("Large", Some(16.0 * GB)), card("Odd", Some(GB)), card("Silent", None)];
    for width in [560.0, 1040.0] {
        let mut s = machine(Hub::Monitor);
        s.metrics.put(Metric::GpuMemoryUsed, reading(State::Ok, used.clone()));
        s.metrics.put(Metric::HardwareGraphics, Reading { rows: rows.clone(), ..reading(State::Ok, []) });
        let rt = app(s, (width, 5000.0));
        let all = texts(&rt);
        let from = all.iter().position(|t| t == "Graphics memory in use").unwrap();
        assert_eq!(all[from + 1..][..6], ["Large", "4.0 GB of 16 GB", "Odd", "2.0 GB", "Silent", "1.0 GB"], "{width}");
        let bars =
            rt.elements().iter().filter(|e| e.path.contains("list gpu.memory_used") && e.role == "meter").count();
        assert_eq!(bars, 1, "{width}");
    }
}
