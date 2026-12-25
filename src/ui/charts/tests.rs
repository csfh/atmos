use super::HEIGHT;
use super::lines::{Line, highest};
use super::plot::strips;
use super::reading::{HOUR, Pointed, ago, ago_width};
use super::scale::{round_up, scale, tick};
use crate::metrics::{History, Metric, Unit};
use crate::state::Span;
use crate::theme::{LINES, type_};

/// They meet without a gap, and none has more than a few points.
#[test]
fn the_strips_make_up_the_whole_area() {
    for points in [2, 8, 9, 10, 17, 288] {
        let line: Vec<[f32; 2]> = (0..points).map(|i| [i as f32, (i % 7) as f32]).collect();
        let strips: Vec<_> = strips(&line).collect();
        let tops: Vec<_> = strips.iter().map(|strip| &strip[..strip.len() - 2]).collect();
        assert!(tops.iter().all(|top| (2..=9).contains(&top.len())), "{points}");
        assert!(tops.windows(2).all(|two| two[0].last() == two[1].first()), "{points}");
        let again: Vec<_> = tops.iter().flat_map(|top| &top[1..]).copied().collect();
        assert_eq!((tops[0][0], &again[..]), (line[0], &line[1..]));
        for (strip, top) in strips.iter().zip(&tops) {
            assert_eq!(strip[top.len()..], [[top[top.len() - 1][0], HEIGHT], [top[0][0], HEIGHT]]);
        }
    }
    assert_eq!(strips(&[[0.0, 0.0]]).count(), 0);
}

#[test]
fn a_time_is_told_as_closely_as_the_readings_are() {
    const MINUTE: i64 = 60 * 1000;
    let to = 1_800_000_000_000;
    for (span, before, want) in [
        (Span::Hour, 0, "Just now"),
        (Span::Hour, 20 * 1000, "Just now"),
        (Span::Hour, 36 * MINUTE + 17_000, "36 minutes ago"),
        (Span::Hour, HOUR, "1 hour ago"),
        (Span::Day, 5 * MINUTE, "5 minutes ago"),
        (Span::Day, 61 * MINUTE, "1 hour 1 minute ago"),
        (Span::Day, 12 * HOUR + 35 * MINUTE, "12 hours 35 minutes ago"),
        // As the axis says it.
        (Span::Day, 24 * HOUR, "24 hours ago"),
        (Span::Month, 15 * HOUR + 20 * MINUTE, "15 hours ago"),
        (Span::Month, 18 * 24 * HOUR + HOUR, "18 days 1 hour ago"),
        (Span::Month, 30 * 24 * HOUR, "30 days ago"),
    ] {
        let (length, steps) = span.steps();
        let history = History { from: to - length, to, step_ms: length / i64::from(steps), ..History::default() };
        assert_eq!(ago(&history, (to - before) as f64), want);
        // Any other time takes no more room.
        for minute in 0..length / MINUTE {
            let said = ago(&history, (to - minute * MINUTE) as f64);
            let width = rune::text::advance(&said, type_::STRONG);
            assert!(width <= ago_width(&history).max(108.0) + 0.5, "{said}: {width}");
        }
    }
}

#[test]
fn the_pointer_is_on_the_nearest_reading() {
    let q = |t: f64, v: f64| [t, v, v, v];
    let history = History { from: 0, to: 1000, step_ms: 100, points: Default::default() };
    let (a, b) = ([q(0.0, 1.0), q(100.0, 2.0), q(900.0, 3.0)], [q(100.0, 7.0)]);
    let lines: [Line; 2] = [("a", &a), ("b", &b)];
    let at = |x| {
        let p = Pointed::at(&history, &lines, x);
        ((p.x * 1000.0).round(), p.time.round(), p.values)
    };
    assert_eq!(at(0.0), (0.0, 0.0, vec![Some(1.0), None]));
    assert_eq!(at(0.08), (100.0, 100.0, vec![Some(2.0), Some(7.0)]));
    // In a gap there is only the time, and that is where the pointer is.
    assert_eq!(at(0.5), (500.0, 500.0, vec![None, None]));
    assert_eq!(at(1.0), (900.0, 900.0, vec![Some(3.0), None]));
}

#[test]
fn a_chart_shows_the_highest_lines_and_all_of_a_share() {
    let points = |v: f64| vec![[0.0, v, v, v]];
    let names = ["a", "b", "c", "d", "e", "f"];
    let history = History {
        points: names.iter().enumerate().map(|(i, n)| (n.to_string(), points(i as f64 * 20.0))).collect(),
        ..History::default()
    };
    let (lines, which) = highest(Metric::GpuUsage, &history, |_| true);
    assert_eq!(lines.iter().map(|(n, _)| *n).collect::<Vec<_>>(), ["c", "d", "e", "f"]);
    assert_eq!(which, "The 4 highest of 6");
    assert_eq!(scale(Metric::CpuUsage, Unit::Percent, &lines), 100.0);
    assert_eq!(scale(Metric::SensorsTemperature, Unit::Celsius, &lines), 120.0);
    assert_eq!(scale(Metric::SensorsTemperature, Unit::Celsius, &[]), 60.0);
}

#[test]
fn what_is_measured_goes_before_what_was() {
    let line = |name: &str, peak: f64| (name.to_string(), vec![[0.0, peak, peak, peak]]);
    let history = |points| History { from: 0, to: 1000, step_ms: 1000, points };
    let names = |history: &History, now: &[&str]| {
        let (lines, which) = highest(Metric::GpuUsage, history, |name| now.contains(&name));
        (lines.iter().map(|(name, _)| name.to_string()).collect::<Vec<_>>().join(" "), which)
    };
    let many = history([("a", 9.0), ("b", 8.0), ("c", 1.0), ("d", 2.0), ("e", 3.0)].map(|(n, v)| line(n, v)).into());
    assert_eq!(names(&many, &["a", "b", "c", "d", "e"]), ("a b d e".into(), "The 4 highest of 5".into()));
    assert_eq!(names(&many, &["c", "d", "e"]), ("c d e".into(), String::new()));
    // Nothing was read yet.
    assert_eq!(names(&many, &[]), ("a b d e".into(), "The 4 highest of 5".into()));
    // There is room for the one that is gone.
    let few = history([("a", 9.0), ("c", 1.0)].map(|(n, v)| line(n, v)).into());
    assert_eq!(names(&few, &["c"]), ("a c".into(), String::new()));
}

#[test]
fn sensors_that_say_little_make_room() {
    let shown = |metric, all: &[(&str, f64)]| {
        let points = all.iter().map(|(name, v)| (name.to_string(), vec![[0.0, *v, *v, *v]])).collect();
        let history = History { points, ..History::default() };
        let (lines, which) = highest(metric, &history, |_| true);
        (lines.iter().map(|(name, _)| name.to_string()).collect::<Vec<_>>(), which)
    };
    // Connectors without a fan, but not all the fans of a machine that is at rest.
    let fans = shown(Metric::SensorsFans, &[("Mainboard 1", 900.0), ("Mainboard 2", 0.0), ("RX 6900", 1200.0)]);
    assert_eq!(fans, (vec!["Mainboard 1".into(), "RX 6900".into()], String::new()));
    assert_eq!(shown(Metric::SensorsFans, &[("1", 0.0), ("2", 0.0)]).0.len(), 2);

    let mut all = vec![
        ("AMD Radeon Graphics", 40.0),
        ("AMD Radeon RX 6900 XT", 61.0),
        ("AMD Radeon RX 6900 XT hot spot", 95.0),
        ("AMD Radeon RX 6900 XT memory", 66.0),
        ("Mainboard near processor", 88.0),
        ("Mainboard processor estimate", 90.0),
        ("Processor", 89.0),
    ];
    let hottest =
        ["AMD Radeon Graphics", "AMD Radeon RX 6900 XT hot spot", "Mainboard processor estimate", "Processor"];
    let (names, which) = shown(Metric::SensorsTemperature, &all);
    assert_eq!((names, which.as_str()), (hottest.map(String::from).to_vec(), "The hottest sensor of each device"));
    all.push(("Wi-Fi", 50.0));
    let (names, which) = shown(Metric::SensorsTemperature, &all);
    assert!(names.contains(&"Wi-Fi".into()) && names.len() == LINES, "{names:?}");
    assert_eq!(which, "The 4 hottest of 5 devices");
    // All of a few are shown.
    assert_eq!(shown(Metric::SensorsTemperature, &all[1..5]).0.len(), 4);
}

/// The top of a scale and the middle of it.
#[test]
fn a_scale_has_round_numbers() {
    let said = |unit, value| {
        let top = round_up(unit, value);
        assert!(top >= value * 0.999 && top <= value * 2.0, "{value} up to {top}");
        [tick(unit, top), tick(unit, top / 2.0)]
    };
    const MB: f64 = 1e6;
    assert_eq!(said(Unit::Percent, 100.0), ["100%", "50%"]);
    assert_eq!(said(Unit::Celsius, 60.0), ["60 °C", "30 °C"]);
    assert_eq!(said(Unit::Celsius, 97.0), ["100 °C", "50 °C"]);
    assert_eq!(said(Unit::Factor, 1.0), ["1", "0.5"]);
    assert_eq!(said(Unit::Factor, 46.2), ["50", "25"]);
    assert_eq!(said(Unit::Watts, 20.0), ["20 W", "10 W"]);
    assert_eq!(said(Unit::Rpm, 4300.0), ["5000 RPM", "2500 RPM"]);
    assert_eq!(said(Unit::BytesPerSecond, MB), ["1 MB/s", "500 KB/s"]);
    assert_eq!(said(Unit::BytesPerSecond, 2.3 * MB), ["3 MB/s", "1.5 MB/s"]);
    assert_eq!(said(Unit::BytesPerSecond, 1010.0 * MB), ["2 GB/s", "1 GB/s"]);
    assert_eq!(said(Unit::BytesPerSecond, 924.0 * MB), ["1 GB/s", "500 MB/s"]);
    for i in 1..4000 {
        let value = f64::from(i * i) * 999.0;
        let [top, _] = said(Unit::BytesPerSecond, value);
        // What is written there is the number that it is at.
        let (number, unit) = top.split_once(' ').unwrap();
        let one = [("KB/s", 1e3), ("MB/s", MB), ("GB/s", 1e3 * MB)].iter().find(|(u, _)| *u == unit).unwrap().1;
        let written = number.parse::<f64>().unwrap() * one;
        assert!((written / round_up(Unit::BytesPerSecond, value) - 1.0).abs() < 1e-9, "{top} for {value}");
    }
}
