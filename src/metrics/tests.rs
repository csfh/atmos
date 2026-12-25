use std::collections::BTreeMap;

use super::call::Call;
use super::feed::Feed;
use super::history::{Chart, History};
use super::link::{Link, News};
use super::reading::{Reading, State};
use super::unit::{span, storage, whole};
use super::value::Value;
use super::{Action, BluetoothDevicesRow, Metric, Unit};

/// atmosd first says of everything that it is still reading it. After it was started again a page would be
/// empty for that long.
#[test]
fn what_was_read_stays_until_it_is_read_again() {
    const METRIC: Metric = Metric::InputSensitivity;
    let mut feed = Feed::default();
    feed.watch(&[METRIC]);
    let arrives = |feed: &mut Feed, state: State, value: Option<f64>| {
        let values = value.into_iter().map(|v| (String::new(), Value::Number(v))).collect();
        feed.arrives(METRIC, Reading { state, values, ..Reading::default() });
        (feed.receive(), feed.number(METRIC), feed.awaits(METRIC))
    };
    assert_eq!(arrives(&mut feed, State::Pending, None), (false, None, true));
    assert_eq!(arrives(&mut feed, State::Ok, Some(0.5)), (true, Some(0.5), false));
    feed.lose(Some("the Atmos service stopped"));
    feed.lose(None);
    assert_eq!(arrives(&mut feed, State::Pending, None), (true, Some(0.5), true));
    assert_eq!(arrives(&mut feed, State::Pending, None), (false, Some(0.5), true));
    assert_eq!(arrives(&mut feed, State::Ok, Some(0.25)), (true, Some(0.25), false));
}

/// While audio is started again there are no speakers for a moment. The page doesn't lose their settings for
/// that, and says so afterwards if they are still missing.
#[test]
fn sound_stays_while_it_is_started_again() {
    const METRIC: Metric = Metric::AudioVolume;
    let mut feed = Feed::default();
    feed.watch(&[METRIC]);
    let arrives = |feed: &mut Feed, state: State, value: Option<f64>| {
        let values = value.into_iter().map(|v| (String::new(), Value::Number(v))).collect();
        feed.arrives(METRIC, Reading { state, values, ..Reading::default() });
        (feed.receive(), feed.number(METRIC), feed.get(METRIC).state)
    };
    feed.run(&Call::new(Action::AudioRestart));
    assert_eq!(arrives(&mut feed, State::Ok, Some(80.0)).1, Some(80.0), "nothing was there before");
    for (last, after) in [(Some(80.0), State::Ok), (None, State::Unavailable)] {
        feed.link = None;
        feed.run(&Call::new(Action::AudioRestart));
        assert_eq!(arrives(&mut feed, State::Unavailable, None), (false, Some(80.0), State::Ok));
        assert_eq!(arrives(&mut feed, after, last), (false, Some(80.0), State::Ok));
        feed.link = None;
        feed.finish(Action::AudioRestart.name(), "");
        assert_eq!((feed.receive(), feed.number(METRIC), feed.get(METRIC).state), (last.is_none(), last, after));
    }
}

#[test]
fn long_times_are_told_in_months_and_years() {
    let hours = [(1.0, "1 hour"), (47.0, "47 hours"), (48.0, "2 days"), (900.0, "37 days"), (12_000.0, "16 months")];
    for (hours, want) in hours.into_iter().chain([(17_540.0, "2 years"), (26_000.0, "2 years")]) {
        assert_eq!(span(hours * 3600.0), want);
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64();
    for (days, want) in [(3.0, "3 d ago"), (59.0, "59 d ago"), (61.0, "2 months ago"), (412.0, "13 months ago")] {
        assert_eq!(Unit::Moment.format((now - days * 86_400.0) * 1000.0), want);
    }
}

#[test]
fn units_are_written_one_way() {
    for (unit, value, want) in [
        (Unit::Percent, 12.4, "12%"),
        (Unit::Count, 60.0, "60"),
        (Unit::Count, 4096.0, "4096"),
        (Unit::Count, 524_288.0, "524,288"),
        (Unit::Count, -1_048_576.0, "-1,048,576"),
        (Unit::Bytes, 512.0, "512 B"),
        (Unit::Bytes, 106_744_881_152.0, "99.4 GB"),
        (Unit::Bytes, 0.0, "0 B"),
        (Unit::Bytes, 999.0, "999 B"),
        (Unit::Bytes, 1000.0, "1.0 KB"),
        (Unit::Bytes, 99.96 * 1024.0, "100 KB"),
        (Unit::Bytes, 999.4 * 1024.0, "999 KB"),
        (Unit::Bytes, 999.6 * 1024.0, "1.0 MB"),
        (Unit::Bytes, 1024.0 * 1024.0, "1.0 MB"),
        (Unit::Bytes, 5000.0 * 1024f64.powi(4), "5000 TB"),
        (Unit::BytesPerSecond, 1500.0, "1.5 KB/s"),
        (Unit::BytesPerSecond, 999.6e3, "1.0 MB/s"),
        (Unit::Hertz, 5_100_000_000.0, "5.10 GHz"),
        (Unit::Celsius, 41.6, "42 °C"),
        (Unit::Seconds, 0.0, "0 s"),
        (Unit::Seconds, 300.0, "5 min"),
        (Unit::Seconds, 4800.0, "1 h 20 min"),
        (Unit::Seconds, 86_460.0, "1 d"),
        (Unit::Factor, 1.25, "1.25"),
        (Unit::Factor, 2.0, "2"),
    ] {
        assert_eq!(unit.format(value), want);
    }
}

/// A drive has the size that is printed on it, and memory too, though they count differently.
#[test]
fn drives_and_memory_have_the_size_on_their_label() {
    assert_eq!(storage(4_000_787_030_016.0), "4.0 TB");
    assert_eq!(storage(1_000_204_886_016.0), "1.0 TB");
    assert_eq!(storage(512_110_190_592.0), "512 GB");
    assert_eq!(Unit::Bytes.format(16.0 * 1024f64.powi(3)), "16.0 GB");
    assert_eq!(whole(storage(4_000_787_030_016.0)), "4 TB");
    assert_eq!(whole(storage(2_143_281_152.0)), "2.1 GB");
    assert_eq!(whole(storage(500_107_862_016.0)), "500 GB");
}

/// Until every chart of another time span is there, all of them show the one before.
#[test]
fn the_charts_go_over_to_another_time_span_together() {
    const HOUR: i64 = 3_600_000;
    let charts = |span_ms| [Metric::CpuUsage, Metric::SystemLoad].map(|metric| Chart { metric, span_ms, points: 9 });
    let mut feed = Feed::default();
    let arrives = |feed: &mut Feed, metric, span: Result<i64, &str>| {
        let history = span.map(|to| History { from: 0, to, step_ms: 1, points: BTreeMap::new() });
        feed.link = Some(Link::told(vec![News::History(metric, history.map_err(String::from))]));
        let changed = feed.receive();
        let shown = [Metric::CpuUsage, Metric::SystemLoad]
            .map(|metric| feed.history(metric).map(|found| found.map(|h| h.to / HOUR).unwrap_or(-1)));
        (changed, shown)
    };
    // What isn't there yet is shown as it comes.
    feed.follow_charts(&charts(24 * HOUR), 0.0);
    assert_eq!(arrives(&mut feed, Metric::CpuUsage, Ok(24 * HOUR)), (true, [Some(24), None]));
    assert_eq!(arrives(&mut feed, Metric::SystemLoad, Ok(24 * HOUR)), (true, [Some(24), Some(24)]));
    feed.follow_charts(&charts(HOUR), 0.0);
    assert_eq!(arrives(&mut feed, Metric::SystemLoad, Ok(HOUR)), (false, [Some(24), Some(24)]));
    // Late, and about a time span that nobody looks at any more.
    assert_eq!(arrives(&mut feed, Metric::CpuUsage, Ok(24 * HOUR)), (false, [Some(24), Some(24)]));
    assert_eq!(arrives(&mut feed, Metric::CpuUsage, Ok(HOUR)), (true, [Some(1), Some(1)]));
    // One that can't be read is there too. Half of a time span that was left again is forgotten.
    feed.follow_charts(&charts(24 * HOUR), 0.0);
    assert_eq!(arrives(&mut feed, Metric::SystemLoad, Err("no")), (false, [Some(1), Some(1)]));
    feed.follow_charts(&charts(HOUR), 0.0);
    assert_eq!(arrives(&mut feed, Metric::CpuUsage, Ok(HOUR)), (true, [Some(1), Some(1)]));
    feed.follow_charts(&charts(24 * HOUR), 0.0);
    assert_eq!(arrives(&mut feed, Metric::CpuUsage, Ok(24 * HOUR)), (false, [Some(1), Some(1)]));
    assert_eq!(arrives(&mut feed, Metric::SystemLoad, Err("no")), (true, [Some(24), Some(-1)]));
}

#[test]
fn a_reading_has_the_type_atmosd_sent() {
    let read = |json: &str| serde_json::from_str::<Reading>(json).unwrap();
    let on = read(r#"{"name":"a","state":"ok","at":1,"values":{"":true}}"#);
    assert_eq!((on.flag(), on.number()), (Some(true), None));
    assert_eq!(Metric::BluetoothPowered.format(on.value().unwrap()), "On");
    let volume = read(r#"{"name":"a","state":"ok","at":1,"values":{"":65}}"#);
    assert_eq!(Metric::AudioVolume.format(volume.value().unwrap()), "65%");

    let mut feed = Feed::default();
    assert!(feed.table::<BluetoothDevicesRow>().is_empty());
    let rows = r#"{"state":"ok","at":1,"rows":[{"address":"1","name":"Headset","kind":"Headset","connected":true,"battery":80},
        {"address":"2","name":"Mouse","kind":"Mouse","connected":false}]}"#;
    feed.put(Metric::BluetoothDevices, read(rows));
    let rows = feed.table::<BluetoothDevicesRow>();
    assert_eq!((rows[0].battery, rows[1].battery, rows[1].name.as_str()), (Some(80.0), None, "Mouse"));
}

#[test]
fn losing_atmosd_keeps_what_was_read() {
    let mut had =
        Reading { state: State::Ok, at: 1, values: [(String::new(), Value::Number(4.0))].into(), ..Reading::default() };
    let mut never = Reading::default();
    // A table with no rows was read all the same.
    let mut empty = Reading { state: State::Ok, at: 1, ..Reading::default() };
    // This machine still has none.
    let why = Some("no battery".to_string());
    let mut lacks = Reading { state: State::Unavailable, at: 1, reason: why.clone(), ..Reading::default() };
    [&mut empty, &mut had, &mut never, &mut lacks].into_iter().for_each(Reading::lose);
    assert_eq!(empty.state, State::Stale);
    assert_eq!((had.state, had.number(), &had.reason), (State::Stale, Some(4.0), &None));
    assert_eq!((never.state, never.value()), (State::Pending, None));
    assert_eq!((lacks.state, lacks.reason), (State::Unavailable, why));
}
